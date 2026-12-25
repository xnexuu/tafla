use std::collections::HashMap;
use std::f32::consts::FRAC_1_SQRT_2;
use std::io::{Cursor, Read, Seek, SeekFrom};
use std::pin::Pin;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Sender};

use sound::blend::band::{Noise, Song};
use sound::blend::{self, Blended, Unfit};
use sound::decode::Media;
use sound::sink::Bench;
use sound::speed::{self, SpeedWriter, Tempo};
use tokio::runtime::Runtime;
use tokio::sync::watch;

use super::blending::Answer;
use super::*;

const RATE: u32 = 44_100;
const PATIENCE: Duration = Duration::from_secs(60);
const TURNS: usize = 8;

#[derive(Clone)]
struct Reel {
    wav: Arc<Vec<u8>>,
    length: Option<Duration>,
    arrived: Arc<watch::Sender<bool>>,
    decks: Arc<Decks>,
}

impl Reel {
    fn new(wav: Vec<u8>) -> Self {
        Self {
            wav: Arc::new(wav),
            length: None,
            arrived: Arc::new(watch::channel(true).0),
            decks: Arc::default(),
        }
    }
}

#[derive(Default)]
struct Decks {
    turning: AtomicUsize,
    started: AtomicUsize,
}

struct Tape {
    bytes: Cursor<Vec<u8>>,
    decks: Arc<Decks>,
}

impl Tape {
    fn new(bytes: Vec<u8>, decks: &Arc<Decks>) -> Self {
        decks.turning.fetch_add(1, Ordering::SeqCst);
        decks.started.fetch_add(1, Ordering::SeqCst);
        Self {
            bytes: Cursor::new(bytes),
            decks: decks.clone(),
        }
    }
}

impl Drop for Tape {
    fn drop(&mut self) {
        self.decks.turning.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Read for Tape {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        self.bytes.read(buffer)
    }
}

impl Seek for Tape {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        self.bytes.seek(to)
    }
}

#[derive(Default)]
struct Door {
    shut: Mutex<()>,
    knocks: AtomicUsize,
}

#[derive(Clone, Default)]
struct Shelf(Arc<Mutex<HashMap<TrackId, Reel>>>, Arc<Door>);

#[async_trait]
impl Fetch for Shelf {
    type Loaded = Reel;

    fn name(&self) -> &'static str {
        "rehearsal"
    }

    async fn load(&self, id: &TrackId, _: Ask) -> Result<Reel> {
        self.0
            .lock()
            .unwrap()
            .get(id)
            .cloned()
            .context("no such song")
    }

    fn length(&self, reel: &Reel) -> Option<Duration> {
        reel.length
    }

    async fn downloaded(&self, reel: &Reel) {
        let mut arrived = reel.arrived.subscribe();
        arrived.wait_for(|arrived| *arrived).await.ok();
    }

    fn open(&self, _: &TrackId, reel: &Reel, at: Duration) -> Option<Decoded> {
        self.1.knocks.fetch_add(1, Ordering::SeqCst);
        let _shut = self.1.shut.lock().unwrap();
        Some(decoder(reel, at))
    }

    fn reopen_to_seek(&self) -> bool {
        true
    }
}

fn decoder(reel: &Reel, at: Duration) -> Decoded {
    let bytes = reel.wav.as_ref().clone();
    let size = bytes.len() as u64;
    let decoder = sound::decode::builder()
        .with_data(Media::new(Tape::new(bytes, &reel.decks)))
        .with_byte_len(size)
        .with_seekable(true)
        .build()
        .unwrap();
    let mut decoded = Decoded::new(decoder);
    if !at.is_zero() {
        decoded.try_seek(at).unwrap();
    }
    decoded
}

fn wav(samples: &[f32], channels: u16, rate: u32) -> Vec<u8> {
    let data = samples.len() as u32 * 2;
    let mut wav = Vec::with_capacity(44 + data as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&channels.to_le_bytes());
    wav.extend_from_slice(&rate.to_le_bytes());
    wav.extend_from_slice(&(rate * 2 * u32::from(channels)).to_le_bytes());
    wav.extend_from_slice(&(2 * channels).to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data.to_le_bytes());
    for sample in samples {
        wav.extend_from_slice(&((sample * 32_767.) as i16).to_le_bytes());
    }
    wav
}

fn noise(seed: u64, seconds: f64, channels: u16, rate: u32) -> Vec<f32> {
    let mut noise = Noise::new(seed);
    (0..(seconds * f64::from(rate)) as usize * usize::from(channels))
        .map(|_| noise.sample() as f32 * 0.4)
        .collect()
}

type Plan = (Sender<Result<Blended, Unfit>>, Answer);

