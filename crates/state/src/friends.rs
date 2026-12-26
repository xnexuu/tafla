use std::sync::{Arc, Weak};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::Result;
use futures::future::{Either, select};
use gpui::{App, BackgroundExecutor, Context, Entity, Task};
use music::features::FriendFeed;
use music::{Contributor, FriendActivity, FriendContext, MediaKind, Track, TrackId};
use tokio::task::JoinHandle;

use crate::follows::FollowSettled;
use crate::{
    Follows, Io, Network, Origin, Playback, PlaybackState, Reconnected, Session, SessionEvent,
    SessionState, Shelf, Whence, join,
};

const EVERY: Duration = Duration::from_secs(30);
const GATHERING: Duration = Duration::from_millis(400);
const BREATHER: Duration = Duration::from_secs(2);
const SLOWEST: Duration = Duration::from_secs(15 * 60);
const DOUBLINGS: u32 = 5;
const LAPSED: u32 = 2;

pub struct Friends {
    session: Entity<Session>,
    playback: Entity<Playback>,
    io: Io,
    friends: Vec<FriendActivity>,
    heard: Option<FriendActivity>,
    played: Option<Played>,
    loaded: bool,
    watched: Weak<()>,
    failures: u32,
    due: Option<Instant>,
    asking: bool,
    poll: Option<Task<()>>,
}

pub struct FriendsWatch {
    _held: Arc<()>,
}

struct Played {
    account: String,
    activity: FriendActivity,
}

impl Friends {
    pub fn new(
        session: Entity<Session>,
        playback: Entity<Playback>,
        network: &Entity<Network>,
        io: Io,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.subscribe(&session, |this, _, event, cx| match event {
            SessionEvent::SignedIn | SessionEvent::Reconnected => this.restart(cx),
            SessionEvent::SignedOut => {
                this.stop();
                this.friends.clear();
                this.heard = None;
                this.played = None;
                this.loaded = false;
                this.failures = 0;
                this.due = None;
                cx.notify();
            }
            SessionEvent::WentOffline => this.stop(),
            SessionEvent::LocalChanged => {}
        })
        .detach();
        cx.subscribe(network, |this, _, _: &Reconnected, cx| this.restart(cx))
            .detach();
        cx.observe(&playback, |this, _, cx| this.hear(cx)).detach();
        Self {
            session,
            playback,
            io,
            friends: Vec::new(),
            heard: None,
            played: None,
            loaded: false,
            watched: Weak::new(),
            failures: 0,
            due: None,
            asking: false,
            poll: None,
        }
    }

    pub(crate) fn heed(&self, follows: &Entity<Follows>, cx: &mut Context<Self>) {
        cx.subscribe(follows, |this, _, _: &FollowSettled, cx| this.retry(cx))
            .detach();
    }

    pub fn available(&self, cx: &App) -> bool {
        self.session
            .read(cx)
            .features_of(Shelf::Streaming)
            .has::<dyn FriendFeed>()
    }

    pub fn list(&self) -> &[FriendActivity] {
        &self.friends
    }

    pub fn own(&self, cx: &App) -> Option<FriendActivity> {
        let account = self.account(cx)?;
        let SessionState::SignedIn(profile) = self.session.read(cx).state() else {
            return None;
        };
        let played = self
            .played
            .as_ref()
            .filter(|played| played.account == account)
            .map(|played| &played.activity);
        let mut own = latest(self.heard.as_ref(), played)?;
        own.who = Contributor {
            id: account,
            name: profile.display_name.clone(),
            avatar: profile.avatar.clone(),
        };
        own.own = true;
        Some(own)
    }

    pub fn sounding_here(&self, track: &Track) -> bool {
        self.played.as_ref().is_some_and(|played| {
            played.activity.playing == Some(true) && played.activity.track.id == track.id
        })
    }

    fn account(&self, cx: &App) -> Option<String> {
        if !self.available(cx) {
            return None;
        }
        self.session.read(cx).own_id().map(str::to_owned)
    }

