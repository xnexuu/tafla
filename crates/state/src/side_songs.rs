use std::collections::HashMap;
use std::future::Future;
use std::mem::DropGuard;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use futures::future::{self, BoxFuture, Either};
use gpui::{App, AsyncApp, Entity};
use music::features::{
    LikesRead, MixedSearch, PlainLikes, PlainLists, PlainPages, PlainSearch, SearchRow, SongPages,
};
use music::link::{self, Linked};
use music::{
    Features, MusicApi, SideId, SideListing, SignInFailure, SignInProblem, Throttled, Track,
    TrackId, challenge, trouble,
};
use tokio::task::AbortHandle;

use crate::session::sides::SideStatus;
use crate::{Hit, Io, Kind, Outcome, Session, Toast, Toasts};

pub const SIDE_SONGS: usize = 200;
const PATIENCE: Duration = Duration::from_secs(20);
pub(crate) const SEARCHING: Duration = Duration::from_secs(8);
const SEARCHED: usize = 20;
pub(crate) const CHECK_PATIENCE: Duration = Duration::from_secs(330);
const LOOK: Duration = Duration::from_millis(100);
const READING: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SideTrouble {
    SigningIn,
    Lapsed,
    Unreachable,
    Unplayable,
    Checked,
    Resting,
}

