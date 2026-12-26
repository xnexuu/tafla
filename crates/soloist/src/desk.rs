//! Synchronizes Sonora's queue with Soloist. Playback starts and reorders use Spotify Connect.
//! State reports, pause, seek and volume use the local WebSocket. Sonora owns shuffle and follows
//! Soloist when it segues into the expected track or another app takes control.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use futures::future::BoxFuture;
use serde_json::{Value, json};
use tokio::sync::{mpsc::UnboundedSender, watch};

use music::connect::{
    Collection, Command, QueueWindow, QueuedTrack, RECENT_QUEUE_LIMIT, Repeat, Shuffle, Snapshot,
    Start, UPCOMING_QUEUE_LIMIT,
};
use music::takeover::Takeover;
use music::{Outlet, PlaybackEvent, Quality, Sound, TrackId, Transition, Unplayable};

use super::hush::{self, ASLEEP, Hush, LAG, PROBE_LIMIT, Probe, RESUME_LIMIT, SETTLED, SUSPICIOUS};
use super::player::gain;
use super::still::{Tally, Watch, Word, console};

/// How close to its end a song counts as played out rather than left by someone.
const END_SLACK: Duration = Duration::from_secs(2);
/// Soloist can segue before the reported duration, so allow more time when it plays the queued next song.
const SEGUE_SLACK: Duration = Duration::from_secs(6);
/// The furthest Soloist's timestamp may lie from this clock and still be trusted as Unix time.
const CLOCK_TRUST: Duration = Duration::from_secs(60);
/// How long after a start Soloist may still put its volume back to full on its own.
const VOLUME_RESET: Duration = Duration::from_secs(5);
/// The shortest start offset worth a seek once a track starts.
const START_SEEK: Duration = Duration::from_millis(500);
/// How long the song Soloist moved on to plays while Sonora's queue decides on the next one.
const SEGUE_GRACE: Duration = Duration::from_secs(2);
/// How long the song another app picked plays while Sonora reads its album or playlist.
const HANDOVER_GRACE: Duration = Duration::from_secs(15);
/// How far a song Sonora takes over may be from where Sonora asks for it before a seek moves it.
const KEPT_SEEK: Duration = Duration::from_secs(2);
/// How close to its end a song is left to segue on its own rather than have its next songs
/// reordered, since the reorder could land after Soloist moved on.
const REQUEUE_MARGIN: Duration = Duration::from_secs(2);
/// How long a change to Soloist's queue has to hold while the same song plays before it counts
/// as another app's edit. Another app starting something new changes the queue first and the
/// song a moment later.
const EDIT_SETTLE: Duration = Duration::from_secs(1);
/// How long a Connect start Spotify took may go without Soloist playing anything before the
/// song is asked for by its uri instead.
const START_PATIENCE: Duration = Duration::from_secs(8);

const HURRY: Duration = Duration::from_secs(5);
const HURRY_SETTLE: Duration = Duration::from_secs(2);
const BUFFERING_PATIENCE: Duration = Duration::from_secs(30);
const ASK_GAP: Duration = Duration::from_secs(1);
const YIELD_GRACE: Duration = Duration::from_secs(5);
const AUTOMIX_OVERLAP: Duration = Duration::from_secs(45);

const TRACK_PREFIX: &str = "spotify:track:";

/// What Soloist needs from the Spotify provider, which owns the account's Connect session.
pub trait Bridge: Send + Sync {
    /// Sends a playback or queue command to the paired device.
    fn write(&self, device: String, write: Write) -> BoxFuture<'static, anyhow::Result<()>>;

    /// The album or playlist a Spotify context uri names, when Sonora can play it as one.
    fn collection(&self, uri: &str) -> Option<Collection>;

    /// Whether the account is in a Jam, during which Soloist follows the Jam and not Sonora's queue.
    fn jam(&self) -> watch::Receiver<bool>;
}

/// An occurrence in Soloist's queue.
#[derive(Clone, Debug)]
pub struct Queued {
    pub uri: String,
    /// The id of Soloist's own entry for the song, which keeps it inside the playing context.
    /// A song Soloist does not list yet has none.
    pub uid: Option<String>,
    source: Source,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Source {
    Context,
    Queue,
    Autoplay,
    Other,
}

impl Queued {
    /// Whether this occurrence came from Spotify's manual queue.
    pub fn by_hand(&self) -> bool {
        self.source == Source::Queue
    }

    /// The provider track ID, when the entry names a song.
    fn id(&self) -> Option<&str> {
        self.uri.strip_prefix(TRACK_PREFIX)
    }
}

/// A request from the player to the connection with Soloist.
pub(crate) enum Order {
    Load {
        id: TrackId,
        at: Duration,
        playing: bool,
    },
    Context(Option<Collection>),
    Play,
    Pause,
    GiveWay,
    Stop,
    Seek(Duration),
    /// From 0 to 100.
    Volume(u8),
    Repeat(Repeat),
    Lineup(QueueWindow),
}

/// A Connect request waiting to be sent to the paired device.
pub enum Write {
    Start(Start),
    Jump {
        entry: Queued,
        forward: bool,
    },
    Queue {
        previous: Vec<Queued>,
        next: Vec<Queued>,
    },
}

/// The result of one Connect request.
pub(crate) enum Written {
    Play(anyhow::Result<()>),
    Queue(anyhow::Result<()>),
}

/// The WebSocket state, wanted track, and pending commands for Soloist.
pub(crate) struct Desk {
    events: UnboundedSender<PlaybackEvent>,
    bridge: Arc<dyn Bridge>,
    pub(crate) takeover: Option<Takeover>,
    pub(crate) transition: Transition,
    pub(crate) outbox: Vec<Value>,
    pub(crate) write: Option<(u64, Write)>,
    within: Option<Collection>,
    lineup: QueueWindow,
    /// Control commands sent and not answered yet, oldest first. Soloist answers each with a
    /// result or an error in the order they arrived.
    sent: VecDeque<Sent>,
    /// Whether a connection is open and Soloist is signed in, so commands can go out.
    ready: bool,
    want: Option<Want>,
    volume: u8,
    status: Status,
    anchor: Option<Anchor>,
    /// A seek sent to the playing track whose landing has not been reported yet.
    seeking: bool,
    /// When the last track was asked for. Soloist turns its volume up to full as a track starts,
    /// so a change of volume soon after is undone.
    asked_at: Option<Instant>,
    /// Invalidates Connect replies when the requested playback changes.
    serial: u64,
    /// The song Soloist reported last, and whether it reported one since the last ask.
    heard: Option<Heard>,
    fresh: bool,
    /// The context uri Soloist reported last.
    context: Option<String>,
    /// Whether Soloist is the account's active device. One that is not only restored what it
    /// played last, which no app asked it to start.
    active: bool,
    /// Whether an inactive Soloist reported moving to a song, as a transfer to it does.
    overheard: bool,
    /// Whether the account is in a Jam. Its songs and its queue are everyone's, so Soloist's
    /// reports are only recorded, and the app steers it through Connect like any other device.
    jam: bool,
    /// How Sonora's queue repeats, which Soloist shows to the other apps.
    repeat: Repeat,
    /// How Soloist last said it shuffles and repeats.
    options: Option<Options>,
    /// A song Soloist plays that Sonora did not ask for, kept until Sonora's queue loads it or
    /// the time runs out.
    drift: Option<Drift>,
    yielded: Option<Instant>,
    /// Everything Soloist plays next as it last reported it in full or was told, unknown until
    /// it reports its queue after a start. Spotify's own autoplay is left out.
    queue: Option<Vec<Queued>>,
    suggested: Vec<String>,
    /// The song Soloist played when `queue` was last read, so a change to the queue while that
    /// song plays on is told apart from Soloist moving on.
    queue_under: Option<String>,
    /// What Soloist last said it played before, most recent first.
    played: Vec<Queued>,
    /// Local and remote occurrence IDs paired by a queue report for the sounding track.
    bindings: HashMap<String, String>,
    /// Whether the last correction included upcoming tracks. History can be retried with an
    /// upcoming edit, but a failed history-only write must never restart playback.
    requeued: Option<bool>,
    /// The next songs the last reorder sent named, which a reorder that lands late, after a song
    /// started meanwhile, makes Soloist show. That is no other app's edit.
    reordered: Option<Vec<String>>,
    /// Whether the whole queue was asked for, whose answer the reorder waits on.
    reading: bool,
    /// A change to Soloist's queue that looks like another app's edit and when it was first
    /// read, taken over once a read after [`EDIT_SETTLE`] still shows it while the same song plays.
    suspect: Option<(Vec<String>, Instant)>,
    /// The kinds of Connect start Soloist stopped at once on this connection, whose songs are
    /// asked for by their uri from then on.
    stops: Vec<Route>,
    /// Set when Soloist stopped as soon as Spotify started a song through Connect, which an
    /// earlier build may not do. The caller takes it.
    pub(crate) stalled: bool,
    pub(crate) eager: bool,
    watch: Watch,
    tally: Tally,
    declared: bool,
    halted: bool,
    asking: bool,
    mute: bool,
    pub(crate) suspicion: Option<Suspicion>,
    turned_down: bool,
    beat: Option<Instant>,
    hush: Hush,
    probe: Option<Probe>,
    unsure: bool,
    faint: bool,
    waiting: Option<Instant>,
    waited: bool,
    goal: Duration,
    questioned: Option<Instant>,
    pub(crate) finding: Option<String>,
    #[cfg(test)]
    pretend: Option<Instant>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Suspicion {
    epoch: u64,
    position: Duration,
}

/// A command waiting for Soloist's answer.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sent {
    Start,
    /// A change of shuffle or repeat, whose own reports are not another app's doing.
    Option,
    Other,
}

/// The track Sonora wants played and how far Soloist has got with it.
struct Want {
    id: TrackId,
    uri: String,
    /// Where it starts, and later where it was last heard, so a restarted daemon picks it up
    /// there.
    at: Duration,
    playing: bool,
    duration: Option<Duration>,
    within: Option<Collection>,
    lineup: QueueWindow,
    stage: Stage,
    /// Whether Soloist's queue has shown Sonora's order since the song started. Any song Sonora
    /// starts finds what the account kept queued by hand from before, even across restarts, and
    /// that is no other app's edit.
    settled: bool,
}

#[derive(Clone, PartialEq, Eq)]
enum Stage {
    /// Not sent to Soloist yet. A paused load waits here until it is played.
    Held,
    /// The track was asked for along `route`. `answered` says Soloist or Spotify accepted the
    /// request, after which the next track Soloist reports is this one, even under the uri of a
    /// relinked copy. `stopped` says Soloist stopped while a Connect start was under way.
    Asked {
        answered: bool,
        route: Route,
        stopped: bool,
    },
    /// Soloist plays it, under the uri it reports.
    Started { uri: String },
}

/// How a track is asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Route {
    /// Through Spotify Connect, inside its album or playlist.
    Collection,
    /// Through Spotify Connect, with the queue's next songs as a list.
    List,
    /// To an occurrence in the current Connect queue.
    Jump { uid: String, unique_uri: bool },
    /// By its uri over the WebSocket.
    Uri,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Status {
    #[default]
    Idle,
    Playing,
    Paused,
    Buffering,
}

impl Status {
    fn of(status: &Value) -> Option<Self> {
        match status.as_str()? {
            "playing" => Some(Self::Playing),
            "paused" => Some(Self::Paused),
            "buffering" => Some(Self::Buffering),
            "idle" => Some(Self::Idle),
            _ => None,
        }
    }
}

/// Soloist's last position report, which the position between reports is reckoned from.
#[derive(Clone, Copy)]
struct Anchor {
    position: Duration,
    at: Instant,
    speed: f64,
}

/// How Soloist shuffles and repeats.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Options {
    shuffle: bool,
    repeat: Repeat,
}

impl Options {
    fn read(options: &Value) -> Option<Self> {
        Some(Self {
            shuffle: options["shuffle"].as_bool()?,
            repeat: match options["repeat"].as_str()? {
                "off" => Repeat::Off,
                "context" => Repeat::All,
                "track" => Repeat::One,
                _ => return None,
            },
        })
    }
}

#[derive(Clone)]
struct Heard {
    uri: String,
    uid: Option<String>,
    duration: Option<Duration>,
    context: Option<String>,
}

struct Drift {
    uri: String,
    selected: Option<String>,
    duration: Option<Duration>,
    until: Instant,
}

impl Desk {
    pub(crate) fn new(
        events: UnboundedSender<PlaybackEvent>,
        bridge: Arc<dyn Bridge>,
        volume: u8,
    ) -> Self {
        Self {
            events,
            bridge,
            takeover: None,
            transition: Transition::Off,
            outbox: Vec::new(),
            write: None,
            within: None,
            lineup: QueueWindow::default(),
            sent: VecDeque::new(),
            ready: false,
            want: None,
            volume,
            status: Status::Idle,
            anchor: None,
            seeking: false,
            asked_at: None,
            serial: 0,
            heard: None,
            fresh: false,
            context: None,
            active: false,
            overheard: false,
            jam: false,
            repeat: Repeat::default(),
            options: None,
            drift: None,
            yielded: None,
            queue: None,
            suggested: Vec::new(),
            queue_under: None,
            played: Vec::new(),
            bindings: HashMap::new(),
            requeued: None,
            reordered: None,
            reading: false,
            suspect: None,
            stops: Vec::new(),
            stalled: false,
            eager: false,
            watch: Watch::new(),
            tally: Tally::default(),
            declared: false,
            halted: false,
            asking: false,
            mute: false,
            suspicion: None,
            turned_down: false,
            beat: None,
            hush: Hush::default(),
            probe: None,
            unsure: false,
            faint: false,
            waiting: None,
            waited: false,
            goal: Duration::ZERO,
            questioned: None,
            finding: None,
            #[cfg(test)]
            pretend: None,
        }
    }

    fn overlap(&self) -> Duration {
        match self.transition {
            Transition::Off => Duration::ZERO,
            Transition::Crossfade(fade) => fade,
            Transition::Mix(fade) => fade.max(AUTOMIX_OVERLAP),
        }
    }

    fn lines_up_next(&self, heard: &Heard) -> bool {
        self.queue
            .as_ref()
            .and_then(|queue| queue.first())
            .is_some_and(|next| next.uri == heard.uri)
    }

    fn now(&self) -> Instant {
        #[cfg(test)]
        if let Some(pretend) = self.pretend {
            return pretend;
        }
        Instant::now()
    }

    fn since(&self, at: Instant) -> Duration {
        self.now().saturating_duration_since(at)
    }

    fn hurried(&self, now: Instant) -> bool {
        self.tally
            .since_start(now)
            .is_some_and(|since| since < HURRY_SETTLE)
            && self.tally.starts_within(HURRY, now) > 1
    }

    fn attend(&self) -> bool {
        self.ready
            && self.active
            && !self.jam
            && self.drift.is_none()
            && self.status == Status::Playing
            && self
                .want
                .as_ref()
                .is_some_and(|want| want.started() && want.playing)
    }

    fn look_again(&mut self) {
        self.watch.rest();
        self.declared = false;
        self.suspicion = None;
    }

    fn look_afresh(&mut self) {
        self.look_again();
        self.watch.restart();
        self.halted = false;
        self.probe = None;
        self.unsure = false;
        self.goal = Duration::ZERO;
        self.hush.restart();
        self.wait_afresh();
    }

    fn wait_afresh(&mut self) {
        self.waiting = None;
        self.waited = false;
    }

    fn wait_again(&mut self) {
        if self.status == Status::Buffering && (self.halted || self.waited) {
            self.halted = false;
            self.wait_afresh();
        }
    }

    fn frozen(&self) -> bool {
        self.halted && self.status == Status::Paused
    }

    pub(crate) fn listens(&self) -> bool {
        self.attend()
            && self.probe.is_none()
            && !self.halted
            && !self.faint
            && !self.mute
            && self.volume > 0
    }

    pub(crate) fn sound(&mut self, sound: Sound) {
        if self.listens() {
            self.hush.hear(sound, self.now());
        }
    }

    fn ask_state(&mut self) {
        self.asking = true;
        self.questioned = Some(self.now());
        self.outbox
            .push(json!({"type": "command", "command": "get_state"}));
    }

    fn notice_sleep(&mut self, now: Instant) {
        let slept = self
            .beat
            .replace(now)
            .is_some_and(|last| now.saturating_duration_since(last) > ASLEEP);
        if slept {
            self.hush.rest();
            self.unsure = true;
            self.waiting = None;
        }
    }

    fn doubt(&mut self, now: Instant) -> bool {
        if !self.listens() {
            self.hush.rest();
            return false;
        }
        let Some((since, silence)) = self.hush.suspicious() else {
            return false;
        };
        if self.anchor.is_none_or(|anchor| anchor.at < since) {
            let waits = self
                .questioned
                .is_some_and(|at| now.saturating_duration_since(at) < ASK_GAP);
            if !waits {
                self.ask_state();
            }
            return false;
        }
        let Some(clock) = self.heard_at() else {
            return false;
        };
        let ending = self.want.as_ref().is_some_and(|want| {
            want.near_end(clock, SUSPICIOUS)
                && want.duration.is_some_and(|duration| clock < duration + LAG)
        });
        if ending {
            return false;
        }
        log::debug!("soloist: nothing is heard, checking where the song really is");
        self.hush.rest();
        self.probe = Some(Probe::new(clock, silence, now));
        self.command(Sent::Other, json!({"command": "pause"}));
        true
    }

    fn follow_probe(&mut self, now: Instant) {
        let Some(probe) = self.probe else {
            return;
        };
        match probe.stage {
            hush::Stage::Pausing | hush::Stage::Reading if probe.since(now) >= PROBE_LIMIT => {
                log::debug!("soloist: did not say where the song really is");
                if !self.unsure {
                    self.hush.clear();
                }
                self.resume(None, now);
            }
            hush::Stage::Reading if probe.since(now) >= SETTLED => self.ask_state(),
            hush::Stage::Resuming { .. } if probe.since(now) >= RESUME_LIMIT => {
                self.probe = None;
                if self.status == Status::Paused {
                    self.tell_paused();
                }
            }
            _ => {}
        }
    }

