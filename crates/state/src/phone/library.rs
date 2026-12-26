use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, bail};
use gpui::{App, Context, Task};
use music::{ItemId, Playlist, Track, TrackId};
use sha2::{Digest as _, Sha256};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Utf8Bytes;

use super::token::{Token, hex};
use super::wire::{self, Browse, Entry, Kind, Listed, Page};
use super::{Phone, Work};
use crate::library::LibraryEvent;
use crate::side_shelves::with_side_likes;
use crate::{
    Library, LibraryPart, LibraryState, Network, Origin, Playback, SessionEvent, Shelf, Sonora,
    Whence, whole_liked,
};

const LISTS: usize = 500;
const PAGE: usize = 100;
const HANDLE: usize = 12;
const COALESCE: Duration = Duration::from_millis(500);
const FRESH: Duration = Duration::from_secs(60);
const PATIENCE: Duration = Duration::from_secs(60);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum List {
    Liked { local: bool },
    Playlist(ItemId),
}

impl List {
    fn local(&self) -> bool {
        match self {
            Self::Liked { local } => *local,
            Self::Playlist(id) => id.is_local(),
        }
    }

    fn handle(&self, token: &Token) -> String {
        let name = match self {
            Self::Liked { local } => format!("liked {local}"),
            Self::Playlist(id) => format!("playlist {} {id}", id.is_local()),
        };
        let digest = Sha256::digest(format!("{} {name}", token.text()));
        hex(&digest[..HANDLE])
    }

    fn played(origin: &Origin) -> Option<Self> {
        match origin.whence {
            Whence::Playlist => Some(Self::Playlist(origin.id.clone())),
            Whence::Saved => Some(Self::Liked { local: false }),
            Whence::Local if origin.name.is_some() => Some(Self::Liked { local: true }),
            _ => None,
        }
    }

    fn origin(&self, cx: &Context<Phone>, phone: &Phone) -> Origin {
        match self {
            Self::Liked { local: true } => {
                Origin::local().named(i18n::lookup("library-liked-songs", None))
            }
            Self::Liked { local: false } => Origin::saved(),
            Self::Playlist(id) => {
                let origin = Origin::playlist(id.clone());
                match phone.sources.library.read(cx).playlist(id) {
                    Some(playlist) => origin.named(playlist.name.clone()),
                    None => origin,
                }
            }
        }
    }
}

struct Row {
    reading: u64,
    at: usize,
}

impl Row {
    fn text(&self) -> String {
        format!("{}-{}", self.reading, self.at)
    }

    fn read(text: &str) -> Option<Self> {
        let (reading, at) = text.split_once('-')?;
        Some(Self {
            reading: reading.parse().ok()?,
            at: at.parse().ok()?,
        })
    }
}

struct Open {
    handle: String,
    list: List,
    reading: u64,
    offset: usize,
    songs: Option<Arc<Vec<Track>>>,
    since: Instant,
    stale: bool,
    given: Range<usize>,
    marked: Option<(Spot, Option<usize>)>,
    _load: Option<Task<()>>,
}

#[derive(Clone, PartialEq)]
struct Spot {
    song: TrackId,
    uid: Option<String>,
    revision: u64,
}

pub(super) struct Visitor {
    news: mpsc::Sender<Utf8Bytes>,
    browses: bool,
    open: Option<Open>,
}

impl Visitor {
    pub(super) fn new(news: mpsc::Sender<Utf8Bytes>) -> Self {
        Self {
            news,
            browses: false,
            open: None,
        }
    }

    fn tell(&self, text: Utf8Bytes) -> bool {
        self.news.try_send(text).is_ok()
    }
}

#[derive(Default)]
pub(super) struct Books {
    visitors: HashMap<u64, Visitor>,
    handles: HashMap<List, String>,
    lists: HashMap<String, List>,
    told: Utf8Bytes,
    readings: u64,
    due: Option<Task<()>>,
}