impl SideTrouble {
    pub(crate) fn rests(self) -> bool {
        matches!(self, Self::Checked | Self::Resting)
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::SigningIn => "side-signing-in",
            Self::Lapsed => "side-lapsed",
            Self::Unreachable => "side-unreachable",
            Self::Unplayable => "side-unplayable",
            Self::Checked => "side-checked",
            Self::Resting => "side-resting",
        }
    }

    pub(crate) fn of(error: &anyhow::Error) -> Self {
        let reason = format!("{error:#}");
        let refusal = error.downcast_ref::<SignInFailure>();
        let slowed = error.is::<Throttled>() || error.chain().any(|cause| cause.is::<Throttled>());
        if trouble::challenged(&reason) {
            Self::Checked
        } else if refusal.is_some_and(|refusal| refusal.0 == SignInProblem::Credentials) {
            Self::Lapsed
        } else if slowed
            || trouble::busy(&reason)
            || trouble::blocked(&reason)
            || trouble::turned_away(&reason)
        {
            Self::Resting
        } else if refusal.is_some() || trouble::offline(&reason) {
            Self::Unreachable
        } else {
            Self::Unplayable
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SideSet {
    pub id: String,
    pub slot: Arc<str>,
    pub service: String,
    pub name: String,
    pub cover: Option<String>,
    pub tracks: Vec<Track>,
    pub cut: bool,
}

impl SideSet {
    pub fn holds(&self, id: &TrackId) -> bool {
        self.tracks
            .iter()
            .any(|track| track.id.as_ref() == Some(id))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum SideFound {
    Song(Box<Track>),
    Set(SideSet),
}

impl SideFound {
    pub(crate) fn cut(&self) -> bool {
        matches!(self, Self::Set(set) if set.cut)
    }

    pub(crate) fn into_tracks(self) -> Vec<Track> {
        match self {
            Self::Song(track) => vec![*track],
            Self::Set(set) => set.tracks,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Miss {
    Elsewhere,
    Trouble(SideTrouble),
}

pub(crate) fn takes(linked: &Linked) -> bool {
    match linked {
        Linked::Track(_) | Linked::Album(_) | Linked::Playlist(_) | Linked::Short => true,
        Linked::Artist(_) | Linked::Station(_) | Linked::User(_) | Linked::Jam(_) => false,
    }
}

pub(crate) async fn find(
    session: Entity<Session>,
    slot: &'static str,
    text: String,
    linked: Linked,
    cx: &mut AsyncApp,
) -> Result<SideFound, Miss> {
    if !takes(&linked) {
        return Err(Miss::Elsewhere);
    }
    session.update(cx, |session, cx| session.wake_side_now(slot, cx));
    let linked = match linked {
        Linked::Short => {
            let io = cx.update(|cx| Io::global(cx));
            let followed = io.spawn(async move { link::follow(&text).await }).await;
            let Some(followed) = followed.ok().flatten() else {
                return Err(Miss::Trouble(SideTrouble::Unreachable));
            };
            let read = session.read_with(cx, |session, _| {
                std::iter::once(followed.address.as_str())
                    .chain(link::addresses(&followed.page))
                    .find_map(|address| {
                        let (owner, linked) = session.read_link(address)?;
                        (owner == slot && linked != Linked::Short).then_some(linked)
                    })
            });
            read.ok_or(Miss::Trouble(SideTrouble::Unplayable))?
        }
        linked => linked,
    };
    if !takes(&linked) {
        return Err(Miss::Elsewhere);
    }
    let service = session.read_with(cx, |session, _| {
        session.account(slot).map_or(slot, |(name, _)| name)
    });
    let work = |reader: Reader| async move { reader.linked(linked).await };
    let reign = session.read_with(cx, |session, _| session.paces.reign(slot));
    let mut found = aloud(&session, slot, reign, work, cx)
        .await
        .map_err(Miss::Trouble)?;
    while let Some(from) = found.next.take().filter(|_| !overflows(&found.tracks)) {
        let asked = from.clone();
        let work = |reader: Reader| async move { reader.more_songs(&asked).await };
        let (more, next) = aloud(&session, slot, reign, work, cx)
            .await
            .map_err(Miss::Trouble)?;
        found.next = next.filter(|next| *next != from && !more.is_empty());
        found.tracks.extend(more);
    }
    found.placed(slot, service).map_err(Miss::Trouble)
}

pub(crate) async fn likes(
    session: Entity<Session>,
    slot: &str,
    cx: &mut AsyncApp,
) -> Result<(Vec<Track>, bool), SideTrouble> {
    session.update(cx, |session, cx| session.wake_side_now(slot, cx));
    let reign = session.read_with(cx, |session, _| session.paces.reign(slot));
    let mut tracks = Vec::new();
    let mut from: Option<String> = None;
    loop {
        let asked = from.clone();
        let work = |reader: Reader| async move { reader.likes_from(asked.as_deref()).await };
        let (more, next) = match aloud(&session, slot, reign, work, cx).await {
            Ok(read) => read,
            Err(trouble) if tracks.is_empty() => return Err(trouble),
            Err(_) => break,
        };
        let empty = more.is_empty();
        tracks.extend(more);
        from = next.filter(|next| Some(next) != from.as_ref() && !empty);
        if from.is_none() || overflows(&tracks) {
            break;
        }
    }
    let cut = overflows(&tracks);
    Ok((beside(tracks, slot)?, cut))
}

pub(crate) fn tell_cut(service: &str, cx: &mut App) {
    let toast = Toast::new(Outcome::Info, "side-cut")
        .name(service.to_owned())
        .count(SIDE_SONGS);
    Toasts::post(toast, cx);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Manner {
    Quiet,
    Pressed,
    Checked,
}

pub(crate) async fn like(
    session: &Entity<Session>,
    song: SideId,
    liked: bool,
    reign: u64,
    manner: Manner,
    cx: &mut AsyncApp,
) -> Result<(), SideTrouble> {
    let slot = song.slot.clone();
    let work = move |reader: Reader| async move { reader.like(&song, liked).await };
    paced(session, &slot, Terms::of(manner, reign), |_| {}, work, cx).await
}

pub(crate) fn unlike_now(
    session: &Session,
    song: &SideId,
) -> Option<BoxFuture<'static, Result<()>>> {
    let slot = session.side_named(&song.slot)?;
    let live = session.side(slot)?;
    let reader = Reader {
        slot,
        api: live.api.clone(),
        features: live.features.clone(),
    };
    let song = song.clone();
    Some(Box::pin(async move {
        challenge::quietly(reader.like(&song, false)).await.0
    }))
}

pub(crate) async fn read_likes(
    session: &Entity<Session>,
    song: SideId,
    reign: u64,
    cx: &mut AsyncApp,
) -> Result<LikesRead, SideTrouble> {
    let slot = song.slot.clone();
    let work = move |reader: Reader| async move { reader.read_likes(&song).await };
    paced(
        session,
        &slot,
        Terms::of(Manner::Quiet, reign),
        |_| {},
        work,
        cx,
    )
    .await
}

pub(crate) async fn lists(
    session: &Entity<Session>,
    slot: &'static str,
    manner: Manner,
    reign: u64,
    cx: &mut AsyncApp,
) -> Result<Vec<SideListing>, SideTrouble> {
    let work = |reader: Reader| async move { reader.lists().await };
    paced(session, slot, Terms::of(manner, reign), |_| {}, work, cx).await
}

pub(crate) async fn likes_from(
    session: &Entity<Session>,
    slot: &'static str,
    from: Option<String>,
    manner: Manner,
    reign: u64,
    cx: &mut AsyncApp,
) -> Result<(Vec<Track>, Option<String>), SideTrouble> {
    let work = |reader: Reader| async move { reader.likes_from(from.as_deref()).await };
    paced(session, slot, Terms::of(manner, reign), |_| {}, work, cx).await
}

pub(crate) struct Terms {
    pub(crate) manner: Manner,
    pub(crate) reign: Option<u64>,
    pub(crate) patience: Duration,
}

impl Terms {
    pub(crate) fn of(manner: Manner, reign: u64) -> Self {
        Self {
            manner,
            reign: Some(reign),
            patience: match manner {
                Manner::Checked => CHECK_PATIENCE,
                Manner::Quiet | Manner::Pressed => PATIENCE,
            },
        }
    }
}

pub(crate) async fn paced<T, F>(
    session: &Entity<Session>,
    slot: &str,
    terms: Terms,
    reached: impl FnOnce(&mut AsyncApp),
    work: impl FnOnce(Reader) -> F,
    cx: &mut AsyncApp,
) -> Result<T, SideTrouble>
where
    T: Send + 'static,
    F: Future<Output = Result<T>> + Send + 'static,
{
    let Terms {
        manner,
        reign,
        patience,
    } = terms;
    let checked = manner == Manner::Checked;
    let resting = session.read_with(cx, |session, cx| {
        let now = cx.background_executor().now();
        session.paces.resting(slot, now)
    });
    if let Some(trouble) = resting.filter(|_| !checked) {
        return Err(trouble);
    }
    if manner != Manner::Quiet {
        session.update(cx, |session, cx| session.excuse_side(slot, cx));
    }
    let reader = reach(session, slot, !checked, patience, cx).await?;
    reached(cx);
    in_turn(session, reader, reign, checked, patience, work, cx).await
}

async fn aloud<T, F>(
    session: &Entity<Session>,
    slot: &str,
    reign: u64,
    work: impl FnOnce(Reader) -> F,
    cx: &mut AsyncApp,
) -> Result<T, SideTrouble>
where
    T: Send + 'static,
    F: Future<Output = Result<T>> + Send + 'static,
{
    let reader = reach(session, slot, false, PATIENCE, cx).await?;
    in_turn(session, reader, Some(reign), true, READING, work, cx).await
}

async fn in_turn<T, F>(
    session: &Entity<Session>,
    reader: Reader,
    reign: Option<u64>,
    loud: bool,
    patience: Duration,
    work: impl FnOnce(Reader) -> F,
    cx: &mut AsyncApp,
) -> Result<T, SideTrouble>
where
    T: Send + 'static,
    F: Future<Output = Result<T>> + Send + 'static,
{
    let slot = reader.slot;
    let turn = session.update(cx, |session, _| session.paces.turn(slot));
    let _turn = turn.lock_owned().await;
    let (resting, wait) = session.read_with(cx, |session, cx| {
        let now = cx.background_executor().now();
        let paces = &session.paces;
        (paces.resting(slot, now), paces.wait(slot, now))
    });
    if let Some(trouble) = resting.filter(|_| !loud) {
        return Err(trouble);
    }
    if !wait.is_zero() {
        cx.background_executor().timer(wait).await;
    }
    let io = session.update(cx, |session, cx| {
        if reign.is_some_and(|reign| session.paces.reign(slot) != reign) {
            return None;
        }
        let now = cx.background_executor().now();
        session.paces.send(slot, now);
        Some(Io::global(cx))
    });
    let work = work(reader);
    let request = io.ok_or(SideTrouble::Lapsed)?.spawn(async move {
        match loud {
            true => (work.await, false),
            false => challenge::quietly(work).await,
        }
    });
    let _abort = DropGuard::new(request.abort_handle(), |handle: AbortHandle| handle.abort());
    let limit = cx.background_executor().timer(patience);
    let answer = match future::select(request, limit).await {
        Either::Left((Ok((Ok(answer), _)), _)) => Ok(answer),
        Either::Left((Ok((Err(error), met)), _)) => {
            let trouble = match met {
                true => SideTrouble::Checked,
                false => SideTrouble::of(&error),
            };
            log::warn!("side songs: {slot} did not answer, {trouble:?}: {error:#}");
            Err(trouble)
        }
        Either::Left((Err(_), _)) | Either::Right(_) => Err(SideTrouble::Unreachable),
    };
    session.update(cx, |session, cx| {
        let now = cx.background_executor().now();
        match &answer {
            Ok(_) => session.paces.recovered(slot),
            Err(trouble) => session.paces.refused(slot, *trouble, now),
        }
    });
    answer
}

pub(crate) async fn search(
    session: &Entity<Session>,
    slot: &'static str,
    query: &str,
    loud: bool,
    asking: impl FnOnce(&mut AsyncApp),
    cx: &mut AsyncApp,
) -> Result<Arc<[Track]>, SideTrouble> {
    let known = session.read_with(cx, |session, _| session.paces.known(slot, query));
    if let Some(known) = known {
        return Ok(known);
    }
    let asked = query.to_owned();
    let work = |reader: Reader| async move { reader.search(&asked).await };
    let tracks = searched(session, slot, loud, asking, work, cx).await?;
    let tracks: Arc<[Track]> = placed(tracks, slot, SEARCHED).into();
    let kept = tracks.clone();
    session.update(cx, |session, _| {
        session.paces.answered(slot, query.to_owned(), kept);
    });
    Ok(tracks)
}

pub(crate) async fn search_all(
    session: &Entity<Session>,
    slot: &'static str,
    query: &str,
    loud: bool,
    asking: impl FnOnce(&mut AsyncApp),
    cx: &mut AsyncApp,
) -> Result<Arc<[Hit]>, SideTrouble> {
    let asked = query.to_owned();
    let work = |reader: Reader| async move { reader.search_all(&asked).await };
    let rows = searched(session, slot, loud, asking, work, cx).await?;
    let rows: Arc<[Hit]> = rows_of(rows, slot, SEARCHED).into();
    let kept = rows.clone();
    session.update(cx, |session, _| {
        session.paces.answered_all(slot, query.to_owned(), kept);
    });
    Ok(rows)
}

async fn searched<T, F>(
    session: &Entity<Session>,
    slot: &str,
    loud: bool,
    asking: impl FnOnce(&mut AsyncApp),
    work: impl FnOnce(Reader) -> F,
    cx: &mut AsyncApp,
) -> Result<T, SideTrouble>
where
    T: Send + 'static,
    F: Future<Output = Result<T>> + Send + 'static,
{
    let (manner, patience) = match loud {
        true => (Manner::Checked, CHECK_PATIENCE),
        false => (Manner::Quiet, SEARCHING),
    };
    let terms = Terms {
        manner,
        reign: None,
        patience,
    };
    let answer = paced(session, slot, terms, asking, work, cx).await;
    answer.map_err(|trouble| match trouble {
        SideTrouble::Unplayable => SideTrouble::Unreachable,
        trouble => trouble,
    })
}

pub(crate) struct Reader {
    slot: &'static str,
    pub(crate) api: Arc<dyn MusicApi>,
    pub(crate) features: Features,
}

pub(crate) async fn reach(
    session: &Entity<Session>,
    slot: &str,
    quiet: bool,
    patience: Duration,
    cx: &mut AsyncApp,
) -> Result<Reader, SideTrouble> {
    let mut status = session.update(cx, |session, cx| match quiet {
        true => session.wake_side_quietly(slot, cx),
        false => session.wake_side(slot, cx),
    });
    let mut waited = Duration::ZERO;
    while status == SideStatus::Waking {
        if waited >= patience {
            return Err(SideTrouble::SigningIn);
        }
        cx.background_executor().timer(LOOK).await;
        waited += LOOK;
        status = session.read_with(cx, |session, _| session.side_status(slot));
    }
    session.read_with(cx, |session, cx| {
        let now = cx.background_executor().now();
        let resting = session.paces.resting(slot, now).filter(|_| quiet);
        let live = session.side(slot).zip(session.side_named(slot));
        let live = live.map(|(live, slot)| Reader {
            slot,
            api: live.api.clone(),
            features: live.features.clone(),
        });
        live.ok_or_else(|| resting.unwrap_or_else(|| session.side_trouble(slot)))
    })
}

struct Listed {
    id: String,
    name: String,
    cover: Option<String>,
    tracks: Vec<Track>,
    next: Option<String>,
    alone: bool,
}

impl Listed {
    fn placed(self, slot: &str, service: &str) -> Result<SideFound, SideTrouble> {
        let cut = overflows(&self.tracks);
        let mut tracks = beside(self.tracks, slot)?;
        if self.alone {
            return Ok(SideFound::Song(Box::new(tracks.remove(0))));
        }
        Ok(SideFound::Set(SideSet {
            id: self.id,
            slot: slot.into(),
            service: service.to_owned(),
            name: self.name,
            cover: self.cover.or_else(|| {
                tracks
                    .iter()
                    .find_map(|track| track.cover.as_deref())
                    .map(str::to_owned)
            }),
            tracks,
            cut,
        }))
    }
}

impl Reader {
    fn own<'a>(&self, song: &'a SideId) -> Result<&'a str> {
        anyhow::ensure!(
            *song.slot == *self.slot,
            "a song of {} was brought to {}",
            song.slot,
            self.slot
        );
        Ok(&song.id)
    }

    async fn like(&self, song: &SideId, liked: bool) -> Result<()> {
        let id = self.own(song)?;
        match self.features.get::<dyn PlainLikes>() {
            Some(plain) => plain.set_liked(id, liked).await,
            None => self.api.set_track_saved(id, liked).await,
        }
    }

    async fn read_likes(&self, song: &SideId) -> Result<LikesRead> {
        let id = self.own(song)?;
        match self.features.get::<dyn PlainLikes>() {
            Some(plain) => plain.read_likes(id).await,
            None => anyhow::bail!("{} does not tell what is liked", self.slot),
        }
    }

    async fn lists(&self) -> Result<Vec<SideListing>> {
        let slot: Arc<str> = self.slot.into();
        let lists = match self.features.get::<dyn PlainPages>() {
            Some(plain) => plain.plain_lists().await?,
            None => self.api.playlists().await?,
        };
        let lists = lists.into_iter();
        Ok(lists
            .filter_map(|list| SideListing::playlist(&slot, list))
            .collect())
    }

    async fn likes_from(&self, from: Option<&str>) -> Result<(Vec<Track>, Option<String>)> {
        let plain = self.features.get::<dyn PlainLists>();
        match (self.features.get::<dyn PlainPages>(), plain, from) {
            (Some(plain), ..) => plain.plain_likes(from).await,
            (None, Some(plain), Some(from)) => plain.plain_continuation(from).await,
            (None, Some(plain), None) => {
                let found = plain.plain_playlist(plain.liked()).await?;
                Ok((found.tracks, found.continuation))
            }
            (None, None, _) => Ok((self.liked().await?, None)),
        }
    }

    pub(crate) async fn search(&self, query: &str) -> Result<Vec<Track>> {
        match self.features.get::<dyn PlainSearch>() {
            Some(plain) => plain.plain_search(query).await,
            None => self.api.search(query).await,
        }
    }

    async fn search_all(&self, query: &str) -> Result<Vec<SearchRow>> {
        match self.features.get::<dyn MixedSearch>() {
            Some(mixed) => mixed.mixed_search(query).await,
            None => {
                let songs = self.search(query).await?;
                Ok(songs.into_iter().map(SearchRow::Song).collect())
            }
        }
    }

    async fn linked(&self, linked: Linked) -> Result<Listed> {
        match linked {
            Linked::Track(id) => {
                let track = match self.features.get::<dyn SongPages>() {
                    Some(pages) => pages.song_track(&id).await?,
                    None => self.api.track(&id).await?,
                };
                Ok(Listed {
                    id,
                    name: track.name.clone(),
                    cover: None,
                    tracks: vec![track],
                    next: None,
                    alone: true,
                })
            }
            Linked::Album(id) => {
                let found = match self.features.get::<dyn PlainPages>() {
                    Some(plain) => plain.plain_album(&id).await?,
                    None => self.api.album(&id).await?,
                };
                Ok(Listed {
                    id,
                    name: found.album.name,
                    cover: found.album.cover,
                    tracks: found.tracks,
                    next: None,
                    alone: false,
                })
            }
            Linked::Playlist(id) => {
                let plain = self.features.get::<dyn PlainLists>();
                let found = match (self.features.get::<dyn PlainPages>(), plain) {
                    (Some(plain), _) => plain.plain_songs(&id).await?,
                    (None, Some(plain)) => plain.plain_playlist(&id).await?,
                    (None, None) => self.api.playlist(&id).await?,
                };
                Ok(Listed {
                    id,
                    name: found.playlist.name,
                    cover: found.playlist.cover,
                    tracks: found.tracks,
                    next: found.continuation,
                    alone: false,
                })
            }
            Linked::Artist(_)
            | Linked::Station(_)
            | Linked::User(_)
            | Linked::Jam(_)
            | Linked::Short => anyhow::bail!("the link names no songs"),
        }
    }

    async fn more_songs(&self, from: &str) -> Result<(Vec<Track>, Option<String>)> {
        let plain = self.features.get::<dyn PlainLists>();
        match (self.features.get::<dyn PlainPages>(), plain) {
            (Some(plain), _) => plain.more_songs(from).await,
            (None, Some(plain)) => plain.plain_continuation(from).await,
            (None, None) => self.api.playlist_continuation(from).await,
        }
    }

    async fn liked(&self) -> Result<Vec<Track>> {
        let mut pages = self.api.saved_tracks_paged().await?;
        let mut tracks = Vec::new();
        while let Some(page) = pages.recv().await {
            match page {
                Ok(page) => tracks.extend(page.items),
                Err(error) if tracks.is_empty() => return Err(error),
                Err(error) => {
                    log::warn!("side songs: the likes stopped part way: {error:#}");
                    break;
                }
            }
            if overflows(&tracks) {
                break;
            }
        }
        Ok(tracks)
    }
}

fn playable(track: &Track) -> bool {
    track.playable && track.provider_id().is_some_and(|id| !id.is_empty())
}

fn enough(tracks: &[Track]) -> Option<usize> {
    let last = SIDE_SONGS.checked_sub(1)?;
    tracks
        .iter()
        .enumerate()
        .filter(|(_, track)| playable(track))
        .nth(last)
        .map(|(at, _)| at)
}

fn overflows(tracks: &[Track]) -> bool {
    enough(tracks).is_some_and(|last| tracks[last + 1..].iter().any(playable))
}

pub(crate) fn placed(tracks: Vec<Track>, slot: &str, most: usize) -> Vec<Track> {
    tracks
        .into_iter()
        .filter(playable)
        .take(most)
        .map(|track| track.into_side(slot))
        .collect()
}

pub(crate) fn rows_of(rows: Vec<SearchRow>, slot: &str, most: usize) -> Vec<Hit> {
    let slot: Arc<str> = slot.into();
    let mut taken: HashMap<Kind, usize> = HashMap::new();
    let hits = rows.into_iter().filter_map(|row| match row {
        SearchRow::Song(track) => {
            playable(&track).then(|| Hit::Song(Box::new(track.into_side(&slot))))
        }
        SearchRow::Artist(it) => SideListing::artist(&slot, it).map(Hit::listing),
        SearchRow::Album(it) => SideListing::album(&slot, it).map(Hit::listing),
        SearchRow::Playlist(it) => SideListing::playlist(&slot, it).map(Hit::listing),
    });
    hits.filter(|hit| {
        let count = taken.entry(hit.kind()).or_default();
        *count += 1;
        *count <= most
    })
    .collect()
}

fn beside(tracks: Vec<Track>, slot: &str) -> Result<Vec<Track>, SideTrouble> {
    let tracks = placed(tracks, slot, SIDE_SONGS);
    match tracks.is_empty() {
        true => Err(SideTrouble::Unplayable),
        false => Ok(tracks),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use cli::commands::{Item, QueueCommand, Request};
    use cli::wire::{Company, Failure, Reply};
    use gpui::{AppContext as _, TestAppContext};
    use logic::transfer::shop::{Fault, Shop};
    use music::{PlaylistDetail, TrackId};
    use storage::{Cache, Database};
    use tokio::sync::oneshot;

    use super::*;
    use crate::playback::sides::tests::{Rig, SLOT, song};
    use crate::playback::tests::Deck;
    use crate::{Control, Hit, Library, QueuePlacement, RadioStations, Search};

    struct Desk<'a> {
        rig: Rig<'a>,
        cloud: Arc<Shop>,
        main: Arc<Shop>,
        control: Entity<Control>,
        search: Entity<Search>,
        _root: tempfile::TempDir,
    }

    fn songs(count: usize) -> Vec<Track> {
        (1..=count)
            .map(|at| Track {
                playable: at % 10 != 0,
                ..song(&at.to_string())
            })
            .collect()
    }

    impl<'a> Desk<'a> {
        fn new(count: usize, status: SideStatus, cx: &'a mut TestAppContext) -> Self {
            cx.executor().allow_parking();
            let mut rig = Rig::new(&["a", "b"], status, cx);
            rig.deck.plays(0);
            let cloud = Arc::new(Shop {
                songs: songs(count),
                listed: songs(count),
                ..Shop::default()
            });
            cloud.shelves.lock().unwrap().playlists =
                vec![("9".to_owned(), "Mix".to_owned(), Vec::new())];
            let main = Shop::new(Vec::new());
            let (session, _) = rig.deck.owners();
            let playback = rig.deck.playback.clone();
            let root = tempfile::tempdir().unwrap();
            let cache = Cache::at(root.path().join("cache.sqlite"));
            let database = Database::at(root.path().join("state.sqlite"));
            session.update(rig.deck.cx, |session, _| {
                session.serve_side(SLOT, cloud.clone());
                session.use_provider(Arc::new(Main));
                session.serve("main", main.clone(), Default::default());
            });
            let cx = &mut *rig.deck.cx;
            let io = cx.update(|cx| Io::global(cx));
            let library = cx.new(|cx| Library::new(session.clone(), io.clone(), cache, cx));
            let stations =
                cx.new(|cx| RadioStations::new(session.clone(), database, io.clone(), cx));
            let search =
                cx.new(|cx| Search::new(session.clone(), library.clone(), stations, io, cx));
            let control = cx.new(|cx| Control::new(session, playback, library, cx));
            Self {
                rig,
                cloud,
                main,
                control,
                search,
                _root: root,
            }
        }

        fn until<T>(&mut self, mut look: impl FnMut(&mut Self) -> Option<T>) -> T {
            for _ in 0..1000 {
                self.rig.wait(Duration::from_millis(100));
                if let Some(found) = look(self) {
                    return found;
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            panic!("nothing came of it");
        }

        fn queue(&mut self, command: QueueCommand) -> Reply {
            let (reply, mut answer) = oneshot::channel();
            self.control.update(self.rig.deck.cx, |control, cx| {
                control.answer(Request::Queue(command), reply, cx)
            });
            self.until(|_| answer.try_recv().ok())
        }

        fn add(&mut self, link: &str) -> Reply {
            self.queue(QueueCommand::Add(vec![Item::Link(link.to_owned())]))
        }

        fn ask(&mut self, query: &str) {
            self.search
                .update(self.rig.deck.cx, |search, cx| search.ask(query, cx));
        }

        fn found(&mut self) -> Vec<Hit> {
            self.until(|desk| {
                desk.rig.deck.cx.read_entity(&desk.search, |search, _| {
                    (!search.is_loading()).then(|| search.hits().to_vec())
                })
            })
        }

        fn note(&mut self) -> Option<String> {
            self.rig.deck.cx.read_entity(&self.search, |search, _| {
                search.side_note().map(|note| note.key().to_owned())
            })
        }

        fn allow(&mut self, on: bool) {
            let (_, settings) = self.rig.deck.owners();
            settings.update(self.rig.deck.cx, |settings, cx| {
                settings.set_all_services(on, cx);
                cx.notify();
            });
            self.rig.deck.cx.run_until_parked();
        }

        fn likes(&mut self) {
            self.rig
                .deck
                .act(|playback, cx| playback.enqueue_side_likes(SLOT, cx));
        }

        fn main_calls(&self) -> usize {
            self.main.count("")
        }
    }

    struct Main;

    #[async_trait::async_trait]
    impl music::MusicProvider for Main {
        fn name(&self) -> &'static str {
            "Main"
        }

        fn slug(&self) -> &'static str {
            "main"
        }

        fn sign_in_options(&self) -> Vec<music::SignIn> {
            Vec::new()
        }

        fn stored(&self) -> bool {
            true
        }

        async fn restore(&self) -> Result<Option<music::ProviderSession>> {
            Ok(None)
        }

        async fn sign_in(
            &self,
            _: music::SignIn,
            _: music::PromptSink,
            _: music::InputSource,
        ) -> Result<music::ProviderSession> {
            anyhow::bail!("nothing to sign in to")
        }

        fn sign_out(&self) {}
    }

    #[gpui::test]
    fn a_link_to_a_side_song_is_queued_only_with_the_switch_on(cx: &mut TestAppContext) {
        let mut desk = Desk::new(3, SideStatus::Live, cx);
        assert_eq!(desk.add("cloud:track:2"), Reply::Done);
        assert_eq!(desk.rig.queue(), ["a", "side:soundcloud:2", "b"]);
        let elsewhere = Reply::Failed(Failure::OtherProvider {
            link: "SoundCloud".to_owned(),
            current: "Main".to_owned(),
        });
        assert_eq!(desk.add("cloud:artist:2"), elsewhere);

        let wakes = desk.rig.wakes();
        desk.allow(false);
        assert_eq!(desk.rig.queue(), ["a", "b"]);
        assert_eq!(desk.add("cloud:track:2"), elsewhere);
        desk.ask("cloud:track:2");
        assert!(desk.found().is_empty());
        assert_eq!((desk.note(), desk.rig.wakes()), (None, wakes));
        assert_eq!(desk.rig.queue(), ["a", "b"]);
        assert_eq!(desk.main_calls(), 0);
    }

    #[gpui::test]
    fn a_long_list_is_cut_to_what_can_be_played(cx: &mut TestAppContext) {
        let mut desk = Desk::new(400, SideStatus::Live, cx);
        desk.ask("cloud:playlist:9");
        let hits = desk.found();
        let [Hit::Set(set)] = hits.as_slice() else {
            panic!("{hits:?}");
        };
        assert_eq!(
            (set.name.as_str(), set.service.as_str()),
            ("Mix", "SoundCloud")
        );
        assert_eq!((set.tracks.len(), set.cut), (SIDE_SONGS, true));
        assert!(
            set.tracks
                .iter()
                .all(|track| track.playable
                    && track.id.as_ref().is_some_and(|id| id.side().is_some()))
        );
        let tracks = set.tracks.clone();
        desk.rig
            .deck
            .act(|playback, cx| playback.start_any(tracks, None, cx));
        assert_eq!(desk.rig.now(), Some("side:soundcloud:1".into()));

        assert_eq!(
            desk.queue(QueueCommand::Play(vec![Item::Link("cloud:track:7".into())])),
            Reply::Done
        );
        assert_eq!(desk.rig.now(), Some("side:soundcloud:7".into()));
        assert_eq!(desk.main_calls(), 0);
    }

    #[gpui::test]
    fn a_link_that_cannot_be_read_says_why(cx: &mut TestAppContext) {
        let mut desk = Desk::new(10, SideStatus::Live, cx);
        for link in ["cloud:track:10", "cloud:track:77"] {
            assert_eq!(
                desk.add(link),
                Reply::Failed(Failure::SideUnplayable(link.to_owned()))
            );
        }
        desk.ask("cloud:track:10");
        assert!(desk.found().is_empty());
        assert_eq!(desk.note().as_deref(), Some("side-unplayable"));
        desk.cloud.fail("track", [Some(Fault::Offline)]);
        assert_eq!(
            desk.add("cloud:track:1"),
            Reply::Failed(Failure::SideUnreachable("SoundCloud".to_owned()))
        );
        desk.rig.seat(SideStatus::Failed);
        let wakes = desk.rig.wakes();
        desk.ask("cloud:track:1");
        desk.rig.wait(Duration::from_secs(1));
        assert_eq!(desk.rig.wakes(), wakes + 1);
        desk.rig.seat(SideStatus::Failed);
        assert!(desk.found().is_empty());
        assert_eq!(desk.note().as_deref(), Some("side-unreachable"));
        assert_eq!(desk.rig.queue(), ["a", "b"]);
    }

    #[gpui::test]
    fn a_refused_sign_in_is_told_apart_and_each_press_tries_once(cx: &mut TestAppContext) {
        let mut desk = Desk::new(3, SideStatus::Failed, cx);
        let refuse = |desk: &mut Desk| {
            let (session, _) = desk.rig.deck.owners();
            session.update(desk.rig.deck.cx, |session, cx| {
                session.refuse_side(SLOT, cx)
            });
        };
        let wakes = desk.rig.wakes();
        for press in 1..=2 {
            desk.ask("");
            desk.ask("cloud:track:1");
            desk.rig.wait(Duration::from_secs(1));
            assert_eq!(desk.note().as_deref(), Some("side-waking"));
            refuse(&mut desk);
            assert!(desk.found().is_empty());
            assert_eq!(desk.note().as_deref(), Some("side-lapsed"));
            assert_eq!(desk.rig.wakes(), wakes + press);
        }
        desk.likes();
        desk.rig.wait(Duration::from_secs(1));
        refuse(&mut desk);
        desk.rig.wait(Duration::from_secs(1));
        assert!(desk.rig.toasts().contains(&"side-lapsed".to_owned()));
        assert_eq!(desk.rig.wakes(), wakes + 3);
        assert_eq!(desk.main_calls(), 0);
    }

    #[gpui::test]
    fn a_link_waits_for_the_sign_in_but_not_for_ever(cx: &mut TestAppContext) {
        let mut desk = Desk::new(3, SideStatus::Asleep, cx);
        desk.ask("cloud:track:1");
        desk.rig.wait(Duration::from_secs(2));
        assert_eq!(desk.note().as_deref(), Some("side-waking"));
        assert_eq!(desk.rig.wakes(), 1);
        desk.rig.wait(PATIENCE);
        assert_eq!(desk.note().as_deref(), Some("side-signing-in"));
        assert_eq!(
            desk.add("cloud:track:1"),
            Reply::Failed(Failure::SideSigningIn("SoundCloud".to_owned()))
        );

        desk.ask("cloud:track:1");
        desk.rig.wait(Duration::from_secs(1));
        desk.rig.seat(SideStatus::Live);
        let (session, _) = desk.rig.deck.owners();
        let cloud = desk.cloud.clone();
        session.update(desk.rig.deck.cx, |session, _| {
            session.serve_side(SLOT, cloud)
        });
        let hits = desk.found();
        assert!(matches!(hits.as_slice(), [Hit::Song(_)]), "{hits:?}");
        assert_eq!(desk.note(), None);
    }

    #[gpui::test]
    fn side_songs_are_refused_in_company(cx: &mut TestAppContext) {
        let mut desk = Desk::new(3, SideStatus::Live, cx);
        let mixed = || ["side:soundcloud:1", "c"].map(song).to_vec();
        let company = |deck: &mut Deck, session: bool, jam: bool| {
            deck.jam.store(jam, Ordering::Relaxed);
            deck.act(|playback, cx| playback.keep_together(session, cx));
        };
        for (session, jam, company_of, text) in [
            (true, false, Company::Session, "side-refused-session"),
            (false, true, Company::Jam, "side-refused-jam"),
        ] {
            company(&mut desk.rig.deck, session, jam);
            assert_eq!(
                desk.add("cloud:track:1"),
                Reply::Failed(Failure::SideRefused(company_of))
            );
            desk.likes();
            desk.rig.deck.act(|playback, cx| {
                playback.play_radio(&song("side:soundcloud:1"), cx);
                playback.enqueue_tracks(mixed(), None, QueuePlacement::End, cx);
            });
            assert!(desk.rig.toasts().contains(&text.to_owned()));
            assert_eq!(desk.rig.now(), Some("a".into()));
            assert!(desk.rig.queue().iter().all(|id| !id.contains("side:")));
        }
        assert_eq!(desk.rig.queue(), ["a", "c", "c", "b"]);
        assert_eq!(desk.cloud.count(""), 0);

        company(&mut desk.rig.deck, false, false);
        assert_eq!(desk.add("cloud:track:1"), Reply::Done);
    }

    #[gpui::test]
    fn likes_are_added_once_however_often_they_are_asked_for(cx: &mut TestAppContext) {
        let mut desk = Desk::new(400, SideStatus::Live, cx);
        desk.likes();
        desk.likes();
        let sides = |desk: &mut Desk| {
            let queue = desk.rig.queue();
            queue.iter().filter(|id| id.contains("side:")).count()
        };
        desk.until(|desk| (sides(desk) > 0).then_some(()));
        desk.rig.wait(Duration::from_secs(1));
        assert_eq!(sides(&mut desk), SIDE_SONGS);
        assert_eq!(desk.cloud.count("likes"), 1);

        desk.likes();
        desk.until(|desk| {
            let told = desk.rig.toasts();
            told.contains(&"side-likes-queued".to_owned()).then_some(())
        });
        assert_eq!(sides(&mut desk), SIDE_SONGS);
        assert_eq!(desk.main_calls(), 0);
    }

    #[gpui::test]
    fn a_cut_list_says_so_and_a_whole_one_does_not(cx: &mut TestAppContext) {
        for (count, cut) in [(400, true), (222, false)] {
            let mut desk = Desk::new(count, SideStatus::Live, cx);
            desk.rig.deck.cx.update(Toasts::clear);
            desk.ask("cloud:playlist:9");
            let hits = desk.found();
            assert!(matches!(hits.as_slice(), [Hit::Set(set)] if set.cut == cut));
            let told = |desk: &mut Desk| desk.rig.toasts().contains(&"side-cut".to_owned());
            assert_eq!(desk.add("cloud:playlist:9"), Reply::Done);
            assert_eq!(told(&mut desk), cut);
            desk.rig.deck.cx.update(Toasts::clear);
            desk.likes();
            desk.until(|desk| {
                let told = desk.rig.toasts();
                told.iter()
                    .any(|key| key == "side-likes-queued")
                    .then_some(())
            });
            assert_eq!(told(&mut desk), cut);
        }
    }

    #[derive(Default)]
    struct Plain(std::sync::Mutex<Vec<String>>);

    impl Plain {
        fn page(&self, at: usize) -> (Vec<Track>, Option<String>) {
            let songs = (at * 100 + 1..=(at + 1) * 100).map(|id| song(&id.to_string()));
            (songs.collect(), Some((at + 1).to_string()))
        }
    }

    #[async_trait::async_trait]
    impl PlainLists for Plain {
        fn liked(&self) -> &'static str {
            "likes"
        }

        async fn plain_playlist(&self, id: &str) -> Result<PlaylistDetail> {
            self.0.lock().unwrap().push(id.to_owned());
            let (tracks, continuation) = self.page(0);
            Ok(PlaylistDetail {
                tracks,
                continuation,
                ..PlaylistDetail::default()
            })
        }

        async fn plain_continuation(&self, from: &str) -> Result<(Vec<Track>, Option<String>)> {
            self.0.lock().unwrap().push(from.to_owned());
            Ok(self.page(from.parse()?))
        }
    }

    #[async_trait::async_trait]
    impl SongPages for Plain {
        async fn song_track(&self, id: &str) -> Result<Track> {
            self.0.lock().unwrap().push(format!("song {id}"));
            Ok(song(id))
        }
    }

    #[gpui::test]
    fn a_service_that_lists_plainly_is_never_asked_for_more(cx: &mut TestAppContext) {
        let mut desk = Desk::new(400, SideStatus::Live, cx);
        let plain = Arc::new(Plain::default());
        let features = Features::default()
            .with::<dyn PlainLists>(plain.clone())
            .with::<dyn SongPages>(plain.clone());
        let (session, _) = desk.rig.deck.owners();
        let cloud = desk.cloud.clone();
        session.update(desk.rig.deck.cx, |session, _| {
            session.serve_side_with(SLOT, cloud, features)
        });
        let asked = || std::mem::take(&mut *plain.0.lock().unwrap());

        assert_eq!(desk.add("cloud:track:7"), Reply::Done);
        assert_eq!(asked(), ["song 7"]);
        assert_eq!(desk.add("cloud:playlist:9"), Reply::Done);
        assert_eq!(asked(), ["9", "1", "2"]);
        desk.likes();
        desk.until(|desk| {
            let told = desk.rig.toasts();
            told.contains(&"side-likes-queued".to_owned()).then_some(())
        });
        assert_eq!(asked(), ["likes", "1", "2"]);
        assert_eq!(desk.cloud.count(""), 0);
        assert_eq!(desk.main_calls(), 0);
    }

    #[gpui::test]
    fn a_link_that_plays_beside_is_not_offered_to_open(cx: &mut TestAppContext) {
        let mut desk = Desk::new(3, SideStatus::Live, cx);
        let offered = |desk: &mut Desk, link: &str| {
            desk.rig
                .deck
                .cx
                .read_entity(&desk.search, |search, cx| search.offers_link(link, cx))
        };
        let song = "cloud:track:1";
        assert!(!offered(&mut desk, song));
        desk.ask(song);
        assert!(!offered(&mut desk, song));
        assert_eq!(desk.found().len(), 1);
        assert!(!offered(&mut desk, song));
        assert!(offered(&mut desk, "cloud:artist:1"));
        desk.allow(false);
        assert!(offered(&mut desk, song));
    }

    #[test]
    fn a_failure_is_told_by_what_can_be_done_about_it() {
        let cases = [
            (
                anyhow::anyhow!("its anti-bot check wants a captcha").context("cannot search"),
                SideTrouble::Checked,
            ),
            (
                anyhow::anyhow!("its anti-bot check refused search outright"),
                SideTrouble::Resting,
            ),
            (Fault::Busy.error(), SideTrouble::Resting),
            (
                anyhow::Error::new(Throttled).context("slowing down"),
                SideTrouble::Resting,
            ),
            (Fault::Blocked.error(), SideTrouble::Resting),
            (Fault::Offline.error(), SideTrouble::Unreachable),
            (Fault::SignedOut.error(), SideTrouble::Lapsed),
            (Fault::Refused.error(), SideTrouble::Unplayable),
        ];
        for (error, trouble) in cases {
            assert_eq!(SideTrouble::of(&error), trouble, "{error:#}");
        }
    }

    #[test]
    fn a_list_is_cut_by_the_songs_that_play() {
        let all = songs(400);
        assert_eq!(enough(&all[..100]), None);
        assert_eq!(enough(&all), Some(221));
        let kept = beside(all, SLOT).unwrap();
        assert_eq!(kept.len(), SIDE_SONGS);
        assert_eq!(
            kept[9].id,
            Some(TrackId::from("side:soundcloud:11")),
            "a song that cannot play takes no place"
        );
        assert_eq!(beside(songs(0), SLOT), Err(SideTrouble::Unplayable));
    }

    #[gpui::test]
    fn everything_asked_of_one_service_goes_out_in_turn_and_a_second_apart(
        cx: &mut TestAppContext,
    ) {
        use crate::side_pages::tests::{Bench, ONE, TWO, offers_all};

        let mut bench = Bench::new(cx);
        let (one, shop) = (offers_all(&bench.one), bench.shops[1].clone());
        bench.session(|session, _| session.serve_side_with(ONE, shop, one));
        let (session, _) = bench.deck.owners();
        let song = |id: &str| SideId {
            slot: ONE.into(),
            id: id.to_owned(),
        };
        bench.open(music::MediaKind::Artist, "side:one:1");
        let asks = bench.deck.cx.update(|cx| {
            let mut asks = Vec::new();
            macro_rules! ask {
                (|$session:ident, $cx:ident| $ask:expr) => {{
                    let $session = session.clone();
                    asks.push(cx.spawn(async move |$cx| $ask.await.is_ok()));
                }};
            }
            ask!(|session, cx| search_all(&session, ONE, "noc", false, |_| {}, cx));
            ask!(|session, cx| search(&session, ONE, "dawn", false, |_| {}, cx));
            ask!(|session, cx| lists(&session, ONE, Manner::Quiet, 0, cx));
            ask!(|session, cx| likes_from(&session, ONE, None, Manner::Quiet, 0, cx));
            let (liked, read) = (song("5"), song("6"));
            ask!(|session, cx| like(&session, liked, true, 0, Manner::Pressed, cx));
            ask!(|session, cx| read_likes(&session, read, 0, cx));
            ask!(|session, cx| likes(session, ONE, cx));
            ask!(|session, cx| find(
                session,
                ONE,
                String::new(),
                Linked::Playlist("7".to_owned()),
                cx
            ));
            ask!(|session, cx| lists(&session, TWO, Manner::Quiet, 0, cx));
            asks
        });
        let done = std::rc::Rc::new(std::cell::Cell::new(0));
        for ask in asks {
            let done = done.clone();
            bench.deck.cx.update(|cx| {
                cx.spawn(async move |_| {
                    assert!(ask.await);
                    done.set(done.get() + 1);
                })
                .detach()
            });
        }
        let end = std::time::Instant::now() + Duration::from_secs(60);
        while done.get() < 9 || bench.read(|pages, _| pages.is_filling()) {
            assert!(std::time::Instant::now() < end, "{} are done", done.get());
            bench.deck.wait(Duration::from_millis(50));
            std::thread::sleep(Duration::from_millis(1));
        }

        let sends = session.read_with(bench.deck.cx, |session, _| session.paces.sends.clone());
        let to = |slot: &str| -> Vec<std::time::Instant> {
            let sends = sends.iter().filter(|(sent, _)| *sent == slot);
            sends.map(|(_, at)| *at).collect()
        };
        let ours = to(ONE);
        let made = bench.one.made();
        assert_eq!(ours.len(), made.len(), "{made:?}");
        assert_eq!(made.len(), 18, "{made:?}");
        for pair in ours.windows(2) {
            assert!(pair[1] - pair[0] >= Duration::from_secs(1));
        }
        assert_eq!(bench.one.busiest.load(Ordering::SeqCst), 1);
        assert_eq!((to(TWO).len(), bench.two.made().len()), (1, 1));
        assert!(to(TWO)[0] - ours[0] < Duration::from_secs(1));
        assert!(bench.main.made().is_empty());
        assert!(bench.shops.iter().all(|shop| shop.count("") == 0));
    }
}