struct Rehearsal {
    runtime: Runtime,
    engine: Pin<Box<dyn Future<Output = ()>>>,
    plans: Arc<Mutex<Vec<Plan>>>,
    prompt: bool,
    shelf: Shelf,
    player: Handle,
    events: UnboundedReceiver<PlaybackEvent>,
    seen: Vec<PlaybackEvent>,
    bench: Bench,
    playlist: Vec<TrackId>,
    heard: Vec<f32>,
    sped: bool,
}

fn id(name: &str) -> TrackId {
    TrackId::from(name)
}

fn crossfade(seconds: u64) -> Transition {
    Transition::Crossfade(Duration::from_secs(seconds))
}

impl Rehearsal {
    fn new(transition: Transition, songs: &[(&str, Vec<u8>)]) -> Self {
        Self::at(None, transition, songs)
    }

    fn at(speed: Option<&SpeedWriter>, transition: Transition, songs: &[(&str, Vec<u8>)]) -> Self {
        let speed = speed.map(SpeedWriter::reader);
        let sped = speed.is_some();
        let shelf = Shelf::default();
        let mut playlist = Vec::new();
        for (name, wav) in songs {
            let reel = Reel::new(wav.clone());
            shelf.0.lock().unwrap().insert(id(name), reel);
            playlist.push(id(name));
        }
        let mut config = super::tests::config();
        config.tuning.transition = transition;
        if let Some(speed) = speed {
            config.speed = speed;
        }
        let (commands, command_rx) = unbounded_channel();
        let (event_tx, events) = unbounded_channel();
        let (lend, borrowed) = mpsc::channel();
        let plans = Arc::new(Mutex::new(Vec::new()));
        let desk = plans.clone();
        let stage = Stage {
            open: Box::new(move |cue, chain, _| {
                let (paced, bench) = match sped {
                    true => Paced::bench_through(cue, RATE, &chain),
                    false => Paced::bench(cue, RATE),
                };
                lend.send(bench).unwrap();
                Ok(paced)
            }),
            plan: Box::new(move |tail, head| {
                let answer = plan(tail, head)?;
                let (tell, told) = mpsc::channel();
                desk.lock().unwrap().push((tell, answer));
                Ok(told)
            }),
        };
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let mut engine: Pin<Box<dyn Future<Output = ()>>> = Box::pin(engine_loop(
            Arc::new(shelf.clone()),
            config,
            command_rx,
            event_tx,
            Spectrum::new(),
            stage,
        ));
        turn(&runtime, &mut engine);
        let player = Handle {
            commands,
            spectrum: Spectrum::new(),
            shelf: None,
            offline: true,
        };
        Self {
            runtime,
            engine,
            plans,
            prompt: true,
            shelf,
            player,
            events,
            seen: Vec::new(),
            bench: borrowed.recv_timeout(PATIENCE).unwrap(),
            playlist,
            heard: Vec::new(),
            sped,
        }
    }

    fn arrive(&self, name: &str, arrived: bool) {
        let reels = self.shelf.0.lock().unwrap();
        reels[&id(name)].arrived.send_replace(arrived);
    }

    fn start(&mut self) -> &mut Self {
        let first = self.playlist[0].clone();
        self.player.load(&first, Duration::ZERO, false).unwrap();
        if let Some(next) = self.playlist.get(1) {
            self.player.blend_next(true);
            self.player.preload(next, true).unwrap();
        }
        self.follow();
        self
    }

    fn follow(&mut self) {
        turn(&self.runtime, &mut self.engine);
        while let Ok(event) = self.events.try_recv() {
            if let PlaybackEvent::Ended { id: Some(ended) } = &event {
                let at = self.playlist.iter().position(|id| id == ended).unwrap();
                if let Some(next) = self.playlist.get(at + 1) {
                    self.player.load(next, Duration::ZERO, true).unwrap();
                }
                if let Some(after) = self.playlist.get(at + 2) {
                    self.player.preload(after, true).unwrap();
                }
            }
            self.seen.push(event);
        }
        turn(&self.runtime, &mut self.engine);
    }

    fn answer(&mut self) -> bool {
        let plans = std::mem::take(&mut *self.plans.lock().unwrap());
        for (tell, answer) in &plans {
            tell.send(answer.recv().unwrap()).ok();
        }
        !plans.is_empty()
    }

