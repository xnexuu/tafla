//! Runs the paired Soloist daemon and plays through its local WebSocket. Sonora's queue picks
//! every song. [`super::desk`] decides what Soloist hears, and this module keeps the daemon, the
//! connection and the Connect starts going.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow, ensure};
use futures::future::BoxFuture;
use futures::{SinkExt as _, StreamExt as _};
use tokio::net::TcpStream;
use tokio::sync::{Notify, mpsc, oneshot, watch};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

use super::daemon::{Daemon, RUNNING, launch};
use super::desk::{Bridge, Desk, Order, Suspicion, Write, Written};
use super::still::console;
use super::{METERED, binary, data, key, prefs, recheck};
use music::connect::{Collection, QueueWindow, Repeat};
use music::takeover::{Takeover, Tools};
use music::vault::Shelf;
use music::{
    Ear, Loudness, Outlet, PlaybackConfig, PlaybackEvent, PlaybackEvents, Player, Quality,
    Spectrum, TrackId, Transition,
};

/// How often the port file is looked for while the daemon starts.
const CONNECT_POLL: Duration = Duration::from_millis(250);
/// The file Soloist writes its WebSocket port to inside the data folder.
const PORT_FILE: &str = "ws.port";

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;
type Writing = BoxFuture<'static, (u64, Written)>;
type Checking = BoxFuture<'static, (Suspicion, Option<Outlet>)>;

/// Starts Soloist and stops it when the player is dropped. `bridge` starts songs inside their
/// album or playlist through the provider's Connect session.
pub fn start(
    username: &str,
    config: &PlaybackConfig,
    bridge: Arc<dyn Bridge>,
) -> (Box<dyn Player>, Box<dyn PlaybackEvents>) {
    let (stop, stopped) = oneshot::channel();
    let (orders, ordered) = mpsc::unbounded_channel();
    let (events, heard) = mpsc::unbounded_channel();
    let username = username.to_owned();
    let tuning = config.tuning;
    let quality = tuning.ask.quality;
    let interval = config.position_interval;
    let volume = level(config.gain);
    let (spectrum, loudness) = METERED.then(|| Spectrum::of_loudness(config.gain)).unzip();
    let metered = loudness.clone();
    let (takeover, held) = spectrum
        .clone()
        .map(|spectrum| {
            let tools = Tools {
                equalizer: config.equalizer.clone(),
                effects: config.effects.clone(),
                audition: config.audition.clone(),
                analyzer: config.analyzer.clone(),
                spectrum,
                meter: config.meter.clone(),
            };
            Takeover::start(tools, config.gain)
        })
        .unzip();
    let taken = takeover.clone();
    let jam = bridge.jam();
    let thread = std::thread::Builder::new()
        .name("soloist".into())
        .spawn(move || {
            let runtime = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(runtime) => runtime,
                Err(error) => return log::error!("soloist: cannot build its runtime: {error}"),
            };
            runtime.block_on(async move {
                let mut stopped = stopped;
                let _running = tokio::select! {
                    biased;
                    _ = &mut stopped => return,
                    running = RUNNING.lock() => running,
                };
                let Some(key) = key().filter(|_| super::set_up_for(&username)) else {
                    recheck();
                    events.send(PlaybackEvent::Refused).ok();
                    return;
                };
                let data = data();
                if let Err(error) = prefs::write(&data, &tuning) {
                    log::warn!("soloist: cannot write the audio settings: {error:#}");
                }
                let mut desk = Desk::new(events.clone(), bridge.clone(), volume);
                desk.takeover = taken.clone();
                desk.transition = tuning.transition;
                let volume = volume.to_string();
                let flags = [
                    "--cache-size",
                    "512",
                    "--initial-volume",
                    &volume,
                    "--ws",
                    "127.0.0.1:0",
                ]
                .map(OsStr::new);
                let mut child = None;
                let refused = drive(
                    Supervised {
                        key: &key,
                        data: &data,
                        flags: &flags,
                        child: &mut child,
                        loudness: metered.as_ref(),
                        takeover: taken.as_ref(),
                        quality,
                    },
                    desk,
                    bridge,
                    ordered,
                    stopped,
                    interval,
                )
                .await;
                if refused {
                    events.send(PlaybackEvent::Refused).ok();
                }
                drop(held);
                if let Some(mut child) = child {
                    child.stop().await;
                }
            });
        });
    if let Err(error) = thread {
        log::error!("soloist: cannot start its thread: {error}");
    }
    let player = Remote {
        orders,
        spectrum,
        loudness,
        takeover,
        transition: config.tuning.transition,
        jam,
        shelf: config.vault.as_ref().map(|vault| vault.shelf("spotify")),
        _stop: stop,
    };
    (Box::new(player), Box::new(Events(heard)))
}