    fn resume(&mut self, at: Option<Duration>, now: Instant) {
        let Some(probe) = &mut self.probe else {
            return;
        };
        let late = matches!(
            probe.stage,
            hush::Stage::Pausing | hush::Stage::Resuming { late: true, .. }
        );
        probe.turn(hush::Stage::Resuming { late, hold: false }, now);
        if let Some(at) = at {
            self.anchor = Some(Anchor {
                position: at,
                at: now,
                speed: 1.0,
            });
            self.seek_remote(at);
        }
        self.command(Sent::Other, json!({"command": "play"}));
    }

    fn tell_paused(&mut self) {
        self.halted = false;
        let heard = self.heard_at();
        let Some(want) = self.want.as_mut().filter(|want| want.started()) else {
            return;
        };
        want.playing = false;
        let (id, at) = (Some(want.id.clone()), heard.unwrap_or(want.at));
        self.emit(PlaybackEvent::Paused { id, at });
    }

    fn weigh(&mut self, message: &Value) {
        let now = self.now();
        let Some(probe) = self
            .probe
            .filter(|probe| probe.stage == hush::Stage::Reading)
        else {
            return;
        };
        let truth = message["position"]["position_ms"]
            .as_u64()
            .filter(|_| Status::of(&message["status"]) == Some(Status::Paused))
            .map(Duration::from_millis);
        let Some(truth) = truth else {
            return;
        };
        let lags = probe.clock.saturating_sub(truth) > LAG;
        if lags && !self.unsure {
            self.probe = None;
            return self.found(probe.clock, truth, Some(probe.silence), now);
        }
        if !lags && probe.since(now) < SETTLED {
            return;
        }
        let leapt = std::mem::take(&mut self.unsure) && lags;
        if !leapt {
            self.hush.clear();
        }
        self.resume(Some(truth), now);
    }

    fn probed(&mut self, status: Status, clock: Option<Duration>) -> bool {
        let now = self.now();
        let anchored = |speed| {
            clock.map(|position| Anchor {
                position,
                at: now,
                speed,
            })
        };
        let Some(probe) = &mut self.probe else {
            return false;
        };
        match (probe.stage, status) {
            (_, Status::Buffering) => true,
            (hush::Stage::Pausing, Status::Paused) => {
                probe.clock = clock.unwrap_or(probe.clock);
                probe.turn(hush::Stage::Reading, now);
                self.anchor = anchored(0.0);
                self.ask_state();
                true
            }
            (hush::Stage::Resuming { late: true, hold }, Status::Paused) => {
                probe.turn(hush::Stage::Resuming { late: false, hold }, now);
                self.anchor = anchored(0.0);
                true
            }
            (hush::Stage::Resuming { hold: true, .. }, Status::Playing) => true,
            (hush::Stage::Resuming { late: true, .. }, Status::Playing) => true,
            (_, Status::Playing) => {
                self.probe = None;
                self.anchor = anchored(1.0);
                true
            }
            (_, Status::Paused | Status::Idle) => {
                self.probe = None;
                false
            }
        }
    }

    fn look_at_buffering(&mut self, now: Instant) {
        let waits = self.ready
            && self.active
            && !self.jam
            && self.drift.is_none()
            && self.status == Status::Buffering
            && self
                .want
                .as_ref()
                .is_some_and(|want| want.playing && want.stage != Stage::Held);
        if !waits {
            self.waiting = None;
        }
        if !waits || self.waited || self.halted {
            return;
        }
        let since = *self.waiting.get_or_insert(now);
        if now.saturating_duration_since(since) < BUFFERING_PATIENCE {
            return;
        }
        self.waited = true;
        let Some(want) = &self.want else {
            return;
        };
        let heard = self
            .heard_at()
            .filter(|_| want.started())
            .unwrap_or_default();
        let at = match (want.started(), self.watch.moved()) {
            (true, true) => heard,
            (true, false) => heard.max(self.goal),
            (false, _) => want.at,
        };
        self.found(heard, at, None, now);
    }

    fn found(
        &mut self,
        reported: Duration,
        truth: Duration,
        silence: Option<Duration>,
        now: Instant,
    ) {
        let Some(want) = &mut self.want else {
            return;
        };
        want.at = truth;
        if want.started() && want.near_end(truth, END_SLACK) {
            return self.ended();
        }
        let id = Some(want.id.clone());
        self.halted = true;
        self.anchor = Some(Anchor {
            position: truth,
            at: now,
            speed: 0.0,
        });
        self.finding = Some(self.report(reported, truth, silence, now));
        self.emit(PlaybackEvent::Stalled { id, at: truth });
    }

    fn hear(&mut self, word: Word, now: Instant) -> bool {
        if !self.attend() {
            return false;
        }
        let moved = self.watch.hear(word, now);
        if moved {
            self.declared = false;
            self.suspicion = None;
        }
        moved && std::mem::take(&mut self.halted)
    }

    pub(crate) fn console(&mut self, line: &str, now: Instant) {
        let Some((id, at)) = console(line) else {
            return;
        };
        let ours = self
            .heard
            .as_ref()
            .is_some_and(|heard| heard.uri.strip_prefix(TRACK_PREFIX) == Some(id));
        if ours && self.hear(Word::Console(at), now) {
            self.resumed(at, now);
        }
    }

    fn resumed(&mut self, at: Duration, now: Instant) {
        self.anchor = Some(Anchor {
            position: at,
            at: now,
            speed: 1.0,
        });
        let Some(want) = self.want.as_mut().filter(|want| want.started()) else {
            return;
        };
        want.at = at;
        let id = Some(want.id.clone());
        log::info!("soloist: the song moves again");
        self.emit(PlaybackEvent::Playing { id, at });
    }

    pub(crate) fn look(&mut self, now: Instant) {
        self.notice_sleep(now);
        if self.probe.is_some() {
            return self.follow_probe(now);
        }
        self.look_at_buffering(now);
        if self.doubt(now) {
            return;
        }
        if !self.attend() {
            self.halted &= self.want.as_ref().is_some_and(Want::started);
            return self.look_again();
        }
        self.watch.beat(now);
        if !self.mute && self.watch.probe(now, self.halted) {
            self.ask_state();
        }
        if self.declared {
            return;
        }
        let Some(position) = self.watch.stuck() else {
            return;
        };
        if self
            .want
            .as_ref()
            .is_some_and(|want| want.near_end(position, END_SLACK))
        {
            return;
        }
        self.declared = true;
        self.suspicion = Some(Suspicion {
            epoch: self.watch.epoch(),
            position,
        });
    }

    pub(crate) fn confirm(
        &mut self,
        suspicion: Suspicion,
        output: Option<Outlet>,
        quality: Quality,
        now: Instant,
    ) {
        if suspicion.epoch != self.watch.epoch() || !self.attend() {
            return;
        }
        if output.is_some_and(|output| output.sounding) {
            log::debug!("soloist: the position stands still but sound comes out, so it plays");
            return self.look_again();
        }
        log::debug!(
            "soloist: the position stands still, output {}, quality {quality:?}",
            match output {
                Some(Outlet { open: true, .. }) => "open",
                Some(Outlet { open: false, .. }) => "closed",
                None => "unknown",
            }
        );
        self.found(suspicion.position, suspicion.position, None, now);
    }

    fn report(
        &self,
        reported: Duration,
        truth: Duration,
        silence: Option<Duration>,
        now: Instant,
    ) -> String {
        let ago = |since: Option<Duration>| match since {
            Some(since) => format!("{:.1}s ago", since.as_secs_f32()),
            None => "never".to_owned(),
        };
        let silence = match silence {
            Some(silence) => format!("silent for {:.1}s", silence.as_secs_f32()),
            None => format!("silence not measured, {:?}", self.status),
        };
        format!(
            "soloist: the song is stuck, reported {:.1}s, really {:.1}s, {silence}, started {}, \
             last seek {}, {} starts and {} seeks in the last minute",
            reported.as_secs_f32(),
            truth.as_secs_f32(),
            ago(self.tally.since_start(now)),
            ago(self.tally.since_seek(now)),
            self.tally.starts(now),
            self.tally.seeks(now),
        )
    }

    pub(crate) fn order(&mut self, order: Order) {
        match order {
            Order::Load { id, at, playing } => {
                self.yielded = None;
                self.load(id, at, playing);
            }
            Order::Context(within) => self.within = within,
            Order::Play => {
                self.yielded = None;
                self.play();
            }
            Order::Pause => self.pause(),
            Order::GiveWay => self.give_way(),
            Order::Stop => {
                self.probe = None;
                self.pause();
                self.forget_queue();
                self.want = None;
                if self.drift.take().is_some() && self.ready {
                    self.command(Sent::Other, json!({"command": "pause"}));
                }
            }
            Order::Seek(position) => self.seek(position),
            Order::Repeat(repeat) => {
                self.repeat = repeat;
                self.show_options();
            }
            // the next tick compares it, since a lineup can come just ahead of a load
            Order::Lineup(lineup) => {
                if let Some(want) = self.want.as_mut().filter(|want| {
                    want.lineup.current_uid == lineup.current_uid && want.lineup != lineup
                }) {
                    want.lineup = lineup.clone();
                    if want.started() {
                        self.write = None;
                        self.serial += 1;
                    }
                    self.requeued = None;
                    self.suspect = None;
                }
                self.lineup = lineup;
            }
            Order::Volume(volume) => {
                self.volume = volume;
                if self.ready {
                    self.show_volume();
                }
            }
        }
    }

    fn give_way(&mut self) {
        let first = self.yielded.replace(self.now()).is_none();
        if self.want.is_some() {
            return self.pause();
        }
        let sounds = first && self.active && !self.jam && self.sounds();
        if (self.drift.take().is_some() || sounds) && self.ready {
            self.command(Sent::Other, json!({"command": "pause"}));
        }
    }

    fn interrupt(&mut self) {
        let Some(at) = self.yielded.filter(|_| self.sounds()) else {
            return;
        };
        if self.since(at) < YIELD_GRACE {
            return self.command(Sent::Other, json!({"command": "pause"}));
        }
        self.yielded = None;
        self.emit(PlaybackEvent::Commanded(Command::Pause));
    }

    fn sounds(&self) -> bool {
        matches!(self.status, Status::Playing | Status::Buffering)
    }

    /// Lets go of playback as a Jam begins. When it ends, the song it left playing plays on for
    /// the app's queue to load, and stops if that never happens.
    pub(crate) fn set_jam(&mut self, joined: bool) {
        if std::mem::replace(&mut self.jam, joined) == joined {
            return;
        }
        self.forget_queue();
        self.reordered = None;
        self.overheard = false;
        self.seeking = false;
        if joined {
            if self.probe.take().is_some() && self.ready {
                self.command(Sent::Other, json!({"command": "play"}));
            }
            self.drift = None;
            let at = self.heard_at();
            // a track that waits for Soloist to sign in again would start over the Jam's song
            let Some(want) = self
                .want
                .as_mut()
                .filter(|want| want.stage != Stage::Held || want.playing)
            else {
                return;
            };
            if let Some(at) = at.filter(|_| want.started()) {
                want.at = at;
            }
            want.hold();
            let (id, at) = (Some(want.id.clone()), want.at);
            return self.emit(PlaybackEvent::Paused { id, at });
        }
        if !self.active {
            return;
        }
        // the track from before the Jam is over, and pausing it would report where it stood then
        self.want = None;
        self.drift = self.heard.clone().map(|heard| Drift {
            uri: heard.uri,
            selected: None,
            duration: heard.duration,
            until: self.now() + HANDOVER_GRACE,
        });
        // the app's queue takes over how the Jam repeated, and shuffles on its own
        if let Some(options) = self.options {
            self.repeat = options.repeat;
        }
        self.show_options();
    }

    /// Clears the connection so the wanted track can resume after reconnecting.
    pub(crate) fn lost(&mut self) {
        self.ready = false;
        self.sent.clear();
        self.outbox.clear();
        self.forget_queue();
        self.reordered = None;
        self.status = Status::Idle;
        self.anchor = None;
        self.seeking = false;
        self.heard = None;
        self.fresh = false;
        self.context = None;
        self.active = false;
        self.options = None;
        self.drift = None;
        self.stops.clear();
        self.look_afresh();
        self.asking = false;
        self.mute = false;
        if let Some(want) = &mut self.want {
            want.stage = Stage::Held;
        }
    }

    pub(crate) fn unstartable(&mut self, error: String) {
        if let Some(want) = self.want.take_if(|want| want.playing) {
            self.emit(PlaybackEvent::Unstartable {
                id: Some(want.id),
                error,
            });
        }
    }

    /// Reads one message from Soloist.
    pub(crate) fn message(&mut self, text: &str) {
        log::trace!("soloist: heard {text}");
        let Ok(message) = serde_json::from_str::<Value>(text) else {
            log::debug!("soloist: cannot read a message: {text}");
            return;
        };
        self.notice_sleep(self.now());
        let was = self.active;
        if let Some(active) = message["is_active"].as_bool() {
            self.active = active;
            if was && !active {
                self.released();
            }
        }
        let kind = message["type"].as_str().unwrap_or_default();
        // an inactive Soloist reports what the account plays on another device, which is none
        // of this app's playback, until a track asked for makes it the active device
        let own = matches!(
            kind,
            "auth_state" | "device_changed" | "command_result" | "error" | "volume_changed"
        );
        let asked = self
            .want
            .as_ref()
            .is_some_and(|want| matches!(want.stage, Stage::Asked { .. }));
        if !own && (self.jam || !self.active && !asked) {
            return self.overhear(kind, &message);
        }
        match kind {
            "auth_state" => self.signed_in(message["logged_in"].as_bool() == Some(true)),
            "playback_state" => {
                self.asking = false;
                self.context_of(&message["context"]);
                // a snapshot can still show what played before the track just asked for, so it
                // tells whether a started track moved on, and starts an asked one only when it
                // shows that very song, which Soloist does not report as a change when it held it
                let item = &message["item"];
                let shown = self.want.as_ref().is_some_and(|want| match want.stage {
                    Stage::Started { .. } => true,
                    Stage::Asked { .. } => self.active && item["uri"].as_str() == Some(&want.uri),
                    Stage::Held => false,
                });
                if !item.is_null() && shown {
                    self.track(item, message["uid"].as_str(), false);
                }
                self.status(&message["status"]);
                self.weigh(&message);
                self.position(&message["position"]);
                self.options(&message["options"]);
            }
            "context_changed" => self.context_of(&message["context"]),
            "track_changed" => self.track(&message["item"], message["uid"].as_str(), true),
            "playback_changed" => self.status(&message["status"]),
            "position_sync" => self.position(&message["position"]),
            "options_changed" => self.options(&message["options"]),
            "queue_changed" => self.queued(&message["previous"], &message["upcoming"]),
            "volume_changed" => {
                let volume = message["volume"].as_u64();
                self.faint = volume == Some(0);
                let reset = self
                    .asked_at
                    .is_some_and(|at| self.since(at) < VOLUME_RESET);
                if reset && volume != Some(u64::from(self.volume)) {
                    self.show_volume();
                } else if let Some(volume) = volume {
                    self.expect_volume(volume.min(100) as u8);
                }
            }
            "command_result" => {
                if self.sent.pop_front() == Some(Sent::Start) {
                    self.answered();
                }
            }
            "error" => {
                let error = message["message"].as_str().unwrap_or_default();
                if self.sent.is_empty() && std::mem::take(&mut self.asking) {
                    log::debug!("soloist: does not answer where it is: {error}");
                    self.mute = true;
                    return;
                }
                log::warn!("soloist: refused a command: {error}");
                if self.sent.pop_front() == Some(Sent::Start) {
                    self.refused();
                }
            }
            _ => {}
        }
        // a transfer from another app makes Soloist the active device with a song this app did
        // not ask for, which it then takes over
        if !was
            && self.active
            && !asked
            && !self.jam
            && std::mem::take(&mut self.overheard)
            && let Some(heard) = self.heard.clone()
        {
            self.hand(heard);
        }
    }

    /// Records what Soloist reports while it is inactive or in a Jam, without acting on it, so the
    /// song it plays can be taken over once a transfer makes it the active device or the Jam ends.
    fn overhear(&mut self, kind: &str, message: &Value) {
        match kind {
            "track_changed" => {
                let Some(heard) = Heard::read(
                    &message["item"],
                    message["uid"].as_str(),
                    self.context.clone(),
                ) else {
                    return;
                };
                self.heard = Some(heard);
                self.anchor = None;
                self.overheard = true;
            }
            "context_changed" => self.context_of(&message["context"]),
            "position_sync" => {
                self.anchor_at(&message["position"]);
            }
            "playback_changed" | "playback_state" => {
                self.context_of(&message["context"]);
                if let Some(status) = Status::of(&message["status"]) {
                    self.status = status;
                }
            }
            _ => {}
        }
        if self.jam
            && let Some(options) = Options::read(&message["options"])
        {
            self.options = Some(options);
        }
    }

    /// Another device took playback from Soloist, so the wanted track pauses here and is asked
    /// for again when it is played.
    fn released(&mut self) {
        self.overheard = false;
        self.drift = None;
        self.seeking = false;
        self.probe = None;
        let heard = self.heard_at();
        self.anchor = None;
        self.status = Status::Idle;
        let Some(want) = self.want.as_mut().filter(|want| want.stage != Stage::Held) else {
            return;
        };
        // a jump not sent yet belongs to playback that is no longer here
        if want.jumping() {
            self.write = None;
            self.serial += 1;
        }
        if let Some(heard) = heard.filter(|_| want.started()) {
            want.at = heard;
        }
        want.hold();
        let (id, at) = (Some(want.id.clone()), want.at);
        self.emit(PlaybackEvent::Paused { id, at });
    }

    /// Applies the result only while its request still describes playback.
    pub(crate) fn written(&mut self, (serial, reply): (u64, Written)) {
        if serial == self.serial {
            match reply {
                Written::Play(result) => self.play_written(result),
                Written::Queue(result) => self.requeued(result),
            }
        }
    }

    /// Falls back to a URI when Spotify refuses a Connect start.
    fn play_written(&mut self, result: anyhow::Result<()>) {
        match result {
            Ok(()) => self.answered(),
            Err(error) => {
                log::warn!("soloist: cannot start the song through connect: {error:#}");
                if self.jam {
                    if let Some(want) = &self.want {
                        let (id, at) = (Some(want.id.clone()), want.at);
                        self.emit(PlaybackEvent::Paused { id, at });
                    }
                } else if self.want.as_ref().is_some_and(Want::jumping) {
                    self.retry_jump();
                } else {
                    self.by_uri();
                    self.turned_down = true;
                }
            }
        }
    }

