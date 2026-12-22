//! What the listener played this week, this month, this year and ever.
//!
//! [`Statistics`] follows whatever plays, here or on another device of the account, adds up how
//! long each song really sounded in a [`Meter`] and keeps it in a [`Log`] of its own. The page
//! reads a [`Report`] made from that log. Nothing of it leaves this computer.

pub(crate) mod log;
mod meter;
mod period;
mod summary;

use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{Context, Entity, Task};
use jiff::ZonedDateTime;
use music::{Track, TrackId};
use storage::Database;
use tokio::sync::{mpsc, oneshot};

use self::log::{Key, Log, Write};
use self::meter::{Heard, Meter, Moment, Sighting};
use crate::history::{HistoryEvent, account_scope};
use crate::playback::PlaybackEvent;
use crate::{History, Io, Playback, PlaybackState, Session, SessionEvent, join};

pub use self::period::{Grain, Period};
pub use self::summary::{Bar, Ranked, RankedAlbum, Report, Summary};

/// How often the time a playing song was heard is written down, which is the most a crash loses.
const BEAT: Duration = Duration::from_secs(30);

/// What the writer is asked to do.
enum Order {
    Write(Write),
    /// Answers once everything ordered before is written.
    Settle(oneshot::Sender<()>),
}

/// The listen under way, as the log knows it.
struct Entry {
    key: Key,
    /// What the page needs to draw the song. A song on another device may take a moment to be
    /// read in, and the log hears of the listen only then.
    track: Option<Track>,
    /// The time heard when it was last written, `None` before it was written at all.
    written: Option<Duration>,
    /// When it was last written.
    at: Instant,
}

/// The listening statistics of the signed-in account.
pub struct Statistics {
    session: Entity<Session>,
    playback: Entity<Playback>,
    io: Io,
    log: Log,
    meter: Meter,
    entry: Option<Entry>,
    /// When this run began, in milliseconds since the Unix epoch. The play history seeds the log
    /// only with what came before, since the meter hears everything after.
    born: i64,
    /// The account the log was last asked to be seeded for.
    seeded: Option<String>,
    orders: mpsc::UnboundedSender<Order>,
    /// Marks the report out of date as writes land.
    _hearing: Task<()>,
    report: Option<Arc<Report>>,
    /// Whether the log changed since the report was made.
    stale: bool,
    failed: bool,
    loading: Option<Task<()>>,
}

impl Statistics {
    pub fn new(
        session: Entity<Session>,
        playback: Entity<Playback>,
        history: &Entity<History>,
        database: Database,
        io: Io,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.subscribe(&session, |this, _, event, cx| {
            this.follow(cx);
            match event {
                SessionEvent::SignedIn | SessionEvent::SignedOut => this.forget(cx),
                SessionEvent::Reconnected | SessionEvent::LocalChanged => {
                    this.failed = false;
                    cx.notify();
                }
                SessionEvent::WentOffline => {}
            }
        })
        .detach();
        cx.subscribe(&playback, |this, _, event, cx| {
            // A song that ends and plays again right away looks like one that never stopped.
            if let PlaybackEvent::EndedPlayback = event {
                let finished = this.meter.end(Moment::now());
                this.finish(finished);
            }
            this.follow(cx);
        })
        .detach();
        cx.observe(&playback, |this, _, cx| this.follow(cx))
            .detach();
        let ticks = playback.read(cx).ticks().clone();
        cx.observe(&ticks, |this, _, cx| this.follow(cx)).detach();
        cx.subscribe(history, |this, _, event, cx| match event {
            // What still plays starts anew, and what was heard of it before is gone.
            HistoryEvent::Cleared => {
                this.meter.end(Moment::now());
                this.entry = None;
            }
            HistoryEvent::Edited => this.outdate(cx),
        })
        .detach();
        cx.on_app_quit(|this, _| this.settle()).detach();

        let log = Log::new(database);
        let (orders, landed) = writer(&io, log.clone());
        let mut statistics = Self {
            session,
            playback,
            io,
            log,
            meter: Meter::default(),
            entry: None,
            born: Moment::now().wall,
            seeded: None,
            orders,
            _hearing: hear(landed, cx),
            report: None,
            stale: false,
            failed: false,
            loading: None,
        };
        statistics.follow(cx);
        statistics
    }

    /// The report last made, which stays while a newer one is on its way.
    pub fn report(&self) -> Option<&Arc<Report>> {
        self.report.as_ref()
    }