    fn until(&mut self, what: &str, done: impl Fn(&Self) -> bool) -> &mut Self {
        let asked = Instant::now();
        loop {
            self.follow();
            if done(self) {
                return self;
            }
            assert!(asked.elapsed() < PATIENCE, "{what} never came");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn sent(&self, wanted: impl Fn(&PlaybackEvent) -> bool) -> usize {
        self.seen.iter().filter(|event| wanted(event)).count()
    }

    fn catch_up(&mut self) -> &mut Self {
        self.until("a full queue", |rig| rig.bench.full())
    }

    fn moved_on(&mut self) -> &mut Self {
        self.until("the next song", |rig| rig.names().len() >= 3)
    }

    fn played_out(&self) -> bool {
        let reels = self.shelf.0.lock().unwrap();
        let turning = |reel: &Reel| reel.decks.turning.load(Ordering::SeqCst) > 0;
        let last = self.playlist.last().map(|last| &reels[last]);
        last.is_some_and(|last| last.decks.started.load(Ordering::SeqCst) > 0)
            && !reels.values().any(turning)
    }

    fn listen(&mut self, seconds: f64) -> &mut Self {
        let wanted = self.heard.len() + (seconds * f64::from(RATE)) as usize * 2;
        let mut waited = Instant::now();
        while self.heard.len() < wanted {
            self.follow();
            if self.prompt && self.answer() {
                waited = Instant::now();
            }
            assert!(waited.elapsed() < PATIENCE, "the engine stopped writing");
            let last = self.played_out();
            let most = match self.bench.queued() {
                0 if self.over() => break,
                0 if last && self.sped => {
                    std::thread::sleep(Duration::from_millis(2));
                    2
                }
                1..=2 if last => 2,
                0..=2 => {
                    std::thread::sleep(Duration::from_millis(2));
                    continue;
                }
                _ => {
                    waited = Instant::now();
                    1_024
                }
            };
            let samples = (wanted - self.heard.len()).min(most);
            self.heard.extend(self.bench.pull(samples));
        }
        std::thread::sleep(Duration::from_millis(30));
        self.follow();
        self
    }

    fn over(&self) -> bool {
        let last = self.playlist.last();
        self.seen
            .iter()
            .any(|event| matches!(event, PlaybackEvent::Ended { id } if id.as_ref() == last))
    }

    fn listen_to_the_end(&mut self) -> &mut Self {
        self.listen(3_600.)
    }

    fn names(&self) -> Vec<String> {
        self.seen
            .iter()
            .filter_map(|event| match event {
                PlaybackEvent::Ended { id: Some(id) } => Some(format!("ended {id}")),
                PlaybackEvent::Playing { id: Some(id), .. } => Some(format!("playing {id}")),
                _ => None,
            })
            .collect()
    }

    fn position(&mut self, name: &str) -> Duration {
        let report = |event: &PlaybackEvent| matches!(event, PlaybackEvent::Position { .. });
        self.follow();
        let before = self.sent(report);
        self.until("a position", |rig| rig.sent(report) >= before + 2);
        let last = self.seen.iter().rev().find_map(|event| match event {
            PlaybackEvent::Position {
                id: Some(at),
                at: position,
            } if *at == id(name) => Some(*position),
            _ => None,
        });
        last.unwrap()
    }
}

fn turn(runtime: &Runtime, engine: &mut Pin<Box<dyn Future<Output = ()>>>) {
    runtime.block_on(async {
        for _ in 0..TURNS {
            assert!(futures::poll!(engine.as_mut()).is_pending());
            tokio::task::yield_now().await;
        }
    });
}

fn decoded(wav: &[u8]) -> Vec<f32> {
    let mut decoder = decoder(&Reel::new(wav.to_vec()), Duration::ZERO);
    decoder.take(usize::MAX, 1., Vec::new())
}

fn same(heard: &[f32], meant: &[f32], what: &str) {
    assert!(
        heard.len() >= meant.len(),
        "{what}: {} of {}",
        heard.len(),
        meant.len()
    );
    let wrong = heard.iter().zip(meant).position(|(a, b)| a != b);
    assert_eq!(wrong, None, "{what} differs");
    let rest = heard.get(meant.len()..).unwrap_or_default();
    assert!(
        rest.iter().all(|sample| *sample == 0.),
        "{what}: {} more",
        rest.len()
    );
}

fn two(first: f64, second: f64) -> [(&'static str, Vec<u8>); 2] {
    [
        ("one", wav(&noise(1, first, 2, RATE), 2, RATE)),
        ("two", wav(&noise(2, second, 2, RATE), 2, RATE)),
    ]
}

fn joined(one: &[f32], two: &[f32], fade: usize) -> Vec<f32> {
    let (before, tail) = one.split_at(one.len() - fade * 2);
    let mut meant = before.to_vec();
    meant.extend(blend::crossfade(tail, &two[..fade * 2], 2, RATE));
    meant.extend_from_slice(&two[fade * 2..]);
    meant
}

#[test]
fn without_a_transition_every_sample_is_the_songs_own() {
    let songs = two(9., 7.);
    let meant = [decoded(&songs[0].1), decoded(&songs[1].1)].concat();
    let mut rig = Rehearsal::new(Transition::Off, &songs);
    rig.start().listen_to_the_end();
    same(&rig.heard, &meant, "a gapless join");
}

#[test]
fn a_crossfade_overlaps_the_songs_and_moves_on_as_it_starts() {
    let songs = two(12., 10.);
    let (one, other) = (decoded(&songs[0].1), decoded(&songs[1].1));
    let mut rig = Rehearsal::new(crossfade(3), &songs);
    rig.start().listen(8.9);
    assert_eq!(rig.names(), ["playing one"]);
    rig.listen(0.4).moved_on();
    assert_eq!(
        rig.names()[..3],
        ["playing one", "ended one", "playing two"]
    );
    rig.listen(2.);
    let at = rig.position("two");
    assert!(
        at > Duration::from_millis(1_800) && at < Duration::from_millis(2_500),
        "{at:?}"
    );
    rig.listen_to_the_end();
    same(
        &rig.heard,
        &joined(&one, &other, RATE as usize * 3),
        "a crossfade",
    );
    assert_eq!(rig.names().last().unwrap(), "ended two");
}

#[test]
fn an_album_in_order_stays_gapless() {
    let songs = two(8., 7.);
    let meant = [decoded(&songs[0].1), decoded(&songs[1].1)].concat();
    let mut rig = Rehearsal::new(crossfade(2), &songs);
    rig.start();
    rig.player.unline();
    rig.player.blend_next(false);
    rig.player.preload(&id("two"), true).unwrap();
    rig.listen_to_the_end();
    same(&rig.heard, &meant, "an album");
}

#[test]
fn silence_at_the_end_is_not_faded() {
    let mut one = noise(1, 10., 2, RATE);
    one.extend(vec![0.; RATE as usize * 2 * 2]);
    let songs = [("one", wav(&one, 2, RATE)), two(1., 9.)[1].clone()];
    let sounding = decoded(&songs[0].1)[..RATE as usize * 20].to_vec();
    let heard_end = blend::audible_frames(&sounding, 2) * 2;
    let mut rig = Rehearsal::new(crossfade(3), &songs);
    rig.start().listen_to_the_end();
    let meant = joined(
        &sounding[..heard_end],
        &decoded(&songs[1].1),
        RATE as usize * 3,
    );
    same(&rig.heard, &meant, "a song with a silent end");
}

#[test]
fn a_long_silence_at_the_end_is_played_as_it_is() {
    let mut one = noise(1, 8., 2, RATE);
    one.extend(vec![0.; RATE as usize * 2 * 10]);
    let songs = [("one", wav(&one, 2, RATE)), two(1., 9.)[1].clone()];
    let meant = [decoded(&songs[0].1), decoded(&songs[1].1)].concat();
    let mut rig = Rehearsal::new(crossfade(2), &songs);
    rig.start().listen_to_the_end();
    same(&rig.heard, &meant, "a song with a long silence");
}

#[test]
fn short_songs_fade_for_a_third_of_the_shorter_one() {
    let songs = two(9., 6.);
    rig_with_length(&songs, 6., 2.);
    let songs = two(6., 9.);
    rig_with_length(&songs, 9., 2.);
}

fn rig_with_length(songs: &[(&str, Vec<u8>); 2], second: f64, fade: f64) {
    let mut rig = Rehearsal::new(crossfade(8), songs);
    let mut reels = rig.shelf.0.lock().unwrap();
    reels.get_mut(&id("two")).unwrap().length = Some(Duration::from_secs_f64(second));
    drop(reels);
    rig.start().listen_to_the_end();
    let fade = (fade * f64::from(RATE)) as usize;
    let meant = joined(&decoded(&songs[0].1), &decoded(&songs[1].1), fade);
    same(&rig.heard, &meant, "a short song");
}

#[test]
fn a_late_song_gets_a_shorter_fade_and_a_missing_one_none() {
    let songs = two(12., 9.);
    let (one, other) = (decoded(&songs[0].1), decoded(&songs[1].1));
    let mut rig = Rehearsal::new(crossfade(4), &songs);
    rig.arrive("two", false);
    rig.start().listen(7.2).catch_up();
    rig.arrive("two", true);
    rig.listen_to_the_end();
    let whole = one.len() + other.len();
    let overlap = (whole - rig.heard.len()) as f64 / f64::from(RATE * 2);
    assert!(overlap > 1. && overlap < 3.5, "an overlap of {overlap} s");

    let mut rig = Rehearsal::new(crossfade(4), &songs);
    rig.arrive("two", false);
    rig.start().listen_to_the_end();
    same(&rig.heard, &[one, other].concat(), "a song still loading");
}

#[test]
fn a_song_still_downloading_is_not_read_ahead() {
    let songs = two(8., 7.);
    let meant = [decoded(&songs[0].1), decoded(&songs[1].1)].concat();
    let mut rig = Rehearsal::new(crossfade(2), &songs);
    rig.arrive("one", false);
    rig.start().listen_to_the_end();
    same(&rig.heard, &meant, "a song never fully in");
}

#[test]
fn the_last_song_plays_out_in_full() {
    let songs = two(6., 1.);
    let mut rig = Rehearsal::new(crossfade(5), &songs[..1]);
    rig.start().listen_to_the_end();
    same(&rig.heard, &decoded(&songs[0].1), "the last song");
    assert_eq!(rig.names(), ["playing one", "ended one"]);
}

#[test]
fn a_pause_in_the_fade_holds_both_songs() {
    let songs = two(10., 10.);
    let mut rig = Rehearsal::new(crossfade(3), &songs);
    rig.start().listen(8.).moved_on();
    rig.player.pause();
    rig.until("a pause", |rig| {
        rig.sent(|event| matches!(event, PlaybackEvent::Paused { .. })) > 0
    });
    let paused = rig.bench.pull(4_096);
    let silent = paused.iter().rev().take(1_000).all(|sample| *sample == 0.);
    assert!(silent, "sounds while paused");
    let held = rig.seen.iter().rev().find_map(|event| match event {
        PlaybackEvent::Paused { id: Some(name), .. } => Some(name.clone()),
        _ => None,
    });
    assert_eq!(held, Some(id("two")));
    rig.heard
        .extend(paused.iter().filter(|sample| **sample != 0.));
    let playing = |event: &PlaybackEvent| matches!(event, PlaybackEvent::Playing { .. });
    let before = rig.sent(playing);
    rig.player.play();
    rig.until("a start", |rig| rig.sent(playing) > before)
        .listen_to_the_end();
    let meant = joined(
        &decoded(&songs[0].1),
        &decoded(&songs[1].1),
        RATE as usize * 3,
    );
    let sounding = |samples: &[f32]| samples.iter().filter(|s| **s != 0.).count();
    assert_eq!(sounding(&rig.heard), sounding(&meant));
}

#[test]
fn a_seek_before_the_first_sound_still_announces_the_start() {
    let songs = two(9., 1.);
    let mut rig = Rehearsal::new(Transition::Off, &songs[..1]);
    let door = rig.shelf.1.clone();
    let shut = door.shut.lock().unwrap();
    rig.start().until("a song to open", |rig| {
        rig.shelf.1.knocks.load(Ordering::SeqCst) > 0
    });
    rig.player.seek(Duration::from_secs(3));
    rig.player.seek(Duration::from_secs(5));
    rig.follow();
    drop(shut);
    rig.listen(1.);
    let started: Vec<Duration> = rig
        .seen
        .iter()
        .filter_map(|event| match event {
            PlaybackEvent::Playing { at, .. } => Some(*at),
            _ => None,
        })
        .collect();
    assert_eq!(started, [Duration::from_secs(5)]);
}

#[test]
fn a_seek_in_the_fade_moves_the_new_song_and_drops_the_old_one() {
    let songs = two(10., 12.);
    let mut rig = Rehearsal::new(crossfade(3), &songs);
    rig.start().listen(8.).moved_on();
    rig.heard.clear();
    rig.player.seek(Duration::from_secs(5));
    rig.listen_to_the_end();
    let other = decoded(&songs[1].1);
    same(
        sounding(&rig.heard),
        sounding(&other[RATE as usize * 10..]),
        "the rest",
    );
}

fn sounding(samples: &[f32]) -> &[f32] {
    let from = samples.iter().position(|sample| *sample != 0.).unwrap_or(0);
    &samples[from..]
}

#[test]
fn a_seek_back_before_the_fade_is_heard_fades_again_later() {
    let songs = two(12., 9.);
    let (one, other) = (decoded(&songs[0].1), decoded(&songs[1].1));
    let mut rig = Rehearsal::new(crossfade(3), &songs);
    rig.start().listen(8.).catch_up();
    rig.heard.clear();
    rig.player.seek(Duration::from_secs(5));
    rig.listen_to_the_end();
    let meant = joined(&one[RATE as usize * 10..], &other, RATE as usize * 3);
    same(sounding(&rig.heard), sounding(&meant), "after a seek back");
    assert_eq!(
        rig.names()
            .iter()
            .filter(|name| *name == "ended one")
            .count(),
        1
    );
}

#[test]
fn a_song_taken_back_before_its_fade_is_heard_never_sounds() {
    let songs = two(10., 9.);
    let one = decoded(&songs[0].1);
    let mut rig = Rehearsal::new(crossfade(3), &songs);
    rig.start().listen(6.).catch_up();
    rig.playlist.truncate(1);
    rig.player.unline();
    rig.until("the first song again", |rig| {
        rig.sent(
            |event| matches!(event, PlaybackEvent::Signal { id: from, .. } if *from == id("one")),
        ) > 1
    });
    rig.listen_to_the_end();
    let end = &one[one.len() - RATE as usize * 4..];
    let heard = &rig.heard[..rig.heard.iter().rposition(|sample| *sample != 0.).unwrap() + 1];
    assert_eq!(
        heard[heard.len() - end.len()..],
        *end,
        "the end is not whole"
    );
}

#[test]
fn a_skip_starts_the_chosen_song_clean() {
    let songs = two(12., 9.);
    let mut rig = Rehearsal::new(crossfade(4), &songs);
    rig.start().listen(2.);
    rig.heard.clear();
    rig.player.load(&id("two"), Duration::ZERO, false).unwrap();
    rig.listen_to_the_end();
    same(
        sounding(&rig.heard),
        sounding(&decoded(&songs[1].1)),
        "the chosen song",
    );
}

#[test]
fn a_station_is_never_faded() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    runtime.block_on(async {
        let shelf = Shelf::default();
        let reel = Reel::new(Vec::new());
        let fetch = Arc::new(shelf);
        let station = Arrival::watch(&fetch, &TrackId::Station("radio".into()), &reel);
        let song = Arrival::watch(&fetch, &id("one"), &reel);
        for _ in 0..10 {
            tokio::task::yield_now().await;
        }
        assert!(!station.complete() && song.complete());
    });
}

#[test]
fn songs_in_other_formats_fade_without_a_click_or_a_dip() {
    for (channels, rate) in [(2, 48_000), (1, 44_100), (1, 48_000)] {
        let songs = [
            ("one", wav(&noise(1, 9., 2, RATE), 2, RATE)),
            ("two", wav(&noise(2, 9., channels, rate), channels, rate)),
        ];
        let mut rig = Rehearsal::new(crossfade(3), &songs);
        rig.start().listen_to_the_end();
        let frames = rig.heard.len() / 2;
        let length = frames as f64 / f64::from(RATE);
        assert!(
            (length - 15.).abs() < 0.1,
            "{channels} at {rate}: {length} s"
        );
        let level = |samples: &[f32]| {
            10. * (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).log10()
        };
        let usual = level(&rig.heard[..RATE as usize * 4]);
        for (at, part) in rig.heard[..RATE as usize * 28]
            .chunks(RATE as usize)
            .enumerate()
        {
            let off = level(part) - usual;
            assert!(
                off.abs() < 0.6,
                "{channels} at {rate}: part {at} is {off} dB off"
            );
        }
    }
}

#[test]
fn a_surround_song_keeps_its_voice() {
    let voice = noise(1, 6., 1, RATE);
    let surround: Vec<f32> = voice
        .iter()
        .flat_map(|voice| [0., 0., *voice, 0., 0., 0.])
        .collect();
    let songs = [("one", wav(&surround, 6, RATE))];
    let mut rig = Rehearsal::new(Transition::Off, &songs);
    rig.start().listen_to_the_end();
    let meant = decoded(&wav(&voice, 1, RATE));
    assert!(rig.heard.len() >= meant.len() * 2);
    let share = FRAC_1_SQRT_2 / (1. + 2. * FRAC_1_SQRT_2);
    for (heard, meant) in rig.heard.as_chunks::<2>().0.iter().zip(&meant) {
        assert_eq!(heard[0], heard[1]);
        assert!((heard[0] - meant * share).abs() < 1e-5);
    }
    let stored = rig.seen.iter().find_map(|event| match event {
        PlaybackEvent::Signal { track, .. } => Some(track.channels),
        _ => None,
    });
    assert_eq!(stored, Some(6));
}

#[test]
fn a_dj_mix_plays_exactly_what_was_planned() {
    let one = Song {
        bpm: 124.,
        seconds: 80.,
        ..Song::default()
    };
    let other = Song {
        bpm: 127.,
        seconds: 70.,
        pickup: 0.3,
        seed: 5,
        ..Song::default()
    };
    let songs = [
        ("one", wav(&one.play(), 2, RATE)),
        ("two", wav(&other.play(), 2, RATE)),
    ];
    let mut rig = Rehearsal::new(Transition::Mix(Duration::from_secs(4)), &songs);
    rig.start().listen_to_the_end();
    let (one, other) = (decoded(&songs[0].1), decoded(&songs[1].1));
    let started = rig.seen.iter().find_map(|event| match event {
        PlaybackEvent::Playing { id: Some(name), at } if *name == id("two") => Some(*at),
        _ => None,
    });
    let entry = (started.unwrap().as_secs_f64() * f64::from(RATE)).round() as usize;
    assert!(entry > 0, "a mix enters on a beat");
    let rest = &other[other.len() - RATE as usize * 2 * 30..];
    let end = rig.heard.iter().rposition(|sample| *sample != 0.).unwrap() + 1;
    let last = rest.iter().rposition(|sample| *sample != 0.).unwrap() + 1;
    assert_eq!(
        rig.heard[end - last..end],
        rest[..last],
        "the next song goes on as it is"
    );
    let own = rig
        .heard
        .iter()
        .zip(&one)
        .take_while(|(a, b)| a == b)
        .count();
    let left = (one.len() - own) as f64 / f64::from(RATE * 2);
    assert!(
        left > 8. && left < 32.,
        "the first song is left {left} s early"
    );
}

#[test]
fn a_mix_planned_too_late_is_a_whole_crossfade() {
    let play = |bpm: f64, seed: u64| {
        let song = Song {
            bpm,
            seconds: 70.,
            seed,
            ..Song::default()
        };
        wav(&song.play(), 2, RATE)
    };
    let songs = [("one", play(124., 7)), ("two", play(127., 5))];
    let (one, other) = (decoded(&songs[0].1), decoded(&songs[1].1));
    let heard = blend::audible_frames(&one, 2);
    let meant = joined(&one[..heard * 2], &other, RATE as usize * 4);
    for answered in [62., 64., 69.] {
        let mut rig = Rehearsal::new(Transition::Mix(Duration::from_secs(4)), &songs);
        rig.prompt = false;
        rig.start().listen(answered).catch_up();
        assert!(rig.answer(), "nothing was planned");
        rig.listen_to_the_end();
        same(&rig.heard, &meant, "a late plan");
    }
}

#[test]
fn songs_that_do_not_mix_get_the_plain_crossfade() {
    let songs = [
        ("one", wav(&noise(1, 70., 2, RATE), 2, RATE)),
        ("two", wav(&noise(2, 61., 2, RATE), 2, RATE)),
    ];
    let mut rig = Rehearsal::new(Transition::Mix(Duration::from_secs(4)), &songs);
    rig.start().listen_to_the_end();
    let meant = joined(
        &decoded(&songs[0].1),
        &decoded(&songs[1].1),
        RATE as usize * 4,
    );
    same(&rig.heard, &meant, "a fallback");
}

#[test]
fn three_songs_fade_one_after_another() {
    let songs = [
        ("one", wav(&noise(1, 9., 2, RATE), 2, RATE)),
        ("two", wav(&noise(2, 9., 2, RATE), 2, RATE)),
        ("three", wav(&noise(3, 9., 2, RATE), 2, RATE)),
    ];
    let mut rig = Rehearsal::new(crossfade(2), &songs);
    rig.start().listen_to_the_end();
    let fade = RATE as usize * 2;
    let first = joined(&decoded(&songs[0].1), &decoded(&songs[1].1), fade);
    let meant = joined(&first, &decoded(&songs[2].1), fade);
    same(&rig.heard, &meant, "three songs");
}

fn sped(heard: &[f32], meant: &[f32], tempo: Tempo, what: &str) {
    let meant = speed::render(meant, RATE, 2, tempo);
    let settled = RATE as usize / 20 * 2;
    let end = meant.len() - RATE as usize / 50 * 2;
    let off = |late: usize, end: usize| {
        let pairs = heard[late..].iter().zip(&meant).take(end).skip(settled);
        pairs.fold(0f32, |most, (a, b)| most.max((a - b).abs()))
    };
    let late = (0..800)
        .step_by(2)
        .min_by(|a, b| off(*a, settled * 2).total_cmp(&off(*b, settled * 2)))
        .unwrap();
    assert!(heard.len() - late >= end, "{what} is cut short");
    let worst = off(late, end);
    assert!(worst < 1e-6, "{what} is {worst} off, {late} late");
    let rest = heard.get(late + meant.len()..).unwrap_or_default();
    assert!(
        rest.iter().all(|sample| sample.abs() < 1e-3),
        "{what} rings on"
    );
}

#[test]
fn joins_and_fades_are_the_usual_ones_at_another_speed() {
    let songs = two(9., 8.);
    let (one, other) = (decoded(&songs[0].1), decoded(&songs[1].1));
    let fade = RATE as usize * 2;
    let gapless = [one.clone(), other.clone()].concat();
    for speed in [0.7, 1.4] {
        let tempo = Tempo::tied(speed);
        let writer = SpeedWriter::new(tempo);
        let mut rig = Rehearsal::at(Some(&writer), Transition::Off, &songs);
        rig.start().listen_to_the_end();
        sped(&rig.heard, &gapless, tempo, "a gapless join");
        assert_eq!(rig.names().last().unwrap(), "ended two");

        let mut rig = Rehearsal::at(Some(&writer), crossfade(2), &songs);
        rig.start().listen_to_the_end();
        sped(
            &rig.heard,
            &joined(&one, &other, fade),
            tempo,
            "a crossfade",
        );
    }
}

#[test]
fn a_dj_mix_stays_on_the_beat_at_another_speed() {
    let play = |bpm: f64, seconds: f64, seed: u64| {
        let song = Song {
            bpm,
            seconds,
            seed,
            drums: 0.6,
            tune: 0.6,
            ..Song::default()
        };
        wav(&song.play(), 2, RATE)
    };
    let songs = [("one", play(124., 80., 7)), ("two", play(127., 70., 5))];
    let mix = Transition::Mix(Duration::from_secs(4));
    let mut usual = Rehearsal::new(mix, &songs);
    usual.start().listen_to_the_end();
    let tempo = Tempo::tied(1.25);
    let writer = SpeedWriter::new(tempo);
    let mut rig = Rehearsal::at(Some(&writer), mix, &songs);
    rig.start().listen_to_the_end();
    let last = usual
        .heard
        .iter()
        .rposition(|sample| *sample != 0.)
        .unwrap();
    sped(
        &rig.heard,
        &usual.heard[..(last + 1).next_multiple_of(2)],
        tempo,
        "a dj mix",
    );
}

#[test]
fn the_next_song_starts_when_the_first_one_is_heard_out() {
    let songs = two(8., 9.);
    for tempo in [Tempo::tied(1.25), Tempo::apart(0.8, 0.)] {
        let writer = SpeedWriter::new(tempo);
        let mut rig = Rehearsal::at(Some(&writer), Transition::Off, &songs);
        let over = 8. / f64::from(tempo.speed());
        rig.start().listen(over - 0.15);
        assert_eq!(rig.names(), ["playing one"], "{tempo:?}");
        rig.listen(0.3).moved_on();
        assert_eq!(rig.names()[1..3], ["ended one", "playing two"], "{tempo:?}");
        rig.listen(2.);
        let at = rig.position("two").as_secs_f64();
        let meant = 2.15 * f64::from(tempo.speed());
        assert!((at - meant).abs() < 0.15, "{tempo:?}: {at} for {meant}");
    }
}

#[test]
fn a_seek_lands_in_the_song_and_not_on_the_clock() {
    let songs = two(12., 9.);
    let one = decoded(&songs[0].1);
    let tempo = Tempo::tied(1.25);
    let writer = SpeedWriter::new(tempo);
    let mut rig = Rehearsal::at(Some(&writer), Transition::Off, &songs[..1]);
    rig.start().listen(2.);
    rig.heard.clear();
    rig.player.seek(Duration::from_secs(7));
    rig.listen(2.);
    let at = rig.position("one").as_secs_f64();
    assert!((at - 9.5).abs() < 0.15, "{at}");
    let meant = speed::render(&one[RATE as usize * 14..], RATE, 2, tempo);
    let part = &rig.heard[RATE as usize..][..4_000];
    let found = (0..RATE as usize * 2).step_by(2).any(|from| {
        meant[from..]
            .iter()
            .zip(part)
            .all(|(a, b)| (a - b).abs() < 1e-6)
    });
    assert!(found, "it plays something else");
}

#[test]
fn a_station_plays_at_its_own_speed_and_a_song_after_it_does_not() {
    let songs = two(4., 8.);
    let station = TrackId::Station("radio".into());
    let writer = SpeedWriter::new(Tempo::tied(1.4));
    let mut rig = Rehearsal::at(Some(&writer), Transition::Off, &songs);
    let reel = rig.shelf.0.lock().unwrap()[&id("one")].clone();
    rig.shelf.0.lock().unwrap().insert(station.clone(), reel);
    rig.playlist = vec![station];
    rig.start().listen(3.);
    let one = decoded(&songs[0].1);
    let heard = sounding(&rig.heard);
    assert_eq!(heard, &sounding(&one)[..heard.len()]);
    rig.playlist = vec![id("two")];
    rig.heard.clear();
    rig.start().listen(3.);
    let at = rig.position("two").as_secs_f64();
    assert!((at - 4.2).abs() < 0.3, "{at}");
}