    /// Reports where the playing track is between Soloist's own reports, stops a song Soloist
    /// moved to once Sonora's queue has not taken it in time, and puts Soloist's next songs in
    /// Sonora's order when a report came while they could not be compared yet.
    pub(crate) fn tick(&mut self) {
        if self.jam {
            return;
        }
        let waited = self
            .asked_at
            .is_some_and(|at| self.since(at) >= START_PATIENCE);
        if waited && self.want.as_ref().is_some_and(Want::jumping) {
            self.retry_jump();
        } else if waited
            && let Some(Want {
                stage:
                    Stage::Asked {
                        answered: true,
                        route: Route::Collection | Route::List,
                        ..
                    },
                ..
            }) = &self.want
        {
            log::warn!("soloist: nothing played after spotify started the song, asking by its uri");
            self.by_uri();
        }
        match &self.suspect {
            Some((_, since)) if self.since(*since) >= EDIT_SETTLE => self.read(),
            Some(_) => {}
            None => self.requeue(),
        }
        if self
            .drift
            .as_ref()
            .is_some_and(|drift| drift.until <= self.now())
        {
            self.drift = None;
            if self.ready {
                self.command(Sent::Other, json!({"command": "pause"}));
            }
        }
        self.look(self.now());
        if self.status != Status::Playing || self.halted {
            return;
        }
        let Some(position) = self.heard_at() else {
            return;
        };
        let Some(want) = self.want.as_mut().filter(|want| want.started()) else {
            return;
        };
        want.at = position;
        let id = Some(want.id.clone());
        let at = self.behind(position);
        self.emit(PlaybackEvent::Position { id, at });
    }

    fn behind(&self, at: Duration) -> Duration {
        let delay = self.takeover.as_ref().map(Takeover::delay);
        at.saturating_sub(delay.unwrap_or_default())
    }

    /// The serial of the playback the latest request belongs to. A request with an older one
    /// is stale.
    pub(crate) fn serial(&self) -> u64 {
        self.serial
    }

    /// Hands the player the next Connect request. A jump's confirmation timer starts here, since
    /// a request still under way can hold it back for longer than [`START_PATIENCE`].
    pub(crate) fn take_write(&mut self) -> Option<(u64, Write)> {
        let write = self.write.take()?;
        if matches!(write.1, Write::Jump { .. }) {
            self.asked_at = Some(self.now());
        }
        Some(write)
    }

    /// Starts the wanted track afresh after a jump failed or went unconfirmed. A listener who
    /// paused meanwhile gets the track held until Play instead.
    fn retry_jump(&mut self) {
        let Some(want) = &mut self.want else {
            return;
        };
        if want.playing {
            return self.ask();
        }
        want.stage = Stage::Held;
        let (id, at) = (Some(want.id.clone()), want.at);
        self.forget_queue();
        self.asked_at = None;
        self.emit(PlaybackEvent::Paused { id, at });
    }

    fn load(&mut self, id: TrackId, at: Duration, playing: bool) {
        let Some(uri) = id.provider().map(|id| format!("{TRACK_PREFIX}{id}")) else {
            return self.emit(PlaybackEvent::Unavailable {
                id: Some(id),
                cause: Unplayable::Failed,
            });
        };
        self.seeking = false;
        let probing = self.probe.take().is_some();
        let mut want = Want {
            id: id.clone(),
            uri,
            at,
            playing,
            duration: None,
            within: self.within.take(),
            lineup: self.lineup.clone(),
            stage: Stage::Held,
            settled: true,
        };
        // the song Soloist already moved to plays on, so the join has no gap
        if let Some(drift) = self.drift.take_if(|drift| {
            drift.uri == want.uri
                && drift
                    .selected
                    .as_ref()
                    .is_none_or(|uid| want.lineup.current_uid.as_ref() == Some(uid))
        }) {
            return self.keep(want, drift.duration);
        }
        if !probing && let Some((route, jump)) = self.jump_target(&want) {
            log::debug!("soloist: jumping within the current queue to {}", want.uri);
            self.begin();
            // the timer starts once the player sends the jump
            self.asked_at = None;
            want.ask(route);
            self.want = Some(want);
            self.write = Some((self.serial, jump));
            return self.emit(PlaybackEvent::Loading { id: Some(id), at });
        }
        let sounding = self.drift.take().is_some()
            || self
                .want
                .as_ref()
                .is_some_and(|want| want.stage != Stage::Held);
        self.want = Some(want);
        if playing {
            return self.ask();
        }
        // what Soloist still plays from before would go on under a paused track
        if sounding && self.ready {
            self.command(Sent::Other, json!({"command": "pause"}));
        }
        let id = Some(id);
        self.emit(PlaybackEvent::Loading { id: id.clone(), at });
        self.emit(PlaybackEvent::Paused { id, at });
    }

    /// Finds Spotify's UID for the Sonora occurrence selected from the sounding queue.
    fn jump_target(&self, next: &Want) -> Option<(Route, Write)> {
        let heard = self.heard.as_ref()?;
        let want = self.want.as_ref().filter(|want| want.started())?;
        let uid = next.lineup.current_uid.as_deref()?;
        if !self.ready
            || !self.active
            || !next.playing
            || !next.at.is_zero()
            || self.status != Status::Playing
            || self.drift.is_some()
            || self.suspect.is_some()
            || heard.uri == next.uri
            || self.queue_under.as_deref() != Some(&heard.uri)
            || heard.context != self.context
        {
            return None;
        }
        let (_, entry, forward) = self
            .mapped_queue(want)
            .find(|(local, entry, _)| local.uid == uid && entry.uri == next.uri)?;
        // A report without a UID identifies the target only when both queues have one copy.
        let unique_uri = want.unique_occurrence(entry.id()?).is_some()
            && self
                .played
                .iter()
                .chain(self.queue.iter().flatten())
                .filter(|other| other.uri == entry.uri)
                .take(2)
                .count()
                == 1;
        Some((
            Route::Jump {
                uid: entry.uid.clone()?,
                unique_uri,
            },
            Write::Jump {
                entry: entry.clone(),
                forward,
            },
        ))
    }

    /// Takes the song Soloist already plays as `want`, without starting it again.
    fn keep(&mut self, mut want: Want, duration: Option<Duration>) {
        self.look_afresh();
        self.forget_queue();
        let asked = want.at;
        let heard = self.heard_at().unwrap_or(asked);
        want.at = heard;
        want.duration = duration;
        want.stage = Stage::Started {
            uri: want.uri.clone(),
        };
        let (id, playing) = (Some(want.id.clone()), want.playing);
        let kept = want.uri.clone();
        self.want = Some(want);
        // Soloist can move on again before Sonora's queue loads the song it moved to
        if let Some(heard) = self.heard.clone().filter(|heard| heard.uri != kept) {
            return self.moved_on(heard, None, false);
        }
        self.emit(PlaybackEvent::Loading {
            id: id.clone(),
            at: heard,
        });
        if let Some(duration) = duration {
            self.emit(PlaybackEvent::Length {
                id: id.clone(),
                duration,
            });
        }
        let entered_late = playing && asked.is_zero() && self.transition.mixes();
        if self.ready && !entered_late && asked.abs_diff(heard) > KEPT_SEEK {
            self.seeking = true;
            self.seek_remote(asked);
        }
        match (playing, self.status) {
            (true, Status::Playing | Status::Buffering) => {
                self.emit(PlaybackEvent::Playing { id, at: heard });
            }
            (true, _) => {
                if self.ready {
                    self.command(Sent::Other, json!({"command": "play"}));
                }
            }
            (false, Status::Playing | Status::Buffering) => {
                if self.ready {
                    self.command(Sent::Other, json!({"command": "pause"}));
                }
            }
            (false, _) => self.emit(PlaybackEvent::Paused { id, at: heard }),
        }
    }

    fn play(&mut self) {
        let now = self.now();
        if let Some(probe) = self.probe {
            if let Some(want) = &mut self.want {
                want.playing = true;
            }
            return match probe.stage {
                hush::Stage::Resuming { hold: false, .. } => {}
                _ => self.resume(None, now),
            };
        }
        self.wait_again();
        let heard = self.heard_at();
        let Some(want) = &mut self.want else {
            return;
        };
        want.playing = true;
        match want.stage {
            Stage::Held => self.ask(),
            Stage::Asked { .. } => {}
            Stage::Started { .. } => {
                if !self.ready {
                    return;
                }
                // a paused Soloist resumes with what was left in its output when it paused, then
                // fades that out and starts again, and a seek in place drops it before resuming
                if let Some(at) = heard.filter(|_| self.status == Status::Paused && !self.seeking) {
                    self.seek_remote(at);
                }
                self.command(Sent::Other, json!({"command": "play"}));
            }
        }
    }

    fn pause(&mut self) {
        let now = self.now();
        if self.frozen() {
            return self.tell_paused();
        }
        match self.probe.map(|probe| probe.stage) {
            Some(hush::Stage::Pausing) => self.probe = None,
            Some(hush::Stage::Reading) => {
                self.probe = None;
                return self.tell_paused();
            }
            Some(hush::Stage::Resuming { late, .. }) => {
                if let Some(probe) = &mut self.probe {
                    probe.turn(hush::Stage::Resuming { late, hold: true }, now);
                }
            }
            None => {}
        }
        let Some(want) = &mut self.want else {
            return;
        };
        want.playing = false;
        match want.stage {
            Stage::Held => {
                let (id, at) = (Some(want.id.clone()), want.at);
                self.emit(PlaybackEvent::Paused { id, at });
            }
            Stage::Asked { .. } | Stage::Started { .. } => {
                // a jump still waiting behind another request is held rather than sent
                if matches!(want.stage, Stage::Asked { .. })
                    && matches!(self.write, Some((_, Write::Jump { .. })))
                {
                    self.write = None;
                    self.asked_at = None;
                    want.stage = Stage::Held;
                    let (id, at) = (Some(want.id.clone()), want.at);
                    self.emit(PlaybackEvent::Paused { id, at });
                }
                if self.ready {
                    self.command(Sent::Other, json!({"command": "pause"}));
                }
            }
        }
    }

    fn seek(&mut self, position: Duration) {
        let now = self.now();
        self.wait_again();
        let Some(want) = &mut self.want else {
            return;
        };
        want.at = position;
        match want.stage {
            Stage::Held => {
                let id = Some(want.id.clone());
                self.emit(PlaybackEvent::Seeked { id, at: position });
            }
            // the track starts where `at` says once Soloist reports it
            Stage::Asked { .. } => {}
            Stage::Started { .. } => {
                if self.ready {
                    let plays = want.playing;
                    self.goal = position;
                    self.tally.seek(now);
                    self.seeking = true;
                    self.unsure = false;
                    self.hush.restart();
                    self.seek_remote(position);
                    if self.probe.is_some() && plays {
                        self.resume(None, now);
                    } else if self.frozen() && plays {
                        self.command(Sent::Other, json!({"command": "play"}));
                    }
                }
            }
        }
    }

    /// Sends the wanted track to Soloist, or leaves it held until Soloist is ready. A track the
    /// queue plays inside its collection starts there through Connect, any other by its uri. In a
    /// Jam the start is all Sonora has a say in, so the track is let go of once it is sent.
    fn ask(&mut self) {
        let Some(want) = &mut self.want else {
            return;
        };
        let (id, at) = (want.id.clone(), want.at);
        if self.ready {
            let track = id
                .provider()
                .map(|track| QueuedTrack::new(track.to_owned(), false));
            let uri = want.uri.clone();
            let (route, context, upcoming) = match (&want.within, &track) {
                (Some(context), Some(_)) if !self.stops.contains(&Route::Collection) => {
                    (Route::Collection, Some(context.clone()), Vec::new())
                }
                (None, Some(_))
                    if !want.lineup.upcoming.is_empty() && !self.stops.contains(&Route::List) =>
                {
                    (
                        Route::List,
                        None,
                        want.lineup
                            .upcoming
                            .iter()
                            .map(|track| QueuedTrack::new(track.id.clone(), false))
                            .collect(),
                    )
                }
                _ => (Route::Uri, None, Vec::new()),
            };
            let connect = route != Route::Uri;
            want.ask(route);
            self.begin();
            if connect && let Some(track) = track {
                log::debug!(
                    "soloist: starting {uri} in {context:?} with {} upcoming",
                    upcoming.len()
                );
                let preserve_queue = !upcoming.is_empty();
                let state = Snapshot {
                    context,
                    track: Some(track),
                    upcoming,
                    position: at,
                    playing: true,
                    shuffle: Some(Shuffle::Off),
                    repeat: Some(self.repeat),
                    ..Default::default()
                };
                self.write = Some((
                    self.serial,
                    Write::Start(Start {
                        state: Arc::new(state),
                        preserve_queue,
                        restart: true,
                    }),
                ));
            } else {
                self.command(Sent::Start, json!({"command": "play", "uri": uri}));
            }
            if self.jam
                && let Some(want) = &mut self.want
            {
                want.hold();
            }
        }
        self.eager = !self.ready;
        self.emit(PlaybackEvent::Loading { id: Some(id), at });
    }

    /// Soloist or Spotify took the request for the wanted track, so the next track Soloist
    /// reports is it. One reported in the meantime is taken now.
    fn answered(&mut self) {
        let Some(Want {
            stage:
                Stage::Asked {
                    answered,
                    stopped,
                    route,
                },
            ..
        }) = &mut self.want
        else {
            return;
        };
        *answered = true;
        if *stopped {
            return self.stalled();
        }
        if !matches!(route, Route::Jump { .. })
            && self.fresh
            && let Some(heard) = self.heard.clone()
        {
            self.start(heard);
        }
    }

    /// Forgets what Soloist reported about the track before the one just asked for.
    fn begin(&mut self) {
        self.tally.start(self.now());
        self.turned_down = false;
        self.look_afresh();
        self.forget_queue();
        self.asked_at = Some(self.now());
        self.fresh = false;
        self.overheard = false;
    }

    /// Starts fresh when playback changes, invalidating Connect writes for the outgoing track.
    fn forget_queue(&mut self) {
        self.queue = None;
        self.suggested.clear();
        self.bindings.clear();
        self.reading = false;
        self.suspect = None;
        self.requeued = None;
        self.write = None;
        self.serial += 1;
    }

    /// Asks Soloist for the wanted track by its uri, in place of a Connect start that Spotify
    /// turned down or that played nothing. Soloist's next songs are put in Sonora's order once it
    /// plays, unless a reorder of this song was already refused, since retrying it would restart
    /// the song over and over while Connect stays down.
    fn by_uri(&mut self) {
        let Some(want) = self
            .want
            .as_mut()
            .filter(|want| matches!(want.stage, Stage::Asked { .. }))
        else {
            return;
        };
        want.within = None;
        want.ask(Route::Uri);
        let uri = want.uri.clone();
        let tried = self.requeued.take();
        self.begin();
        self.requeued = tried;
        if self.ready {
            self.command(Sent::Start, json!({"command": "play", "uri": uri}));
        }
    }

    /// Soloist stopped while a Connect start of the wanted track was under way, as a build
    /// that cannot play that start does at once. It counts once Spotify took the start.
    fn stopped(&mut self) {
        if !self.active {
            return;
        }
        let Some(Want {
            stage:
                Stage::Asked {
                    answered,
                    route: Route::Collection | Route::List,
                    stopped,
                },
            ..
        }) = &mut self.want
        else {
            return;
        };
        *stopped = true;
        if *answered {
            self.stalled();
        }
    }

    /// A Connect start Spotify took ended with Soloist stopped. The song is asked for by its uri,
    /// starts of that kind go by uri for the rest of the connection, and the caller learns of it
    /// through `stalled`.
    fn stalled(&mut self) {
        let Some(Want {
            stage: Stage::Asked { route, .. },
            ..
        }) = &self.want
        else {
            return;
        };
        let route = route.clone();
        log::warn!(
            "soloist: stopped as soon as spotify started the song ({route:?}), asking by its uri"
        );
        if !self.stops.contains(&route) {
            self.stops.push(route);
        }
        self.stalled = true;
        self.by_uri();
    }

    /// The request for the wanted track was refused, so the track cannot play.
    fn refused(&mut self) {
        if let Some(want) = self
            .want
            .take_if(|want| matches!(want.stage, Stage::Asked { .. }))
        {
            self.emit(PlaybackEvent::Unavailable {
                id: Some(want.id),
                cause: Unplayable::Failed,
            });
        }
    }

    fn signed_in(&mut self, signed_in: bool) {
        if !signed_in {
            let was = self.ready;
            self.lost();
            if was {
                log::warn!("soloist: signed out");
            }
            return;
        }
        if self.ready {
            return;
        }
        self.ready = true;
        self.show_options();
        self.show_volume();
        if self.want.as_ref().is_some_and(|want| want.playing) {
            self.ask();
        }
    }

    fn context_of(&mut self, context: &Value) {
        if let Some(uri) = context["uri"].as_str() {
            // another app started something new, which is no edit of the queue
            if self.context.as_deref() != Some(uri) {
                self.suspect = None;
            }
            self.context = Some(uri.to_owned());
        }
    }

    /// Reads a song Soloist reports. `changed` marks a report that Soloist moved to it, rather
    /// than a snapshot repeating it.
    fn track(&mut self, item: &Value, uid: Option<&str>, changed: bool) {
        let Some(mut heard) = Heard::read(item, uid, self.context.clone()) else {
            return;
        };
        // the last position report belongs to the song before, so the new one reads as unknown
        // until Soloist reports where it is
        let moved = self.heard.as_ref().is_some_and(|before| {
            before.uri != heard.uri
                || changed
                    && before
                        .uid
                        .as_ref()
                        .zip(heard.uid.as_ref())
                        .is_some_and(|(a, b)| a != b)
        });
        let before = self.heard_at();
        let changed_context = self
            .heard
            .as_ref()
            .and_then(|before| before.context.as_ref())
            .zip(heard.context.as_ref())
            .is_some_and(|(before, now)| before != now);
        if moved {
            self.probe = None;
            self.anchor = None;
            self.suspect = None;
        } else if heard.uid.is_none() {
            heard.uid = self.heard.as_ref().and_then(|before| before.uid.clone());
        }
        self.heard = Some(heard.clone());
        self.fresh |= changed;
        let Some(want) = &self.want else {
            // Sonora plays nothing of its own, so a song another app starts is taken over
            if changed && self.active && self.drift.is_none() && self.status != Status::Paused {
                self.hand(heard);
            }
            return;
        };
        match &want.stage {
            Stage::Held => {
                if changed && self.active {
                    self.hand(heard);
                }
            }
            Stage::Asked {
                route: Route::Jump { uid, unique_uri },
                ..
            } => {
                let target = heard.uid.as_ref().map_or(*unique_uri, |heard| heard == uid);
                if heard.uri == want.uri && target {
                    self.start(heard);
                }
            }
            Stage::Asked { answered, .. } if heard.uri == want.uri || *answered => {
                self.start(heard)
            }
            Stage::Asked { .. } => {}
            Stage::Started { uri: ours } if *ours == heard.uri && !moved => {}
            Stage::Started { .. } => self.moved_on(heard, before, changed_context),
        }
    }