/// What the supervisor needs to keep a daemon running.
struct Supervised<'a> {
    key: &'a str,
    data: &'a Path,
    flags: &'a [&'a OsStr],
    child: &'a mut Option<Daemon>,
    loudness: Option<&'a Loudness>,
    takeover: Option<&'a Takeover>,
    quality: Quality,
}

/// Keeps the daemon running and talks to each one it starts until the player is dropped. Says
/// whether it stopped because Soloist can no longer sign in.
async fn drive(
    supervised: Supervised<'_>,
    mut desk: Desk,
    bridge: Arc<dyn Bridge>,
    mut orders: mpsc::UnboundedReceiver<Order>,
    mut stopped: oneshot::Receiver<()>,
    interval: Duration,
) -> bool {
    let data = supervised.data.to_owned();
    let (launched, mut launches) = watch::channel(0u64);
    let (stalls, stalled) = mpsc::unbounded_channel();
    let loudness = supervised.loudness.cloned();
    let quality = supervised.quality;
    let (hears, mut heard) = mpsc::unbounded_channel();
    let ear = loudness.clone().and_then(|loudness| {
        Ear::open(loudness, supervised.takeover.cloned(), move |sound| {
            hears.send(sound).ok();
        })
    });
    let (says, mut said) = mpsc::unbounded_channel();
    let (fails, mut failed) = mpsc::unbounded_channel();
    let hurry = Notify::new();
    let supervision = supervise(supervised, &launched, stalled, says, fails, &hurry);
    tokio::pin!(supervision);
    let mut socket: Option<Socket> = None;
    let mut opening: Option<BoxFuture<'static, Socket>> = None;
    let mut writing: Option<Writing> = None;
    let mut checking: Option<Checking> = None;
    let mut jam = bridge.jam();
    jam.mark_changed();
    let current = Arc::new(AtomicU64::new(0));
    let mut ticks = tokio::time::interval(interval);
    ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        current.store(desk.serial(), Ordering::Relaxed);
        if writing.is_none() {
            writing = desk
                .take_write()
                .map(|write| send(bridge.clone(), current.clone(), write));
        }
        if checking.is_none() {
            checking = desk
                .suspicion
                .take()
                .map(|suspicion| check(suspicion, loudness.clone()));
        }
        if let Some(ear) = &ear {
            ear.attend(desk.listens());
        }
        if let Some(finding) = desk.finding.take() {
            tokio::spawn(note(finding));
        }
        let mut reconnect = None;
        tokio::select! {
            biased;
            _ = &mut stopped => return false,
            () = &mut supervision => return true,
            // ahead of the orders, so what the app does about a Jam finds the desk knowing of it
            Ok(()) = jam.changed() => {
                let joined = *jam.borrow_and_update();
                desk.set_jam(joined);
            }
            Ok(()) = launches.changed() => reconnect = Some(Duration::ZERO),
            opened = ready(&mut opening) => {
                opening = None;
                socket = Some(opened);
            }
            message = read(&mut socket) => match message {
                Some(text) => desk.message(&text),
                None => {
                    log::debug!("soloist: the websocket closed");
                    reconnect = Some(Duration::ZERO);
                }
            },
            Some(order) = orders.recv() => desk.order(order),
            result = ready(&mut writing) => {
                writing = None;
                desk.written(result);
            }
            Some(line) = said.recv() => desk.console(&line, Instant::now()),
            (suspicion, outlet) = ready(&mut checking) => {
                checking = None;
                desk.confirm(suspicion, outlet, quality, Instant::now());
            }
            Some(sound) = heard.recv() => desk.sound(sound),
            Some(error) = failed.recv() => desk.unstartable(error),
            _ = ticks.tick() => desk.tick(),
        }
        if std::mem::take(&mut desk.stalled) {
            stalls.send(()).ok();
        }
        if std::mem::take(&mut desk.eager) {
            hurry.notify_one();
        }
        let commands = std::mem::take(&mut desk.outbox);
        if reconnect.is_none()
            && let Some(open) = &mut socket
        {
            for command in commands {
                if let Err(error) = open.send(Message::text(command.to_string())).await {
                    log::debug!("soloist: cannot send a command: {error}");
                    reconnect = Some(CONNECT_POLL);
                    break;
                }
            }
        }
        if let Some(delay) = reconnect {
            socket = None;
            desk.lost();
            opening = Some(Box::pin(open(data.clone(), delay)));
        }
    }
}

