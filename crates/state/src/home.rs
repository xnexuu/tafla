use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gpui::{App, AppContext as _, Context, Entity, Task};
use logic::home::{
    Added, RECENT_LIMIT, RETRIES, blank, composed, editors_shelf, is_new_releases, library_mix,
    played_shelf, pruned, quick_picks, similar, suggested_shelf,
};
pub use logic::home::{is_played, is_suggested};
use music::features::{AiMarks, EditorsPicks, Radio};
use music::{Album, GenreItem, GenreSection, HomeFeed, ItemId, MusicApi, Track, TrackId};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::releases::account;
use crate::{
    AppSettings, History, Io, Library, LibraryPart, LibraryState, Network, Releases, Session,
    SessionEvent, Shelf, join,
};

/// How long the stored editors' picks stand in for the provider's own at the start of a run.
const KEEP_EDITORS: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// How long the songs like the library's are mixed in before the radio is asked for others.
const KEEP_SIMILAR: Duration = Duration::from_secs(12 * 60 * 60);
const SIMILAR_REST: Duration = Duration::from_secs(60 * 60);
const HEARD: usize = 200;

pub struct Home {
    library: Entity<Library>,
    session: Entity<Session>,
    settings: Entity<AppSettings>,
    history: Entity<History>,
    io: Io,
    /// What the provider listed as played lately, as it came.
    recent: Rc<Vec<GenreItem>>,
    /// What follows the recent items: the provider's Quick picks, or a mix of the library when the
    /// provider has none.
    picks: Rc<Vec<GenreItem>>,
    /// `recent` and then `picks`, up to `PICKS_LIMIT`, which is what the page draws as Quick
    /// picks.
    quick_picks: Rc<Vec<GenreItem>>,
    /// Mixes picks from the library and the songs like its own.
    mixing: Option<Task<()>>,
    fetching: Option<Task<Vec<Track>>>,
    asked: Option<Instant>,
    similar: Rc<Vec<Track>>,
    recalling: Option<Task<()>>,
    served: bool,
    owned: Option<Arc<Vec<Track>>>,
    /// The provider's shelves, as its feed listed them.
    sections: Rc<Vec<GenreSection>>,
    /// `sections` with the shelves Sonora adds among them, which is what the page draws.
    page: Rc<Vec<GenreSection>>,
    /// What the history lists as played lately, on the services in reach.
    played: Option<GenreSection>,
    reached: Vec<&'static str>,
    releases: Entity<Releases>,
    /// The newest releases last put on the page, to tell when the feed of them lists others.
    released: Rc<Vec<Album>>,
    /// The shelf of editors' picks: the stored one until the provider's page of them answers.
    editors: Option<GenreSection>,
    cache: storage::Cache,
    /// Reads the editors' picks.
    picking: Option<Task<()>>,
    /// Whether the last read of the editors' picks failed, so the next load reads them again.
    unpicked: bool,
    feeding: bool,
    /// Why the last fetch brought nothing, kept until a lot lands.
    error: Option<String>,
    /// How many fetches have ended with no feed at all since the last sign-in.
    failures: usize,
    /// Whether the home page is on screen. While it is, a lot may add to the page but never
    /// change what is already drawn, so nothing jumps under the user's eyes.
    visible: bool,
    lacking: bool,
    refreshed: bool,
    /// The last lot that would have changed something on screen, kept whole for the moment
    /// the page is out of sight.
    pending: Option<HomeFeed>,
    task: Option<Task<()>>,
    naming: Option<Task<()>>,
}

/// The shelf of editors' picks as `cache.sqlite` keeps it.
#[derive(Serialize, Deserialize)]
struct Stored {
    saved: u64,
    shelf: GenreSection,
}

#[derive(Serialize, Deserialize)]
struct Similar {
    saved: u64,
    songs: Vec<Track>,
}

struct Mix {
    songs: Arc<Vec<Track>>,
    albums: Arc<Vec<Album>>,
    key: Option<String>,
    radio: Option<Arc<dyn Radio>>,
    marks: Option<Arc<dyn AiMarks>>,
}

impl Home {
    pub fn new(
        library: Entity<Library>,
        session: Entity<Session>,
        settings: Entity<AppSettings>,
        releases: Entity<Releases>,
        history: Entity<History>,
        io: Io,
        cx: &mut Context<Self>,
    ) -> Self {
        let cache = storage::Cache::standard();
        Self::over(
            (library, history),
            session,
            settings,
            releases,
            io,
            cache,
            cx,
        )
    }

