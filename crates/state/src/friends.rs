use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use anyhow::Result;
use futures::future::{Either, select};
use gpui::{App, BackgroundExecutor, Context, Entity, Task};
use music::FriendActivity;
use music::features::FriendFeed;
use tokio::task::JoinHandle;

use crate::{Io, Network, Reconnected, Session, SessionEvent, Shelf, join};

const EVERY: Duration = Duration::from_secs(30);
const GATHERING: Duration = Duration::from_millis(400);
const BREATHER: Duration = Duration::from_secs(2);
const SLOWEST: Duration = Duration::from_secs(15 * 60);
const DOUBLINGS: u32 = 5;

pub struct Friends {
    session: Entity<Session>,
    io: Io,
    friends: Vec<FriendActivity>,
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

impl Friends {
    pub fn new(
        session: Entity<Session>,
        network: &Entity<Network>,
        io: Io,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.subscribe(&session, |this, _, event, cx| match event {
            SessionEvent::SignedIn | SessionEvent::Reconnected => this.restart(cx),
            SessionEvent::SignedOut => {
                this.stop();
                this.friends.clear();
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
        Self {
            session,
            io,
            friends: Vec::new(),
            loaded: false,
            watched: Weak::new(),
            failures: 0,
            due: None,
            asking: false,
            poll: None,
        }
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

    pub fn loaded(&self) -> bool {
        self.loaded
    }

    pub fn failed(&self) -> bool {
        self.failures > 0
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
            Ok(friends) => {
                self.failures = 0;
                self.loaded = true;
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
    use gpui::TestAppContext;
    use music::Track;
    use tokio::sync::Notify;

    use super::*;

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
}