    pub(crate) fn hear(&mut self, cx: &mut Context<Self>) {
        let account = self.account(cx);
        let playback = self.playback.read(cx);
        let steered = playback.steered(cx);
        let spotify = |track: &Track| track.id.as_ref().and_then(TrackId::provider).is_some();
        let playing = match &steered {
            Some(other) => other.ours && other.state.playing,
            None => match playback.state() {
                PlaybackState::Playing => true,
                PlaybackState::Loading if playback.track().is_some_and(spotify) => return,
                _ => false,
            },
        };
        let sounding = playing
            .then(|| playback.shown_track(cx))
            .flatten()
            .filter(spotify);
        match account.zip(sounding) {
            Some((account, track)) => {
                let context = playback.shown_origin(cx).and_then(context);
                let same = self.played.as_ref().is_some_and(|played| {
                    played.account == account
                        && played.activity.playing == Some(true)
                        && played.activity.track == track
                        && played.activity.context == context
                });
                if same {
                    return;
                }
                self.played = Some(Played {
                    account,
                    activity: FriendActivity {
                        track,
                        context,
                        at: now(),
                        playing: Some(true),
                        own: true,
                        ..FriendActivity::default()
                    },
                });
            }
            None => {
                let Some(played) = self
                    .played
                    .as_mut()
                    .filter(|played| played.activity.playing == Some(true))
                else {
                    return;
                };
                played.activity.playing = Some(false);
                played.activity.at = now();
            }
        }
        cx.notify();
    }

    pub fn loaded(&self) -> bool {
        self.loaded
    }

    pub fn failed(&self) -> bool {
        self.failures > 0
    }

    pub fn lapsed(&self, cx: &App) -> bool {
        self.failures >= LAPSED || Network::lost(cx)
    }

    #[must_use = "reading stops when the watch is dropped"]
    pub fn watch(&mut self, cx: &mut Context<Self>) -> FriendsWatch {
        if let Some(held) = self.watched.upgrade() {
            return FriendsWatch { _held: held };
        }
        let held = Arc::new(());
        self.watched = Arc::downgrade(&held);
        if !self.asking {
            self.start(cx);
        }
        FriendsWatch { _held: held }
    }

    pub fn playing(friend: &FriendActivity, now: i64) -> bool {
        if let Some(playing) = friend.playing {
            return playing;
        }
        let since = u64::try_from(now.saturating_sub(friend.at)).unwrap_or_default();
        !friend.track.duration.is_zero() && since < friend.track.duration.as_secs()
    }

    pub fn retry(&mut self, cx: &mut Context<Self>) {
        self.restart(cx);
        cx.notify();
    }

    fn restart(&mut self, cx: &mut Context<Self>) {
        self.stop();
        self.failures = 0;
        self.due = None;
        self.start(cx);
    }

    fn stop(&mut self) {
        self.poll = None;
        self.asking = false;
    }

    fn start(&mut self, cx: &mut Context<Self>) {
        if self.watched.strong_count() == 0 {
            return;
        }
        self.poll = Some(cx.spawn(async move |this, cx| {
            loop {
                let Ok((wait, feed)) = this.update(cx, |this, cx| (this.wait(), this.live(cx)))
                else {
                    return;
                };
                pass(wait, feed, cx.background_executor()).await;
                let Ok(Some(asked)) = this.update(cx, |this, cx| this.ask(cx)) else {
                    return;
                };
                let found = join(asked).await;
                if this.update(cx, |this, cx| this.take(found, cx)).is_err() {
                    return;
                }
            }
        }));
    }

    fn live(&self, cx: &App) -> Option<Arc<dyn FriendFeed>> {
        (self.loaded && self.failures == 0)
            .then(|| self.feed(cx))
            .flatten()
    }

    fn feed(&self, cx: &App) -> Option<Arc<dyn FriendFeed>> {
        self.session
            .read(cx)
            .features_of(Shelf::Streaming)
            .get::<dyn FriendFeed>()
    }

    fn wait(&self) -> Duration {
        self.due.map_or(Duration::ZERO, |due| {
            due.saturating_duration_since(Instant::now())
        })
    }

    fn ask(&mut self, cx: &mut Context<Self>) -> Option<JoinHandle<Result<Vec<FriendActivity>>>> {
        if self.watched.strong_count() == 0 || Network::lost(cx) {
            return None;
        }
        let feed = self.feed(cx)?;
        self.asking = true;
        Some(self.io.spawn(async move { feed.friend_activity().await }))
    }

    fn take(&mut self, found: Result<Vec<FriendActivity>>, cx: &mut Context<Self>) {
        self.asking = false;
        match found {
            Ok(mut friends) => {
                self.failures = 0;
                self.loaded = true;
                self.heard = friends.iter().find(|friend| friend.own).cloned();
                friends.retain(|friend| !friend.own);
                self.friends = friends;
            }
            Err(error) => {
                self.failures = self.failures.saturating_add(1);
                log::warn!("friends: cannot read the friend activity: {error:#}");
                crate::noted(&error, cx);
            }
        }
        self.due = Some(Instant::now() + pause(self.failures));
        cx.notify();
    }
}