impl Books {
    #[cfg(test)]
    pub(super) fn idle(&self) -> bool {
        self.visitors.is_empty() && self.handles.is_empty() && self.due.is_none()
    }

    pub(super) fn welcome(&mut self, phone: u64, visitor: Visitor) {
        self.visitors.insert(phone, visitor);
    }

    pub(super) fn part(&mut self) {
        self.visitors.retain(|_, visitor| !visitor.news.is_closed());
    }

    fn tell(&mut self, phone: u64, text: impl Into<Utf8Bytes>) {
        if self
            .visitors
            .get(&phone)
            .is_some_and(|visitor| !visitor.tell(text.into()))
        {
            self.visitors.remove(&phone);
        }
    }

    fn handle(&mut self, list: &List, token: &Token) -> String {
        if let Some(handle) = self.handles.get(list) {
            return handle.clone();
        }
        let handle = list.handle(token);
        self.handles.insert(list.clone(), handle.clone());
        self.lists.insert(handle.clone(), list.clone());
        handle
    }

    fn drop_lists(&mut self, gone: impl Fn(&List) -> bool) {
        self.lists.retain(|_, list| !gone(list));
        self.handles.retain(|list, _| !gone(list));
        let closed: Vec<_> = self
            .visitors
            .iter_mut()
            .filter(|(_, visitor)| visitor.open.as_ref().is_some_and(|open| gone(&open.list)))
            .filter_map(|(phone, visitor)| Some((*phone, visitor.open.take()?.handle)))
            .collect();
        for (phone, handle) in closed {
            self.tell(phone, wire::list_failed(&handle, 0));
        }
    }

    fn mark_stale(&mut self, changed: impl Fn(&Open) -> bool) {
        for visitor in self.visitors.values_mut() {
            if let Some(open) = &mut visitor.open
                && changed(open)
            {
                open.stale = true;
            }
        }
    }
}

impl Phone {
    pub(super) fn follow_library(&self, cx: &mut Context<Self>) {
        cx.observe(&self.sources.library, |this, library, cx| {
            let library = library.read(cx);
            let liked = |local| favorites(library, local, cx);
            this.books
                .mark_stale(|open| match (&open.list, &open.songs) {
                    (List::Liked { local }, Some(songs)) => {
                        liked(*local).is_some_and(|liked| !Arc::ptr_eq(&liked, songs))
                    }
                    _ => false,
                });
            this.tell_library_soon(cx);
        })
        .detach();
        cx.subscribe(&self.sources.library, |this, _, event, _| {
            let changed = match event {
                LibraryEvent::TrackAdded { playlist }
                | LibraryEvent::TracksDropped { playlist, .. }
                | LibraryEvent::TracksHeld { playlist, .. }
                | LibraryEvent::TracksRestored { playlist, .. }
                | LibraryEvent::PlaylistChanged(playlist)
                | LibraryEvent::PlaylistChangedRemotely(playlist, _)
                | LibraryEvent::PlaylistReordered(playlist) => playlist,
                _ => return,
            };
            let changed = List::Playlist(changed.clone());
            this.books.mark_stale(|open| open.list == changed);
        })
        .detach();
        cx.subscribe(&self.sources.session, |this, _, event, cx| match event {
            SessionEvent::SignedOut | SessionEvent::SignedIn => this.turn_over(cx),
            SessionEvent::LocalChanged => {
                this.books.mark_stale(|open| open.list.local());
                this.tell_library_soon(cx);
            }
            SessionEvent::Reconnected | SessionEvent::WentOffline => {}
        })
        .detach();
    }

    fn turn_over(&mut self, cx: &mut Context<Self>) {
        self.books.drop_lists(|_| true);
        self.books.told = Utf8Bytes::default();
        self.art = None;
        self.drawing = None;
        if let Some(server) = &self.server {
            server.hub.covers().clear();
        }
        self.refresh(true, cx);
        self.tell_library_soon(cx);
    }

