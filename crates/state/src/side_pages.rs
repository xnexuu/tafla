use std::sync::Arc;

use anyhow::{Context as _, Result};
use gpui::{App, AsyncApp, Context, Entity, Task};
use music::features::{AccountPages, BannerShape, PlainPages};
use music::{
    AlbumDetail, Artist, ArtistCatalogue, MediaKind, PlaylistDetail, ReleaseType, SideId,
    SideListing, Track,
};

use crate::side_songs::{self, Manner, Reader, Terms};
use crate::{AppSettings, Network, Session, SideTrouble};

const KEPT: usize = 12;
const ROUND: usize = 500;
const STEP: usize = 50;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SidePlace {
    pub kind: MediaKind,
    pub at: SideId,
    pub of_song: Option<usize>,
}

impl From<&SideListing> for SidePlace {
    fn from(listing: &SideListing) -> Self {
        Self {
            kind: listing.kind,
            at: listing.at.clone(),
            of_song: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SideCredit {
    pub name: String,
    pub page: Option<SideId>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SidePage {
    pub name: String,
    pub cover: Option<String>,
    pub banner: Option<(String, Option<BannerShape>)>,
    pub listeners: Option<u64>,
    pub followers: Option<u64>,
    pub by: Vec<SideCredit>,
    pub release: Option<ReleaseType>,
    pub year: i32,
    pub count: usize,
    pub tracks: Vec<Track>,
    pub albums: Vec<SideListing>,
    pub playlists: Vec<SideListing>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SideStop {
    Offline,
    SignedOut,
    Leads,
    SwitchedOff,
    Changed,
    Trouble(SideTrouble),
}

impl SideStop {
    pub fn key(self) -> &'static str {
        match self {
            Self::Offline => "trouble-offline",
            Self::SignedOut => "side-page-signed-out",
            Self::Leads => "side-page-leads",
            Self::SwitchedOff => "side-page-switched-off",
            Self::Changed => "side-page-changed",
            Self::Trouble(SideTrouble::Unplayable) => "side-page-lost",
            Self::Trouble(trouble) => trouble.key(),
        }
    }

    pub fn retries(self) -> bool {
        matches!(self, Self::Changed | Self::Trouble(_))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Next {
    Page,
    Releases,
    Songs(String),
    Done,
}

enum Found {
    Page(Box<SidePage>, SideId, Next),
    Releases(Vec<SideListing>, Vec<SideListing>),
    Songs(Vec<Track>, Next),
}

struct Held {
    place: SidePlace,
    at: SideId,
    reign: u64,
    page: Option<SidePage>,
    next: Next,
    read: usize,
    room: usize,
    trouble: Option<SideTrouble>,
    changed: bool,
    task: Option<Task<()>>,
}

impl Held {
    fn new(place: SidePlace, reign: u64) -> Self {
        Self {
            at: place.at.clone(),
            place,
            reign,
            page: None,
            next: Next::Page,
            read: 0,
            room: ROUND,
            trouble: None,
            changed: false,
            task: None,
        }
    }

    fn full(&self) -> bool {
        matches!(self.next, Next::Songs(_)) && self.read >= self.room
    }

    fn rests(&self) -> bool {
        self.next == Next::Done || self.full() || self.trouble.is_some() || self.changed
    }

    fn take_in(&mut self, found: Found) {
        match (found, &mut self.page) {
            (Found::Page(page, at, next), _) => {
                self.at = at;
                self.read = page.tracks.len();
                self.page = Some(*page);
                self.next = next;
            }
            (Found::Releases(albums, playlists), Some(page)) => {
                if !albums.is_empty() {
                    page.albums = albums;
                }
                page.playlists = playlists;
                self.next = Next::Done;
            }
            (Found::Songs(songs, next), Some(page)) => {
                self.read += songs.len().max(STEP);
                page.tracks.extend(songs);
                self.next = match next == self.next {
                    true => Next::Done,
                    false => next,
                };
                if page.count > 0 || self.next == Next::Done {
                    page.count = page.count.max(page.tracks.len());
                }
            }
            (Found::Releases(..) | Found::Songs(..), None) => {}
        }
    }
}

pub struct SidePages {
    session: Entity<Session>,
    settings: Entity<AppSettings>,
    held: Vec<Held>,
    at: Option<SidePlace>,
    visits: usize,
}

impl SidePages {
    pub fn new(
        session: Entity<Session>,
        settings: Entity<AppSettings>,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&session, |this, _, cx| this.follow(cx)).detach();
        Self {
            session,
            settings,
            held: Vec::new(),
            at: None,
            visits: 0,
        }
    }

    pub fn open(&mut self, place: SidePlace, cx: &mut Context<Self>) {
        self.pause();
        let reign = self.session.read(cx).side_reign(&place.at.slot);
        let known = self.held.iter().position(|held| held.place == place);
        let mut held = match known.map(|at| self.held.remove(at)) {
            Some(held) if held.reign == reign && !held.changed => held,
            _ => Held::new(place.clone(), reign),
        };
        held.trouble = None;
        self.held.push(held);
        let spare = self.held.len().saturating_sub(KEPT);
        self.held.drain(..spare);
        if self.at.as_ref() != Some(&place) {
            self.visits += 1;
        }
        self.at = Some(place);
        self.go_on(false, cx);
        cx.notify();
    }

    pub fn leave(&mut self) {
        self.pause();
        self.at = None;
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        if let Some(place) = self.at.clone() {
            self.held.retain(|held| held.place != place);
            self.open(place, cx);
        }
    }

    pub fn retry(&mut self, cx: &mut Context<Self>) {
        let (Some(place), Some(held)) = (self.at.clone(), self.current()) else {
            return;
        };
        if held.changed {
            return self.refresh(cx);
        }
        let Some(trouble) = held.trouble else {
            return;
        };
        self.session.update(cx, |session, cx| {
            session.excuse_side(&place.at.slot, cx);
        });
        if let Some(held) = self.current_mut() {
            held.trouble = None;
        }
        self.go_on(trouble == SideTrouble::Checked, cx);
        cx.notify();
    }

    pub fn more(&mut self, cx: &mut Context<Self>) {
        let Some(held) = self.current_mut().filter(|held| held.full()) else {
            return;
        };
        held.room = held.read + ROUND;
        self.go_on(false, cx);
        cx.notify();
    }

    pub fn visits(&self) -> usize {
        self.visits
    }

    pub fn place(&self) -> Option<&SidePlace> {
        self.at.as_ref()
    }

    pub fn page(&self) -> Option<&SidePage> {
        self.current()?.page.as_ref()
    }

    pub fn tracks(&self) -> &[Track] {
        self.page().map_or(&[], |page| &page.tracks)
    }

    pub fn is_loading(&self) -> bool {
        self.current()
            .is_some_and(|held| held.page.is_none() && held.task.is_some())
    }

    pub fn is_filling(&self) -> bool {
        self.current().is_some_and(|held| held.task.is_some())
    }

    pub fn has_more(&self) -> bool {
        self.current().is_some_and(Held::full)
    }

    pub fn trouble(&self) -> Option<SideTrouble> {
        self.current()?.trouble
    }

    pub fn service(&self, cx: &App) -> String {
        let slot = self.at.as_ref().map_or("", |place| &*place.at.slot);
        let name = self.session.read(cx).service_name(slot);
        name.unwrap_or(slot).to_owned()
    }

    pub fn stop(&self, cx: &App) -> Option<SideStop> {
        let slot = &*self.at.as_ref()?.at.slot;
        let session = self.session.read(cx);
        if !session.side_stored(slot) {
            return Some(SideStop::SignedOut);
        }
        if session.provider_slug() == Some(slot) {
            return Some(SideStop::Leads);
        }
        if !self.settings.read(cx).all_services() {
            return Some(SideStop::SwitchedOff);
        }
        if Network::lost(cx) {
            return Some(SideStop::Offline);
        }
        let held = self.current()?;
        if held.changed {
            return Some(SideStop::Changed);
        }
        let trouble = held.trouble.filter(|_| held.page.is_none())?;
        Some(SideStop::Trouble(trouble))
    }

    fn current(&self) -> Option<&Held> {
        let place = self.at.as_ref()?;
        self.held.iter().find(|held| held.place == *place)
    }

    fn current_mut(&mut self) -> Option<&mut Held> {
        let place = self.at.as_ref()?;
        self.held.iter_mut().find(|held| held.place == *place)
    }

    fn pause(&mut self) {
        for held in &mut self.held {
            held.task = None;
        }
    }

    fn follow(&mut self, cx: &mut Context<Self>) {
        let allowed = self.settings.read(cx).all_services();
        let session = self.session.read(cx);
        let at = self.at.as_ref();
        self.held.retain_mut(|held| {
            let slot = &*held.place.at.slot;
            let here = at == Some(&held.place);
            if held.reign != session.side_reign(slot) {
                held.page = None;
                held.task = None;
                held.changed = true;
            }
            if !allowed || !session.side_stored(slot) || session.provider_slug() == Some(slot) {
                *held = Held::new(held.place.clone(), session.side_reign(slot));
                return here;
            }
            if !session.side_eligible(slot) {
                held.task = None;
            }
            here || !held.changed
        });
        self.go_on(false, cx);
        cx.notify();
    }

    fn go_on(&mut self, loud: bool, cx: &mut Context<Self>) {
        if self.stop(cx).is_some() {
            return;
        }
        let session = self.session.clone();
        let Some(held) = self.current_mut() else {
            return;
        };
        if held.task.is_some() || held.rests() {
            return;
        }
        let place = held.place.clone();
        let known = session.read(cx).eligible_sides();
        let Some(slot) = known.into_iter().find(|slot| **slot == *place.at.slot) else {
            return;
        };
        let reign = held.reign;
        let mut manner = match loud {
            true => Manner::Checked,
            false => Manner::Quiet,
        };
        held.task = Some(cx.spawn(async move |this, cx| {
            while let Ok(Some((at, next))) = this.update(cx, |this, _| this.step(&place)) {
                let terms = Terms::of(manner, reign);
                let asked = SidePlace {
                    at,
                    ..place.clone()
                };
                let work = |reader| read(reader, asked, next);
                let read = side_songs::paced(&session, slot, terms, |_| {}, work, cx);
                let found = read.await;
                manner = Manner::Quiet;
                this.update(cx, |this, cx| this.land(&place, found, cx))
                    .ok();
            }
        }));
    }

    fn step(&mut self, place: &SidePlace) -> Option<(SideId, Next)> {
        let mut held = self.held.iter_mut();
        let held = held.find(|held| held.place == *place)?;
        if held.rests() {
            held.task = None;
            return None;
        }
        Some((held.at.clone(), held.next.clone()))
    }

    fn land(
        &mut self,
        place: &SidePlace,
        found: Result<Found, SideTrouble>,
        cx: &mut Context<Self>,
    ) {
        let session = self.session.read(cx);
        let reign = session.side_reign(&place.at.slot);
        let ours = session.side_eligible(&place.at.slot);
        let Some(held) = self.held.iter_mut().find(|held| held.place == *place) else {
            return;
        };
        if !ours || held.reign != reign {
            held.task = None;
            return;
        }
        match found {
            Ok(found) => held.take_in(found),
            Err(trouble) => held.trouble = Some(trouble),
        }
        cx.notify();
    }
}

pub(crate) struct SideReading {
    place: SidePlace,
    next: Next,
}

impl SideReading {
    pub(crate) fn new(place: SidePlace) -> Self {
        Self {
            place,
            next: Next::Page,
        }
    }

    pub(crate) fn done(&self) -> bool {
        matches!(self.next, Next::Done | Next::Releases)
    }

    pub(crate) async fn step(
        &mut self,
        session: &Entity<Session>,
        terms: Terms,
        cx: &mut AsyncApp,
    ) -> Result<Vec<Track>, SideTrouble> {
        let slot = self.place.at.slot.clone();
        let (asked, from) = (self.place.clone(), self.next.clone());
        let work = |reader| read(reader, asked, from);
        let found = side_songs::paced(session, &slot, terms, |_| {}, work, cx).await?;
        let (tracks, next) = match found {
            Found::Page(page, _, next) => (page.tracks, next),
            Found::Songs(tracks, next) => (tracks, next),
            Found::Releases(..) => (Vec::new(), Next::Done),
        };
        self.next = match next == self.next {
            true => Next::Done,
            false => next,
        };
        Ok(tracks)
    }
}

async fn read(reader: Reader, place: SidePlace, next: Next) -> Result<Found> {
    let SidePlace { kind, at, of_song } = place;
    match next {
        Next::Releases => return releases(reader, at).await,
        Next::Songs(from) => return songs(reader, at, from).await,
        Next::Done => anyhow::bail!("the page is whole already"),
        Next::Page => {}
    }
    let at = match of_song {
        Some(credit) => named_by(&reader, kind, credit, &at).await?,
        None => at,
    };
    match kind {
        MediaKind::Artist => artist(reader, at).await,
        MediaKind::Album => album(reader, at).await,
        MediaKind::Playlist | MediaKind::Track => playlist(reader, at).await,
    }
}

async fn named_by(reader: &Reader, kind: MediaKind, credit: usize, at: &SideId) -> Result<SideId> {
    let song = match reader.features.get::<dyn PlainPages>() {
        Some(plain) => plain.plain_song(&at.id).await?,
        None => reader.api.track(&at.id).await?,
    };
    let song = song.into_side(&at.slot);
    let page = match kind {
        MediaKind::Artist => song.side_artist(credit),
        MediaKind::Album => song.side_album(),
        MediaKind::Playlist | MediaKind::Track => None,
    };
    page.context("the song names no such page")
}

async fn artist(reader: Reader, at: SideId) -> Result<Found> {
    let found: Artist = match reader.features.get::<dyn PlainPages>() {
        Some(plain) => plain.plain_artist(&at.id).await?,
        None => reader.api.artist(&at.id).await?,
    };
    let shape = reader.features.get::<BannerShape>();
    let tracks = rows(found.top_tracks, &at.slot);
    let page = SidePage {
        name: found.name,
        cover: found.cover_large,
        banner: found
            .banner
            .map(|banner| (banner, shape.as_deref().copied())),
        listeners: found.monthly_listeners,
        followers: found.followers,
        count: tracks.len(),
        tracks,
        albums: listed(found.albums, &at.slot, SideListing::album),
        ..SidePage::default()
    };
    Ok(Found::Page(Box::new(page), at, Next::Releases))
}

async fn releases(reader: Reader, at: SideId) -> Result<Found> {
    let found: ArtistCatalogue = match reader.features.get::<dyn PlainPages>() {
        Some(plain) => plain.plain_releases(&at.id).await?,
        None => reader.api.artist_catalogue(&at.id, &[]).await?,
    };
    Ok(Found::Releases(
        listed(found.albums, &at.slot, SideListing::album),
        listed(found.playlists, &at.slot, SideListing::playlist),
    ))
}

async fn album(reader: Reader, at: SideId) -> Result<Found> {
    let found: AlbumDetail = match reader.features.get::<dyn PlainPages>() {
        Some(plain) => plain.plain_album(&at.id).await?,
        None => reader.api.album(&at.id).await?,
    };
    let album = found.album;
    let by = match album.artist_refs.is_empty() {
        true => vec![SideCredit {
            name: album.artists,
            page: None,
        }],
        false => album
            .artist_refs
            .into_iter()
            .map(|artist| SideCredit {
                name: artist.name,
                page: artist
                    .id
                    .filter(|id| !id.is_local())
                    .map(|id| own(&at, id.as_str())),
            })
            .collect(),
    };
    let tracks = rows(found.tracks, &at.slot);
    let page = SidePage {
        name: album.name,
        cover: album.cover_large.or(album.cover),
        by: named(by),
        release: Some(album.release_type),
        year: album.year,
        count: tracks.len(),
        tracks,
        ..SidePage::default()
    };
    Ok(Found::Page(Box::new(page), at, Next::Done))
}

async fn playlist(reader: Reader, at: SideId) -> Result<Found> {
    let found: PlaylistDetail = match reader.features.get::<dyn PlainPages>() {
        Some(plain) => plain.plain_songs(&at.id).await?,
        None => reader.api.playlist(&at.id).await?,
    };
    let list = found.playlist;
    let artists = reader.features.get::<AccountPages>().as_deref() == Some(&AccountPages::Artists);
    let owner = SideCredit {
        page: (artists && !list.owner_id.is_empty()).then(|| own(&at, &list.owner_id)),
        name: list.owner,
    };
    let tracks = rows(found.tracks, &at.slot);
    let cover = list.cover.or_else(|| {
        let mut covers = tracks.iter().filter_map(|track| track.cover.as_deref());
        covers.next().map(str::to_owned)
    });
    let page = SidePage {
        name: list.name,
        cover,
        by: named(vec![owner]),
        count: match (list.track_count, &found.continuation) {
            (0, Some(_)) => 0,
            (told, _) => tracks.len().max(told as usize),
        },
        tracks,
        ..SidePage::default()
    };
    Ok(Found::Page(Box::new(page), at, after(found.continuation)))
}

async fn songs(reader: Reader, at: SideId, from: String) -> Result<Found> {
    let (more, next) = match reader.features.get::<dyn PlainPages>() {
        Some(plain) => plain.more_songs(&from).await?,
        None => reader.api.playlist_continuation(&from).await?,
    };
    Ok(Found::Songs(rows(more, &at.slot), after(next)))
}

fn after(continuation: Option<String>) -> Next {
    continuation.map_or(Next::Done, Next::Songs)
}

fn own(at: &SideId, id: &str) -> SideId {
    SideId {
        slot: at.slot.clone(),
        id: id.to_owned(),
    }
}

fn named(credits: Vec<SideCredit>) -> Vec<SideCredit> {
    let credits = credits.into_iter();
    credits.filter(|credit| !credit.name.is_empty()).collect()
}

fn rows(tracks: Vec<Track>, slot: &str) -> Vec<Track> {
    let own = |track: &Track| track.provider_id().is_some_and(|id| !id.is_empty());
    let tracks = tracks.into_iter().filter(own);
    tracks.map(|track| track.into_side(slot)).collect()
}

fn listed<T>(
    items: Vec<T>,
    slot: &Arc<str>,
    read: impl Fn(&Arc<str>, T) -> Option<SideListing>,
) -> Vec<SideListing> {
    let items = items.into_iter();
    items.filter_map(|item| read(slot, item)).collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::VecDeque;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use gpui::{AppContext as _, TestAppContext};
    use logic::transfer::shop::{Fault, Shop, track};
    use music::features::{LikesRead, MixedSearch, PlainLikes, PlainSearch, SearchRow};
    use music::{
        Album, ArtistRef, Features, InputSource, ItemId, MusicProvider, PlaybackConfig,
        PlaybackEvents, PlaybackFactory, Player, Playlist, PromptSink, ProviderSession, SignIn,
        UserProfile, challenge,
    };
    use tokio::sync::Semaphore;

    use super::*;
    use crate::SideStatus;
    use crate::playback::tests::Deck;

    pub(crate) const MAIN: &str = "main";
    pub(crate) const ONE: &str = "one";
    pub(crate) const TWO: &str = "two";
    const OPEN: usize = 1 << 10;
    const STEP_IN: Duration = Duration::from_millis(100);

    struct Service(&'static str);

    #[async_trait::async_trait]
    impl MusicProvider for Service {
        fn name(&self) -> &'static str {
            self.0
        }

        fn slug(&self) -> &'static str {
            self.0
        }

        fn plays_beside(&self) -> bool {
            true
        }

        fn sign_in_options(&self) -> Vec<SignIn> {
            Vec::new()
        }

        fn stored(&self) -> bool {
            true
        }

        async fn restore(&self) -> Result<Option<ProviderSession>> {
            std::future::pending().await
        }

        async fn sign_in(
            &self,
            _: SignIn,
            _: PromptSink,
            _: InputSource,
        ) -> Result<ProviderSession> {
            anyhow::bail!("nothing to sign in to")
        }

        fn sign_out(&self) {}
    }

    struct Silent;

    impl PlaybackFactory for Silent {
        fn start(&self, _: PlaybackConfig) -> (Box<dyn Player>, Box<dyn PlaybackEvents>) {
            panic!("a page plays nothing by itself")
        }
    }

    pub(crate) struct Stand {
        name: &'static str,
        calls: Mutex<Vec<String>>,
        faults: Mutex<VecDeque<Option<Fault>>>,
        gate: Semaphore,
        now: AtomicUsize,
        pub(crate) busiest: AtomicUsize,
        steps: usize,
        pub(crate) loved: Mutex<Vec<(u32, Option<i64>)>>,
    }

    impl Stand {
        pub(crate) fn new(name: &'static str) -> Arc<Self> {
            Arc::new(Self {
                name,
                calls: Mutex::default(),
                faults: Mutex::default(),
                gate: Semaphore::new(OPEN),
                now: AtomicUsize::new(0),
                busiest: AtomicUsize::new(0),
                steps: 12,
                loved: Mutex::default(),
            })
        }

        pub(crate) fn made(&self) -> Vec<String> {
            self.calls.lock().unwrap().clone()
        }

        pub(crate) fn fails(&self, faults: impl IntoIterator<Item = Option<Fault>>) {
            self.faults.lock().unwrap().extend(faults);
        }

        pub(crate) fn shut(&self) {
            self.gate.forget_permits(OPEN);
        }

        pub(crate) fn open(&self) {
            self.gate.add_permits(OPEN);
        }

        async fn ask(&self, call: &str, id: &str) -> Result<()> {
            let now = self.now.fetch_add(1, Ordering::SeqCst) + 1;
            self.busiest.fetch_max(now, Ordering::SeqCst);
            self.calls.lock().unwrap().push(format!("{call} {id}"));
            let fault = self.faults.lock().unwrap().pop_front().flatten();
            self.gate.acquire().await?.forget();
            self.now.fetch_sub(1, Ordering::SeqCst);
            match fault {
                None => Ok(()),
                Some(Fault::Challenged) => {
                    let check = challenge::Challenge {
                        url: "https://check.example".to_owned(),
                        landing: "check.example".to_owned(),
                        domain: "check.example".to_owned(),
                        proof: "passed".to_owned(),
                        script: None,
                        agent: None,
                        provider: "Stand",
                    };
                    match challenge::pass(check).await {
                        Some(_) => Ok(()),
                        None => Err(Fault::Challenged.error()),
                    }
                }
                Some(fault) => Err(fault.error()),
            }
        }

        fn songs(&self, from: usize, count: usize) -> Vec<Track> {
            let songs = from..from + count;
            songs
                .map(|at| Track {
                    artist_refs: Arc::from([self.artist()]),
                    album_id: Some(ItemId::provider("9")),
                    ..track(&at.to_string(), &format!("{} {at}", self.name), "A", 200)
                })
                .collect()
        }

        fn artist(&self) -> ArtistRef {
            ArtistRef {
                name: format!("{} artist", self.name),
                id: Some(ItemId::provider("1")),
                channel: false,
            }
        }

        fn record(&self) -> Album {
            Album {
                id: ItemId::provider("9"),
                name: format!("{} album", self.name),
                artist_refs: vec![self.artist()],
                ..Album::default()
            }
        }

        fn list(&self) -> Playlist {
            Playlist {
                id: ItemId::provider("7"),
                name: format!("{} list", self.name),
                owner: "Owner".to_owned(),
                owner_id: "1".to_owned(),
                track_count: 600,
                ..Playlist::default()
            }
        }
    }

    #[async_trait::async_trait]
    impl PlainPages for Stand {
        async fn plain_artist(&self, id: &str) -> Result<Artist> {
            self.ask("artist", id).await?;
            Ok(Artist {
                name: format!("{} artist", self.name),
                top_tracks: self.songs(0, 5),
                ..Artist::default()
            })
        }

        async fn plain_releases(&self, id: &str) -> Result<ArtistCatalogue> {
            self.ask("releases", id).await?;
            Ok(ArtistCatalogue {
                albums: vec![self.record()],
                playlists: vec![self.list()],
                ..ArtistCatalogue::default()
            })
        }

        async fn plain_album(&self, id: &str) -> Result<AlbumDetail> {
            self.ask("album", id).await?;
            Ok(AlbumDetail {
                album: self.record(),
                tracks: self.songs(0, 3),
                release_at: None,
            })
        }

        async fn plain_songs(&self, id: &str) -> Result<PlaylistDetail> {
            self.ask("songs", id).await?;
            Ok(PlaylistDetail {
                playlist: self.list(),
                tracks: self.songs(0, 50),
                continuation: Some("1".to_owned()),
            })
        }

        async fn more_songs(&self, from: &str) -> Result<(Vec<Track>, Option<String>)> {
            self.ask("more", from).await?;
            let at: usize = from.parse()?;
            let next = (at + 1 < self.steps).then(|| (at + 1).to_string());
            Ok((self.songs(at * 50, 50), next))
        }

        async fn plain_song(&self, id: &str) -> Result<Track> {
            self.ask("song", id).await?;
            Ok(self.songs(id.parse()?, 1).remove(0))
        }

        async fn plain_lists(&self) -> Result<Vec<Playlist>> {
            self.ask("lists", "").await?;
            Ok(vec![self.list()])
        }

        async fn plain_likes(&self, from: Option<&str>) -> Result<(Vec<Track>, Option<String>)> {
            self.ask("likes", from.unwrap_or("first")).await?;
            let at = from.map_or(Ok(0), str::parse::<usize>)?;
            let loved = self.loved.lock().unwrap().clone();
            if !loved.is_empty() {
                let page = loved.iter().skip(at).take(3).map(|(id, date)| Track {
                    added_at: *date,
                    ..track(&id.to_string(), &format!("{} {id}", self.name), "A", 200)
                });
                let next = (at + 3 < loved.len()).then(|| (at + 3).to_string());
                return Ok((page.collect(), next));
            }
            let next = (at + 1 < self.steps).then(|| (at + 1).to_string());
            Ok((self.songs(at * 50, 50), next))
        }
    }

    pub(crate) struct Bench<'a> {
        pub(crate) deck: Deck<'a>,
        pages: Entity<SidePages>,
        pub(crate) main: Arc<Stand>,
        pub(crate) one: Arc<Stand>,
        pub(crate) two: Arc<Stand>,
        pub(crate) shops: [Arc<Shop>; 3],
    }

    pub(crate) fn offers(stand: &Arc<Stand>) -> Features {
        Features::default()
            .fact(AccountPages::Artists)
            .with::<dyn PlainPages>(stand.clone())
    }

    #[async_trait::async_trait]
    impl PlainLikes for Stand {
        async fn read_likes(&self, id: &str) -> Result<LikesRead> {
            self.ask("liked", id).await?;
            Ok(LikesRead::Song(true))
        }

        async fn set_liked(&self, id: &str, liked: bool) -> Result<()> {
            self.ask("heart", &format!("{id} {liked}")).await
        }
    }

    #[async_trait::async_trait]
    impl PlainSearch for Stand {
        async fn plain_search(&self, query: &str) -> Result<Vec<Track>> {
            self.ask("find", query).await?;
            Ok(self.songs(0, 3))
        }
    }

    #[async_trait::async_trait]
    impl MixedSearch for Stand {
        async fn mixed_search(&self, query: &str) -> Result<Vec<SearchRow>> {
            self.ask("search", query).await?;
            Ok(vec![SearchRow::Playlist(self.list())])
        }
    }

    pub(crate) fn offers_all(stand: &Arc<Stand>) -> Features {
        offers(stand)
            .with::<dyn PlainLikes>(stand.clone())
            .with::<dyn PlainSearch>(stand.clone())
            .with::<dyn MixedSearch>(stand.clone())
    }

    fn place(kind: MediaKind, text: &str) -> SidePlace {
        SidePlace {
            kind,
            at: SideId::read(text).unwrap(),
            of_song: None,
        }
    }

    impl<'a> Bench<'a> {
        pub(crate) fn new(cx: &'a mut TestAppContext) -> Self {
            cx.executor().allow_parking();
            let mut deck = Deck::new(false, &["first"], cx);
            let (session, settings) = deck.owners();
            let stands = [MAIN, ONE, TWO].map(Stand::new);
            let shops = [(); 3].map(|()| Shop::new(Vec::new()));
            settings.update(deck.cx, |settings, cx| settings.set_all_services(true, cx));
            session.update(deck.cx, |session, _| {
                for slug in [ONE, TWO, MAIN] {
                    session.use_provider(Arc::new(Service(slug)));
                }
                session.serve(MAIN, shops[0].clone(), offers(&stands[0]));
                let me = UserProfile {
                    id: "me".to_owned(),
                    ..UserProfile::default()
                };
                session.sign_in_as(Some(me), offers(&stands[0]));
            });
            let pages = deck.cx.new(|cx| SidePages::new(session, settings, cx));
            let [main, one, two] = stands;
            let mut bench = Self {
                deck,
                pages,
                main,
                one,
                two,
                shops,
            };
            bench.seat();
            bench
        }

        pub(crate) fn seat(&mut self) {
            let (session, _) = self.deck.owners();
            let sides = [(ONE, &self.one, 1), (TWO, &self.two, 2)];
            session.update(self.deck.cx, |session, cx| {
                for (slot, stand, at) in sides {
                    let playback = Some(Arc::new(Silent) as Arc<dyn PlaybackFactory>);
                    session.seat_side(Arc::new(Service(slot)), SideStatus::Live, playback, cx);
                    session.serve_side_with(slot, self.shops[at].clone(), offers(stand));
                }
            });
            self.deck.cx.run_until_parked();
        }

        pub(crate) fn act(&mut self, act: impl FnOnce(&mut SidePages, &mut Context<SidePages>)) {
            self.pages.update(self.deck.cx, act);
        }

        pub(crate) fn open(&mut self, kind: MediaKind, text: &str) {
            let place = place(kind, text);
            self.act(|pages, cx| pages.open(place, cx));
        }

        pub(crate) fn read<T>(&mut self, read: impl FnOnce(&SidePages, &App) -> T) -> T {
            self.deck.cx.read_entity(&self.pages, read)
        }

        fn until(&mut self, met: impl Fn(&SidePages, &App) -> bool) {
            for _ in 0..1500 {
                self.deck.wait(STEP_IN);
                if self.read(&met) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            panic!("the page never got there");
        }

        fn settle(&mut self) {
            self.until(|pages, _| !pages.is_filling());
        }

        fn stop(&mut self) -> Option<SideStop> {
            self.read(SidePages::stop)
        }

        fn name(&mut self) -> Option<String> {
            self.read(|pages, _| pages.page().map(|page| page.name.clone()))
        }

        pub(crate) fn session(&mut self, act: impl FnOnce(&mut Session, &mut Context<Session>)) {
            let (session, _) = self.deck.owners();
            session.update(self.deck.cx, |session, cx| {
                act(session, cx);
                cx.notify();
            });
            self.deck.cx.run_until_parked();
        }

        pub(crate) fn allow(&mut self, on: bool) {
            let (_, settings) = self.deck.owners();
            settings.update(self.deck.cx, |settings, cx| {
                settings.set_all_services(on, cx);
                cx.notify();
            });
            self.deck.cx.run_until_parked();
        }
    }

    #[gpui::test]
    fn a_page_is_read_from_its_own_account_one_request_after_another(cx: &mut TestAppContext) {
        let mut bench = Bench::new(cx);
        for (kind, text) in [
            (MediaKind::Artist, "side:one:1"),
            (MediaKind::Artist, "side:two:1"),
            (MediaKind::Album, "side:one:9"),
            (MediaKind::Playlist, "side:two:7"),
        ] {
            bench.open(kind, text);
            bench.settle();
            assert_eq!(bench.stop(), None, "{text}");
            let slot = SideId::read(text).unwrap().slot;
            bench.read(|pages, _| {
                let page = pages.page().unwrap();
                assert!(page.name.starts_with(&*slot), "{text}: {}", page.name);
                for track in &page.tracks {
                    assert_eq!(track.id.as_ref().unwrap().side().unwrap().slot, slot);
                    assert_eq!(track.side_artist(0).unwrap().slot, slot);
                    assert_eq!(track.side_album().unwrap().slot, slot);
                    assert_eq!(track.album_id, None);
                    assert_eq!(track.artist_refs[0].id, None);
                }
                let listed = page.albums.iter().chain(&page.playlists);
                assert!(listed.into_iter().all(|listing| listing.at.slot == slot));
                let credited = page.by.iter().filter_map(|credit| credit.page.as_ref());
                assert!(credited.into_iter().all(|page| page.slot == slot));
            });
        }
        assert_eq!(bench.one.made(), ["artist 1", "releases 1", "album 9"]);
        let two = bench.two.made();
        assert_eq!(two[..4], ["artist 1", "releases 1", "songs 7", "more 1"]);
        assert_eq!(bench.main.made(), Vec::<String>::new());
        assert!(bench.shops.iter().all(|shop| shop.count("") == 0));
        for stand in [&bench.one, &bench.two] {
            assert_eq!(stand.busiest.load(Ordering::SeqCst), 1);
        }
    }

    #[gpui::test]
    fn a_song_kept_without_its_pages_finds_them_through_its_service(cx: &mut TestAppContext) {
        let mut bench = Bench::new(cx);
        let of = |kind, credit| SidePlace {
            of_song: Some(credit),
            ..place(kind, "side:one:3")
        };
        bench.act(|pages, cx| pages.open(of(MediaKind::Artist, 0), cx));
        bench.settle();
        assert_eq!(bench.name(), Some("one artist".to_owned()));
        assert_eq!(bench.one.made(), ["song 3", "artist 1", "releases 1"]);
        bench.act(|pages, cx| pages.open(of(MediaKind::Album, 0), cx));
        bench.settle();
        assert_eq!(bench.name(), Some("one album".to_owned()));
        bench.act(|pages, cx| pages.open(of(MediaKind::Artist, 1), cx));
        bench.settle();
        assert_eq!(
            bench.stop(),
            Some(SideStop::Trouble(SideTrouble::Unplayable))
        );
        assert_eq!(bench.one.made()[3..], ["song 3", "album 9", "song 3"]);
        assert_eq!(bench.one.busiest.load(Ordering::SeqCst), 1);
        assert!(bench.main.made().is_empty() && bench.two.made().is_empty());
    }

    #[gpui::test]
    fn an_artist_shows_before_their_releases_are_in(cx: &mut TestAppContext) {
        let mut bench = Bench::new(cx);
        bench.one.gate.forget_permits(OPEN - 1);
        bench.open(MediaKind::Artist, "side:one:1");
        bench.until(|pages, _| pages.page().is_some());
        bench.until(|_, _| true);
        assert_eq!(bench.read(|pages, _| pages.tracks().len()), 5);
        assert!(bench.read(|pages, _| pages.is_filling() && !pages.is_loading()));
        bench.one.open();
        bench.settle();
        let shelves = bench.read(|pages, _| {
            let page = pages.page().unwrap();
            (page.albums.len(), page.playlists.len())
        });
        assert_eq!(shelves, (1, 1));
    }

    #[gpui::test]
    fn going_back_and_forward_asks_nothing_again(cx: &mut TestAppContext) {
        let mut bench = Bench::new(cx);
        let trail = [
            (MediaKind::Artist, "side:one:1"),
            (MediaKind::Album, "side:one:9"),
            (MediaKind::Artist, "side:two:1"),
        ];
        for (kind, text) in trail {
            bench.open(kind, text);
            bench.settle();
        }
        let asked = (bench.one.made(), bench.two.made());
        for (kind, text) in trail.into_iter().rev().chain(trail) {
            bench.open(kind, text);
            bench.settle();
            assert!(bench.name().unwrap().starts_with(&text[5..8]));
        }
        assert_eq!((bench.one.made(), bench.two.made()), asked);
        bench.act(|pages, cx| pages.refresh(cx));
        bench.settle();
        assert_eq!(bench.two.made().len(), asked.1.len() + 2);
    }

    #[gpui::test]
    fn a_long_playlist_is_read_part_by_part_and_waits_for_a_press(cx: &mut TestAppContext) {
        let mut bench = Bench::new(cx);
        bench.open(MediaKind::Playlist, "side:one:7");
        bench.settle();
        assert!(bench.read(|pages, _| pages.has_more()));
        assert_eq!(bench.read(|pages, _| pages.tracks().len()), 500);
        assert_eq!(bench.one.made().len(), 10);
        bench.act(|pages, cx| pages.more(cx));
        bench.settle();
        assert!(!bench.read(|pages, _| pages.has_more()));
        assert_eq!(bench.read(|pages, _| pages.tracks().len()), 600);
        assert_eq!(bench.one.busiest.load(Ordering::SeqCst), 1);
        let ids: Vec<String> = bench.read(|pages, _| {
            let ids = pages.tracks().iter().filter_map(|track| track.id.as_ref());
            ids.map(ToString::to_string).collect()
        });
        let whole: Vec<String> = (0..600).map(|at| format!("side:one:{at}")).collect();
        assert_eq!(ids, whole);
    }

    #[gpui::test]
    fn leaving_a_page_stops_reading_it_and_coming_back_goes_on(cx: &mut TestAppContext) {
        let mut bench = Bench::new(cx);
        bench.open(MediaKind::Playlist, "side:one:7");
        bench.until(|pages, _| pages.tracks().len() >= 100);
        bench.act(|pages, _| pages.leave());
        bench.until(|_, _| true);
        let asked = bench.one.made().len();
        for _ in 0..30 {
            bench.deck.wait(STEP_IN);
        }
        assert_eq!(bench.one.made().len(), asked);
        assert!(asked < 10);
        bench.open(MediaKind::Playlist, "side:one:7");
        bench.settle();
        assert_eq!(bench.read(|pages, _| pages.tracks().len()), 500);
        assert_eq!(bench.one.made()[0], "songs 7");
        assert!(!bench.one.made()[1..].contains(&"songs 7".to_owned()));
    }

    #[gpui::test]
    fn a_service_in_trouble_says_so_on_the_page_and_opens_no_window(cx: &mut TestAppContext) {
        let _window = crate::challenge::window();
        let mut bench = Bench::new(cx);
        bench.one.fails([Some(Fault::Challenged)]);
        bench.open(MediaKind::Artist, "side:one:1");
        bench.settle();
        assert_eq!(bench.stop(), Some(SideStop::Trouble(SideTrouble::Checked)));
        assert!(challenge::wanted().is_none());

        bench.open(MediaKind::Album, "side:one:9");
        bench.settle();
        assert_eq!(bench.stop(), Some(SideStop::Trouble(SideTrouble::Checked)));
        assert_eq!(bench.one.made(), ["artist 1"]);

        bench.act(|pages, cx| pages.retry(cx));
        bench.settle();
        assert_eq!(
            (bench.stop(), bench.name()),
            (None, Some("one album".into()))
        );

        for (fault, trouble) in [
            (Fault::Refused, SideTrouble::Unplayable),
            (Fault::Offline, SideTrouble::Unreachable),
            (Fault::Busy, SideTrouble::Resting),
        ] {
            bench.two.fails([Some(fault)]);
            bench.open(MediaKind::Artist, "side:two:1");
            bench.settle();
            assert_eq!(bench.stop(), Some(SideStop::Trouble(trouble)));
            assert_eq!(bench.name(), None);
        }
        assert_eq!(bench.main.made(), Vec::<String>::new());
    }

    #[gpui::test]
    fn a_part_that_fails_leaves_the_page_and_can_be_tried_again(cx: &mut TestAppContext) {
        let mut bench = Bench::new(cx);
        bench.one.fails([None, Some(Fault::Offline)]);
        bench.open(MediaKind::Artist, "side:one:1");
        bench.settle();
        assert_eq!(
            (bench.stop(), bench.name()),
            (None, Some("one artist".into()))
        );
        assert_eq!(
            bench.read(|pages, _| pages.trouble()),
            Some(SideTrouble::Unreachable)
        );
        bench.act(|pages, cx| pages.retry(cx));
        bench.settle();
        assert_eq!(bench.read(|pages, _| pages.trouble()), None);
        assert_eq!(bench.one.made(), ["artist 1", "releases 1", "releases 1"]);
    }

    #[gpui::test]
    fn a_press_opens_a_check_for_one_request_only(cx: &mut TestAppContext) {
        let _window = crate::challenge::window();
        let mut bench = Bench::new(cx);
        let check = Some(Fault::Challenged);
        bench.one.fails([check, None, check]);
        bench.open(MediaKind::Artist, "side:one:1");
        bench.settle();
        bench.act(|pages, cx| pages.retry(cx));
        bench.settle();
        assert_eq!(bench.name(), Some("one artist".to_owned()));
        let trouble = bench.read(|pages, _| pages.trouble());
        assert_eq!(trouble, Some(SideTrouble::Checked));
        assert!(challenge::wanted().is_none());
    }

    #[gpui::test]
    fn an_answer_that_comes_after_the_account_changed_is_never_shown(cx: &mut TestAppContext) {
        let mut bench = Bench::new(cx);
        bench.one.shut();
        bench.open(MediaKind::Artist, "side:one:1");
        for _ in 0..5 {
            bench.deck.wait(STEP_IN);
        }
        bench.session(|session, _| session.paces.forget(ONE));
        bench.one.open();
        for _ in 0..20 {
            bench.deck.wait(STEP_IN);
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(bench.stop(), Some(SideStop::Changed));
        assert_eq!(bench.name(), None);
        bench.act(|pages, cx| pages.retry(cx));
        bench.settle();
        assert_eq!(bench.name(), Some("one artist".to_owned()));

        bench.session(|session, _| session.paces.forget(TWO));
        assert_eq!(bench.stop(), None);
    }

    #[gpui::test]
    fn a_page_whose_service_is_gone_says_so_and_asks_nobody(cx: &mut TestAppContext) {
        let mut bench = Bench::new(cx);
        bench.open(MediaKind::Artist, "side:one:1");
        bench.settle();
        let asked = bench.one.made();

        bench.allow(false);
        assert_eq!(bench.stop(), Some(SideStop::SwitchedOff));
        assert_eq!(bench.name(), None);
        bench.open(MediaKind::Album, "side:one:9");
        assert_eq!(bench.stop(), Some(SideStop::SwitchedOff));
        bench.act(|pages, cx| pages.retry(cx));

        bench.open(MediaKind::Artist, "side:main:1");
        assert_eq!(bench.stop(), Some(SideStop::Leads));
        bench.open(MediaKind::Artist, "side:nobody:1");
        assert_eq!(bench.stop(), Some(SideStop::SignedOut));
        for _ in 0..10 {
            bench.deck.wait(STEP_IN);
        }
        assert_eq!(bench.one.made(), asked);

        bench.open(MediaKind::Artist, "side:one:1");
        bench.allow(true);
        assert!(bench.read(|pages, _| pages.is_loading()));
        bench.seat();
        bench.settle();
        assert_eq!(
            (bench.stop(), bench.name()),
            (None, Some("one artist".into()))
        );

        bench.session(|session, cx| session.lose_side(ONE, cx));
        assert_eq!(bench.stop(), Some(SideStop::SignedOut));
        assert_eq!(bench.name(), None);
        assert_eq!(bench.main.made(), Vec::<String>::new());
        assert!(bench.shops.iter().all(|shop| shop.count("") == 0));
    }
}