fn check(suspicion: Suspicion, loudness: Option<Loudness>) -> Checking {
    Box::pin(async move {
        let outlet = tokio::task::spawn_blocking(move || loudness?.outlet())
            .await
            .ok()
            .flatten();
        (suspicion, outlet)
    })
}

async fn note(finding: String) {
    let version = tokio::task::spawn_blocking(binary::running)
        .await
        .ok()
        .flatten()
        .unwrap_or_else(|| "unknown".to_owned());
    log::info!("{finding}, soloist {version}");
}

/// Sends one Connect command while the event loop keeps reading the socket. A command whose
/// playback changed before its first send, as a Stop does, is dropped unsent.
fn send(
    bridge: Arc<dyn Bridge>,
    current: Arc<AtomicU64>,
    (serial, write): (u64, Write),
) -> Writing {
    Box::pin(async move {
        let reply = match write {
            Write::Start(_) | Write::Jump { .. } => Written::Play as fn(Result<()>) -> Written,
            Write::Queue { .. } => Written::Queue,
        };
        if current.load(Ordering::Relaxed) != serial {
            return (
                serial,
                reply(Err(anyhow!("the request went stale before it was sent"))),
            );
        }
        let result = match super::device_id() {
            Some(device) => bridge.write(device, write).await,
            None => Err(anyhow!("soloist has no device id yet")),
        };
        (serial, reply(result))
    })
}