fn latest(
    heard: Option<&FriendActivity>,
    played: Option<&FriendActivity>,
) -> Option<FriendActivity> {
    let (Some(heard), Some(played)) = (heard, played) else {
        return heard.or(played).cloned();
    };
    let newer = played.playing == Some(true) || played.at >= heard.at;
    if heard.track.id != played.track.id {
        return Some(match newer {
            true => played.clone(),
            false => heard.clone(),
        });
    }
    let mut own = heard.clone();
    if newer {
        own.at = played.at;
        own.playing = played.playing;
    }
    if own.context.is_none() {
        own.context.clone_from(&played.context);
    }
    Some(own)
}

fn context(origin: Origin) -> Option<FriendContext> {
    let kind = match origin.whence {
        Whence::Album => MediaKind::Album,
        Whence::Artist => MediaKind::Artist,
        Whence::Playlist => MediaKind::Playlist,
        _ => return None,
    };
    let name = origin.name.filter(|name| !name.is_empty())?;
    Some(FriendContext {
        name: name.to_string(),
        page: Some((kind, origin.id)),
    })
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|now| i64::try_from(now.as_secs()).ok())
        .unwrap_or_default()
}

async fn pass(wait: Duration, feed: Option<Arc<dyn FriendFeed>>, clock: &BackgroundExecutor) {
    let Some(feed) = feed.filter(|_| wait > BREATHER) else {
        return clock.timer(wait).await;
    };
    clock.timer(BREATHER).await;
    let moved = select(clock.timer(wait - BREATHER), feed.friends_moved()).await;
    if let Either::Right(_) = moved {
        clock.timer(GATHERING).await;
    }
}

fn pause(failures: u32) -> Duration {
    (EVERY * 2u32.pow(failures.min(DOUBLINGS))).min(SLOWEST)
}

#[cfg(test)]
mod tests {
    use gpui::{AppContext as _, TestAppContext};
    use music::{Features, UserProfile};
    use tokio::sync::Notify;

    use super::*;
    use crate::follows::tests::{Account, Listener};
    use crate::playback::tests::Deck;

    #[derive(Default)]
    struct Feed(Notify);

    #[async_trait::async_trait]
    impl FriendFeed for Feed {
        async fn friend_activity(&self) -> Result<Vec<FriendActivity>> {
            Ok(Vec::new())
        }

        async fn friends_moved(&self) {
            self.0.notified().await
        }
    }

    #[gpui::test]
    async fn a_friend_who_changes_song_ends_the_wait_early(cx: &mut TestAppContext) {
        let clock = cx.executor();
        let feed = Arc::new(Feed::default());
        let passing = |feed: Option<Arc<dyn FriendFeed>>| {
            let clock = clock.clone();
            cx.executor()
                .spawn(async move { pass(EVERY, feed, &clock).await })
        };
        let told = passing(Some(feed.clone()));
        let quiet = passing(None);
        clock.advance_clock(BREATHER);
        clock.run_until_parked();
        assert!(!told.is_ready());
        feed.0.notify_one();
        clock.run_until_parked();
        clock.advance_clock(GATHERING);
        clock.run_until_parked();
        assert!(told.is_ready() && !quiet.is_ready());
        clock.advance_clock(EVERY);
        clock.run_until_parked();
        assert!(quiet.is_ready());
    }

    #[test]
    fn a_song_counts_as_playing_only_for_its_length() {
        let friend = FriendActivity {
            track: Track {
                duration: Duration::from_secs(180),
                ..Track::default()
            },
            at: 1_000,
            ..FriendActivity::default()
        };
        assert!(Friends::playing(&friend, 1_179));
        assert!(!Friends::playing(&friend, 1_180));
        assert!(Friends::playing(&friend, 990));

        for told in [true, false] {
            let friend = FriendActivity {
                playing: Some(told),
                ..friend.clone()
            };
            assert_eq!(Friends::playing(&friend, 1_000), told);
            assert_eq!(Friends::playing(&friend, 9_000), told);
        }

        let unknown = FriendActivity {
            at: 1_000,
            ..FriendActivity::default()
        };
        assert!(!Friends::playing(&unknown, 1_000));
    }

