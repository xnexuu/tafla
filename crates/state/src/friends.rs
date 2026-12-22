//! What the people the listener follows are playing, where the provider tells. It is read about
//! once a minute and only while something on screen holds a watch.

use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use anyhow::Result;
use gpui::{App, Context, Entity, Task};
use music::FriendActivity;
use music::features::FriendFeed;
use tokio::task::JoinHandle;

use crate::{Io, Network, Reconnected, Session, SessionEvent, Shelf, join};

/// How long after one read the next one starts.
const EVERY: Duration = Duration::from_secs(60);
/// The longest wait between two reads while they keep failing.
const SLOWEST: Duration = Duration::from_secs(15 * 60);
/// How many failures in a row still double the wait, which is past [`SLOWEST`] by then.
const DOUBLINGS: u32 = 4;

/// The friend activity of the signed-in account. A failed read keeps what the last one found and
/// waits longer before the next, and signing out forgets everything.
pub struct Friends {
    session: Entity<Session>,
    io: Io,
    friends: Vec<FriendActivity>,
    loaded: bool,
    /// Alive while a [`FriendsWatch`] is held. Every holder shares the one `Arc`, so reading
    /// stops only once the last lets go.
    watched: Weak<()>,
    /// How many reads in a row have failed.
    failures: u32,
    /// When the next read may start, kept while nobody watches so that opening the list again
    /// and again reads no more often.
    due: Option<Instant>,
    /// Whether a read is on its way.
    asking: bool,
    poll: Option<Task<()>>,
}

/// Keeps the friend activity read for as long as it is held.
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

    /// Whether the streaming provider tells what the people the listener follows are playing.
    pub fn available(&self, cx: &App) -> bool {
        self.session
            .read(cx)
            .features_of(Shelf::Streaming)
            .has::<dyn FriendFeed>()
    }

    /// What each friend is playing or last played, the most recent first.
    pub fn list(&self) -> &[FriendActivity] {
        &self.friends
    }

    /// Whether a read has come back since the account signed in, so an empty list means that
    /// nobody shares what they play.
    pub fn loaded(&self) -> bool {
        self.loaded
    }

    /// Whether the last read failed, so an empty list that never loaded is not still loading.
    pub fn failed(&self) -> bool {
        self.failures > 0
    }

    /// Reads the friend activity now and about once a minute for as long as the returned watch is
    /// held. A read made less than a minute ago stands, so the first may wait for its turn.
    #[must_use = "reading stops when the watch is dropped"]
    pub fn watch(&mut self, cx: &mut Context<Self>) -> FriendsWatch {
        if let Some(held) = self.watched.upgrade() {
            return FriendsWatch { _held: held };
        }
        let held = Arc::new(());
        self.watched = Arc::downgrade(&held);
        // a read on its way goes on into the new watch
        if !self.asking {
            self.start(cx);
        }
        FriendsWatch { _held: held }
    }

    /// Whether `friend` still plays their song at `now`, in Unix seconds. The provider only says
    /// when it last heard of the song, so it counts as playing for as long as it lasts.
    pub fn playing(friend: &FriendActivity, now: i64) -> bool {
        let since = u64::try_from(now.saturating_sub(friend.at)).unwrap_or_default();
        !friend.track.duration.is_zero() && since < friend.track.duration.as_secs()
    }

    /// Reads again at once, for a listener who asks after a read that failed.
    pub fn retry(&mut self, cx: &mut Context<Self>) {
        self.restart(cx);
        cx.notify();
    }

    /// Reads again without waiting, for an account or a network that just came back.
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

    /// Reads whenever the next read is due, until nobody watches or nothing can answer.
    fn start(&mut self, cx: &mut Context<Self>) {
        if self.watched.strong_count() == 0 {
            return;
        }
        self.poll = Some(cx.spawn(async move |this, cx| {
            loop {
                let Ok(wait) = this.update(cx, |this, _| this.wait()) else {
                    return;
                };
                cx.background_executor().timer(wait).await;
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

    fn wait(&self) -> Duration {
        self.due.map_or(Duration::ZERO, |due| {
            due.saturating_duration_since(Instant::now())
        })
    }

    /// Starts one read, or answers `None` when nobody watches, the network is gone or the
    /// provider tells nothing about friends.
    fn ask(&mut self, cx: &mut Context<Self>) -> Option<JoinHandle<Result<Vec<FriendActivity>>>> {
        if self.watched.strong_count() == 0 || Network::lost(cx) {
            return None;
        }
        let feed = self
            .session
            .read(cx)
            .features_of(Shelf::Streaming)
            .get::<dyn FriendFeed>()?;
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

/// How long to wait after a read, longer with every failure in a row.
fn pause(failures: u32) -> Duration {
    (EVERY * 2u32.pow(failures.min(DOUBLINGS))).min(SLOWEST)
}

#[cfg(test)]
mod tests {
    use super::*;
    use music::Track;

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
        // the provider's clock may run ahead of this one
        assert!(Friends::playing(&friend, 990));

        let unknown = FriendActivity {
            at: 1_000,
            ..FriendActivity::default()
        };
        assert!(!Friends::playing(&unknown, 1_000));
    }
}