    pub fn is_loading(&self) -> bool {
        self.loading.is_some()
    }

    /// Whether the log could not be read the last time.
    pub fn failed(&self) -> bool {
        self.failed
    }

    /// Whether a page that shows the report should call [`load`](Self::load): there is none yet,
    /// the log changed since, or a new day began.
    pub fn due(&self) -> bool {
        self.loading.is_none()
            && !self.failed
            && self
                .report
                .as_ref()
                .is_none_or(|report| self.stale || report.today != ZonedDateTime::now().date())
    }

    /// Makes a new report from the log.
    pub fn load(&mut self, cx: &mut Context<Self>) {
        if self.loading.is_some() {
            return;
        }
        let Some(scope) = account_scope(self.session.read(cx)) else {
            // Nobody is signed in to read the log of, until the account comes back.
            self.failed = self.report.is_none();
            cx.notify();
            return;
        };
        self.stale = false;
        self.failed = false;
        let (log, born, read) = (self.log.clone(), self.born, scope.clone());
        let made = self.io.spawn_blocking(move || {
            let found = log.read(&read, born)?;
            Ok(Report::new(
                &found.listens,
                found.estimated,
                &ZonedDateTime::now(),
            ))
        });
        self.loading = Some(cx.spawn(async move |this, cx| {
            let made = join(made).await;
            this.update(cx, |this, cx| {
                this.loading = None;
                if account_scope(this.session.read(cx)).as_ref() != Some(&scope) {
                    return;
                }
                match made {
                    Ok(report) => this.report = Some(Arc::new(report)),
                    Err(error) => {
                        ::log::warn!("statistics: cannot make a report: {error:#}");
                        this.failed = true;
                    }
                }
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    /// Drops the report of the account before.
    fn forget(&mut self, cx: &mut Context<Self>) {
        self.report = None;
        self.loading = None;
        self.stale = false;
        self.failed = false;
        cx.notify();
    }

    fn outdate(&mut self, cx: &mut Context<Self>) {
        self.stale = true;
        cx.notify();
    }

    /// Looks at what plays now, and writes down what the last look and this one add up to.
    fn follow(&mut self, cx: &mut Context<Self>) {
        let now = Moment::now();
        let scope = account_scope(self.session.read(cx));
        if scope.is_some() && scope != self.seeded {
            self.seeded = scope.clone();
            if let Some(scope) = scope.clone() {
                let before = self.born;
                self.order(Write::Seed { scope, before });
            }
        }
        // A song that plays on while the account changes is heard by both, each for its part.
        if self
            .entry
            .as_ref()
            .is_some_and(|entry| Some(&entry.key.scope) != scope.as_ref())
        {
            let finished = self.meter.end(now);
            self.finish(finished);
        }
        let seen = scope.and_then(|scope| {
            let seen = self.sighting(cx)?;
            let provider = self.session.read(cx).track_slug(&seen.id)?;
            Some((scope, provider, seen))
        });
        let turn = self.meter.see(seen.as_ref().map(|(_, _, seen)| seen), now);
        self.finish(turn.finished);
        if let (true, Some((scope, provider, seen)), Some(current)) =
            (turn.began, seen, self.meter.current())
        {
            self.entry = Some(Entry {
                key: Key {
                    scope,
                    provider: provider.to_owned(),
                    track_id: seen.id.to_string(),
                    started_at: current.started_at,
                },
                track: None,
                written: None,
                at: now.instant,
            });
        }
        self.learn(cx);
        self.keep(now);
    }

    /// What is in the player: this app's own song while it sounds, else the one on the device
    /// that has playback, else this app's own as it stands. Only ever one of them, so two
    /// devices never count at once. Soloist plays this app's own song unless a Jam owns its
    /// queue, which reads as another device. A station is no song.
    fn sighting(&self, cx: &Context<Self>) -> Option<Sighting> {
        let playback = self.playback.read(cx);
        let playing = *playback.state() == PlaybackState::Playing;
        let remote = match playing {
            true => None,
            false => playback.steered(cx),
        };
        if let Some(remote) = remote {
            let id = TrackId::Provider(remote.state.track.as_ref()?.id.clone());
            let (position, length) = playback.shown_time(cx);
            return Some(Sighting {
                id,
                // A device that fell silent without a word seems to play on, but only until the
                // song would have ended.
                playing: remote.state.playing && position < length,
                away: Some((position, length)),
            });
        }
        if playback.listen_mode().live() {
            return None;
        }
        let id = playback.track()?.id.clone().filter(|id| !id.is_station())?;
        Some(Sighting {
            id,
            playing,
            away: None,
        })
    }

    /// Notes what the song under way is called once the player knows.
    fn learn(&mut self, cx: &Context<Self>) {
        let Some(entry) = self.entry.as_mut().filter(|entry| entry.track.is_none()) else {
            return;
        };
        let playback = self.playback.read(cx);
        let named = |track: &Track| {
            !track.name.is_empty()
                && track
                    .id
                    .as_ref()
                    .is_some_and(|id| *id == *entry.key.track_id.as_str())
        };
        entry.track = playback
            .track()
            .filter(|track| named(track))
            .cloned()
            .or_else(|| playback.shown_track(cx).filter(named));
    }

    /// Writes the song under way down: as it begins, every [`BEAT`] while it sounds, and as it
    /// falls silent.
    fn keep(&mut self, now: Moment) {
        let (Some(current), Some(entry)) = (self.meter.current(), &self.entry) else {
            return;
        };
        let due = match entry.written {
            None => entry.track.is_some(),
            Some(written) if self.meter.sounding() => {
                written != current.heard && now.instant.duration_since(entry.at) >= BEAT
            }
            Some(written) => written != current.heard,
        };
        if due {
            let current = current.clone();
            self.note(current, now.instant);
        }
    }

    /// Writes down the song that is over and lets go of it.
    fn finish(&mut self, finished: Option<Heard>) {
        if let Some(finished) = finished {
            self.note(finished, Instant::now());
        }
        if self.meter.current().is_none() {
            self.entry = None;
        }
    }

    /// Orders one write of the song under way. Only the first one adds it to the log, so a
    /// listen the listener removed since does not come back.
    fn note(&mut self, heard: Heard, at: Instant) {
        let Some(entry) = self.entry.as_mut() else {
            return;
        };
        let key = entry.key.clone();
        let write = match (entry.written, &entry.track) {
            (Some(written), _) if written == heard.heard => return,
            (Some(_), _) => Write::Heard { key, heard },
            (None, Some(track)) => Write::Begin {
                key,
                track: Box::new(track.clone()),
                heard,
            },
            (None, None) => {
                ::log::debug!("statistics: leaving out a song that was never read in");
                return;
            }
        };
        entry.written = Some(match &write {
            Write::Heard { heard, .. } | Write::Begin { heard, .. } => heard.heard,
            Write::Seed { .. } => Duration::ZERO,
        });
        entry.at = at;
        self.order(write);
    }

    fn order(&self, write: Write) {
        self.orders.send(Order::Write(write)).ok();
    }

    /// Writes down what is left as the app quits, for it to wait on.
    fn settle(&mut self) -> impl Future<Output = ()> + use<> {
        let finished = self.meter.end(Moment::now());
        self.finish(finished);
        let (done, settled) = oneshot::channel();
        self.orders.send(Order::Settle(done)).ok();
        async move {
            settled.await.ok();
        }
    }
}

/// Starts the task that writes to the log, one batch at a time and in order, off the main
/// thread. The receiver hears of every batch that landed.
fn writer(io: &Io, log: Log) -> (mpsc::UnboundedSender<Order>, mpsc::UnboundedReceiver<()>) {
    let (orders, mut ordered) = mpsc::unbounded_channel();
    let (land, landed) = mpsc::unbounded_channel();
    io.spawn(async move {
        while let Some(first) = ordered.recv().await {
            let mut writes = Vec::new();
            let mut waiting = Vec::new();
            let mut next = Some(first);
            while let Some(order) = next {
                match order {
                    Order::Write(write) => writes.push(write),
                    Order::Settle(done) => waiting.push(done),
                }
                next = ordered.try_recv().ok();
            }
            if !writes.is_empty() {
                let log = log.clone();
                let written = tokio::task::spawn_blocking(move || log.write(writes)).await;
                if let Err(error) = written {
                    ::log::warn!("statistics: write task failed: {error}");
                }
                land.send(()).ok();
            }
            for done in waiting {
                done.send(()).ok();
            }
        }
    });
    (orders, landed)
}

fn hear(mut landed: mpsc::UnboundedReceiver<()>, cx: &mut Context<Statistics>) -> Task<()> {
    cx.spawn(async move |this, cx| {
        while landed.recv().await.is_some() {
            if this.update(cx, |this, cx| this.outdate(cx)).is_err() {
                break;
            }
        }
    })
}