    fn sign_in(deck: &mut Deck, account: Option<&str>, spotify: bool) {
        let (session, _) = deck.owners();
        let profile = account.map(|id| UserProfile {
            id: id.to_owned(),
            display_name: "Me".to_owned(),
            avatar: Some("face".to_owned()),
        });
        let features = match spotify {
            true => Features::default().with::<dyn FriendFeed>(Arc::new(Feed::default())),
            false => Features::default(),
        };
        session.update(deck.cx, |session, _| session.sign_in_as(profile, features));
    }

    fn watching(deck: &mut Deck) -> Entity<Friends> {
        let (session, settings) = deck.owners();
        let playback = deck.playback.clone();
        deck.cx.update(|cx| {
            let io = cx.global::<Io>().clone();
            let network = cx.new(|cx| Network::new(session.clone(), settings, io.clone(), cx));
            cx.new(|cx| Friends::new(session, playback, &network, io, cx))
        })
    }

    fn shown(deck: &mut Deck, friends: &Entity<Friends>) -> Option<FriendActivity> {
        deck.cx.read_entity(friends, |friends, cx| friends.own(cx))
    }

    fn song(who: &str, id: &str, at: i64, playing: bool) -> FriendActivity {
        FriendActivity {
            who: Contributor::unnamed(who),
            track: Track {
                id: Some(TrackId::Provider(id.to_owned())),
                name: id.to_owned(),
                ..Track::default()
            },
            at,
            playing: Some(playing),
            own: who == "me",
            ..FriendActivity::default()
        }
    }

    fn id(own: &FriendActivity) -> &str {
        own.track.id.as_ref().and_then(TrackId::provider).unwrap()
    }

    #[gpui::test]
    fn the_listener_sees_what_plays_here_as_soon_as_it_changes(cx: &mut TestAppContext) {
        let mut deck = Deck::new(false, &["a", "b"], cx);
        sign_in(&mut deck, Some("me"), true);
        let friends = watching(&mut deck);
        assert_eq!(shown(&mut deck, &friends), None);

        deck.plays(0);
        let own = shown(&mut deck, &friends).unwrap();
        assert_eq!((id(&own), own.playing, own.own), ("a", Some(true), true));
        assert_eq!(own.who.name, "Me");
        assert_eq!(own.who.avatar.as_deref(), Some("face"));

        deck.shows(TrackId::Provider("b".to_owned()), PlaybackState::Playing);
        assert_eq!(id(&shown(&mut deck, &friends).unwrap()), "b");

        deck.shows(TrackId::Provider("b".to_owned()), PlaybackState::Paused);
        let own = shown(&mut deck, &friends).unwrap();
        assert_eq!((id(&own), own.playing), ("b", Some(false)));
    }

    #[gpui::test]
    fn songs_from_elsewhere_never_pass_for_spotify(cx: &mut TestAppContext) {
        let mut deck = Deck::new(false, &["a"], cx);
        sign_in(&mut deck, Some("me"), true);
        let friends = watching(&mut deck);
        let radio = TrackId::Station("https://radio.example".to_owned());

        deck.shows(radio.clone(), PlaybackState::Playing);
        assert_eq!(shown(&mut deck, &friends), None);

        deck.shows(TrackId::Provider("a".to_owned()), PlaybackState::Playing);
        deck.shows(radio, PlaybackState::Playing);
        let own = shown(&mut deck, &friends).unwrap();
        assert_eq!((id(&own), own.playing), ("a", Some(false)));

        sign_in(&mut deck, Some("me"), false);
        deck.shows(
            TrackId::Provider("other".to_owned()),
            PlaybackState::Playing,
        );
        assert_eq!(shown(&mut deck, &friends), None);
        sign_in(&mut deck, Some("me"), true);
        assert_eq!(id(&shown(&mut deck, &friends).unwrap()), "a");
    }

    #[gpui::test]
    fn nobody_signed_in_and_another_account_show_nothing(cx: &mut TestAppContext) {
        let mut deck = Deck::new(false, &["a"], cx);
        sign_in(&mut deck, None, true);
        let friends = watching(&mut deck);
        deck.plays(0);
        assert_eq!(shown(&mut deck, &friends), None);

        sign_in(&mut deck, Some("me"), true);
        deck.shows(TrackId::Provider("a".to_owned()), PlaybackState::Playing);
        assert!(shown(&mut deck, &friends).is_some());

        sign_in(&mut deck, Some("someone-else"), true);
        assert_eq!(shown(&mut deck, &friends), None);
    }