    pub(super) fn playing_list(&self, cx: &App) -> Option<String> {
        if self.books.handles.is_empty() {
            return None;
        }
        let playback = self.sources.playback.read(cx);
        let origin = playback.shown_origin(cx);
        let origin = origin.or_else(|| playback.liked_origin(cx))?;
        self.books.handles.get(&List::played(&origin)?).cloned()
    }

    pub(super) fn browse(&mut self, phone: u64, asked: Browse, cx: &mut Context<Self>) {
        match asked {
            Browse::Library => {
                let Some(visitor) = self.books.visitors.get_mut(&phone) else {
                    return;
                };
                if std::mem::replace(&mut visitor.browses, true) {
                    self.retry_library(cx);
                }
                let before = self.books.told.clone();
                self.tell_library(cx);
                if self.books.told == before {
                    self.books.tell(phone, before);
                    self.refresh(false, cx);
                }
            }
            Browse::Open { id, offset } => self.open(phone, id, offset, cx),
            Browse::PlayList { id, shuffle } => {
                self.play_list(phone, &id, shuffle, cx);
                self.refresh(true, cx);
            }
            Browse::PlayFrom { id, item } => {
                self.play_from(phone, &id, &item, cx);
                self.refresh(true, cx);
            }
        }
    }

    fn library_failed(&self, shelf: Shelf, cx: &App) -> bool {
        let library = self.sources.library.read(cx);
        let state = library.state(shelf);
        state.playlists().is_empty()
            && (matches!(state, LibraryState::Failed(_))
                || library.part_failed(shelf, LibraryPart::Playlists))
    }

    fn retry_library(&mut self, cx: &mut Context<Self>) {
        for shelf in [Shelf::Streaming, Shelf::Local] {
            if self.library_failed(shelf, cx) {
                self.sources
                    .library
                    .update(cx, |library, cx| library.refresh(shelf, cx));
            }
        }
    }