    fn over(
        (library, history): (Entity<Library>, Entity<History>),
        session: Entity<Session>,
        settings: Entity<AppSettings>,
        releases: Entity<Releases>,
        io: Io,
        cache: storage::Cache,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.subscribe(&session, |this, _, event, cx| match event {
            SessionEvent::SignedIn => this.reload(cx),
            SessionEvent::SignedOut => {
                this.clear();
                cx.notify();
            }
            SessionEvent::LocalChanged => {
                if this.is_local(cx) {
                    this.reload(cx);
                }
            }
            SessionEvent::Reconnected => {
                this.refreshed = false;
                this.fill(cx);
            }
            // A mix still on its way may be asking the radio, so it is made again without it.
            SessionEvent::WentOffline => {
                this.mixing = None;
                this.fetching = None;
                this.mix(cx);
            }
        })
        .detach();

        cx.observe(&library, |this, _, cx| {
            this.follow_library(cx);
            this.fill(cx);
        })
        .detach();
        cx.observe(&releases, |this, releases, cx| {
            let latest = releases.read(cx).latest();
            if Rc::ptr_eq(&latest, &this.released) {
                return;
            }
            this.released = latest;
            this.compose(cx);
            cx.notify();
        })
        .detach();
        cx.observe(&history, |this, _, cx| this.list_played(cx))
            .detach();
        // A restore that ends offline sends no event of its own, and Quick picks wait for it.
        cx.observe(&session, |this, _, cx| {
            this.list_played(cx);
            this.mix(cx);
            cx.notify();
        })
        .detach();

        let mut home = Self {
            library,
            session,
            settings,
            history,
            io,
            recent: Rc::new(Vec::new()),
            picks: Rc::new(Vec::new()),
            quick_picks: Rc::new(Vec::new()),
            mixing: None,
            fetching: None,
            asked: None,
            similar: Rc::new(Vec::new()),
            recalling: None,
            served: false,
            owned: None,
            sections: Rc::new(Vec::new()),
            page: Rc::new(Vec::new()),
            played: None,
            reached: Vec::new(),
            releases,
            released: Rc::new(Vec::new()),
            editors: None,
            cache,
            picking: None,
            unpicked: false,
            feeding: false,
            error: None,
            failures: 0,
            visible: false,
            lacking: false,
            refreshed: false,
            pending: None,
            task: None,
            naming: None,
        };
        home.list_played(cx);
        home.feed(cx);
        home
    }

    /// The shelves the page draws: what was played lately, then the provider's, and among them the
    /// new releases and the editors' picks where the provider has those pages but no shelf of its
    /// own for them, and the songs suggested to a provider that picks none itself.
    pub fn sections(&self) -> Rc<Vec<GenreSection>> {
        self.page.clone()
    }

    pub fn leads_played(&self) -> bool {
        self.page.first().is_some_and(is_played)
    }

    pub fn is_feeding(&self) -> bool {
        self.feeding
    }

    /// Why the page is empty, when the feed failed rather than came back empty. Nothing while
    /// a fetch or a mix of the library is in flight or the page has anything to draw, Quick picks
    /// mixed from the library included, so the failure only shows where there is nothing else.
    pub fn error(&self) -> Option<&str> {
        let filling = self.feeding || self.mixing.is_some();
        match filling || !self.sections.is_empty() || !self.quick_picks.is_empty() {
            true => None,
            false => self.error.as_deref(),
        }
    }

    /// Asks for the feed again after a failure, with the pauses between tries started over.
    pub fn retry(&mut self, cx: &mut Context<Self>) {
        self.failures = 0;
        self.task = None;
        self.session
            .update(cx, |session, cx| session.restore_if_offline(cx));
        self.feed(cx);
    }

    fn client(&self, cx: &App) -> Option<Arc<dyn MusicApi>> {
        self.session.read(cx).browsing_client()
    }

    fn shelf(&self, cx: &App) -> Shelf {
        self.session.read(cx).primary_shelf()
    }

    pub fn is_local(&self, cx: &App) -> bool {
        self.shelf(cx) == Shelf::Local
    }