    #[gpui::test]
    fn the_listeners_entry_in_the_feed_is_never_a_friend(cx: &mut TestAppContext) {
        let mut deck = Deck::new(false, &["a"], cx);
        sign_in(&mut deck, Some("me"), true);
        let friends = watching(&mut deck);

        friends.update(deck.cx, |friends, cx| {
            friends.take(Ok(vec![song("me", "t1", 10, true)]), cx)
        });
        assert!(
            deck.cx
                .read_entity(&friends, |friends, _| friends.list().is_empty())
        );
        let own = shown(&mut deck, &friends).unwrap();
        assert_eq!((id(&own), own.who.name.as_str()), ("t1", "Me"));

        friends.update(deck.cx, |friends, cx| {
            let feed = vec![song("ada", "t2", 20, true), song("me", "t1", 10, true)];
            friends.take(Ok(feed), cx)
        });
        let listed = deck.cx.read_entity(&friends, |friends, _| {
            friends
                .list()
                .iter()
                .map(|friend| friend.who.id.clone())
                .collect::<Vec<_>>()
        });
        assert_eq!(listed, ["ada"]);

        deck.plays(0);
        assert_eq!(id(&shown(&mut deck, &friends).unwrap()), "a");
    }

    #[gpui::test]
    fn a_feed_that_keeps_failing_no_longer_tells_who_plays_now(cx: &mut TestAppContext) {
        let mut deck = Deck::new(false, &["a"], cx);
        sign_in(&mut deck, Some("me"), true);
        let friends = watching(&mut deck);
        let answers = [
            (true, false),
            (false, false),
            (false, true),
            (false, true),
            (true, false),
        ];
        for (read, lapsed) in answers {
            let found = match read {
                true => Ok(vec![song("ada", "t1", 10, true)]),
                false => Err(anyhow::anyhow!("403 Forbidden")),
            };
            friends.update(deck.cx, |friends, cx| {
                friends.take(found, cx);
                assert_eq!(friends.lapsed(cx), lapsed);
                assert_eq!(friends.list().len(), 1);
            });
        }
    }

    #[test]
    fn the_feed_leads_until_this_app_knows_something_newer() {
        let pick = |heard: &FriendActivity, played: &FriendActivity| {
            let own = latest(Some(heard), Some(played)).unwrap();
            (id(&own).to_owned(), own.at, own.playing)
        };
        let told = |id: &str, at, playing| (id.to_owned(), at, Some(playing));
        let heard = song("me", "t1", 100, true);

        assert_eq!(
            pick(&heard, &song("me", "t2", 90, true)),
            told("t2", 90, true)
        );
        assert_eq!(
            pick(&heard, &song("me", "t2", 90, false)),
            told("t1", 100, true)
        );
        assert_eq!(
            pick(&heard, &song("me", "t2", 110, false)),
            told("t2", 110, false)
        );
        assert_eq!(
            pick(&heard, &song("me", "t1", 110, false)),
            told("t1", 110, false)
        );
        assert_eq!(
            pick(&heard, &song("me", "t1", 90, false)),
            told("t1", 100, true)
        );
        assert_eq!(latest(Some(&heard), None), Some(heard.clone()));
        assert_eq!(latest(None, None), None);
    }

    #[gpui::test]
    fn the_panel_takes_in_who_was_just_followed_and_drops_who_was_not(cx: &mut TestAppContext) {
        let account = Account::new(&["bo"]);
        let mut listener = Listener::new(account.features(), cx);
        let friends = watching(&mut listener.deck);
        let follows = listener.follows.clone();
        let watch = friends.update(listener.deck.cx, |friends, cx| {
            friends.heed(&follows, cx);
            friends.watch(cx)
        });
        let shows = |listener: &mut Listener, who: &[&str]| {
            let friends = friends.clone();
            listener.waits("the panel", move |cx| {
                cx.read_entity(&friends, |friends, _| {
                    let shown = friends.list().iter().map(|friend| friend.who.id.as_str());
                    shown.eq(who.iter().copied())
                })
            });
        };
        shows(&mut listener, &["bo"]);

        listener.learns("ada");
        listener.clicks("ada");
        listener.settles();
        shows(&mut listener, &["ada", "bo"]);

        listener.clicks("ada");
        listener.settles();
        shows(&mut listener, &["bo"]);
        drop(watch);
    }
}