    /// Follows Soloist from the started song to `heard`, another one. `before` is where the
    /// started song was last heard, and `changed_context` says Soloist plays from another album,
    /// playlist or list of songs now.
    fn moved_on(&mut self, heard: Heard, before: Option<Duration>, changed_context: bool) {
        let Some(want) = self.want.as_ref().filter(|want| want.started()) else {
            return;
        };
        let selected = (!changed_context && heard.context.is_some())
            .then(|| self.selected_occurrence(want, &heard))
            .flatten();
        let next = want.lineup.upcoming.first();
        // another occurrence of the next song than the one bound to it is not what plays next
        let follows = self.follows(want, &heard.uri)
            && selected
                .as_ref()
                .is_none_or(|uid| next.is_some_and(|next| next.uid == *uid))
            && heard.uid.as_ref().is_none_or(|uid| {
                next.and_then(|next| self.bindings.get(&next.uid))
                    .is_none_or(|bound| bound == uid)
            });
        let own_next =
            self.suggested.contains(&heard.uri) || !changed_context && self.lines_up_next(&heard);
        let crosses = own_next && next.is_none() && want.lineup.cut;
        let slack = if want.playing && (follows && !changed_context || crosses) {
            SEGUE_SLACK + self.overlap()
        } else if want.playing && own_next {
            END_SLACK + self.overlap()
        } else if want.playing && self.suggested.is_empty() && next.is_none() && selected.is_none()
        {
            END_SLACK + self.transition.fade().unwrap_or_default()
        } else {
            END_SLACK
        };
        let near_end = before.is_some_and(|at| want.near_end(at, slack));
        let command = match (near_end, follows, selected.as_ref()) {
            (true, true, _) => None,
            (true, false, _) => {
                self.command(Sent::Other, json!({"command": "pause"}));
                return self.ended();
            }
            (false, true, _) if !changed_context => Some(Command::Next),
            (false, _, Some(uid)) => Some(Command::SelectQueue(uid.clone())),
            (false, _, None) if crosses => Some(Command::Next),
            _ => return self.hand(heard),
        };
        self.drift = Some(Drift {
            uri: heard.uri,
            selected,
            duration: heard.duration,
            until: self.now() + SEGUE_GRACE,
        });
        if let Some(command) = command {
            self.forget_queue();
            self.want = None;
            self.seeking = false;
            self.emit(PlaybackEvent::Commanded(command));
        } else {
            self.ended();
        }
    }

    /// Maps a same-context Spotify jump to the existing Sonora occurrence.
    fn selected_occurrence(&self, want: &Want, heard: &Heard) -> Option<String> {
        let id = heard.uri.strip_prefix(TRACK_PREFIX)?;
        if let Some(uid) = &heard.uid
            && let Some((local, _, _)) = self
                .mapped_queue(want)
                .find(|(local, entry, _)| local.id == id && entry.uid.as_ref() == Some(uid))
            && !local.uid.is_empty()
        {
            return Some(local.uid.clone());
        }
        // a report naming another occurrence than the one bound to the local song is no match
        want.unique_occurrence(id)
            .filter(|local| !local.uid.is_empty())
            .filter(|local| {
                heard.uid.as_ref().is_none_or(|uid| {
                    self.bindings
                        .get(&local.uid)
                        .is_none_or(|bound| bound == uid)
                })
            })
            .map(|local| local.uid.clone())
    }

    /// Pairs occurrences outward from the current song while both orders agree.
    fn mapped_queue<'a>(
        &'a self,
        want: &'a Want,
    ) -> impl Iterator<Item = (&'a QueuedTrack, &'a Queued, bool)> {
        matched(want.lineup.upcoming.iter(), self.queue.iter().flatten())
            .map(|(local, entry)| (local, entry, true))
            .chain(
                matched(want.lineup.previous.iter().rev(), self.played.iter())
                    .map(|(local, entry)| (local, entry, false)),
            )
            .filter(|(local, entry, _)| {
                self.bindings
                    .get(&local.uid)
                    .is_some_and(|uid| entry.uid.as_ref() == Some(uid))
            })
    }

    /// Takes the song Soloist reported as the wanted track.
    fn start(&mut self, heard: Heard) {
        let Some(want) = &mut self.want else {
            return;
        };
        // a jump to the song that already plays, sent or not, has nothing left to do
        if want.jumping() {
            self.write = None;
            self.serial += 1;
        }
        want.stage = Stage::Started { uri: heard.uri };
        want.duration = heard.duration;
        let (id, at, playing) = (Some(want.id.clone()), want.at, want.playing);
        if let Some(duration) = heard.duration {
            self.emit(PlaybackEvent::Length {
                id: id.clone(),
                duration,
            });
        }
        self.goal = at;
        if at >= START_SEEK {
            self.seek_remote(at);
        }
        self.read();
        match playing {
            true if self.status == Status::Playing => {
                self.emit(PlaybackEvent::Playing { id, at });
            }
            true => {}
            false => self.command(Sent::Other, json!({"command": "pause"})),
        }
    }

    /// Hands Sonora the song another app started on Soloist, with the album or playlist it plays
    /// from, so Sonora's queue takes it over. It plays on meanwhile and is kept once the queue
    /// loads it.
    fn hand(&mut self, heard: Heard) {
        let Some(track) = heard.uri.strip_prefix(TRACK_PREFIX) else {
            // an episode or an ad has no place in Sonora's queue
            self.interrupt();
            return self.ended();
        };
        log::debug!("soloist: another app started {}", heard.uri);
        let context = self
            .context
            .as_deref()
            .and_then(|uri| self.bridge.collection(uri));
        let state = Snapshot {
            context,
            track: Some(QueuedTrack::new(track.to_owned(), false)),
            position: self.heard_at().unwrap_or_default(),
            playing: matches!(self.status, Status::Playing | Status::Buffering),
            stamp: Some(SystemTime::now()),
            ..Default::default()
        };
        self.seeking = false;
        self.want = None;
        self.drift = Some(Drift {
            uri: heard.uri,
            selected: None,
            duration: heard.duration,
            until: self.now() + HANDOVER_GRACE,
        });
        self.emit(PlaybackEvent::Commanded(Command::Start(Start {
            state: Arc::new(state),
            restart: true,
            ..Default::default()
        })));
    }

    fn status(&mut self, status: &Value) {
        let Some(status) = Status::of(status) else {
            return;
        };
        let clock = self.heard_at();
        let before = std::mem::replace(&mut self.status, status);
        if before == status {
            return;
        }
        self.look_again();
        self.wait_afresh();
        if self.probe.is_some() && self.probed(status, clock) {
            return;
        }
        if before == Status::Paused || status != Status::Buffering && before != Status::Buffering {
            self.halted = false;
        }
        if status == Status::Idle {
            self.stopped();
        }
        // another app started or resumed a song on Soloist while Sonora plays nothing of its own
        if self.want.is_none()
            && status == Status::Playing
            && self.active
            && self.drift.is_none()
            && let Some(heard) = self.heard.clone()
        {
            return self.hand(heard);
        }
        let heard = self.heard_at();
        let Some(want) = self.want.as_mut().filter(|want| want.started()) else {
            return;
        };
        let at = heard.unwrap_or(want.at);
        let id = Some(want.id.clone());
        match status {
            Status::Playing if self.halted => {}
            Status::Playing => {
                want.playing = true;
                self.emit(PlaybackEvent::Playing { id, at });
            }
            Status::Paused if want.playing && want.near_end(at, END_SLACK) => self.ended(),
            Status::Paused => {
                want.playing = false;
                self.emit(PlaybackEvent::Paused { id, at });
            }
            Status::Idle if want.playing => self.ended(),
            Status::Idle | Status::Buffering => {}
        }
    }

    fn position(&mut self, position: &Value) {
        if self.probe.is_some() && !self.seeking {
            return;
        }
        let before = self.heard_at();
        let Some(at) = self.anchor_at(position) else {
            return;
        };
        let raw = Duration::from_millis(position["position_ms"].as_u64().unwrap_or_default());
        let word = Word::Socket {
            position: raw,
            stamp: position["timestamp_ms"].as_u64(),
        };
        let now = self.now();
        if self.hear(word, now) {
            self.seeking = false;
            return self.resumed(at, now);
        }
        if self.halted {
            self.seeking = false;
            self.anchor = Some(Anchor {
                position: raw,
                at: now,
                speed: 0.0,
            });
            if let Some(want) = &mut self.want {
                want.at = raw;
            }
            return;
        }
        let seeking = std::mem::take(&mut self.seeking);
        let overlap = self.overlap();
        let Some(want) = self.want.as_mut().filter(|want| want.started()) else {
            return;
        };
        // a repeating Soloist starts the song or its single-song context over by itself, which
        // ends it for Sonora's queue, and it plays on if the queue picks the same song again
        let alone = self.repeat == Repeat::One || want.lineup.upcoming.is_empty();
        let slack = match alone {
            true => END_SLACK + overlap,
            false => END_SLACK,
        };
        let wrapped = !seeking
            && want.playing
            && self.repeat != Repeat::Off
            && at < END_SLACK
            && before.is_some_and(|before| want.near_end(before, slack));
        if wrapped && let Stage::Started { uri } = &want.stage {
            self.drift = Some(Drift {
                uri: uri.clone(),
                selected: None,
                duration: want.duration,
                until: self.now() + SEGUE_GRACE,
            });
            return self.ended();
        }
        want.at = at;
        let id = Some(want.id.clone());
        match seeking {
            true => self.emit(PlaybackEvent::Seeked { id, at }),
            false => {
                let at = self.behind(at);
                self.emit(PlaybackEvent::Position { id, at });
            }
        }
    }

    /// Takes Soloist's position report as the anchor the position between reports is reckoned
    /// from, and answers where it puts the song now.
    fn anchor_at(&mut self, position: &Value) -> Option<Duration> {
        let millis = position["position_ms"].as_u64()?;
        let speed = position["speed"].as_f64().unwrap_or(1.0);
        let mut at = Duration::from_millis(millis);
        // carry the report forward to now when its timestamp reads as this machine's Unix time
        if let Some(stamp) = position["timestamp_ms"].as_u64() {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default();
            let since = now.saturating_sub(Duration::from_millis(stamp));
            if since < CLOCK_TRUST {
                at += since.mul_f64(speed.max(0.0));
            }
        }
        self.anchor = Some(Anchor {
            position: at,
            at: self.now(),
            speed,
        });
        Some(at)
    }

    /// Reads how Soloist shuffles and repeats. A change Sonora did not ask for came from another
    /// app, and Sonora's queue takes it over. Soloist never shuffles itself, since Sonora hands it
    /// the queue in Sonora's own order, so shuffle switched on there switches Sonora's on and goes
    /// back off on Soloist.
    fn options(&mut self, options: &Value) {
        let Some(options) = Options::read(options) else {
            return;
        };
        self.options = Some(options);
        let Options { shuffle, repeat } = options;
        let arranging = self.sent.contains(&Sent::Option);
        if !self.ready || arranging {
            return;
        }
        if shuffle {
            log::debug!("soloist: another app switched shuffle on");
            self.emit(PlaybackEvent::Commanded(Command::Shuffle(Shuffle::On)));
        }
        if repeat != self.repeat {
            log::debug!("soloist: another app switched repeat to {repeat:?}");
            self.repeat = repeat;
            self.emit(PlaybackEvent::Commanded(Command::Repeat(repeat)));
        }
        self.show_options();
    }

    /// Has Soloist repeat as Sonora's queue does, so the other apps show it, and keeps its own
    /// shuffle off. Repeat takes two commands, sent in the order Spotify documents.
    fn show_options(&mut self) {
        let shown = Options {
            shuffle: false,
            repeat: self.repeat,
        };
        if !self.ready || self.jam || self.options == Some(shown) {
            return;
        }
        let Options { shuffle, repeat } = shown;
        let option = |command: &str, enabled: bool| json!({"command": command, "enabled": enabled});
        if self
            .options
            .is_none_or(|options| options.shuffle != shuffle)
        {
            self.command(Sent::Option, option("set_shuffle", shuffle));
        }
        if self.options.is_none_or(|options| options.repeat != repeat) {
            let (disable, other) = match repeat {
                Repeat::Off | Repeat::All => ("set_repeat_track", "set_repeat_context"),
                Repeat::One => ("set_repeat_context", "set_repeat_track"),
            };
            self.command(Sent::Option, option(disable, false));
            self.command(Sent::Option, option(other, repeat != Repeat::Off));
        }
        self.options = Some(shown);
    }

    /// Uses full queue reads and waits for a second observation before adopting a remote edit.
    fn queued(&mut self, previous: &Value, upcoming: &Value) {
        let Some(upcoming) = upcoming.as_array() else {
            return;
        };
        if !std::mem::take(&mut self.reading) {
            return self.read();
        }
        self.played = entries(previous.as_array().map_or(&[], Vec::as_slice))
            .filter(|entry| entry.id().is_some())
            .collect();
        let (suggested, next): (Vec<_>, Vec<_>) =
            entries(upcoming).partition(|entry| entry.source == Source::Autoplay);
        self.suggested = suggested.into_iter().map(|entry| entry.uri).collect();
        let under = self.heard.as_ref().map(|heard| heard.uri.clone());
        let same = under == self.queue_under;
        let listed: Vec<String> = next.iter().map(|entry| entry.uri.clone()).collect();
        let edited = same
            && self
                .queue
                .as_ref()
                .is_some_and(|before| self.edited(before, &next));
        let loose = self.loose();
        if let Some(want) = self.want.as_mut().filter(|want| want.started()) {
            bind(
                &mut self.bindings,
                loose,
                matched(want.lineup.upcoming.iter(), next.iter()).chain(matched(
                    want.lineup.previous.iter().rev(),
                    self.played.iter(),
                )),
            );
            want.settled |= lined_up(want, &next, self.repeat, &self.bindings);
        }
        // bound ids, taken after this read bound its own, tell apart two orders of the same
        // copies of a song, and the manual queue mark two edits of the same songs
        let by_hand = |entry: &Queued| !loose && entry.by_hand();
        let order: Vec<String> = next
            .iter()
            .map(|entry| {
                let mark = if by_hand(entry) { " queued" } else { "" };
                match &entry.uid {
                    Some(uid) if self.bindings.values().any(|bound| bound == uid) => {
                        format!("{} {uid}{mark}", entry.uri)
                    }
                    _ => format!("{}{mark}", entry.uri),
                }
            })
            .collect();
        let suspect = self
            .suspect
            .take()
            .filter(|(suspect, _)| same && *suspect == order);
        if self.reordered.as_ref() == Some(&listed) {
            self.reordered = None;
        }
        self.queue = Some(next);
        self.queue_under = under;
        match suspect {
            Some((_, since)) if self.since(since) >= EDIT_SETTLE => self.adopt(),
            // a later tick reads it again
            Some(suspect) => self.suspect = Some(suspect),
            None if edited => self.suspect = Some((order, self.now())),
            None => self.requeue(),
        }
    }

    /// Checks whether a change while the same track plays is an edit from another app.
    fn edited(&self, before: &[Queued], next: &[Queued]) -> bool {
        let Some(want) = self
            .want
            .as_ref()
            .filter(|want| want.started() && want.settled)
        else {
            return false;
        };
        let loose = self.loose();
        let by_hand = |entry: &Queued| !loose && entry.by_hand();
        let bound = |entry: &Queued| {
            entry
                .uid
                .as_ref()
                .is_some_and(|uid| self.bindings.values().any(|bound| bound == uid))
        };
        // two copies of a song that trade places keep their uris, so their bound ids tell
        let same = before.iter().zip(next).all(|(a, b)| {
            a.uri == b.uri && by_hand(a) == by_hand(b) && (a.uid == b.uid || !bound(a) && !bound(b))
        });
        // A repeating collection adds only its own songs at the end.
        let tail = |count| {
            next.get(count..).is_some_and(|extra| {
                extra
                    .iter()
                    .all(|entry| loose || entry.source == Source::Context)
            })
        };
        let repeated = same && next.len() > before.len() && tail(before.len());
        let ours = !want.lineup.upcoming.is_empty()
            && tail(want.lineup.upcoming.len())
            && next
                .iter()
                .zip(&want.lineup.upcoming)
                .all(|(entry, track)| {
                    entry.id() == Some(&track.id)
                        && by_hand(entry) == (!loose && track.queued)
                        && self.bindings.get(&track.uid).is_none_or(|uid| {
                            entry.uid.as_ref() == Some(uid)
                                || !next.iter().any(|entry| entry.uid.as_ref() == Some(uid))
                        })
                });
        let late = self
            .reordered
            .as_ref()
            .is_some_and(|sent| next.iter().map(|entry| &entry.uri).eq(sent));
        !(same && next.len() == before.len() || repeated || ours || late)
    }

    /// Hands Sonora's queue the order another app gave Soloist's, each song as the entry Sonora's
    /// queue already has for it, and stops pushing Sonora's order back until the queue took it.
    fn adopt(&mut self) {
        let (Some(want), Some(next)) = (&self.want, &self.queue) else {
            return;
        };
        let loose = self.loose();
        let mut held = want.lineup.upcoming.clone();
        let mut upcoming = Vec::new();
        for entry in next {
            let Some(id) = entry.id() else {
                continue;
            };
            let queued = entry.by_hand();
            // A manual entry needs a manual match unless Soloist marks every song as queued.
            let kept = held
                .iter()
                .position(|track| {
                    track.id == id
                        && entry
                            .uid
                            .as_ref()
                            .is_some_and(|uid| self.bindings.get(&track.uid) == Some(uid))
                })
                .or_else(|| {
                    held.iter()
                        .position(|track| track.id == id && track.queued == queued)
                })
                .or_else(|| {
                    (!queued || loose)
                        .then(|| held.iter().position(|track| track.id == id))
                        .flatten()
                });
            match kept {
                Some(at) => upcoming.push(held.remove(at)),
                None if queued => upcoming.push(QueuedTrack::new(id.to_owned(), true)),
                // The remainder belongs to Soloist's collection or repeat tail.
                None => break,
            }
        }
        log::debug!(
            "soloist: another app reordered the next {} songs",
            upcoming.len()
        );
        // a correction of the order before is moot, and its failure must not restart the song
        self.write = None;
        self.serial += 1;
        self.requeued = Some(true);
        self.emit(PlaybackEvent::Commanded(Command::SetQueue { upcoming }));
    }

    /// Whether Soloist started by URI and marks every upcoming song as queued by hand.
    fn loose(&self) -> bool {
        self.context
            .as_deref()
            .is_none_or(|uri| uri.is_empty() || uri.starts_with(TRACK_PREFIX))
    }

    /// Asks Soloist for its whole queue, unless a read is under way or Soloist plays nothing of
    /// Sonora's. A query answers with its report alone, without a command result.
    fn read(&mut self) {
        if self.reading || !self.ready || !self.active || self.want.is_none() {
            return;
        }
        self.reading = true;
        self.outbox
            .push(json!({"type": "command", "command": "get_queue", "limit": 0}));
    }

    /// Puts Soloist's next songs in Sonora's order when they differ, keeping the entries
    /// Soloist has for them.
    fn requeue(&mut self) {
        let Some(queue) = &self.queue else {
            return self.read();
        };
        if self.queue_under.as_deref() != self.heard.as_ref().map(|heard| heard.uri.as_str()) {
            return self.read();
        }
        let Some(want) = self.want.as_ref().filter(|want| want.started()) else {
            return;
        };
        let margin = REQUEUE_MARGIN + self.transition.fade().unwrap_or_default();
        if !self.ready
            || !self.active
            || self.drift.is_some()
            || self.reading
            || self.suspect.is_some()
            || self.halted
            || self.probe.is_some()
            || self.hurried(self.now())
            || !matches!(self.status, Status::Playing | Status::Paused)
            || self.heard_at().is_none_or(|at| want.near_end(at, margin))
        {
            return;
        }
        let upcoming = !lined_up(want, queue, self.repeat, &self.bindings);
        let played = &self.played;
        let past = &want.lineup.previous;
        let history = !past.is_empty()
            && (played.len().min(RECENT_QUEUE_LIMIT) != past.len().min(RECENT_QUEUE_LIMIT)
                || matched(past.iter().rev(), played.iter()).count() != past.len());
        if !upcoming && (!history || queue.len() > UPCOMING_QUEUE_LIMIT)
            || self.requeued == Some(true)
            || self.requeued == Some(false) && !upcoming
        {
            return;
        }

        let mut previous = if history {
            rebind(
                past.iter().rev(),
                played.iter().collect(),
                true,
                &self.bindings,
            )
        } else {
            played.iter().take(RECENT_QUEUE_LIMIT).cloned().collect()
        };
        previous.reverse();
        let mut next = if upcoming {
            rebind(
                want.lineup.upcoming.iter(),
                queue.iter().collect(),
                self.loose(),
                &self.bindings,
            )
        } else {
            queue.to_vec()
        };
        next.truncate(UPCOMING_QUEUE_LIMIT);
        log::debug!(
            "soloist: publishing {} previous and {} upcoming tracks",
            previous.len(),
            next.len()
        );
        self.reordered = Some(next.iter().map(|entry| entry.uri.clone()).collect());
        self.requeued = Some(upcoming);
        self.serial += 1;
        self.write = Some((self.serial, Write::Queue { previous, next }));
    }

    /// A refused reorder starts the song again where it is, with the new order behind it.
    fn requeued(&mut self, result: anyhow::Result<()>) {
        let Err(error) = result else {
            return;
        };
        log::warn!("soloist: cannot synchronize the queue: {error:#}");
        if self.requeued != Some(true) || self.turned_down {
            return;
        }
        let heard = self.heard_at();
        let Some(want) = self.want.as_mut().filter(|want| want.started()) else {
            return;
        };
        if let Some(heard) = heard {
            want.at = heard;
        }
        want.stage = Stage::Held;
        want.within = None;
        if want.playing {
            // a start forgets the reorder, which would be tried and refused again after it
            let tried = self.requeued.take();
            self.ask();
            self.requeued = tried;
        }
    }

    /// Whether Sonora's queue plays `uri` after `want`. Only the first song lined up counts, since
    /// a queue that starts over or repeats the song picks it in Sonora alone.
    fn follows(&self, want: &Want, uri: &str) -> bool {
        self.repeat != Repeat::One
            && want
                .lineup
                .upcoming
                .first()
                .is_some_and(|next| uri.strip_prefix(TRACK_PREFIX) == Some(next.id.as_str()))
    }

    /// Hands the wanted track back as played out, so Sonora's queue picks the next one.
    fn ended(&mut self) {
        self.seeking = false;
        if let Some(want) = self.want.take() {
            self.emit(PlaybackEvent::Ended { id: Some(want.id) });
        }
    }

    /// Where Soloist is now, reckoned from its last report.
    fn heard_at(&self) -> Option<Duration> {
        let anchor = self.anchor?;
        let speed = match self.status {
            Status::Playing => anchor.speed.max(0.0),
            _ => 0.0,
        };
        Some(anchor.position + self.since(anchor.at).mul_f64(speed))
    }

    fn seek_remote(&mut self, at: Duration) {
        self.look_again();
        self.wait_afresh();
        self.command(
            Sent::Other,
            json!({"command": "seek", "position_ms": at.as_millis() as u64}),
        );
    }

    fn expect_volume(&self, volume: u8) {
        if let Some(takeover) = &self.takeover {
            takeover.set_gain(gain(volume));
        }
    }

    fn show_volume(&mut self) {
        self.faint &= self.volume == 0;
        self.expect_volume(self.volume);
        self.command(
            Sent::Other,
            json!({"command": "set_volume", "volume": self.volume}),
        );
    }

    fn command(&mut self, kind: Sent, mut command: Value) {
        command["type"] = json!("command");
        log::debug!("soloist: asking {command}");
        self.sent.push_back(kind);
        self.outbox.push(command);
    }

    fn emit(&self, event: PlaybackEvent) {
        self.events.send(event).ok();
    }
}