    fn clear(&mut self) {
        self.task = None;
        self.naming = None;
        self.mixing = None;
        self.fetching = None;
        self.asked = None;
        self.similar = Rc::new(Vec::new());
        self.recalling = None;
        self.served = false;
        self.owned = None;
        self.lacking = false;
        self.refreshed = false;
        self.picking = None;
        self.unpicked = false;
        self.recent = Rc::new(Vec::new());
        self.picks = Rc::new(Vec::new());
        self.quick_picks = Rc::new(Vec::new());
        self.sections = Rc::new(Vec::new());
        self.page = Rc::new(Vec::new());
        self.editors = None;
        self.feeding = false;
        self.error = None;
        self.failures = 0;
        self.pending = None;
    }

    /// Drops the feed and asks the provider for it again, showing the loading shelves meanwhile.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.clear();
        self.feed(cx);
        cx.notify();
    }

    /// Fetches the feed again and refreshes the library it mixes Quick picks from. Local folders
    /// are rescanned first, so files added outside Sonora appear too.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        let shelf = self.shelf(cx);
        self.library.update(cx, |library, cx| match shelf.local() {
            true => library.reload(shelf, cx),
            false => library.refresh(shelf, cx),
        });
        self.reload(cx);
    }

    pub fn feed(&mut self, cx: &mut Context<Self>) {
        if self.feeding || !self.sections.is_empty() {
            return;
        }
        let Some(client) = self.client(cx) else {
            return;
        };

        self.feeding = true;
        self.error = None;
        self.pick(cx);
        self.recall(cx);
        self.released = self.releases.update(cx, |releases, cx| {
            releases.peek(cx);
            releases.latest()
        });
        let io = self.io.clone();
        self.task = Some(cx.spawn(async move |this, cx| {
            let opened = join(io.spawn(async move { client.home_paged().await })).await;
            let mut feed = match opened {
                Ok(feed) => feed,
                Err(error) => {
                    log::warn!("home: cannot load the feed: {error:#}");
                    this.update(cx, |this, cx| {
                        this.error = Some(crate::blamed(&error, cx));
                        this.fed(cx);
                    })
                    .ok();
                    return;
                }
            };

            // Every lot is the whole feed so far, so each one replaces the last on the page.
            while let Some(lot) = feed.recv().await {
                let landed = this.update(cx, |this, cx| {
                    match lot {
                        Ok(feed) => this.land(feed, cx),
                        Err(error) => {
                            log::warn!("home: cannot load the feed: {error:#}");
                            this.error = Some(crate::blamed(&error, cx));
                        }
                    }
                    cx.notify();
                });
                if landed.is_err() {
                    return;
                }
            }
            this.update(cx, |this, cx| this.fed(cx)).ok();
        }));
    }

    /// Puts a lot on the page. With the page in view only what is missing lands: a shelf
    /// already drawn keeps its rows even when the lot has other ones for it, Quick picks may
    /// only grow at their end, and the lot is kept whole to land once the page is out of
    /// sight. Out of sight, the lot lands as it is.
    fn land(&mut self, feed: HomeFeed, cx: &mut Context<Self>) {
        self.error = None;
        if answered(&feed) {
            Network::reached(cx);
        }
        if !self.visible {
            self.pending = None;
            self.take(feed, cx);
            return;
        }

        let mut held = false;
        let mut sections = pruned(&feed.sections);
        for section in &mut sections {
            let shown = self
                .sections
                .iter()
                .find(|shown| shown.title == section.title);
            if let Some(shown) = shown.filter(|shown| shown.items != section.items) {
                *section = shown.clone();
                held = true;
            }
        }
        let grown = feed.listen_again.starts_with(&self.recent);
        let listen_again = match grown {
            true => feed.listen_again.clone(),
            false => self.recent.as_ref().clone(),
        };
        let quick_picks = feed
            .quick_picks
            .clone()
            .filter(|picks| items(picks).starts_with(&self.picks));
        held |= !grown || (feed.quick_picks.is_some() && quick_picks.is_none());

        self.pending = held.then_some(feed);
        self.take(
            HomeFeed {
                listen_again,
                quick_picks,
                sections,
            },
            cx,
        );
    }

    /// Puts a lot on the page as it is.
    fn take(&mut self, feed: HomeFeed, cx: &mut Context<Self>) {
        let mut recent = feed.listen_again;
        recent.truncate(RECENT_LIMIT);
        self.recent = Rc::new(recent);
        if let Some(quick_picks) = feed.quick_picks {
            self.served |= !quick_picks.is_empty();
            self.picks = Rc::new(items(&quick_picks));
        }
        self.merge();
        self.sections = Rc::new(pruned(&feed.sections));
        self.compose(cx);
        self.name_playlists(feed.sections, cx);
    }

    /// Reads the editors' picks for a shelf of them, where the provider has such a page: the
    /// ones stored by an earlier run at once, then the provider's, which take their place and
    /// are stored for the next run.
    fn pick(&mut self, cx: &mut Context<Self>) {
        if self.picking.is_some() && !self.unpicked {
            return;
        }
        let session = self.session.read(cx);
        if session.local_only() {
            return;
        }
        let picks = session
            .features_of(Shelf::Streaming)
            .get::<dyn EditorsPicks>();
        let (Some(picks), Some(slug), Some(account)) =
            (picks, session.provider_slug(), account(session))
        else {
            return;
        };
        let key = editors_key(slug, &account);
        self.unpicked = false;

        let io = self.io.clone();
        let cache = self.cache.clone();
        self.picking = Some(cx.spawn(async move |this, cx| {
            let stored = {
                let cache = cache.clone();
                let key = key.clone();
                io.spawn_blocking(move || stored_editors(&cache, &key))
                    .await
            };
            if let Ok(Some(shelf)) = stored {
                let kept = this.update(cx, |this, cx| {
                    this.editors = Some(shelf);
                    this.compose(cx);
                    cx.notify();
                });
                if kept.is_err() {
                    return;
                }
            }

            let read = join(io.spawn(async move { picks.editors_picks().await })).await;
            let shelf = match read {
                Ok(detail) => editors_shelf(detail),
                Err(error) => {
                    log::warn!("home: cannot load the editors' picks: {error:#}");
                    this.update(cx, |this, _| this.unpicked = true).ok();
                    return;
                }
            };
            if let Some(shelf) = shelf.clone() {
                let saved = now();
                io.spawn_blocking(move || remember(&cache, &key, saved, &Stored { saved, shelf }))
                    .await
                    .ok();
            }
            this.update(cx, |this, cx| {
                this.editors = shelf;
                this.compose(cx);
                cx.notify();
            })
            .ok();
        }));
    }

    fn recall(&mut self, cx: &mut Context<Self>) {
        let shelf = self.shelf(cx);
        let Some(key) = similar_key(self.session.read(cx), shelf) else {
            return;
        };
        let cache = self.cache.clone();
        let stored = self
            .io
            .spawn_blocking(move || recalled::<Similar>(&cache, &key));
        self.recalling = Some(cx.spawn(async move |this, cx| {
            let Ok(Some(stored)) = stored.await else {
                return;
            };
            this.update(cx, |this, cx| {
                if this.similar.is_empty() {
                    this.similar = Rc::new(stored.songs);
                    this.compose(cx);
                    cx.notify();
                }
            })
            .ok();
        }));
    }

    fn follow_library(&mut self, cx: &mut Context<Self>) {
        if self.served || self.similar.is_empty() {
            return;
        }
        let shelf = self.shelf(cx);
        let songs = match self.library.read(cx).state(shelf) {
            LibraryState::Ready(ready) => Some(ready.tracks.share()),
            _ => None,
        };
        let same = match (&songs, &self.owned) {
            (Some(songs), Some(owned)) => Arc::ptr_eq(songs, owned),
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }
        let before = self.page.clone();
        self.compose(cx);
        if self.page != before {
            cx.notify();
        }
    }

    fn suggested(&mut self, cx: &App) -> Option<GenreSection> {
        if self.served || self.similar.is_empty() {
            return None;
        }
        let shelf = self.shelf(cx);
        let LibraryState::Ready(ready) = self.library.read(cx).state(shelf) else {
            self.owned = None;
            return None;
        };
        let songs = ready.tracks.share();
        let sections: Vec<&GenreSection> = self
            .played
            .iter()
            .chain(self.sections.iter())
            .chain(self.editors.iter())
            .collect();
        let plays = self.history.read(cx).tracks();
        let suggested = suggested_shelf(&self.similar, &songs, plays, &self.recent, &sections);
        self.owned = Some(songs);
        suggested
    }

    /// Rebuilds what the page draws: what was played lately, then the provider's shelves, with the
    /// new releases and the editors' picks among them unless the provider has a shelf of its own
    /// for them. With the page in view a shelf already drawn stays where it is with the cards it
    /// has, and one that only arrives now goes to the end, so nothing moves under the listener's
    /// eyes, and one whose cards are gone stays as it was drawn. Out of sight each goes to its
    /// place near the top. While the feed is still on its way and has brought no shelf yet, the
    /// added ones wait for it rather than be pushed aside when it lands.
    fn compose(&mut self, cx: &App) {
        let empty = self.sections.is_empty();
        if empty && self.feeding {
            self.page = Rc::new(Vec::new());
            return;
        }
        let suggested = self.suggested(cx);
        if empty && self.recent.is_empty() && self.played.is_none() && suggested.is_none() {
            self.page = Rc::new(Vec::new());
            return;
        }
        let drawn = (self.visible && !self.page.is_empty()).then(|| self.page.as_slice());
        let added = Added {
            played: self.played.as_ref(),
            released: &self.released,
            editors: self.editors.as_ref(),
            suggested: suggested.as_ref(),
        };
        self.page = Rc::new(composed(&self.sections, added, drawn));
    }

    /// Takes in what the history lists as played lately. A page in view keeps the shelf it draws as
    /// songs change, except that songs of a service that went out of reach leave it at once.
    fn list_played(&mut self, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        let reached: Vec<&'static str> = session
            .side_slots()
            .filter(|slot| session.side_held(slot))
            .collect();
        let plays = self.history.read(cx).tracks();
        let played = played_shelf(plays, |slot| reached.contains(&slot));
        let moved = reached != self.reached;
        if played == self.played && !moved {
            return;
        }
        self.played = played;
        self.reached = reached;
        let before = self.page.clone();
        if moved {
            let page = Rc::make_mut(&mut self.page);
            let at = page.iter().position(is_played);
            match (at, &self.played) {
                (Some(at), Some(played)) => page[at] = played.clone(),
                (Some(at), None) => drop(page.remove(at)),
                (None, _) => {}
            }
        }
        self.compose(cx);
        if self.page != before {
            cx.notify();
        }
    }

    /// Rebuilds what the page draws as Quick picks: the recent items, then the picks that are
    /// not among them already, up to `PICKS_LIMIT`.
    fn merge(&mut self) {
        self.quick_picks = Rc::new(quick_picks(&self.recent, &self.picks));
    }

    /// Tells the feed whether the home page is on screen. Leaving it lands whatever was held
    /// back while it was, so the page comes back changed rather than changing in view.
    pub fn set_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        let shown = visible && !self.visible;
        self.visible = visible;
        if shown {
            self.refreshed = false;
            self.fill(cx);
        }
        if visible {
            return;
        }
        match self.pending.take() {
            Some(pending) => self.take(pending, cx),
            None => self.compose(cx),
        }
        cx.notify();
    }

    /// The end of a fetch. One that brought nothing is tried again after a `RETRIES` pause,
    /// since a provider's home is the kind of call that fails for a moment and then works.
    fn fed(&mut self, cx: &mut Context<Self>) {
        self.feeding = false;
        self.compose(cx);
        self.mix(cx);
        if self.sections.is_empty() && self.recent.is_empty() {
            if let Some(&after) = RETRIES.get(self.failures) {
                self.failures += 1;
                self.task = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(after).await;
                    this.update(cx, |this, cx| this.feed(cx)).ok();
                }));
            }
        } else {
            self.failures = 0;
        }
        // A feed with no shelf of new releases of its own gets one from the followed artists'
        // feed, which is then read again once it is half a day old.
        let arrived = !self.sections.is_empty() || !self.recent.is_empty();
        self.lacking = arrived && !self.sections.iter().any(is_new_releases);
        self.fill(cx);
        cx.notify();
    }

    /// Asks for what the page adds to the provider's feed: the new releases of followed artists,
    /// where the feed has no shelf of them, and songs like the library's. Nothing is asked for
    /// before the page is on screen. The new releases wait for the library, which lists the
    /// followed artists, so they are not listed twice.
    fn fill(&mut self, cx: &mut Context<Self>) {
        if !self.visible {
            return;
        }
        let library = self.library.read(cx);
        let listed = !library.waiting(Shelf::Streaming, LibraryPart::Artists, cx);
        if self.lacking && listed && !std::mem::replace(&mut self.refreshed, true) {
            let heard = self.heard(cx);
            self.releases
                .update(cx, |releases, cx| releases.freshen(heard, cx));
        }
        self.mix(cx);
    }

    fn heard(&self, cx: &App) -> Vec<ItemId> {
        let plays = self.history.read(cx).tracks().iter().take(HEARD);
        plays
            .filter(|track| track.id.as_ref().is_some_and(TrackId::of_main))
            .filter_map(|track| track.artist_refs.first()?.id.clone())
            .collect()
    }

    fn name_playlists(&mut self, sections: Vec<GenreSection>, cx: &mut Context<Self>) {
        if !sections
            .iter()
            .any(|section| section.items.iter().any(blank))
        {
            return;
        }
        let Some(client) = self.client(cx) else {
            return;
        };

        let io = self.io.clone();
        self.naming = Some(cx.spawn(async move |this, cx| {
            let named = io
                .spawn(async move { client.name_home_playlists(sections).await })
                .await;
            let Ok(named) = named else {
                return;
            };

            this.update(cx, |this, cx| {
                this.sections = Rc::new(named);
                this.compose(cx);
                cx.notify();
            })
            .ok();
        }));
    }

    /// What the page draws as Quick picks: what the provider listed as played lately, mixed,
    /// tracks beside albums, playlists and artists in the provider's own order, and after
    /// them the provider's picks, up to `PICKS_LIMIT` rows in all.
    pub fn quick_picks(&self) -> Rc<Vec<GenreItem>> {
        self.quick_picks.clone()
    }

    pub fn recents(&self) -> usize {
        self.recent.len().min(self.quick_picks.len())
    }

    /// Whether Quick picks are still on their way: the account is still being restored, the
    /// feed is in flight and nothing of it has landed yet, or the library the picks would
    /// otherwise be mixed from is on its way, or the mix itself.
    pub fn is_loading(&self, cx: &App) -> bool {
        let shelf = self.shelf(cx);
        let library = self.library.read(cx);
        self.session.read(cx).is_pending()
            || (self.feeding && self.quick_picks.is_empty())
            || library.loading(shelf, LibraryPart::Tracks)
            || (self.quick_picks.is_empty()
                && (self.mixing.is_some() || library.waiting(shelf, LibraryPart::Albums, cx)))
    }

    /// Mixes picks from the library, but only in place of a provider's that never came: not
    /// while the account is still being restored or the feed is in flight, and never over picks
    /// already there. The songs and albums of the library have to be in, since the mix is made
    /// once. A signed-out run has no feed, so it mixes as soon as the library is ready.
    ///
    /// The songs like the library's come from the radio of three of its own, which are kept for
    /// `KEEP_SIMILAR`. Older ones are mixed in all the same while others are fetched for the next
    /// mix, so only the first mix of an account waits for the radio.
    fn mix(&mut self, cx: &mut Context<Self>) {
        if !self.visible
            || self.feeding
            || self.mixing.is_some()
            || !self.picks.is_empty()
            || self.session.read(cx).is_pending()
        {
            return;
        }
        let shelf = self.shelf(cx);
        let library = self.library.read(cx);
        let LibraryState::Ready(ready) = library.state(shelf) else {
            return;
        };
        let (songs, albums) = (ready.tracks.share(), ready.albums.share());
        let waiting = [LibraryPart::Tracks, LibraryPart::Albums]
            .into_iter()
            .any(|part| library.waiting(shelf, part, cx));
        if waiting || (songs.is_empty() && albums.is_empty()) {
            return;
        }

        let session = self.session.read(cx);
        let features = session.features_of(shelf);
        let marks = match self.settings.read(cx).skip_ai_music() {
            true => features.get::<dyn AiMarks>(),
            false => None,
        };
        let key = similar_key(session, shelf);
        let reached = key.is_some() && !Network::lost(cx);
        let mix = Mix {
            songs,
            albums,
            radio: features.get::<dyn Radio>().filter(|_| reached),
            key,
            marks,
        };
        let cache = self.cache.clone();
        let read = mix.key.clone();
        let stored = self
            .io
            .spawn_blocking(move || read.and_then(|key| recalled::<Similar>(&cache, &key)));
        self.mixing = Some(cx.spawn(async move |this, cx| {
            let stored = stored.await.ok().flatten();
            let fresh = stored.as_ref().is_some_and(|kept| kept.is_fresh());
            let mut asking = None;
            if !fresh {
                let asked = this.update(cx, |this, cx| this.ask_similar(&mix, cx));
                asking = asked.ok().flatten();
            }
            let similar = match (stored, asking) {
                (Some(stored), asking) => {
                    this.update(cx, |this, _| this.fetching = asking).ok();
                    stored.songs
                }
                (None, Some(asking)) => asking.await,
                (None, None) => Vec::new(),
            };
            let like = similar.clone();
            let mixed = cx
                .background_spawn(async move { library_mix(&mix.songs, &mix.albums, like) })
                .await;
            this.update(cx, |this, cx| {
                this.mixing = None;
                if !similar.is_empty() {
                    this.similar = Rc::new(similar);
                    this.compose(cx);
                }
                if this.picks.is_empty() {
                    this.picks = Rc::new(mixed);
                    this.merge();
                }
                cx.notify();
            })
            .ok();
        }));
    }

    /// Asks the radio of three songs of the library for others like them and keeps the answer. A
    /// radio asked less than `SIMILAR_REST` ago is left alone, whatever it answered.
    fn ask_similar(&mut self, mix: &Mix, cx: &mut Context<Self>) -> Option<Task<Vec<Track>>> {
        let radio = mix.radio.clone()?;
        if self.asked.is_some_and(|at| at.elapsed() < SIMILAR_REST) {
            return None;
        }
        self.asked = Some(Instant::now());
        let (songs, marks, key) = (mix.songs.clone(), mix.marks.clone(), mix.key.clone());
        let (io, cache) = (self.io.clone(), self.cache.clone());
        let asked = io.spawn(async move { similar(&*radio, &songs, marks).await });
        Some(cx.spawn(async move |_, _| {
            let songs = match join(asked).await {
                Ok(songs) => songs,
                Err(error) => {
                    log::warn!("home: no radio to mix from: {error:#}");
                    return Vec::new();
                }
            };
            if let Some(key) = key.filter(|_| !songs.is_empty()) {
                let saved = now();
                let kept = Similar {
                    saved,
                    songs: songs.clone(),
                };
                io.spawn_blocking(move || remember(&cache, &key, saved, &kept))
                    .await
                    .ok();
            }
            songs
        }))
    }
}