/// Restarts failed daemons, signalling each new launch, and rolls back after a playback stall.
/// From the third failure in a row on, each one is told over `fails`.
async fn supervise(
    supervised: Supervised<'_>,
    launched: &watch::Sender<u64>,
    mut stalls: mpsc::UnboundedReceiver<()>,
    says: mpsc::UnboundedSender<String>,
    fails: mpsc::UnboundedSender<String>,
    hurry: &Notify,
) {
    const RETRY_FIRST: Duration = Duration::from_secs(5);
    const RETRY_LAST: Duration = Duration::from_secs(60);
    const FAILURES: u32 = 3;

    let Supervised {
        key: api_key,
        data,
        flags,
        child,
        loudness,
        takeover,
        quality: _,
    } = supervised;
    let tell = |line: &str| {
        if console(line).is_some() {
            says.send(line.to_owned()).ok();
        }
    };
    let meter = |process| {
        if let Some(loudness) = loudness {
            loudness.set_process(process);
        }
        if let Some(takeover) = takeover {
            takeover.set_process(process);
        }
    };
    let mut delay = RETRY_FIRST;
    let mut refreshed = false;
    let mut refused_before = false;
    let mut failures = 0;
    'launch: loop {
        let started = Instant::now();
        // a port left by an earlier run would point the connection at nothing
        std::fs::remove_file(data.join(PORT_FILE)).ok();
        let exit = match launch(api_key, data, flags).await {
            Ok(daemon) => {
                launched.send_modify(|launches| *launches += 1);
                meter(daemon.id());
                let daemon = child.insert(daemon);
                loop {
                    tokio::select! {
                        exit = daemon.wait(tell) => break exit.map_err(anyhow::Error::from),
                        Some(()) = stalls.recv() => {
                            if let Ok(Some(_)) = tokio::task::spawn_blocking(binary::earlier).await {
                                meter(None);
                                daemon.stop().await;
                                *child = None;
                                match tokio::task::spawn_blocking(binary::roll_back)
                                    .await.map_err(anyhow::Error::from).flatten()
                                {
                                    Ok(build) => log::warn!(
                                        "soloist: going back to {} since this build stops songs",
                                        build.version
                                    ),
                                    Err(error) => log::warn!("soloist: cannot roll back after a stall: {error:#}"),
                                }
                                continue 'launch;
                            }
                        }
                    }
                }
            }
            Err(error) => Err(error),
        };
        meter(None);
        if started.elapsed() >= RETRY_LAST {
            delay = RETRY_FIRST;
            refreshed = false;
            refused_before = false;
            failures = 0;
        }
        let refused = matches!(exit, Ok(None));
        if refused && refused_before {
            return;
        }
        refused_before = refused;

        if let Some(daemon) = child.as_mut()
            && !matches!(exit, Ok(Some(_)))
        {
            daemon.stop().await;
        }
        *child = None;
        let failure = match exit {
            Ok(Some(status)) if status.code() == Some(binary::EXPIRED) && !refreshed => {
                match binary::fetch().await {
                    Ok(_) => {
                        refreshed = true;
                        continue;
                    }
                    Err(error) => Some(format!("cannot update the daemon: {error:#}")),
                }
            }
            Ok(Some(status)) => Some(format!("the daemon stopped: {status}")),
            Ok(None) => None,
            Err(error) => Some(format!("{error:#}")),
        };
        if let Some(failure) = failure {
            log::warn!("soloist: {failure}");
            failures += 1;
            if failures >= FAILURES {
                fails.send(failure).ok();
            }
        }
        match failures >= FAILURES {
            true => {
                tokio::time::timeout(delay, hurry.notified()).await.ok();
            }
            false => tokio::time::sleep(delay).await,
        }
        delay = (delay * 2).min(RETRY_LAST);
    }
}

/// Connects to the daemon's WebSocket once it has written its port, retrying until it answers.
async fn open(data: PathBuf, delay: Duration) -> Socket {
    if !delay.is_zero() {
        tokio::time::sleep(delay).await;
    }
    loop {
        if let Some(port) = port(&data) {
            match tokio_tungstenite::connect_async(format!("ws://127.0.0.1:{port}")).await {
                Ok((socket, _)) => return socket,
                Err(error) => log::debug!("soloist: cannot connect to the websocket: {error}"),
            }
        }
        tokio::time::sleep(CONNECT_POLL).await;
    }
}

fn port(data: &Path) -> Option<u16> {
    std::fs::read_to_string(data.join(PORT_FILE))
        .ok()?
        .trim()
        .parse()
        .ok()
}

/// Waits for an operation under way, or forever when none is.
async fn ready<T>(operation: &mut Option<BoxFuture<'static, T>>) -> T {
    match operation {
        Some(operation) => operation.await,
        None => std::future::pending().await,
    }
}

/// The next text message, `None` once the connection is gone, or never while there is none.
async fn read(socket: &mut Option<Socket>) -> Option<String> {
    let Some(socket) = socket else {
        return std::future::pending().await;
    };
    loop {
        match socket.next().await? {
            Ok(Message::Text(text)) => return Some(text.as_str().to_owned()),
            Ok(Message::Close(_)) | Err(_) => return None,
            Ok(_) => {}
        }
    }
}

/// Soloist's volume, from 0 to 100, for a linear gain.
fn level(gain: f32) -> u8 {
    (gain.clamp(0.0, 1.0).cbrt() * 100.0).round() as u8
}

pub(super) fn gain(level: u8) -> f32 {
    (f32::from(level) / 100.0).powi(3)
}