/// Keeps each reported UID at most once, matching occurrences in the supplied playback order.
fn rebind<'a>(
    tracks: impl Iterator<Item = &'a QueuedTrack>,
    mut listed: Vec<&Queued>,
    loose: bool,
    bindings: &HashMap<String, String>,
) -> Vec<Queued> {
    tracks
        .map(|track| {
            let uri = format!("{TRACK_PREFIX}{}", track.id);
            let expected = bindings.get(&track.uid);
            let fits = |entry: &Queued| loose || track.queued || !entry.by_hand();
            listed
                .iter()
                .position(|entry| {
                    entry.uri == uri
                        && fits(entry)
                        && expected.is_some_and(|uid| entry.uid.as_ref() == Some(uid))
                })
                .or_else(|| {
                    listed.iter().position(|entry| {
                        entry.uri == uri
                            && fits(entry)
                            && entry
                                .uid
                                .as_ref()
                                .is_none_or(|uid| !bindings.values().any(|bound| bound == uid))
                    })
                })
                .map_or_else(
                    || Queued {
                        uri: uri.clone(),
                        uid: None,
                        source: Source::Context,
                    },
                    |at| listed.remove(at).clone(),
                )
        })
        .collect()
}

/// Checks the queue order, allowing the tail of a longer or repeating collection.
fn lined_up(
    want: &Want,
    next: &[Queued],
    repeat: Repeat,
    bindings: &HashMap<String, String>,
) -> bool {
    let count = want.lineup.upcoming.len();
    let allow_tail = want.within.is_some() || repeat == Repeat::All;
    next.get(..count).is_some_and(|prefix| {
        (allow_tail || next.len() == count)
            && prefix
                .iter()
                .zip(&want.lineup.upcoming)
                .all(|(entry, track)| {
                    entry.id() == Some(&track.id)
                        && bindings.get(&track.uid).is_none_or(|uid| {
                            entry.uid.as_ref() == Some(uid)
                                || !next.iter().any(|entry| entry.uid.as_ref() == Some(uid))
                        })
                })
    })
}

/// Remembers the first pairing of each occurrence until the sounding track changes. Unless
/// `loose`, a song Sonora plays from its collection is never bound to a copy queued by hand.
fn bind<'a>(
    bindings: &mut HashMap<String, String>,
    loose: bool,
    pairs: impl Iterator<Item = (&'a QueuedTrack, &'a Queued)>,
) {
    for (local, entry) in pairs {
        if let Some(uid) = &entry.uid
            && !local.uid.is_empty()
            && (loose || local.queued || !entry.by_hand())
            && !bindings.contains_key(&local.uid)
            && !bindings.values().any(|bound| bound == uid)
        {
            bindings.insert(local.uid.clone(), uid.clone());
        }
    }
}

/// Binds Sonora and Spotify entries up to the first difference in order.
fn matched<'a>(
    local: impl Iterator<Item = &'a QueuedTrack>,
    remote: impl Iterator<Item = &'a Queued>,
) -> impl Iterator<Item = (&'a QueuedTrack, &'a Queued)> {
    local
        .zip(remote)
        .take_while(|(local, entry)| entry.id() == Some(&local.id))
}

/// Reads the entries of a queue report.
fn entries(list: &[Value]) -> impl Iterator<Item = Queued> + '_ {
    list.iter().filter_map(|entry| {
        let uri = entry["item"]["uri"].as_str()?;
        let uid = entry["uid"]
            .as_str()
            .filter(|uid| !uid.is_empty() && *uid != uri);
        let source = match entry["source"].as_str() {
            Some("context") => Source::Context,
            Some("queue") => Source::Queue,
            Some("autoplay") => Source::Autoplay,
            _ => Source::Other,
        };
        Some(Queued {
            uid: uid.map(str::to_owned),
            uri: uri.to_owned(),
            source,
        })
    })
}

impl Heard {
    /// Reads the track and duration from a Soloist playback report.
    fn read(item: &Value, uid: Option<&str>, context: Option<String>) -> Option<Self> {
        let uri = item["uri"]
            .as_str()
            .filter(|uri| !uri.is_empty())?
            .to_owned();
        let duration = item["decorations"]["playback"]["duration_ms"]
            .as_u64()
            .map(Duration::from_millis);
        let uid = uid
            .or_else(|| item["uid"].as_str())
            .filter(|uid| !uid.is_empty() && *uid != uri)
            .map(str::to_owned);
        Some(Self {
            uri,
            uid,
            context,
            duration,
        })
    }
}

impl Want {
    /// Finds a song only when it has one occurrence in the local queue window.
    fn unique_occurrence(&self, id: &str) -> Option<&QueuedTrack> {
        let mut matches = self
            .lineup
            .previous
            .iter()
            .chain(&self.lineup.upcoming)
            .filter(|entry| entry.id == id);
        matches.next().filter(|_| matches.next().is_none())
    }

    fn jumping(&self) -> bool {
        matches!(
            self.stage,
            Stage::Asked {
                route: Route::Jump { .. },
                ..
            }
        )
    }

    fn ask(&mut self, route: Route) {
        self.stage = Stage::Asked {
            answered: false,
            route,
            stopped: false,
        };
        self.settled = false;
    }

    /// Keeps the track paused here until it is played again.
    fn hold(&mut self) {
        self.stage = Stage::Held;
        self.playing = false;
    }

    fn started(&self) -> bool {
        matches!(self.stage, Stage::Started { .. })
    }

    fn near_end(&self, at: Duration, slack: Duration) -> bool {
        self.duration
            .is_some_and(|duration| duration.saturating_sub(at) <= slack)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::mpsc::unbounded_channel;

    /// A Connect bridge for replaying local Soloist messages without Spotify.
    struct ReplayBridge;

    impl Bridge for ReplayBridge {
        fn write(&self, _: String, _: Write) -> BoxFuture<'static, anyhow::Result<()>> {
            panic!("replay does not send Connect commands");
        }

        fn collection(&self, _: &str) -> Option<Collection> {
            None
        }

        fn jam(&self) -> watch::Receiver<bool> {
            watch::channel(false).1
        }
    }

    /// What a replayed report made Soloist's desk tell Sonora's queue.
    #[derive(Debug, PartialEq, Eq)]
    enum Outcome {
        Ended,
        Next,
        HandedOver,
    }

    impl Outcome {
        fn of(event: PlaybackEvent) -> Self {
            match event {
                PlaybackEvent::Ended { .. } => Self::Ended,
                PlaybackEvent::Commanded(Command::Next) => Self::Next,
                PlaybackEvent::Commanded(Command::Start(_)) => Self::HandedOver,
                event => panic!("unexpected {event:?}"),
            }
        }
    }