impl Similar {
    fn is_fresh(&self) -> bool {
        now().saturating_sub(self.saved) < KEEP_SIMILAR.as_secs()
    }
}

/// The shelf of editors' picks stored under `key` within `KEEP_EDITORS`. This blocks on
/// sqlite.
fn stored_editors(cache: &storage::Cache, key: &str) -> Option<GenreSection> {
    recalled::<Stored>(cache, key)
        .filter(|stored| now().saturating_sub(stored.saved) < KEEP_EDITORS.as_secs())
        .map(|stored| stored.shelf)
}

fn recalled<T: DeserializeOwned>(cache: &storage::Cache, key: &str) -> Option<T> {
    match cache.read(key, |text| serde_json::from_str::<T>(text).ok()) {
        Ok(stored) => stored.flatten(),
        Err(error) => {
            log::warn!("home: {error:#}");
            None
        }
    }
}

/// Stores `value` under `key`, replacing the one kept before. This blocks on sqlite.
fn remember(cache: &storage::Cache, key: &str, saved: u64, value: &impl Serialize) {
    let written = serde_json::to_string(value)
        .map_err(anyhow::Error::from)
        .and_then(|value| cache.write(key, &value, saved as i64));
    if let Err(error) = written {
        log::warn!("home: cannot store a part of the page: {error:#}");
    }
}

fn similar_key(session: &Session, shelf: Shelf) -> Option<String> {
    session
        .provider_slug()
        .filter(|_| !shelf.local())
        .zip(account(session))
        .map(|(slug, account)| format!("home-similar-v1/{slug}/{account}"))
}

fn items(tracks: &[Track]) -> Vec<GenreItem> {
    tracks.iter().cloned().map(GenreItem::Track).collect()
}

/// Where the editors' picks of one account are kept. A provider picks them by the account's
/// country, so another account on the same provider never reads them.
fn editors_key(slug: &str, account: &str) -> String {
    format!("home-editors-v2/{slug}/{account}")
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn answered(feed: &HomeFeed) -> bool {
    let picked = feed
        .quick_picks
        .as_ref()
        .is_some_and(|picks| !picks.is_empty());
    picked || !feed.listen_again.is_empty() || !feed.sections.is_empty()
}

#[cfg(test)]
mod tests;