    fn tell_library_soon(&mut self, cx: &mut Context<Self>) {
        let watched = self.books.visitors.values().any(|visitor| visitor.browses);
        if !watched || self.books.due.is_some() {
            return;
        }
        self.books.due = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(COALESCE).await;
            this.update(cx, |this, cx| {
                this.books.due = None;
                this.tell_library(cx);
            })
            .ok();
        }));
    }

    fn tell_library(&mut self, cx: &mut Context<Self>) {
        let before = self.books.told.clone();
        self.read_library(cx);
        if self.books.told == before {
            return;
        }
        let watching: Vec<u64> = self
            .books
            .visitors
            .iter()
            .filter(|(_, visitor)| visitor.browses)
            .map(|(phone, _)| *phone)
            .collect();
        for phone in watching {
            let told = self.books.told.clone();
            self.books.tell(phone, told);
        }
        self.refresh(false, cx);
    }

    fn read_library(&mut self, cx: &mut Context<Self>) {
        let Some(token) = &self.token else {
            return;
        };
        let library = self.sources.library.read(cx);
        let streams = self
            .sources
            .session
            .read(cx)
            .client_of(Shelf::Streaming)
            .is_some()
            || library.stocked(Shelf::Streaming);
        let liked = match streams {
            true => Some((
                List::Liked { local: false },
                favorites(library, false, cx)
                    .map(|songs| songs.len())
                    .or_else(|| library.expected(Shelf::Streaming, LibraryPart::Tracks)),
            )),
            false => library
                .whole_favorites(Shelf::Local)
                .map(|songs| (List::Liked { local: true }, Some(songs.len()))),
        };
        let shelves = [Shelf::Streaming, Shelf::Local];
        let playlists = || {
            shelves
                .into_iter()
                .flat_map(|shelf| library.state(shelf).playlists())
        };
        let loading = shelves
            .into_iter()
            .any(|shelf| library.waiting(shelf, LibraryPart::Playlists, cx));
        let failed = shelves
            .into_iter()
            .any(|shelf| self.library_failed(shelf, cx));
        let room = LISTS - usize::from(liked.is_some());
        let more = playlists().count().saturating_sub(room);

        let mut covers = self.server.as_ref().map(|server| server.hub.covers());
        let mut shown = HashSet::new();
        let mut kept = HashSet::new();
        let mut items = Vec::new();
        if let Some((list, count)) = liked {
            items.push(Listed {
                id: self.books.handle(&list, token),
                kind: Kind::Liked,
                title: i18n::lookup("library-liked-songs", None).to_string(),
                count,
                cover: None,
            });
            shown.insert(list);
        }
        for playlist in playlists().take(room) {
            let list = List::Playlist(playlist.id.clone());
            let cover = playlist.cover.as_deref().and_then(|source| {
                kept.insert(source);
                covers.as_mut()?.promise(source)
            });
            items.push(Listed {
                id: self.books.handle(&list, token),
                kind: Kind::Playlist,
                title: wire::clipped(&playlist.name),
                count: counted(playlist),
                cover,
            });
            shown.insert(list);
        }
        if let Some(covers) = &mut covers {
            covers.keep_promised(|source| kept.contains(source));
        }
        drop(covers);
        self.books.told = wire::library(loading, failed, &items, more).into();
        if !loading && !failed {
            self.books.drop_lists(|list| !shown.contains(list));
        }
    }

    fn open(&mut self, phone: u64, handle: String, offset: usize, cx: &mut Context<Self>) {
        let Some(list) = self.books.lists.get(&handle).cloned() else {
            return self.books.tell(phone, wire::list_failed(&handle, offset));
        };
        let Some(visitor) = self.books.visitors.get_mut(&phone) else {
            return;
        };
        if let Some(open) = &mut visitor.open
            && open.list == list
        {
            let fresh = !open.stale && open.since.elapsed() < FRESH;
            if open.songs.is_none() {
                open.offset = offset;
                return self.tell_loading(phone, &handle, &list, offset, cx);
            }
            if offset > 0 || fresh {
                open.offset = offset;
                return self.tell_page(phone, cx);
            }
        }

        visitor.open = None;
        self.books.readings += 1;
        let mut open = Open {
            handle: handle.clone(),
            list: list.clone(),
            reading: self.books.readings,
            offset,
            songs: self.at_hand(&list, cx),
            since: Instant::now(),
            stale: false,
            given: 0..0,
            marked: None,
            _load: None,
        };
        let ready = open.songs.is_some();
        if !ready {
            open._load = Some(self.load_list(phone, open.reading, &list, cx));
        }
        if let Some(visitor) = self.books.visitors.get_mut(&phone) {
            visitor.open = Some(open);
        }
        match ready {
            true => self.tell_page(phone, cx),
            false => self.tell_loading(phone, &handle, &list, offset, cx),
        }
    }

    fn at_hand(&self, list: &List, cx: &App) -> Option<Arc<Vec<Track>>> {
        let List::Liked { local } = list else {
            return None;
        };
        favorites(self.sources.library.read(cx), *local, cx)
    }

    fn load_list(&self, phone: u64, reading: u64, list: &List, cx: &mut Context<Self>) -> Task<()> {
        let loading = Work(self.io.spawn(songs_of(self.source_of(list, cx))));
        cx.spawn(async move |this, cx| {
            let loaded = loading.finish().await;
            this.update(cx, |this, cx| this.loaded(phone, reading, loaded, cx))
                .ok();
        })
    }

    fn source_of(&self, list: &List, cx: &App) -> Source {
        let session = self.sources.session.read(cx);
        match list {
            List::Liked { local } => {
                let shelf = match local {
                    true => Shelf::Local,
                    false => Shelf::Streaming,
                };
                session.client_of(shelf).map_or(Source::Gone, Source::Liked)
            }
            List::Playlist(id) if Network::lost(cx) && !id.is_local() => cx
                .try_global::<Sonora>()
                .and_then(|sonora| sonora.downloads.read(cx).playlist_detail(id))
                .map_or(Source::Gone, |detail| Source::Ready(detail.tracks)),
            List::Playlist(id) => {
                let row = self.sources.library.read(cx).playlist(id).cloned();
                match row.zip(session.catalog(Shelf::of(id))) {
                    Some((row, catalog)) => Source::Playlist(Box::new(row), catalog),
                    None => Source::Gone,
                }
            }
        }
    }

    fn loaded(
        &mut self,
        phone: u64,
        reading: u64,
        loaded: Result<Vec<Track>>,
        cx: &mut Context<Self>,
    ) {
        let loaded = crate::settled(loaded, cx);
        let Some(visitor) = self.books.visitors.get_mut(&phone) else {
            return;
        };
        let Some(open) = visitor.open.as_mut().filter(|open| open.reading == reading) else {
            return;
        };
        match loaded {
            Ok(mut songs) => {
                if open.list == (List::Liked { local: false }) {
                    songs = with_side_likes(songs, cx);
                }
                if let List::Playlist(id) = &open.list {
                    let withheld = self.sources.library.read(cx).withheld(id);
                    if !withheld.is_empty() {
                        songs.retain(|song| {
                            !song.id.as_ref().is_some_and(|id| withheld.contains(id))
                        });
                    }
                }
                open.songs = Some(Arc::new(songs));
                open.since = Instant::now();
                self.tell_page(phone, cx);
            }
            Err(_) => {
                log::debug!("phone: cannot load a list");
                let (handle, offset) = (open.handle.clone(), open.offset);
                visitor.open = None;
                self.books.tell(phone, wire::list_failed(&handle, offset));
            }
        }
    }

    fn tell_loading(
        &mut self,
        phone: u64,
        handle: &str,
        list: &List,
        offset: usize,
        cx: &mut Context<Self>,
    ) {
        let total = match list {
            List::Playlist(id) => self.sources.library.read(cx).playlist(id).and_then(counted),
            List::Liked { .. } => None,
        };
        let page = Page {
            id: handle,
            offset,
            loading: true,
            failed: false,
            total,
            more: false,
            items: &[],
        };
        self.books.tell(phone, page.text());
    }

    fn tell_page(&mut self, phone: u64, cx: &mut Context<Self>) {
        let Some(open) = self
            .books
            .visitors
            .get(&phone)
            .and_then(|visitor| visitor.open.as_ref())
        else {
            return;
        };
        let Some(songs) = &open.songs else {
            return;
        };
        let playback = self.sources.playback.read(cx);
        let session = self.sources.session.read(cx);
        let items: Vec<Entry> = songs
            .iter()
            .enumerate()
            .skip(open.offset)
            .take(PAGE)
            .map(|(at, song)| Entry {
                id: Row {
                    reading: open.reading,
                    at,
                }
                .text(),
                title: match session.unnamed(song) {
                    Some(name) => wire::clipped(&name),
                    None => wire::clipped(&song.name),
                },
                artists: wire::clipped(&song.artists),
                duration_ms: wire::millis(song.duration),
                playable: plays(playback, song, cx),
            })
            .collect();
        let page = Page {
            id: &open.handle,
            offset: open.offset,
            loading: false,
            failed: false,
            total: Some(songs.len()),
            more: open.offset.saturating_add(items.len()) < songs.len() && !items.is_empty(),
            items: &items,
        };
        let text = page.text();
        let given = open.offset..open.offset + items.len();
        if let Some(visitor) = self.books.visitors.get_mut(&phone)
            && let Some(open) = &mut visitor.open
            && !given.is_empty()
        {
            open.given = match open.given.is_empty() {
                true => given,
                false => open.given.start.min(given.start)..open.given.end.max(given.end),
            };
        }
        self.books.tell(phone, text);
        self.refresh(false, cx);
    }

    pub(super) fn marks(&mut self, cx: &App) -> HashMap<u64, String> {
        let mut marks = HashMap::new();
        let opened = |visitor: &Visitor| visitor.open.is_some();
        if !self.books.visitors.values().any(opened) {
            return marks;
        }
        let playback = self.sources.playback.read(cx);
        let playing = playback
            .shown_origin(cx)
            .or_else(|| playback.liked_origin(cx))
            .and_then(|origin| List::played(&origin));
        let song = playback.shown_track(cx).and_then(|track| track.id);
        let (Some(playing), Some(song)) = (playing, song) else {
            return marks;
        };
        let here = playback.steered(cx).is_none();
        let queue = self.sources.queue.read(cx);
        let spot = Spot {
            song,
            uid: here
                .then(|| queue.current_uid().map(str::to_owned))
                .flatten(),
            revision: match here {
                true => queue.revision(),
                false => 0,
            },
        };
        for (phone, visitor) in &mut self.books.visitors {
            let Some(open) = visitor.open.as_mut().filter(|open| open.list == playing) else {
                continue;
            };
            let Some(songs) = &open.songs else {
                continue;
            };
            let known = open.marked.as_ref().filter(|(marked, _)| *marked == spot);
            let row = match known {
                Some((_, row)) => *row,
                None => {
                    let turn = here
                        .then(|| turn(queue.collection(), queue.place(), &spot.song))
                        .flatten();
                    let row = row_of(songs, &spot.song, turn);
                    open.marked = Some((spot.clone(), row));
                    row
                }
            };
            if let Some(at) = row.filter(|at| open.given.contains(at)) {
                let reading = open.reading;
                marks.insert(*phone, Row { reading, at }.text());
            }
        }
        marks
    }

    fn play_list(&mut self, phone: u64, handle: &str, shuffle: bool, cx: &mut Context<Self>) {
        let Some(list) = self.books.lists.get(handle).cloned() else {
            return self.books.tell(phone, wire::list_failed(handle, 0));
        };
        let origin = list.origin(cx, self);
        let supplied = match list {
            List::Liked { local: true } => self.at_hand(&list, cx),
            _ => None,
        };
        self.sources.playback.update(cx, |playback, cx| {
            if !shuffle {
                playback.stop_shuffling(cx);
            }
            match (supplied, shuffle) {
                (Some(songs), true) => playback.shuffle_any(songs.to_vec(), Some(origin), cx),
                (Some(songs), false) => playback.start_any(songs.to_vec(), Some(origin), cx),
                (None, true) => playback.shuffle_origin(origin, cx),
                (None, false) => playback.play_origin(origin, cx),
            }
        });
    }

    fn play_from(&mut self, phone: u64, handle: &str, item: &str, cx: &mut Context<Self>) {
        let picked = self
            .books
            .visitors
            .get(&phone)
            .and_then(|visitor| visitor.open.as_ref())
            .filter(|open| open.handle == handle)
            .and_then(|open| {
                let row = Row::read(item).filter(|row| row.reading == open.reading)?;
                let songs = open.songs.clone().filter(|songs| row.at < songs.len())?;
                Some((open.list.clone(), songs, row.at))
            });
        let Some((list, songs, at)) = picked else {
            return self.books.tell(phone, wire::list_failed(handle, 0));
        };
        let origin = list.origin(cx, self);
        self.sources.playback.update(cx, |playback, cx| {
            if plays(playback, &songs[at], cx) {
                playback.start(songs.to_vec(), at, Some(origin), cx);
            }
        });
    }
}