/// The player Sonora drives. Each call becomes an order for the Soloist thread, and dropping it
/// stops the daemon.
struct Remote {
    orders: mpsc::UnboundedSender<Order>,
    spectrum: Option<Spectrum>,
    loudness: Option<Loudness>,
    takeover: Option<Takeover>,
    transition: Transition,
    jam: watch::Receiver<bool>,
    shelf: Option<Shelf>,
    _stop: oneshot::Sender<()>,
}

impl Remote {
    fn send(&self, order: Order) {
        self.orders.send(order).ok();
    }

    fn load(&self, track_id: &TrackId, at: Duration, playing: bool) -> Result<()> {
        let id = track_id.require_provider()?;
        ensure!(
            id.len() == 22 && id.bytes().all(|byte| byte.is_ascii_alphanumeric()),
            "invalid Spotify track ID"
        );
        // a load no thread takes would stay loading for good, so it fails instead
        self.orders
            .send(Order::Load {
                id: track_id.clone(),
                at,
                playing,
            })
            .map_err(|_| anyhow!("soloist has stopped"))
    }
}

impl Player for Remote {
    fn load(&self, track_id: &TrackId, at: Duration, _seamless: bool) -> Result<()> {
        Remote::load(self, track_id, at, true)
    }

    fn load_paused_at(&self, track_id: &TrackId, at: Duration) -> Result<()> {
        Remote::load(self, track_id, at, false)
    }

    fn preload(&self, _track_id: &TrackId, _segue: bool) -> Result<()> {
        Ok(())
    }

    /// Soloist opens the default output as it starts and stays on it under WASAPI. Elsewhere it
    /// plays through a sound server that moves its stream to the new default.
    fn transition_at_start(&self) -> Option<Transition> {
        Some(self.transition)
    }

    fn in_jam(&self) -> bool {
        *self.jam.borrow()
    }

    fn keeps_device(&self) -> bool {
        cfg!(windows)
    }

    fn takes_device_at_start(&self) -> bool {
        true
    }

    fn gathers(&self) -> bool {
        true
    }

    fn within(&self, collection: Option<&Collection>) {
        self.send(Order::Context(collection.cloned()));
    }

    fn lineup(&self, queue: QueueWindow) {
        self.send(Order::Lineup(queue));
    }

    fn repeat(&self, mode: Repeat) {
        self.send(Order::Repeat(mode));
    }

    fn play(&self) {
        self.send(Order::Play);
    }

    fn pause(&self) {
        self.send(Order::Pause);
    }

    fn give_way(&self) {
        self.send(Order::GiveWay);
    }

    fn stop(&self) {
        self.send(Order::Stop);
    }

    fn seek(&self, position: Duration) {
        self.send(Order::Seek(position));
    }

    fn set_gain(&self, gain: f32) {
        if let Some(loudness) = &self.loudness {
            loudness.set_gain(gain);
        }
        if let Some(takeover) = &self.takeover {
            takeover.set_gain(gain);
        }
        self.send(Order::Volume(level(gain)));
    }

    fn spectrum(&self) -> Option<Spectrum> {
        self.spectrum.clone()
    }

    fn downloaded(&self, track_id: &TrackId) -> bool {
        self.shelf
            .as_ref()
            .zip(track_id.provider())
            .is_some_and(|(shelf, id)| shelf.holds(id))
    }

    fn plays_offline(&self, _track_id: &TrackId) -> bool {
        false
    }

    fn discard(&self, track_id: &TrackId) {
        if let (Some(shelf), Some(id)) = (&self.shelf, track_id.provider()) {
            shelf.discard(id);
        }
    }
}

struct Events(mpsc::UnboundedReceiver<PlaybackEvent>);

#[async_trait::async_trait]
impl PlaybackEvents for Events {
    async fn next(&mut self) -> Option<PlaybackEvent> {
        self.0.recv().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_level_soloist_reports_reads_as_the_gain_behind_it() {
        for shown in 0..=100 {
            assert_eq!(level(gain(shown)), shown);
        }
        assert_eq!((gain(0), gain(100)), (0.0, 1.0));
    }
}