    /// A desk playing `current` inside `playlist` at `position_ms` of its 69 seconds, with
    /// `lineup` after it.
    fn playing(
        current: &str,
        lineup: &[&str],
        position_ms: u64,
    ) -> (Desk, tokio::sync::mpsc::UnboundedReceiver<PlaybackEvent>) {
        let (events, mut received) = unbounded_channel();
        let mut desk = Desk::new(events, Arc::new(ReplayBridge), 50);
        desk.ready = true;
        load(&mut desk, current, lineup);
        report(&mut desk, current, "playlist");
        desk.message(r#"{"type":"playback_changed","status":"playing"}"#);
        desk.message(
            &json!({"type": "position_sync", "position": {"position_ms": position_ms}}).to_string(),
        );
        while received.try_recv().is_ok() {}
        (desk, received)
    }

    fn load(desk: &mut Desk, current: &str, lineup: &[&str]) {
        desk.order(Order::Lineup(QueueWindow {
            upcoming: lineup
                .iter()
                .map(|id| QueuedTrack::new((*id).into(), false))
                .collect(),
            ..QueueWindow::default()
        }));
        desk.order(Order::Load {
            id: TrackId::Provider(current.to_owned()),
            at: Duration::ZERO,
            playing: true,
        });
    }

    fn report(desk: &mut Desk, track: &str, context: &str) {
        report_occurrence(desk, track, context, None);
    }

    /// Reports a track change with the occurrence UID, when Soloist knows it.
    fn report_occurrence(desk: &mut Desk, track: &str, context: &str, uid: Option<&str>) {
        desk.message(
            &json!({"type": "context_changed", "is_active": true, "context": {"uri": context}})
                .to_string(),
        );
        desk.message(
            &json!({
                "type": "track_changed",
                "is_active": true,
                "uid": uid,
                "item": {
                    "uri": format!("spotify:track:{track}"),
                    "decorations": {"playback": {"duration_ms": 69_000}}
                }
            })
            .to_string(),
        );
    }

    /// The last event that tells Sonora's queue to move, skipping reports of where a song is.
    fn outcome(received: &mut tokio::sync::mpsc::UnboundedReceiver<PlaybackEvent>) -> Outcome {
        std::iter::from_fn(|| received.try_recv().ok())
            .filter(|event| {
                matches!(
                    event,
                    PlaybackEvent::Ended { .. } | PlaybackEvent::Commanded(_)
                )
            })
            .map(Outcome::of)
            .last()
            .expect("no event moved the queue")
    }

    fn events(received: &mut tokio::sync::mpsc::UnboundedReceiver<PlaybackEvent>) -> Vec<String> {
        std::iter::from_fn(|| received.try_recv().ok())
            .filter_map(|event| match event {
                PlaybackEvent::Stalled { at, .. } => Some(format!("stalled {}", at.as_secs())),
                PlaybackEvent::Playing { at, .. } => Some(format!("playing {}", at.as_secs())),
                PlaybackEvent::Paused { .. } => Some("paused".to_owned()),
                _ => None,
            })
            .collect()
    }

    fn wait(desk: &mut Desk, now: &mut Instant, secs: u64) {
        for _ in 0..secs * 2 {
            *now += Duration::from_millis(500);
            desk.look(*now);
        }
    }

    fn say(desk: &mut Desk, at: u64, now: Instant) {
        desk.console(
            &format!("playing spotify:track:current [0:{at:02} / 1:09]"),
            now,
        );
    }

    fn settle(desk: &mut Desk, outlet: Option<Outlet>, now: Instant) {
        if let Some(suspicion) = desk.suspicion.take() {
            desk.confirm(suspicion, outlet, Quality::High, now);
        }
    }

    fn standing(
        status: &str,
    ) -> (
        Desk,
        tokio::sync::mpsc::UnboundedReceiver<PlaybackEvent>,
        Instant,
    ) {
        let (mut desk, received) = playing("current", &["next"], 0);
        let mut now = Instant::now();
        say(&mut desk, 0, now);
        wait(&mut desk, &mut now, 10);
        say(&mut desk, 10, now);
        desk.message(&json!({"type": "playback_changed", "status": status}).to_string());
        wait(&mut desk, &mut now, 10);
        say(&mut desk, 10, now);
        wait(&mut desk, &mut now, 10);
        say(&mut desk, 10, now);
        (desk, received, now)
    }

    #[test]
    fn a_song_that_stands_still_is_reported_once_and_again_after_a_seek() {
        let (mut desk, mut received, mut now) = standing("playing");
        wait(&mut desk, &mut now, 1);
        settle(&mut desk, None, now);
        assert_eq!(events(&mut received), ["stalled 10"]);
        desk.outbox.clear();
        for _ in 0..4 {
            wait(&mut desk, &mut now, 10);
            say(&mut desk, 10, now);
            settle(&mut desk, None, now);
        }
        assert!(events(&mut received).is_empty());
        assert!(
            desk.outbox
                .iter()
                .all(|command| command["command"] == "get_state"),
            "the watch asked for more than the state: {:?}",
            desk.outbox
        );

        desk.order(Order::Seek(Duration::from_secs(40)));
        say(&mut desk, 40, now);
        wait(&mut desk, &mut now, 10);
        say(&mut desk, 40, now);
        wait(&mut desk, &mut now, 1);
        settle(&mut desk, None, now);
        assert_eq!(events(&mut received), ["stalled 40"]);
    }

    #[test]
    fn a_stuck_song_that_moves_again_plays_again() {
        let (mut desk, mut received, mut now) = standing("playing");
        wait(&mut desk, &mut now, 1);
        settle(&mut desk, None, now);
        events(&mut received);
        desk.message(r#"{"type":"playback_changed","status":"buffering"}"#);
        desk.message(r#"{"type":"playback_changed","status":"playing"}"#);
        assert!(events(&mut received).is_empty());
        say(&mut desk, 10, now);
        wait(&mut desk, &mut now, 5);
        say(&mut desk, 15, now);
        assert_eq!(events(&mut received), ["playing 15"]);
    }

    #[test]
    fn only_a_song_that_should_sound_is_called_stuck() {
        for status in ["paused", "buffering", "idle"] {
            let (mut desk, _, mut now) = standing(status);
            wait(&mut desk, &mut now, 1);
            assert_eq!(desk.suspicion, None, "{status}");
        }
        let elsewhere: [fn(&mut Desk); 2] = [
            |desk| desk.message(r#"{"type":"device_changed","is_active":false}"#),
            |desk| desk.set_jam(true),
        ];
        for leave in elsewhere {
            let (mut desk, _, mut now) = standing("playing");
            leave(&mut desk);
            wait(&mut desk, &mut now, 1);
            assert_eq!(desk.suspicion, None);
        }
        let (mut desk, mut received, mut now) = standing("playing");
        wait(&mut desk, &mut now, 1);
        let outlet = Outlet {
            open: true,
            sounding: true,
        };
        settle(&mut desk, Some(outlet), now);
        assert!(events(&mut received).is_empty(), "the song was heard");
    }

    #[test]
    fn a_choice_made_during_the_check_wins() {
        let (mut desk, mut received, mut now) = standing("playing");
        wait(&mut desk, &mut now, 1);
        let suspicion = desk.suspicion.take().expect("a stuck song");
        desk.order(Order::Seek(Duration::from_secs(20)));
        desk.confirm(suspicion, None, Quality::High, now);
        assert!(events(&mut received).is_empty());
    }

    #[test]
    fn a_stuck_song_is_logged_without_naming_it() {
        let (mut desk, _, mut now) = standing("playing");
        desk.order(Order::Seek(Duration::from_secs(12)));
        now += Duration::from_secs(3);
        let line = desk.report(Duration::from_secs(21), Duration::from_secs(12), None, now);
        assert!(line.contains("reported 21.0s, really 12.0s"), "{line}");
        assert!(line.contains("silence not measured, Playing"), "{line}");
        assert!(line.contains("1 starts and 1 seeks"), "{line}");
        assert!(!line.contains("current"), "{line}");
    }

    #[test]
    fn an_older_soloist_without_the_question_is_asked_once() {
        let (mut desk, _, mut now) = standing("playing");
        desk.sent.clear();
        assert!(desk.asking);
        desk.message(r#"{"type":"error","message":"unknown command"}"#);
        desk.outbox.clear();
        wait(&mut desk, &mut now, 10);
        assert!(desk.outbox.is_empty());
    }

    #[test]
    fn a_soloist_that_does_not_start_gives_the_song_back() {
        let (events, mut received) = unbounded_channel();
        let mut desk = Desk::new(events, Arc::new(ReplayBridge), 50);
        let ask = |desk: &mut Desk, playing: bool| {
            desk.order(Order::Load {
                id: TrackId::Provider("current".to_owned()),
                at: Duration::ZERO,
                playing,
            });
        };
        ask(&mut desk, false);
        desk.unstartable("denied".to_owned());
        assert!(desk.want.is_some(), "nobody asked it to play");
        assert!(!desk.eager);
        ask(&mut desk, true);
        assert!(desk.eager, "soloist was not asked to start sooner");
        while received.try_recv().is_ok() {}
        desk.unstartable("denied".to_owned());
        assert!(matches!(
            received.try_recv(),
            Ok(PlaybackEvent::Unstartable { error, .. }) if error == "denied"
        ));
        desk.message(r#"{"type":"auth_state","logged_in":true}"#);
        assert!(
            desk.outbox
                .iter()
                .all(|command| command["command"] != "play"),
            "the song started by itself"
        );
        ask(&mut desk, true);
        assert!(!desk.eager);
    }

    #[test]
    fn a_song_connect_refused_is_not_started_twice() {
        let (events, _received) = unbounded_channel();
        let mut desk = Desk::new(events, Arc::new(ReplayBridge), 50);
        desk.ready = true;
        load(&mut desk, "current", &["next", "later"]);
        let refuse = |desk: &mut Desk, reply: fn(anyhow::Result<()>) -> Written| {
            let (serial, _) = desk.take_write().expect("a connect request");
            desk.written((serial, reply(Err(anyhow::anyhow!("502")))));
        };
        refuse(&mut desk, Written::Play);
        desk.message(r#"{"type":"command_result"}"#);
        report(&mut desk, "current", "");
        desk.message(r#"{"type":"playback_changed","status":"playing"}"#);
        desk.message(r#"{"type":"position_sync","position":{"position_ms":3000,"speed":1}}"#);
        desk.tally = Tally::default();
        for _ in 0..2 {
            queue(&mut desk, &[]);
        }
        refuse(&mut desk, Written::Queue);
        assert!(desk.write.is_none(), "the song was started over");
        let plays = desk
            .outbox
            .iter()
            .filter(|command| command["command"] == "play");
        assert_eq!(plays.count(), 1);
    }

    #[test]
    fn songs_skipped_quickly_publish_no_queue() {
        let (mut desk, _) = playing("current", &["next", "later"], 3_000);
        desk.write = None;
        desk.tally.start(Instant::now());
        queue(&mut desk, &[("later", "context"), ("next", "context")]);
        assert!(desk.write.is_none());
        desk.tally = Tally::default();
        desk.tick();
        assert!(matches!(desk.write, Some((_, Write::Queue { .. }))));
    }

    const STEP: Duration = Duration::from_millis(250);

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Mode {
        Playing,
        Pausing(Instant),
        Paused,
        Buffering,
    }

    struct FakePlayer {
        mode: Mode,
        clock: Duration,
        truth: Duration,
        sound_until: Duration,
        quiet: std::ops::Range<u64>,
        muted: bool,
        answers: bool,
    }

    impl FakePlayer {
        fn healthy() -> Self {
            Self {
                mode: Mode::Playing,
                clock: Duration::ZERO,
                truth: Duration::ZERO,
                sound_until: Duration::MAX,
                quiet: 0..0,
                muted: false,
                answers: true,
            }
        }

        fn stuck_after(millis: u64) -> Self {
            Self {
                sound_until: Duration::from_millis(millis),
                ..Self::healthy()
            }
        }

        fn silent_in(quiet: std::ops::Range<u64>) -> Self {
            Self {
                quiet,
                ..Self::healthy()
            }
        }

        fn status(&self) -> &'static str {
            match self.mode {
                Mode::Playing | Mode::Pausing(_) => "playing",
                Mode::Paused => "paused",
                Mode::Buffering => "buffering",
            }
        }

        fn sound(&self) -> Sound {
            match self.mode {
                _ if self.muted => Sound::Muted,
                Mode::Playing
                    if self.truth < self.sound_until
                        && !self.quiet.contains(&self.truth.as_secs()) =>
                {
                    Sound::Heard
                }
                _ => Sound::Silent,
            }
        }
    }

    struct Rig {
        desk: Desk,
        received: tokio::sync::mpsc::UnboundedReceiver<PlaybackEvent>,
        player: FakePlayer,
        begun: Instant,
        now: Instant,
        ear: bool,
        told: Vec<String>,
        told_at: Option<Duration>,
        shown: Duration,
        back: Duration,
        pauses: usize,
    }

    impl Rig {
        fn new(player: FakePlayer) -> Self {
            let (mut desk, received) = playing("current", &["next"], 0);
            let now = Instant::now();
            desk.pretend = Some(now);
            if let Some(want) = &mut desk.want {
                want.duration = Some(Duration::from_secs(172));
            }
            desk.outbox.clear();
            desk.sent.clear();
            let mut rig = Self {
                desk,
                received,
                player,
                begun: now,
                now,
                ear: true,
                told: Vec::new(),
                told_at: None,
                shown: Duration::ZERO,
                back: Duration::ZERO,
                pauses: 0,
            };
            rig.report("playback_state");
            rig
        }

        fn report(&mut self, kind: &str) {
            let position = match self.player.mode {
                Mode::Paused | Mode::Buffering => self.player.truth,
                _ => self.player.clock,
            };
            let speed = u8::from(matches!(self.player.mode, Mode::Playing | Mode::Pausing(_)));
            let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap()
                + self.now.duration_since(self.begun)
                + Duration::from_secs(1);
            self.desk.message(
                &json!({
                    "type": kind,
                    "status": self.player.status(),
                    "position": {
                        "position_ms": position.as_millis() as u64,
                        "speed": speed,
                        "timestamp_ms": stamp.as_millis() as u64,
                    },
                })
                .to_string(),
            );
            self.collect();
        }

        fn turn(&mut self, mode: Mode) {
            self.player.mode = mode;
            if mode == Mode::Paused {
                self.player.clock = self.player.truth;
            }
            self.report("playback_changed");
        }

        fn answer(&mut self) {
            for command in std::mem::take(&mut self.desk.outbox) {
                let name = command["command"].as_str().unwrap();
                if !matches!(name, "get_state" | "get_queue") {
                    self.desk.message(r#"{"type":"command_result"}"#);
                }
                match name {
                    "get_state" if self.player.answers => self.report("playback_state"),
                    "pause" => {
                        self.pauses += 1;
                        if self.player.mode == Mode::Playing {
                            self.player.mode = Mode::Pausing(self.now + STEP);
                        }
                    }
                    "play" if !matches!(self.player.mode, Mode::Playing | Mode::Buffering) => {
                        self.turn(Mode::Playing)
                    }
                    "seek" => {
                        let at = Duration::from_millis(command["position_ms"].as_u64().unwrap());
                        self.player.clock = at;
                        self.player.truth = at;
                        self.report("position_sync");
                    }
                    _ => {}
                }
            }
            self.collect();
        }

        fn collect(&mut self) {
            while let Ok(event) = self.received.try_recv() {
                let (name, at) = match event {
                    PlaybackEvent::Stalled { at, .. } => ("stalled", at),
                    PlaybackEvent::Playing { at, .. } => ("playing", at),
                    PlaybackEvent::Paused { at, .. } => ("paused", at),
                    PlaybackEvent::Seeked { at, .. } => ("seeked", at),
                    PlaybackEvent::Ended { .. } => ("ended", Duration::ZERO),
                    PlaybackEvent::Loading { at, .. } => ("loading", at),
                    PlaybackEvent::Position { at, .. } => {
                        self.back = self.back.max(self.shown.saturating_sub(at));
                        self.shown = at;
                        continue;
                    }
                    _ => continue,
                };
                self.told.push(format!("{name} {}", at.as_secs()));
                self.told_at = Some(self.now.duration_since(self.begun));
                self.shown = at;
            }
        }

        fn step(&mut self) {
            self.now += STEP;
            self.desk.pretend = Some(self.now);
            match self.player.mode {
                Mode::Pausing(until) if until <= self.now => self.turn(Mode::Paused),
                Mode::Playing | Mode::Pausing(_) => {
                    self.player.clock += STEP;
                    if self.player.truth < self.player.sound_until {
                        self.player.truth += STEP;
                        self.player.truth = self.player.truth.min(self.player.sound_until);
                    }
                }
                _ => {}
            }
            if self.ear && self.desk.listens() {
                self.desk.sound(self.player.sound());
            }
            if self
                .now
                .duration_since(self.begun)
                .as_millis()
                .is_multiple_of(500)
            {
                self.desk.tick();
            }
            self.collect();
            self.answer();
        }

        fn run(&mut self, secs: u64) {
            for _ in 0..secs * 4 {
                self.step();
            }
        }

        fn until_probed(&mut self) {
            for _ in 0..200 {
                if self.desk.probe.is_some() {
                    return;
                }
                self.step();
            }
            panic!("nothing was checked");
        }

        fn sleep(&mut self, secs: u64) {
            self.now += Duration::from_secs(secs);
            self.desk.pretend = Some(self.now);
        }

        fn order(&mut self, order: Order) {
            self.desk.order(order);
            self.collect();
        }

        fn told(&mut self) -> Vec<String> {
            std::mem::take(&mut self.told)
        }
    }

    #[test]
    fn a_song_that_runs_on_in_silence_is_found_at_its_true_place() {
        for (stops, place) in [(9_798, 9), (3_715, 3)] {
            let mut rig = Rig::new(FakePlayer::stuck_after(stops));
            rig.run(25);
            assert_eq!(rig.told(), [format!("stalled {place}")]);
            let took = rig.told_at.unwrap() - Duration::from_millis(stops);
            assert!(took < Duration::from_secs(8), "found after {took:?}");
            let finding = rig.desk.finding.take().expect("nothing was logged");
            assert!(
                finding.contains(&format!("really {:.1}s", stops as f32 / 1_000.)),
                "{finding}"
            );
            assert!(finding.contains("silent for 6."), "{finding}");
            assert!(!finding.contains("current"), "{finding}");
            rig.run(600);
            assert!(rig.told().is_empty(), "it was told twice");
        }
    }

    #[test]
    fn without_an_ear_a_silent_song_goes_on() {
        let mut rig = Rig::new(FakePlayer::stuck_after(9_798));
        rig.ear = false;
        rig.run(100);
        assert!(rig.told().is_empty());
        assert_eq!(rig.pauses, 0);
    }

    #[test]
    fn a_silent_passage_is_checked_once_and_nobody_notices() {
        let mut rig = Rig::new(FakePlayer::silent_in(20..60));
        rig.run(100);
        assert_eq!(rig.pauses, 1);
        assert_eq!(rig.told(), Vec::<String>::new());
        assert_eq!(rig.back, Duration::ZERO, "the bar moved back");
        assert!(rig.shown > Duration::from_secs(97), "{:?}", rig.shown);
        assert!(rig.desk.want.as_ref().is_some_and(|want| want.playing));
        rig.player.sound_until = rig.player.truth;
        rig.run(12);
        assert_eq!(rig.told().len(), 1, "a later stop was missed");
    }

    #[test]
    fn a_song_that_fades_out_is_left_alone() {
        let mut rig = Rig::new(FakePlayer::silent_in(164..200));
        rig.run(170);
        assert_eq!(rig.pauses, 0);
        assert!(rig.told().is_empty());
    }

    #[test]
    fn a_song_nobody_can_hear_is_not_checked() {
        let faints: [fn(&mut Rig); 3] = [
            |rig| rig.player.muted = true,
            |rig| rig.order(Order::Volume(0)),
            |rig| {
                rig.desk
                    .message(r#"{"type":"volume_changed","volume":0,"is_active":true}"#)
            },
        ];
        for faint in faints {
            let mut rig = Rig::new(FakePlayer::healthy());
            rig.desk.asked_at = None;
            faint(&mut rig);
            if !rig.player.muted {
                rig.player.quiet = 0..1_000;
            }
            rig.run(60);
            assert_eq!(rig.pauses, 0);
            assert!(rig.told().is_empty());
        }
    }

    #[test]
    fn a_meter_that_never_hears_stops_the_checks() {
        let mut rig = Rig::new(FakePlayer::silent_in(0..1_000));
        for at in [10, 30, 50, 70] {
            rig.order(Order::Seek(Duration::from_secs(at)));
            rig.run(15);
        }
        assert_eq!(rig.pauses, 2);
        assert_eq!(
            rig.told(),
            ["seeked 10", "seeked 30", "seeked 50", "seeked 70"]
        );
    }

    #[test]
    fn a_choice_during_the_silence_check_wins() {
        type Case = (fn(&mut Rig), &'static [&'static str], &'static str);
        let cases: [Case; 3] = [
            (|rig| rig.order(Order::Pause), &["paused"], "paused"),
            (
                |rig| rig.order(Order::Seek(Duration::from_secs(90))),
                &["seeked"],
                "playing",
            ),
            (|rig| rig.order(Order::Play), &[], "playing"),
        ];
        for (act, told, left) in cases {
            for delay in 0..5 {
                let mut rig = Rig::new(FakePlayer::silent_in(20..60));
                rig.until_probed();
                for _ in 0..delay {
                    rig.step();
                }
                act(&mut rig);
                rig.run(5);
                let names: Vec<_> = rig
                    .told()
                    .iter()
                    .map(|event| event.split(' ').next().unwrap().to_owned())
                    .collect();
                assert_eq!(names, told, "after {delay} steps");
                assert_eq!(rig.player.status(), left, "after {delay} steps");
            }
        }
    }

    #[test]
    fn a_skip_during_the_silence_check_wins() {
        for delay in 0..5 {
            let mut rig = Rig::new(FakePlayer::stuck_after(9_798));
            rig.until_probed();
            for _ in 0..delay {
                rig.step();
            }
            rig.told();
            load(&mut rig.desk, "next", &[]);
            assert!(rig.desk.probe.is_none());
            rig.player = FakePlayer {
                mode: Mode::Paused,
                ..FakePlayer::healthy()
            };
            rig.run(3);
            report(&mut rig.desk, "next", "playlist");
            rig.turn(Mode::Playing);
            rig.run(20);
            assert_eq!(rig.told(), ["loading 0", "playing 0"]);
            assert_eq!(rig.player.status(), "playing");
        }
    }

    #[test]
    fn a_stuck_song_still_obeys() {
        let mut rig = Rig::new(FakePlayer::stuck_after(9_798));
        rig.run(20);
        assert_eq!(rig.told(), ["stalled 9"]);
        rig.order(Order::Pause);
        assert_eq!(rig.told(), ["paused 9"]);
        rig.player.sound_until = Duration::MAX;
        rig.order(Order::Play);
        rig.run(10);
        assert_eq!(rig.told(), ["playing 9"]);

        let mut rig = Rig::new(FakePlayer::stuck_after(9_798));
        rig.run(20);
        rig.told();
        rig.player.sound_until = Duration::MAX;
        rig.order(Order::Seek(Duration::from_secs(40)));
        rig.run(10);
        assert_eq!(rig.told(), ["playing 40"]);
        assert_eq!(rig.player.status(), "playing");
    }

    #[test]
    fn a_check_without_an_answer_lets_the_song_go_on() {
        let mut rig = Rig::new(FakePlayer::silent_in(20..60));
        rig.run(27);
        rig.player.answers = false;
        rig.until_probed();
        rig.run(30);
        assert_eq!(rig.player.status(), "playing");
        assert_eq!(rig.pauses, 1);
        assert!(rig.told().is_empty());
    }

    #[test]
    fn a_computer_that_slept_does_not_make_a_song_stuck() {
        for (before, leaps) in [(10, false), (10, true), (23, true), (27, true)] {
            let mut rig = Rig::new(FakePlayer::silent_in(20..60));
            rig.run(before);
            rig.sleep(8 * 3600);
            if leaps && rig.player.mode == Mode::Playing {
                rig.player.clock += Duration::from_secs(8 * 3600);
            }
            rig.report("position_sync");
            rig.run(80);
            assert!(
                rig.told().iter().all(|event| !event.starts_with("stalled")),
                "slept after {before} s"
            );
            assert_eq!(rig.player.status(), "playing");
        }
        for step in 0..4 {
            let mut rig = Rig::new(FakePlayer::silent_in(20..60));
            rig.until_probed();
            for _ in 0..step {
                rig.step();
            }
            rig.sleep(8 * 3600);
            rig.run(60);
            assert!(rig.told().is_empty(), "slept {step} steps into the check");
            assert_eq!(rig.player.status(), "playing");
        }
    }

    #[test]
    fn a_song_that_stops_after_the_computer_slept_is_still_found() {
        let mut rig = Rig::new(FakePlayer::stuck_after(20_000));
        rig.run(10);
        rig.sleep(3600);
        rig.player.clock += Duration::from_secs(3600);
        rig.report("position_sync");
        rig.run(30);
        assert_eq!(rig.pauses, 2);
        assert_eq!(rig.told(), ["stalled 20"]);
    }

    #[test]
    fn buffering_without_an_end_is_stuck() {
        for ear in [true, false] {
            let mut rig = Rig::new(FakePlayer::healthy());
            rig.ear = ear;
            rig.turn(Mode::Buffering);
            rig.run(29);
            assert!(rig.told().is_empty(), "a slow start is not stuck");
            rig.run(2);
            assert_eq!(rig.told(), ["stalled 0"]);
            rig.run(600);
            assert!(rig.told().is_empty(), "it was told twice");
            rig.turn(Mode::Playing);
            rig.run(6);
            assert_eq!(rig.told().len(), 1, "it did not play again");
        }
    }

    #[test]
    fn a_song_touched_while_it_buffers_is_found_again() {
        type Touch = (fn(&mut Rig), &'static str);
        let touches: [Touch; 4] = [
            (
                |rig| rig.order(Order::Seek(Duration::from_secs(40))),
                "stalled 40",
            ),
            (|rig| rig.order(Order::Play), "stalled 0"),
            (
                |rig| {
                    rig.order(Order::Pause);
                    rig.run(5);
                    rig.order(Order::Play);
                },
                "stalled 0",
            ),
            (
                |rig| {
                    rig.order(Order::Pause);
                    rig.turn(Mode::Paused);
                    rig.run(5);
                    rig.order(Order::Play);
                    rig.desk.outbox.clear();
                    rig.turn(Mode::Buffering);
                },
                "stalled 0",
            ),
        ];
        for (at, (touch, found)) in touches.into_iter().enumerate() {
            let mut rig = Rig::new(FakePlayer::healthy());
            rig.turn(Mode::Buffering);
            rig.run(31);
            assert_eq!(rig.told(), ["stalled 0"], "case {at}");
            touch(&mut rig);
            rig.run(28);
            let stalled = |event: &String| event.starts_with("stalled");
            assert!(!rig.told().iter().any(stalled), "case {at} was hurried");
            rig.run(3);
            assert_eq!(rig.told(), [found], "case {at}");
        }
    }

    #[test]
    fn a_song_touched_before_it_started_is_found_again() {
        let mut rig = Rig::new(FakePlayer::healthy());
        load(&mut rig.desk, "next", &[]);
        rig.desk.outbox.clear();
        rig.turn(Mode::Buffering);
        rig.run(31);
        assert!(rig.told().contains(&"stalled 0".to_owned()));
        rig.order(Order::Seek(Duration::from_secs(20)));
        rig.run(31);
        assert_eq!(rig.told(), ["stalled 20"]);
    }

    #[test]
    fn a_resumed_song_that_only_buffers_keeps_its_place() {
        let (events, received) = unbounded_channel();
        let mut desk = Desk::new(events, Arc::new(ReplayBridge), 50);
        desk.ready = true;
        desk.order(Order::Load {
            id: TrackId::Provider("current".to_owned()),
            at: Duration::from_secs(40),
            playing: true,
        });
        report(&mut desk, "current", "playlist");
        let mut rig = Rig::new(FakePlayer::healthy());
        desk.pretend = Some(rig.now);
        rig.desk = desk;
        rig.received = received;
        rig.collect();
        rig.told();
        rig.player.truth = Duration::ZERO;
        rig.turn(Mode::Buffering);
        rig.desk.outbox.clear();
        rig.run(31);
        assert_eq!(rig.told(), ["stalled 40"]);
    }

    #[test]
    fn buffering_is_not_stuck_when_paused_asleep_or_short() {
        let mut rig = Rig::new(FakePlayer::healthy());
        rig.turn(Mode::Buffering);
        rig.run(20);
        rig.sleep(3600);
        rig.run(20);
        rig.turn(Mode::Playing);
        rig.run(2);
        rig.turn(Mode::Buffering);
        rig.run(20);
        rig.order(Order::Pause);
        rig.run(60);
        assert!(!rig.told().iter().any(|event| event.starts_with("stalled")));
    }

    /// A Jam moves between songs and reorders its queue without Sonora sending Soloist a thing,
    /// and the song it leaves playing goes on once Sonora's queue loads it.
    #[test]
    fn a_jam_plays_without_sonoras_queue() {
        let (mut desk, mut received) = playing("current", &["next"], 30_000);
        desk.set_jam(true);
        assert!(matches!(
            received.try_recv(),
            Ok(PlaybackEvent::Paused { .. })
        ));
        desk.outbox.clear();
        report(&mut desk, "guest-pick", "jam");
        desk.message(r#"{"type":"options_changed","options":{"shuffle":true,"repeat":"context"}}"#);
        desk.message(r#"{"type":"queue_changed","previous":[],"upcoming":[]}"#);
        desk.message(r#"{"type":"playback_changed","status":"idle"}"#);
        desk.message(r#"{"type":"playback_changed","status":"playing"}"#);
        desk.order(Order::Pause);
        desk.tick();
        assert!(desk.outbox.is_empty() && desk.write.is_none());

        desk.set_jam(false);
        desk.outbox.clear();
        while received.try_recv().is_ok() {}
        desk.order(Order::Pause);
        assert!(received.try_recv().is_err());
        load(&mut desk, "guest-pick", &["next"]);
        assert!(desk.outbox.is_empty() && desk.write.is_none());
        let events: Vec<_> = std::iter::from_fn(|| received.try_recv().ok()).collect();
        assert!(matches!(events.last(), Some(PlaybackEvent::Playing { .. })));
    }

    /// Replays an early segue and checks that only the expected next song advances Sonora's
    /// queue, and that a skip to it mid-song skips the queue rather than replacing it.
    #[test]
    fn early_segue_keeps_the_queue() {
        for (next, position_ms, context, expected) in [
            ("next", 65_000, "playlist", Outcome::Ended),
            ("other", 65_000, "playlist", Outcome::HandedOver),
            ("next", 30_000, "playlist", Outcome::Next),
            ("next", 65_000, "different-playlist", Outcome::HandedOver),
        ] {
            let (mut desk, mut received) = playing("current", &["next"], position_ms);
            report(&mut desk, next, context);
            assert_eq!(outcome(&mut received), expected, "{next} at {position_ms}");
        }
    }

    fn before_another_service(cut: bool, position_ms: u64) -> (Outcome, bool) {
        let (mut desk, mut received) = playing("current", &[], position_ms);
        let lineup = QueueWindow {
            cut,
            ..desk.lineup.clone()
        };
        desk.order(Order::Lineup(lineup));
        queue(&mut desk, &[("other", "context")]);
        desk.outbox.clear();
        report(&mut desk, "other", "playlist");
        let paused = desk
            .outbox
            .iter()
            .any(|command| command["command"] == "pause");
        (outcome(&mut received), paused)
    }

    #[test]
    fn an_early_end_before_another_services_song_keeps_the_queue() {
        assert_eq!(before_another_service(true, 65_000), (Outcome::Ended, true));
        assert_eq!(
            before_another_service(false, 65_000),
            (Outcome::HandedOver, false)
        );
        assert_eq!(
            before_another_service(false, 68_000),
            (Outcome::Ended, true)
        );
    }

    #[test]
    fn a_skip_elsewhere_before_another_services_song_keeps_the_queue() {
        for (source, context, cut, expected) in [
            ("context", "playlist", true, Outcome::Next),
            ("autoplay", "station", true, Outcome::Next),
            ("context", "station", true, Outcome::HandedOver),
            ("context", "playlist", false, Outcome::HandedOver),
        ] {
            let (mut desk, mut received) = playing("current", &[], 30_000);
            let lineup = QueueWindow {
                cut,
                ..desk.lineup.clone()
            };
            desk.order(Order::Lineup(lineup));
            queue(&mut desk, &[("other", source)]);
            report(&mut desk, "other", context);
            let case = format!("{source} {context} {cut}");
            assert_eq!(outcome(&mut received), expected, "{case}");
            desk.outbox.clear();
            desk.order(Order::GiveWay);
            let paused = desk
                .outbox
                .iter()
                .any(|command| command["command"] == "pause");
            assert!(paused, "{case}");
        }
    }

    #[test]
    fn a_crossfade_is_the_end_of_the_song_and_not_a_skip() {
        let secs = Duration::from_secs;
        for (transition, next, position_ms, expected) in [
            (Transition::Off, "next", 55_000, Outcome::Next),
            (
                Transition::Crossfade(secs(12)),
                "next",
                57_000,
                Outcome::Ended,
            ),
            (
                Transition::Crossfade(secs(12)),
                "next",
                30_000,
                Outcome::Next,
            ),
            (
                Transition::Crossfade(secs(12)),
                "other",
                57_000,
                Outcome::HandedOver,
            ),
            (Transition::Mix(secs(5)), "next", 30_000, Outcome::Ended),
            (Transition::Mix(secs(5)), "next", 10_000, Outcome::Next),
        ] {
            let (mut desk, mut received) = playing("current", &["next"], position_ms);
            desk.transition = transition;
            report(&mut desk, next, "playlist");
            assert_eq!(
                outcome(&mut received),
                expected,
                "{next} at {position_ms} with {transition:?}"
            );
        }
    }

    #[test]
    fn a_fade_out_of_the_last_song_ends_the_queue() {
        let secs = Duration::from_secs;
        let fade = Transition::Crossfade(secs(6));
        let mix = Transition::Mix(secs(6));
        for (transition, listed, context, position_ms, expected) in [
            (fade, true, "playlist", 63_000, Outcome::Ended),
            (fade, true, "station", 63_000, Outcome::Ended),
            (fade, false, "playlist", 63_000, Outcome::Ended),
            (fade, false, "station", 63_000, Outcome::Ended),
            (fade, true, "station", 68_000, Outcome::Ended),
            (fade, true, "station", 40_000, Outcome::HandedOver),
            (fade, false, "station", 40_000, Outcome::HandedOver),
            (mix, true, "station", 40_000, Outcome::Ended),
            (mix, false, "station", 40_000, Outcome::HandedOver),
            (
                Transition::Off,
                false,
                "station",
                63_000,
                Outcome::HandedOver,
            ),
            (Transition::Off, false, "station", 68_000, Outcome::Ended),
        ] {
            let (mut desk, mut received) = playing("current", &[], position_ms);
            desk.transition = transition;
            if listed {
                queue(&mut desk, &[("like-it", "autoplay")]);
            }
            desk.outbox.clear();
            report(&mut desk, "like-it", context);
            let case = format!("{transition:?} {listed} {context} {position_ms}");
            assert_eq!(outcome(&mut received), expected, "{case}");
            let paused = desk
                .outbox
                .iter()
                .any(|command| command["command"] == "pause");
            assert_eq!(paused, expected == Outcome::Ended, "{case}");
        }
    }

    #[test]
    fn a_song_soloist_moved_on_to_is_silenced_when_it_gives_way() {
        let (mut desk, mut received) = playing("current", &["next"], 65_000);
        report(&mut desk, "next", "playlist");
        assert_eq!(outcome(&mut received), Outcome::Ended);
        let pauses = |desk: &mut Desk| {
            std::mem::take(&mut desk.outbox)
                .iter()
                .filter(|command| command["command"] == "pause")
                .count()
        };
        pauses(&mut desk);
        desk.order(Order::Pause);
        assert_eq!(pauses(&mut desk), 0);
        desk.order(Order::GiveWay);
        assert_eq!(pauses(&mut desk), 1);
        desk.order(Order::GiveWay);
        assert_eq!(pauses(&mut desk), 0);

        let (mut desk, _received) = playing("current", &["next"], 30_000);
        pauses(&mut desk);
        desk.order(Order::GiveWay);
        assert_eq!(pauses(&mut desk), 1);
        assert!(desk.want.as_ref().is_some_and(|want| !want.playing));
    }

    #[test]
    fn a_song_left_sounding_by_a_refused_one_gives_way() {
        let (mut desk, mut received) = playing("current", &["refused"], 30_000);
        load(&mut desk, "refused", &[]);
        desk.refused();
        assert!(desk.want.is_none() && desk.drift.is_none());
        while received.try_recv().is_ok() {}
        for pauses in [1, 0] {
            desk.outbox.clear();
            desk.order(Order::GiveWay);
            assert_eq!(desk.outbox.len(), pauses);
        }
    }

    #[test]
    fn an_episode_picked_elsewhere_never_sounds_over_another_services_song() {
        let episode = |desk: &mut Desk| {
            desk.message(
                &json!({
                    "type": "track_changed",
                    "is_active": true,
                    "item": {"uri": "spotify:episode:talk"}
                })
                .to_string(),
            );
            desk.message(r#"{"type":"playback_changed","status":"playing"}"#);
        };
        for (gives_way, waits, asked, paused) in [
            (true, YIELD_GRACE, 1, 0),
            (true, Duration::from_secs(1), 0, 1),
            (false, YIELD_GRACE, 0, 0),
        ] {
            let (mut desk, mut received) = playing("current", &[], 30_000);
            let now = Instant::now();
            desk.pretend = Some(now);
            desk.order(match gives_way {
                true => Order::GiveWay,
                false => Order::Pause,
            });
            desk.message(r#"{"type":"playback_changed","status":"paused"}"#);
            desk.outbox.clear();
            while received.try_recv().is_ok() {}
            desk.pretend = Some(now + waits);
            episode(&mut desk);
            let commands = std::iter::from_fn(|| received.try_recv().ok())
                .filter(|event| matches!(event, PlaybackEvent::Commanded(Command::Pause)))
                .count();
            let case = format!("{gives_way} {waits:?}");
            assert_eq!(commands, asked, "{case}");
            let pauses = desk
                .outbox
                .iter()
                .filter(|command| command["command"] == "pause")
                .count();
            assert_eq!(pauses, paused, "{case}");
        }
    }

    #[test]
    fn music_picked_elsewhere_while_the_last_song_fades_out_plays_on() {
        let (mut desk, mut received) = playing("current", &[], 63_000);
        desk.transition = Transition::Crossfade(Duration::from_secs(6));
        queue(&mut desk, &[("like-it", "autoplay")]);
        desk.outbox.clear();
        report(&mut desk, "picked", "album");
        assert_eq!(outcome(&mut received), Outcome::HandedOver);
        assert!(
            desk.outbox
                .iter()
                .all(|command| command["command"] != "pause")
        );
    }

    #[test]
    fn a_queue_changed_too_late_for_the_fade_is_not_another_app() {
        let (mut desk, mut received) = playing("current", &["next"], 30_000);
        desk.transition = Transition::Crossfade(Duration::from_secs(10));
        queue(&mut desk, &[("next", "context")]);
        desk.order(Order::Lineup(QueueWindow {
            upcoming: vec![QueuedTrack::new("chosen".into(), false)],
            ..QueueWindow::default()
        }));
        desk.message(r#"{"type":"position_sync","position":{"position_ms":60000}}"#);
        while received.try_recv().is_ok() {}
        report(&mut desk, "next", "playlist");
        assert_eq!(outcome(&mut received), Outcome::Ended);
    }

    #[test]
    fn a_repeated_song_that_fades_into_itself_ends_each_time() {
        for (transition, ended) in [
            (Transition::Off, false),
            (Transition::Crossfade(Duration::from_secs(10)), true),
        ] {
            let (mut desk, mut received) = playing("current", &["next"], 59_500);
            desk.transition = transition;
            desk.repeat = Repeat::One;
            desk.message(r#"{"type":"position_sync","position":{"position_ms":100}}"#);
            let told = std::iter::from_fn(|| received.try_recv().ok())
                .any(|event| matches!(event, PlaybackEvent::Ended { .. }));
            assert_eq!(told, ended, "{transition:?}");
        }
    }

    #[test]
    fn a_song_automix_enters_past_its_start_is_not_sent_back() {
        for (transition, seeks) in [
            (Transition::Off, true),
            (Transition::Mix(Duration::from_secs(5)), false),
        ] {
            let (mut desk, mut received) = playing("current", &["next", "after"], 66_000);
            desk.transition = transition;
            report(&mut desk, "next", "playlist");
            assert_eq!(outcome(&mut received), Outcome::Ended);
            desk.message(r#"{"type":"position_sync","position":{"position_ms":14000}}"#);
            desk.outbox.clear();
            load(&mut desk, "next", &["after"]);
            let sent = desk
                .outbox
                .iter()
                .any(|command| command["command"] == "seek");
            assert_eq!(sent, seeks, "{transition:?}");
            let at =
                std::iter::from_fn(|| received.try_recv().ok()).find_map(|event| match event {
                    PlaybackEvent::Playing { at, .. } => Some(at.as_secs()),
                    _ => None,
                });
            assert_eq!(at, Some(14));
        }
    }

    #[test]
    fn a_song_automix_entered_is_held_at_its_start_when_the_music_stops() {
        let (mut desk, mut received) = playing("current", &["next", "after"], 66_000);
        desk.transition = Transition::Mix(Duration::from_secs(5));
        report(&mut desk, "next", "playlist");
        assert_eq!(outcome(&mut received), Outcome::Ended);
        desk.message(r#"{"type":"position_sync","position":{"position_ms":14000}}"#);
        desk.outbox.clear();
        desk.order(Order::Load {
            id: TrackId::Provider("next".to_owned()),
            at: Duration::ZERO,
            playing: false,
        });
        let sent: Vec<_> = desk
            .outbox
            .iter()
            .map(|command| (command["command"].as_str(), command["position_ms"].as_u64()))
            .collect();
        assert_eq!(sent, [(Some("seek"), Some(0)), (Some("pause"), None)]);
    }

    #[test]
    fn overlapping_songs_are_never_called_stuck() {
        let (mut desk, mut received) = playing("current", &["next"], 58_000);
        desk.transition = Transition::Crossfade(Duration::from_secs(10));
        let mut now = Instant::now();
        desk.pretend = Some(now);
        report(&mut desk, "next", "playlist");
        load(&mut desk, "next", &[]);
        for second in 0..12u64 {
            now += Duration::from_secs(1);
            desk.pretend = Some(now);
            desk.sound(Sound::Heard);
            desk.message(
                &json!({"type": "position_sync", "position": {"position_ms": second * 1_000}})
                    .to_string(),
            );
            desk.look(now);
            assert!(desk.suspicion.is_none() && desk.finding.is_none());
        }
        assert!(
            std::iter::from_fn(|| received.try_recv().ok())
                .all(|event| !matches!(event, PlaybackEvent::Stalled { .. }))
        );
    }

    /// Replays #2213, where a seek to the very end made Soloist run through the song after it
    /// within milliseconds, and checks that Sonora's queue skips along instead of emptying.
    #[test]
    fn running_past_the_next_song_keeps_the_queue() {
        for reported_before_load in [false, true] {
            let (mut desk, mut received) = playing("current", &["next", "after", "last"], 68_500);
            report(&mut desk, "next", "playlist");
            assert_eq!(outcome(&mut received), Outcome::Ended);
            if reported_before_load {
                report(&mut desk, "after", "playlist");
            }
            load(&mut desk, "next", &["after", "last"]);
            if !reported_before_load {
                report(&mut desk, "after", "playlist");
            }
            assert_eq!(
                outcome(&mut received),
                Outcome::Next,
                "reported before load: {reported_before_load}"
            );
        }
    }

    /// Replays Soloist's report of one queue, each song as `(uri id, source)`.
    fn queue(desk: &mut Desk, upcoming: &[(&str, &str)]) {
        queue_with_history(desk, &[], upcoming);
    }

    fn queue_with_history(desk: &mut Desk, previous: &[(&str, &str)], upcoming: &[(&str, &str)]) {
        let entries = |songs: &[(&str, &str)]| -> Vec<Value> {
            songs
                .iter()
                .enumerate()
                .map(|(at, (id, source))| {
                    json!({
                        "uid": format!("{source}{at}"),
                        "source": source,
                        "item": {"uri": format!("spotify:track:{id}")},
                    })
                })
                .collect()
        };
        desk.message(
            &json!({"type": "queue_changed", "is_active": true, "previous": entries(previous), "upcoming": entries(upcoming)})
                .to_string(),
        );
    }

    #[test]
    fn queue_jumps_keep_the_context_from_sonora_and_remote_apps() {
        for (remote, forward) in [(true, true), (false, true), (true, false), (false, false)] {
            let (mut desk, mut received) = playing("current", &["next", "later", "tail"], 3_000);
            let mut lineup = desk.lineup.clone();
            lineup
                .previous
                .push(QueuedTrack::new("earlier".into(), false));
            let target = if forward {
                &mut lineup.upcoming[1]
            } else {
                &mut lineup.previous[0]
            };
            target.uid = "locally-selected".into();
            let track = target.id.clone();
            desk.order(Order::Lineup(lineup));
            for _ in 0..2 {
                queue_with_history(
                    &mut desk,
                    &[("earlier", "context")],
                    &[
                        ("next", "context"),
                        ("later", "context"),
                        ("tail", "context"),
                    ],
                );
            }
            if remote {
                report(&mut desk, &track, "playlist");
                assert!(std::iter::from_fn(|| received.try_recv().ok()).any(|event| {
                    matches!(event, PlaybackEvent::Commanded(Command::SelectQueue(uid)) if uid == "locally-selected")
                }));
            }
            desk.order(Order::Lineup(QueueWindow {
                current_uid: Some("locally-selected".into()),
                ..QueueWindow::default()
            }));
            desk.order(Order::Load {
                id: TrackId::Provider(track.clone()),
                at: Duration::ZERO,
                playing: true,
            });
            if !remote {
                let Some((
                    serial,
                    Write::Jump {
                        entry,
                        forward: sent_forward,
                    },
                )) = desk.write.take()
                else {
                    panic!("expected a Connect jump")
                };
                assert_eq!(sent_forward, forward);
                assert_eq!(
                    entry.uid.as_deref(),
                    Some(if forward { "context1" } else { "context0" })
                );
                report(&mut desk, "current", "playlist");
                desk.written((serial, Written::Play(Ok(()))));
                assert!(desk.want.as_ref().is_some_and(Want::jumping));
                if forward {
                    report_occurrence(&mut desk, &track, "playlist", Some("wrong-occurrence"));
                    report(&mut desk, &track, "playlist");
                    assert!(desk.want.as_ref().is_some_and(Want::jumping));
                    report_occurrence(&mut desk, &track, "playlist", entry.uid.as_deref());
                } else {
                    report(&mut desk, &track, "playlist");
                }
            }
            assert!(desk.write.is_none());
            assert!(desk.want.as_ref().is_some_and(Want::started));
        }
    }

    #[test]
    fn unexpected_mapped_segue_ends_the_track() {
        let (mut desk, mut received) = playing("current", &["next", "later"], 68_000);
        let mut lineup = desk.lineup.clone();
        lineup.upcoming[1].uid = "local-later".into();
        desk.order(Order::Lineup(lineup));
        desk.read();
        queue(&mut desk, &[("next", "context"), ("later", "context")]);

        report_occurrence(&mut desk, "later", "playlist", Some("context1"));
        assert_eq!(outcome(&mut received), Outcome::Ended);
        assert_eq!(desk.outbox.last().unwrap()["command"], "pause");
    }

    #[test]
    fn reordered_duplicates_keep_their_occurrence_ids() {
        let (mut desk, _) = playing("current", &["same", "same"], 3_000);
        let mut lineup = desk.lineup.clone();
        lineup.upcoming[0].uid = "first".into();
        lineup.upcoming[1].uid = "second".into();
        desk.order(Order::Lineup(lineup.clone()));
        desk.read();
        queue(&mut desk, &[("same", "context"), ("same", "context")]);

        lineup.upcoming.swap(0, 1);
        desk.order(Order::Lineup(lineup));
        desk.requeue();
        assert_eq!(desk.mapped_queue(desk.want.as_ref().unwrap()).count(), 0);
        let Some((_, Write::Queue { next, .. })) = desk.write.take() else {
            panic!("expected a queue correction for swapped occurrences");
        };
        assert_eq!(next[0].uid.as_deref(), Some("context1"));
        assert_eq!(next[1].uid.as_deref(), Some("context0"));

        desk.read();
        desk.queued(
            &json!([]),
            &json!([
                {"uid": "context1", "source": "context", "item": {"uri": "spotify:track:same"}},
                {"uid": "context0", "source": "context", "item": {"uri": "spotify:track:same"}},
            ]),
        );
        desk.order(Order::Lineup(QueueWindow {
            current_uid: Some("second".into()),
            ..QueueWindow::default()
        }));
        desk.order(Order::Load {
            id: TrackId::Provider("same".into()),
            at: Duration::ZERO,
            playing: true,
        });
        let Some((
            serial,
            Write::Jump {
                entry,
                forward: true,
            },
        )) = desk.write.take()
        else {
            panic!("expected a jump after the new order was confirmed");
        };
        assert_eq!(entry.uid.as_deref(), Some("context1"));
        desk.written((serial, Written::Play(Ok(()))));
        report_occurrence(&mut desk, "same", "playlist", Some("context0"));
        report(&mut desk, "same", "playlist");
        assert!(desk.want.as_ref().is_some_and(Want::jumping));
        report_occurrence(&mut desk, "same", "playlist", entry.uid.as_deref());
        assert!(desk.want.as_ref().is_some_and(Want::started));
    }

    #[test]
    fn aligns_history_without_restarting_playback() {
        let (mut desk, _) = playing("current", &["next"], 3_000);
        desk.repeat = Repeat::All;
        desk.order(Order::Lineup(QueueWindow {
            previous: vec![QueuedTrack::new("earlier".into(), false)],
            ..desk.lineup.clone()
        }));
        let reported = vec![("next", "context"); UPCOMING_QUEUE_LIMIT + 1];
        for _ in 0..2 {
            queue(&mut desk, &reported);
        }
        assert!(desk.write.is_none());

        desk.read();
        queue(&mut desk, &reported[..UPCOMING_QUEUE_LIMIT]);
        let Some((serial, Write::Queue { previous, next })) = desk.write.take() else {
            panic!("expected a history update");
        };
        assert_eq!(previous[0].uri, "spotify:track:earlier");
        assert_eq!(next.len(), UPCOMING_QUEUE_LIMIT);
        assert_eq!(next[0].uid.as_deref(), Some("context0"));
        desk.written((serial, Written::Queue(Err(anyhow::anyhow!("refused")))));
        assert!(desk.want.as_ref().is_some_and(Want::started));
    }

    /// Replays #2420, where Connect answered every write with 404 after a network switch, and
    /// checks that the song started over by its uri does not try the refused reorder again,
    /// which restarted it every half second.
    #[test]
    fn refused_reorder_restarts_the_song_once() {
        let (mut desk, _) = playing("current", &["next", "later"], 3_000);
        let reported = [("later", "context"), ("next", "context")];
        for _ in 0..2 {
            queue(&mut desk, &reported);
        }
        let Some((serial, Write::Queue { .. })) = desk.write.take() else {
            panic!("expected a reorder");
        };
        desk.written((serial, Written::Queue(Err(anyhow::anyhow!("404")))));
        let Some((serial, Write::Start(_))) = desk.write.take() else {
            panic!("expected a connect restart with the new order");
        };
        desk.outbox.clear();
        desk.written((serial, Written::Play(Err(anyhow::anyhow!("404")))));
        let plays = |desk: &Desk| {
            desk.outbox
                .iter()
                .filter(|command| command["command"] == "play")
                .count()
        };
        assert_eq!(plays(&desk), 1);
        desk.message(r#"{"type":"command_result"}"#);
        report(&mut desk, "current", "playlist");
        assert!(desk.want.as_ref().is_some_and(Want::started));
        for _ in 0..2 {
            queue(&mut desk, &reported);
        }
        assert!(desk.write.is_none(), "the refused reorder was tried again");
        assert_eq!(plays(&desk), 1);
    }

    /// Replays the reports of a lab run on 2026-12-09, where songs the account kept queued by hand
    /// from an earlier session came ahead of the playlist Sonora started, and checks that Sonora's
    /// queue keeps its own songs and Soloist is told to drop the leftovers.
    #[test]
    fn leftover_account_queue_is_no_edit() {
        let (events, mut received) = unbounded_channel();
        let mut desk = Desk::new(events, Arc::new(ReplayBridge), 50);
        desk.ready = true;
        load(&mut desk, "current", &["next", "after"]);
        let (serial, _) = desk.write.take().expect("a connect start");
        desk.written((serial, Written::Play(Ok(()))));
        report(&mut desk, "current", "spotify:internal:queue");
        desk.message(r#"{"type":"playback_changed","status":"playing"}"#);
        desk.message(r#"{"type":"position_sync","position":{"position_ms":3000,"speed":1}}"#);
        let leftovers = [("old", "queue"), ("next", "queue")];
        let full = [
            leftovers.as_slice(),
            &[("next", "context"), ("after", "context")],
        ]
        .concat();
        for list in [leftovers.as_slice(), &leftovers, &full, &full] {
            queue(&mut desk, list);
        }
        if let Some((_, since)) = &mut desk.suspect {
            *since -= EDIT_SETTLE;
        }
        desk.tick();
        queue(&mut desk, &full);
        let adopted = std::iter::from_fn(|| received.try_recv().ok())
            .any(|event| matches!(event, PlaybackEvent::Commanded(Command::SetQueue { .. })));
        assert!(!adopted, "the leftovers were taken for another app's edit");
        let Some((_, Write::Queue { next, .. })) = &desk.write else {
            panic!("expected a reorder");
        };
        let next: Vec<(&str, bool)> = next
            .iter()
            .map(|entry| (entry.uri.as_str(), entry.by_hand()))
            .collect();
        assert_eq!(
            next,
            [
                ("spotify:track:next", false),
                ("spotify:track:after", false)
            ]
        );
    }

    /// Gives each upcoming song of the desk's lineup a local occurrence id.
    fn name_occurrences(desk: &mut Desk, uids: &[&str]) {
        let mut lineup = desk.lineup.clone();
        for (track, uid) in lineup.upcoming.iter_mut().zip(uids) {
            track.uid = (*uid).into();
        }
        desk.order(Order::Lineup(lineup));
    }

    /// A jump held back behind another Connect request only starts its timer once sent, and a
    /// pause before Spotify confirmed it, or before it was even sent, holds the song instead of
    /// starting it over.
    #[test]
    fn jump_waits_for_its_send_and_for_play_after_a_pause() {
        for sent in [true, false] {
            let (mut desk, mut received) = playing("current", &["next", "later"], 3_000);
            name_occurrences(&mut desk, &["local-next", "local-later"]);
            for _ in 0..2 {
                queue(&mut desk, &[("next", "context"), ("later", "context")]);
            }
            desk.order(Order::Lineup(QueueWindow {
                current_uid: Some("local-later".into()),
                ..QueueWindow::default()
            }));
            desk.order(Order::Load {
                id: TrackId::Provider("later".into()),
                at: Duration::ZERO,
                playing: true,
            });
            assert!(desk.asked_at.is_none(), "the timer started before the send");
            if sent {
                desk.take_write().expect("a connect jump");
                let at = desk.asked_at.expect("the timer starts with the send");
                desk.order(Order::Pause);
                desk.asked_at = Some(at - START_PATIENCE);
                desk.outbox.clear();
                desk.tick();
            } else {
                desk.order(Order::Pause);
            }
            assert!(desk.write.is_none(), "sent: {sent}");
            let play = |desk: &Desk| {
                desk.outbox
                    .iter()
                    .any(|command| command["command"] == "play")
            };
            assert!(!play(&desk), "sent: {sent}");
            assert!(
                desk.want
                    .as_ref()
                    .is_some_and(|want| want.stage == Stage::Held)
            );
            assert!(
                std::iter::from_fn(|| received.try_recv().ok())
                    .any(|event| matches!(event, PlaybackEvent::Paused { .. }))
            );
            desk.order(Order::Play);
            assert!(play(&desk), "sent: {sent}");
        }
    }

    /// A jump to an occurrence other than the one bound to Sonora's only copy of the song is no
    /// selection of that copy.
    #[test]
    fn conflicting_occurrence_is_no_selection() {
        for track in ["next", "later"] {
            let (mut desk, mut received) = playing("current", &["next", "later"], 3_000);
            name_occurrences(&mut desk, &["local-next", "local-later"]);
            for _ in 0..2 {
                queue(&mut desk, &[("next", "context"), ("later", "context")]);
            }
            report_occurrence(&mut desk, track, "playlist", Some("context9"));
            assert_eq!(outcome(&mut received), Outcome::HandedOver, "{track}");
        }
    }

    /// A copy the account queued by hand ahead of the playlist does not stand in for the
    /// playlist's own copy of the song when Soloist's queue is put in Sonora's order.
    #[test]
    fn context_song_skips_a_manual_copy() {
        let (mut desk, _) = playing("current", &["same", "after"], 3_000);
        name_occurrences(&mut desk, &["local-same", "local-after"]);
        for _ in 0..2 {
            queue(
                &mut desk,
                &[("same", "queue"), ("same", "context"), ("after", "context")],
            );
        }
        let Some((_, Write::Queue { next, .. })) = desk.write.take() else {
            panic!("expected a reorder that drops the manual copy");
        };
        let uids: Vec<_> = next.iter().map(|entry| entry.uid.as_deref()).collect();
        assert_eq!(uids, [Some("context1"), Some("context2")]);
    }

    /// Another app swapping two copies of a song is an edit Sonora's queue takes over, rather
    /// than an order to push back.
    #[test]
    fn remote_swap_of_duplicates_is_an_edit() {
        let (mut desk, mut received) = playing("current", &["same", "same"], 3_000);
        name_occurrences(&mut desk, &["first", "second"]);
        for _ in 0..2 {
            queue(&mut desk, &[("same", "context"), ("same", "context")]);
        }
        assert!(desk.write.is_none());
        let swapped = json!([
            {"uid": "context1", "source": "context", "item": {"uri": "spotify:track:same"}},
            {"uid": "context0", "source": "context", "item": {"uri": "spotify:track:same"}},
        ]);
        desk.read();
        desk.queued(&json!([]), &swapped);
        assert!(desk.write.is_none(), "the swap was pushed back");
        if let Some((_, since)) = &mut desk.suspect {
            *since -= EDIT_SETTLE;
        }
        desk.tick();
        desk.queued(&json!([]), &swapped);
        let adopted =
            std::iter::from_fn(|| received.try_recv().ok()).find_map(|event| match event {
                PlaybackEvent::Commanded(Command::SetQueue { upcoming }) => Some(upcoming),
                _ => None,
            });
        let uids: Vec<_> = adopted
            .expect("the swap was not taken over")
            .into_iter()
            .map(|track| track.uid)
            .collect();
        assert_eq!(uids, ["second", "first"]);
    }
}