fn favorites(library: &Library, local: bool, cx: &App) -> Option<Arc<Vec<Track>>> {
    match local {
        true => library.whole_favorites(Shelf::Local),
        false => whole_liked(library, cx),
    }
}

enum Source {
    Liked(Arc<dyn music::MusicApi>),
    Playlist(Box<Playlist>, Arc<crate::catalog::CatalogSource>),
    Ready(Vec<Track>),
    Gone,
}

async fn songs_of(source: Source) -> Result<Vec<Track>> {
    let reading = async {
        match source {
            Source::Liked(client) => client.saved_tracks().await,
            Source::Playlist(row, catalog) => {
                if catalog.kept_matches(&row).await
                    && let Some(kept) = catalog.kept_playlist(&row.id).await
                {
                    return Ok(kept.tracks);
                }
                Ok(catalog.whole_playlist(&row.id).await?.tracks)
            }
            Source::Ready(songs) => Ok(songs),
            Source::Gone => bail!("the list is out of reach"),
        }
    };
    tokio::time::timeout(PATIENCE, reading)
        .await
        .context("the list took too long")?
}

fn turn<'a>(
    collection: impl Iterator<Item = &'a Track>,
    place: Option<usize>,
    song: &TrackId,
) -> Option<(usize, usize)> {
    let place = place?;
    let same: Vec<usize> = collection
        .enumerate()
        .filter(|(_, track)| track.id.as_ref() == Some(song))
        .map(|(at, _)| at)
        .collect();
    let nth = same.iter().position(|at| *at == place)?;
    Some((nth, same.len()))
}

