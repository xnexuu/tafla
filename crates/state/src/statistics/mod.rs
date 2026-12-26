mod ledger;
pub(crate) mod log;
mod meter;
mod period;
mod ranking;
mod streak;
mod summary;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{App, Context, Entity, Task};
use jiff::ZonedDateTime;
use music::{Track, TrackId};
use storage::Database;
use tokio::sync::{mpsc, oneshot};

use self::log::{Key, Log, Write};
use self::meter::{Heard, Meter, Moment, Sighting};
use crate::history::{HistoryEvent, account_scope};
use crate::playback::PlaybackEvent;
use crate::{History, Io, Playback, PlaybackState, Session, SessionEvent, SessionState, join};

pub use self::period::{Grain, Period};
pub use self::ranking::{Order, Ranked, Ranking};
pub use self::streak::Streak;
pub use self::summary::{Bar, Look, RankedAlbum, Report, Sum, Summary};

const BEAT: Duration = Duration::from_secs(30);

enum Errand {
    Write(Write),
    Settle(oneshot::Sender<()>),
}

struct Entry {
    key: Key,
    track: Option<Track>,
    written: Option<Duration>,
    at: Instant,
}

pub struct Statistics {
    session: Entity<Session>,
    playback: Entity<Playback>,
    io: Io,
    log: Log,
    meter: Meter,
    entry: Option<Entry>,
    born: i64,
    seeded: Option<String>,
    former: Vec<String>,
    orders: mpsc::UnboundedSender<Errand>,
    _hearing: Task<()>,
    report: Option<Arc<Report>>,
    look: Look,
    summary: Option<Arc<Summary>>,
    summing: Option<Task<()>>,
    stale: bool,
    failed: bool,
    loading: Option<Task<()>>,
    plays: Option<(String, Arc<HashMap<String, u64>>)>,
    recount: bool,
    counting: Option<Task<()>>,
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
                SessionEvent::SignedIn => this.forget(cx),
                SessionEvent::SignedOut => {
                    this.former.clear();
                    this.forget(cx);
                }
                SessionEvent::Reconnected => {
                    this.failed = false;
                    cx.notify();
                }
                SessionEvent::LocalChanged => {
                    this.failed = false;
                    this.outdate(cx);
                }
                SessionEvent::WentOffline => {}
            }
        })
        .detach();
        cx.subscribe(&playback, |this, _, event, cx| {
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
        let kept = log.clone();
        let found = io.spawn_blocking(move || kept.scopes());
        cx.spawn(async move |this, cx| {
            let found = match join(found).await {
                Ok(found) => found,
                Err(error) => {
                    ::log::warn!("statistics: cannot read whose listens are kept: {error:#}");
                    return;
                }
            };
            this.update(cx, |this, cx| this.recall(found, cx)).ok();
        })
        .detach();
        let mut statistics = Self {
            session,
            playback,
            io,
            log,
            meter: Meter::default(),
            entry: None,
            born: Moment::now().wall,
            seeded: None,
            former: Vec::new(),
            orders,
            _hearing: hear(landed, cx),
            report: None,
            look: Look::new(Period::Week),
            summary: None,
            summing: None,
            stale: false,
            failed: false,
            loading: None,
            plays: None,
            recount: false,
            counting: None,
        };
        statistics.follow(cx);
        statistics
    }

    pub fn report(&self) -> Option<&Arc<Report>> {
        self.report.as_ref()
    }

    pub fn summary(&self) -> Option<&Arc<Summary>> {
        self.summary.as_ref()
    }

    pub fn show(&mut self, look: Look, cx: &mut Context<Self>) {
        if self.look == look {
            return;
        }
        self.look = look;
        let Some(report) = self.report.clone() else {
            return;
        };
        let made = self.io.spawn_blocking(move || Ok(report.summary(look)));
        self.summing = Some(cx.spawn(async move |this, cx| {
            let made = join(made).await;
            this.update(cx, |this, cx| {
                this.summing = None;
                match made {
                    Ok(summary) => this.summary = Some(Arc::new(summary)),
                    Err(error) => ::log::warn!("statistics: cannot sum a period up: {error:#}"),
                }
                cx.notify();
            })
            .ok();
        }));
    }

    pub fn is_loading(&self) -> bool {
        self.loading.is_some()
    }

    pub fn failed(&self) -> bool {
        self.failed
    }

    pub fn due(&self, cx: &App) -> bool {
        if self.loading.is_some() || self.failed {
            return false;
        }
        let Some(report) = &self.report else {
            return true;
        };
        (self.stale || report.today != ZonedDateTime::now().date()) && self.scope(cx).is_some()
    }

    fn scope(&self, cx: &App) -> Option<String> {
        let session = self.session.read(cx);
        account_scope(session).or_else(|| match session.state() {
            SessionState::Offline(_) | SessionState::Restoring | SessionState::Authorizing(_) => {
                last_of(&self.former, session.playback_slug()?).cloned()
            }
            _ => None,
        })
    }

    fn recall(&mut self, found: Vec<String>, cx: &mut Context<Self>) {
        for scope in found {
            if !self.former.contains(&scope) {
                self.former.push(scope);
            }
        }
        self.failed = false;
        self.follow(cx);
        cx.notify();
    }

    pub fn plays(&self) -> Option<&Arc<HashMap<String, u64>>> {
        self.plays.as_ref().map(|(_, plays)| plays)
    }

    pub fn count_plays(&mut self, cx: &mut Context<Self>) {
        if self.counting.is_some() {
            return;
        }
        let scope = self.scope(cx);
        let counted = self.plays.as_ref().map(|(counted, _)| counted);
        if !self.recount && counted == scope.as_ref() {
            return;
        }
        self.recount = false;
        let Some(scope) = scope else {
            self.plays = None;
            return;
        };
        let (log, born, read) = (self.log.clone(), self.born, scope.clone());
        let counted = self.io.spawn_blocking(move || log.plays(&read, born));
        self.counting = Some(cx.spawn(async move |this, cx| {
            let counted = join(counted).await;
            this.update(cx, |this, cx| {
                this.counting = None;
                let plays = counted.unwrap_or_else(|error| {
                    ::log::warn!("statistics: cannot count plays: {error:#}");
                    HashMap::new()
                });
                let same = this
                    .plays
                    .as_ref()
                    .is_some_and(|(held, known)| *held == scope && **known == plays);
                if !same {
                    this.plays = Some((scope, Arc::new(plays)));
                }
                cx.notify();
            })
            .ok();
        }));
    }

    pub fn load(&mut self, cx: &mut Context<Self>) {
        if self.loading.is_some() {
            return;
        }
        let Some(scope) = self.scope(cx) else {
            self.failed = self.report.is_none();
            cx.notify();
            return;
        };
        self.stale = false;
        self.failed = false;
        let (log, born, read) = (self.log.clone(), self.born, scope.clone());
        let look = self.look;
        let made = self.io.spawn_blocking(move || {
            let found = log.read(&read, born)?;
            let report = Report::new(&found.listens, found.estimated, &ZonedDateTime::now());
            let summary = report.summary(look);
            Ok((report, summary))
        });
        self.loading = Some(cx.spawn(async move |this, cx| {
            let made = join(made).await;
            this.update(cx, |this, cx| {
                this.loading = None;
                if this.scope(cx).as_ref() != Some(&scope) {
                    return;
                }
                match made {
                    Ok((report, summary)) => {
                        this.report = Some(Arc::new(report));
                        let wanted = this.look;
                        this.summing = None;
                        this.look = look;
                        if this.summary.is_none() || wanted == look {
                            this.summary = Some(Arc::new(summary));
                        }
                        this.show(wanted, cx);
                    }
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

    fn forget(&mut self, cx: &mut Context<Self>) {
        self.report = None;
        self.summary = None;
        self.summing = None;
        self.loading = None;
        self.stale = false;
        self.failed = false;
        cx.notify();
    }

    fn outdate(&mut self, cx: &mut Context<Self>) {
        self.stale = true;
        self.recount = true;
        cx.notify();
    }

    fn follow(&mut self, cx: &mut Context<Self>) {
        let now = Moment::now();
        if let Some(live) = account_scope(self.session.read(cx))
            && self.former.first() != Some(&live)
        {
            self.former.retain(|scope| *scope != live);
            self.former.insert(0, live);
            self.order(Write::Accounts(self.former.clone()));
        }
        let scope = self.scope(cx);
        if scope.is_some() && scope != self.seeded {
            self.seeded = scope.clone();
            if let Some(scope) = scope.clone() {
                let before = self.born;
                self.order(Write::Seed { scope, before });
            }
        }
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

    fn finish(&mut self, finished: Option<Heard>) {
        if let Some(finished) = finished {
            self.note(finished, Instant::now());
        }
        if self.meter.current().is_none() {
            self.entry = None;
        }
    }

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
            Write::Seed { .. } | Write::Accounts(_) => Duration::ZERO,
        });
        entry.at = at;
        self.order(write);
    }

    fn order(&self, write: Write) {
        self.orders.send(Errand::Write(write)).ok();
    }

    fn settle(&mut self) -> impl Future<Output = ()> + use<> {
        let finished = self.meter.end(Moment::now());
        self.finish(finished);
        let (done, settled) = oneshot::channel();
        self.orders.send(Errand::Settle(done)).ok();
        async move {
            settled.await.ok();
        }
    }
}

fn last_of<'a>(scopes: &'a [String], provider: &str) -> Option<&'a String> {
    scopes.iter().find(|scope| {
        scope
            .split_once(':')
            .is_some_and(|(slug, _)| slug == provider)
    })
}

fn writer(io: &Io, log: Log) -> (mpsc::UnboundedSender<Errand>, mpsc::UnboundedReceiver<()>) {
    let (orders, mut ordered) = mpsc::unbounded_channel();
    let (land, landed) = mpsc::unbounded_channel();
    io.spawn(async move {
        while let Some(first) = ordered.recv().await {
            let mut writes = Vec::new();
            let mut waiting = Vec::new();
            let mut next = Some(first);
            while let Some(order) = next {
                match order {
                    Errand::Write(write) => writes.push(write),
                    Errand::Settle(done) => waiting.push(done),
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

#[cfg(test)]
mod tests {
    use super::last_of;

    #[test]
    fn an_offline_account_is_the_last_one_of_its_provider() {
        let scopes = ["local:local", "spotify:new", "spotify:old"].map(str::to_owned);
        assert_eq!(last_of(&scopes, "spotify"), Some(&scopes[1]));
        assert_eq!(last_of(&scopes, "local"), Some(&scopes[0]));
        assert_eq!(last_of(&scopes, "spot"), None);
    }
}