fn row_of(songs: &[Track], song: &TrackId, turn: Option<(usize, usize)>) -> Option<usize> {
    let rows: Vec<usize> = songs
        .iter()
        .enumerate()
        .filter(|(_, track)| track.id.as_ref() == Some(song))
        .map(|(at, _)| at)
        .collect();
    match (rows.as_slice(), turn) {
        ([row], _) => Some(*row),
        (rows, Some((nth, count))) if rows.len() == count => rows.get(nth).copied(),
        _ => None,
    }
}

fn counted(playlist: &Playlist) -> Option<usize> {
    (playlist.track_count > 0).then_some(playlist.track_count as usize)
}

fn plays(playback: &Playback, song: &Track, cx: &App) -> bool {
    song.playable && playback.unreachable_reason(song, cx).is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_favorites_started_here_are_told_from_plain_local_files() {
        let favorites = Origin::local().named("Favorites");
        assert_eq!(List::played(&favorites), Some(List::Liked { local: true }));
        assert_eq!(List::played(&Origin::local()), None);
    }

    #[test]
    fn a_list_keeps_its_handle_for_as_long_as_the_pairing_lasts() {
        let (token, newer) = (Token::fresh().unwrap(), Token::fresh().unwrap());
        let list = |id: &str| List::Playlist(ItemId::provider(id));
        let handle = list("mix").handle(&token);

        assert_eq!(handle.len(), HANDLE * 2);
        assert_eq!(list("mix").handle(&token), handle);
        for other in [
            list("mix").handle(&newer),
            list("other").handle(&token),
            List::Playlist(ItemId::local("mix")).handle(&token),
            List::Liked { local: false }.handle(&token),
            List::Liked { local: true }.handle(&token),
        ] {
            assert_ne!(other, handle);
        }
    }

    fn songs(ids: &[&str]) -> Vec<Track> {
        ids.iter()
            .map(|id| Track {
                id: Some(TrackId::Provider((*id).to_owned())),
                ..Track::default()
            })
            .collect()
    }

    #[test]
    fn a_song_listed_twice_is_marked_only_where_the_queue_knows_it_plays() {
        let list = songs(&["a", "b", "a", "c"]);
        let song = TrackId::Provider("a".to_owned());
        let marked = |collection: &[&str], place| {
            let collection = songs(collection);
            row_of(&list, &song, turn(collection.iter(), place, &song))
        };

        assert_eq!(marked(&["a", "b", "a", "c"], Some(0)), Some(0));
        assert_eq!(marked(&["a", "b", "a", "c"], Some(2)), Some(2));
        assert_eq!(marked(&["b", "a", "a", "c"], Some(2)), Some(2));
        assert_eq!(marked(&["b", "a", "c"], Some(1)), None);
        assert_eq!(marked(&["a", "b", "a", "c"], None), None);
        let once = TrackId::Provider("c".to_owned());
        assert_eq!(row_of(&list, &once, None), Some(3));
        let gone = TrackId::Provider("d".to_owned());
        assert_eq!(row_of(&list, &gone, None), None);
    }
}
