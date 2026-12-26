use std::num::NonZero;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result};
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use windows::Win32::Media::Audio::{
    IAudioSessionControl2, IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::core::Interface as _;

use super::capture::{Capture, Heard};
use super::live::{Feeder, LEAD, line};
use super::{ALLOWED, Standing, State, Tools};
use crate::audio::{Chain, Volume};
use crate::output::{self, Output};
use crate::spectrum::loudness::sessions::{Apartment, sessions_of};

const HUSHED: f32 = 0.001;
const RAISE: f32 = 1. / HUSHED;
const SLACK: f32 = 1.001;
const REST: Duration = Duration::from_millis(250);
const TURN: Duration = Duration::from_millis(12);
const DOZE: Duration = Duration::from_millis(30);
const PASSAGE: Duration = Duration::from_millis(40);
const HUSH: Duration = Duration::from_millis(40);
const SETTLE: Duration = Duration::from_millis(120);
const CHECK: Duration = Duration::from_millis(60);
const SEARCH: Duration = Duration::from_secs(2);
const HEAL: Duration = Duration::from_millis(500);
const HEAL_LATER: Duration = Duration::from_secs(2);
const HEALS: u32 = 20;
const LEAVE: Duration = Duration::from_millis(15);
const QUIET: Duration = Duration::from_secs(4);
const RETRY: Duration = Duration::from_secs(3);
const SILENCE: f32 = 1e-6;
const MARGIN: f32 = 3.;
const LEAST: f32 = 0.1;
const CEILING: f32 = 1.6;
const CALM: f32 = 0.995;
const TRIPS: u32 = 6;
const STUBBORN: u32 = 4;
const PERSIST: Duration = Duration::from_millis(400);
const FORGIVE: Duration = Duration::from_secs(20);
const FAILURES: u32 = 3;
const FAINTEST: f32 = 0.01;

struct Voice {
    id: String,
    volume: ISimpleAudioVolume,
    usual: f32,
}

impl Voice {
    fn of(session: &IAudioSessionControl2) -> windows::core::Result<Self> {
        let volume: ISimpleAudioVolume = session.cast()?;
        let level = unsafe { volume.GetMasterVolume() }?;
        let name = unsafe { session.GetSessionInstanceIdentifier() }?;
        let id = unsafe { name.to_string() }.unwrap_or_default();
        unsafe { CoTaskMemFree(Some(name.0.cast_const().cast())) };
        Ok(Self {
            id,
            volume,
            usual: usual(level),
        })
    }

    fn hush(&mut self) -> windows::core::Result<bool> {
        let level = unsafe { self.volume.GetMasterVolume() }?;
        if hushed(level) || level <= 0. {
            return Ok(false);
        }
        self.usual = level;
        unsafe {
            self.volume
                .SetMasterVolume(level * HUSHED, std::ptr::null())
        }?;
        Ok(true)
    }

    fn free(&self) {
        let level = unsafe { self.volume.GetMasterVolume() };
        if level.is_ok_and(hushed) {
            unsafe { self.volume.SetMasterVolume(self.usual, std::ptr::null()) }.ok();
        }
    }
}

fn audible(raised: &[f32]) -> bool {
    raised.iter().any(|sample| sample.abs() > SILENCE)
}

fn hushed(level: f32) -> bool {
    level > 0. && level <= HUSHED * SLACK
}

fn usual(level: f32) -> f32 {
    match hushed(level) {
        true => (level * RAISE).min(1.),
        false => level,
    }
}

struct Voices(Vec<Voice>);

impl Voices {
    fn find(devices: &IMMDeviceEnumerator, process: u32) -> windows::core::Result<Self> {
        Ok(Self(
            sessions_of(devices, process)?
                .iter()
                .filter_map(|session| Voice::of(session).ok())
                .collect(),
        ))
    }

    fn hush(&mut self) -> bool {
        let mut moved = false;
        for voice in &mut self.0 {
            moved |= voice.hush().unwrap_or(false);
        }
        moved
    }

    fn adopt(&mut self, mut found: Self) {
        for voice in std::mem::take(&mut found.0) {
            self.0.retain(|known| known.id != voice.id);
            self.0.push(voice);
        }
    }
}

impl Drop for Voices {
    fn drop(&mut self) {
        for voice in &self.0 {
            voice.free();
        }
    }
}

struct Guard {
    recent: f32,
}

impl Guard {
    fn new(gain: f32) -> Self {
        Self { recent: gain }
    }

    fn follow(&mut self, gain: f32) {
        self.recent = (self.recent * CALM).max(gain);
    }

    fn trust(&mut self) {
        self.recent = 1.;
    }

    fn limit(&self) -> f32 {
        (self.recent * MARGIN).clamp(LEAST, CEILING)
    }

    fn passes(&self, raised: &[f32]) -> bool {
        let limit = self.limit();
        raised.iter().all(|sample| sample.abs() <= limit)
    }
}

struct Engaged {
    process: u32,
    output: Output,
    feeder: Feeder,
    capture: Capture,
    voices: Voices,
    guard: Guard,
    raised: Vec<f32>,
    settled: Instant,
    checked: Instant,
    searched: Instant,
    sounded: Instant,
    caught: Instant,
    tripped: Option<Instant>,
    trips: u32,
    bursts: u32,
    playing: bool,
    _changed: UnboundedReceiver<()>,
}

impl Engaged {
    fn open(process: u32, mut voices: Voices, tools: &Tools, gain: f32) -> Result<Self> {
        let chain = Chain {
            volume: Volume::new(1.),
            analyzer: tools.analyzer.clone(),
            speed: Default::default(),
            equalizer: tools.equalizer.clone(),
            effects: tools.effects.clone(),
            audition: tools.audition.clone(),
            spectrum: tools.spectrum.clone(),
            meter: tools.meter.clone(),
        };
        let (changed, listening) = unbounded_channel();
        let output = Output::open(chain, changed)?;
        output.sink().pause();
        let rate = NonZero::new(output.rate()).context("the output has no rate")?;
        let capture = Capture::open(process, rate.get())
            .context("cannot listen to the program that plays")?;
        let (feeder, live) = line(rate, output.format().clone());
        output.sink().append(live);
        voices.hush();
        let now = Instant::now();
        Ok(Self {
            process,
            output,
            feeder,
            capture,
            voices,
            guard: Guard::new(gain),
            raised: Vec::new(),
            settled: now + SETTLE,
            checked: now,
            searched: now,
            sounded: now,
            caught: now,
            tripped: None,
            trips: 0,
            bursts: 0,
            playing: false,
            _changed: listening,
        })
    }

    fn turn(&mut self, devices: &IMMDeviceEnumerator, gain: f32) -> Result<bool> {
        if self.sounded.elapsed() >= QUIET {
            std::thread::sleep(DOZE);
        }
        self.capture.wait(TURN);
        self.guard.follow(gain);
        let settling = Instant::now() < self.settled;
        let raised = &mut self.raised;
        raised.clear();
        self.capture.read(|heard| match heard {
            Heard::Sound(samples) => raised.extend(samples.iter().map(|sample| sample * RAISE)),
            Heard::Silence(samples) => raised.resize(raised.len() + samples, 0.),
        })?;
        if audible(raised) {
            self.caught = Instant::now();
        }
        if settling {
            raised.fill(0.);
        } else if !self.guard.passes(raised) {
            raised.fill(0.);
            self.trip(devices)?;
        }
        if audible(&self.raised) {
            self.sounded = Instant::now();
        }
        let sounding = self.sounded.elapsed() < QUIET;
        if sounding != self.playing {
            self.playing = sounding;
            match sounding {
                true => self.output.play(),
                false => self.output.pause(),
            }
        }
        if self.playing {
            self.feeder.push(&self.raised);
        }
        if self.checked.elapsed() >= CHECK {
            self.checked = Instant::now();
            if self.voices.hush() {
                self.settled = Instant::now() + SETTLE;
            }
        }
        if self.playing && self.searched.elapsed() >= SEARCH {
            self.search(devices)?;
        }
        Ok(self.trips < TRIPS && !self.output.failed())
    }

    fn trip(&mut self, devices: &IMMDeviceEnumerator) -> Result<()> {
        let since = self.tripped.map(|at| at.elapsed());
        self.tripped = Some(Instant::now());
        if since.is_none_or(|since| since >= FORGIVE) {
            self.trips = 0;
        }
        if since.is_none_or(|since| since >= PERSIST) {
            self.bursts = 0;
        }
        let moved = self.voices.hush();
        if self.search(devices)? || moved {
            self.trips += 1;
            self.settled = Instant::now() + SETTLE;
            return Ok(());
        }
        self.bursts += 1;
        self.settled = Instant::now() + HUSH;
        if self.bursts >= STUBBORN {
            self.guard.trust();
        }
        Ok(())
    }

    fn search(&mut self, devices: &IMMDeviceEnumerator) -> Result<bool> {
        self.searched = Instant::now();
        let mut found = Voices::find(devices, self.process)?;
        let moved = found.hush();
        if moved {
            self.settled = Instant::now() + SETTLE;
        }
        self.voices.adopt(found);
        Ok(moved)
    }

    fn lag(&self) -> Duration {
        LEAD + PASSAGE + self.output.lag()
    }

    fn leave(self, hurried: bool) {
        self.feeder.end();
        if self.playing && !hurried && !self.output.failed() {
            std::thread::sleep(LEAVE + self.output.lag());
        }
        self.output.pause();
        drop(self.voices);
    }
}

pub(super) fn run(state: &State, tools: &Tools) {
    if let Err(error) = work(state, tools) {
        log::warn!("takeover: cannot reach the system's sound: {error:#}");
    }
    release(state, tools);
}

fn release(state: &State, tools: &Tools) {
    state.set_delay(Duration::ZERO);
    state.set_caught(None);
    tools.spectrum.set_follows_loudness(true);
    tools.spectrum.set_lift(1.);
}

fn work(state: &State, tools: &Tools) -> Result<()> {
    let _apartment = Apartment::enter()?;
    let devices: IMMDeviceEnumerator =
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }?;
    let mut engaged: Option<Engaged> = None;
    let mut healed = None;
    let mut looked = (None, 0);
    let mut refused: Option<(u32, u32, Instant)> = None;
    while !state.over() {
        let process = state.process();
        let wanted = process.filter(|_| {
            ALLOWED.load(std::sync::atomic::Ordering::Relaxed)
                && tools.shape()
                && !output::plays_directly()
        });
        if let Some(mut playing) = engaged.take() {
            if wanted != Some(playing.process) {
                playing.leave(state.over());
                release(state, tools);
                Standing::Idle.announce();
                continue;
            }
            let gain = state.gain();
            tools.spectrum.set_lift(1. / gain.max(FAINTEST));
            match playing.turn(&devices, gain) {
                Ok(true) => {
                    state.set_caught(Some(playing.caught));
                    engaged = Some(playing);
                }
                outcome => {
                    let gone = playing.output.failed();
                    if let Err(error) = outcome {
                        log::warn!("takeover: lost the sound: {error:#}");
                    }
                    let process = playing.process;
                    playing.leave(state.over());
                    release(state, tools);
                    if !gone {
                        refused = Some(counted(refused, process));
                    }
                }
            }
            continue;
        }
        let Some(process) = wanted else {
            if process.is_some() && healed != process {
                if looked.0 != process {
                    looked = (process, 0);
                }
                looked.1 += 1;
                match Voices::find(&devices, process.unwrap_or_default()) {
                    Ok(found) if !found.0.is_empty() => healed = process,
                    _ => {
                        std::thread::park_timeout(match looked.1 < HEALS {
                            true => HEAL,
                            false => HEAL_LATER,
                        });
                        continue;
                    }
                }
            }
            if process.is_none() || !ALLOWED.load(std::sync::atomic::Ordering::Relaxed) {
                refused = None;
                Standing::Idle.announce();
            }
            std::thread::park_timeout(REST);
            continue;
        };
        if let Some((_, times, at)) = refused.filter(|(id, ..)| *id == process) {
            if times >= FAILURES {
                Standing::Failed.announce();
                std::thread::park_timeout(REST);
                continue;
            }
            if at.elapsed() < RETRY {
                std::thread::park_timeout(REST);
                continue;
            }
        }
        let voices = match Voices::find(&devices, process) {
            Ok(voices) if !voices.0.is_empty() => voices,
            _ => {
                std::thread::park_timeout(REST);
                continue;
            }
        };
        match Engaged::open(process, voices, tools, state.gain()) {
            Ok(playing) => {
                output::raise_decoder_priority();
                healed = Some(process);
                state.set_delay(playing.lag());
                tools.spectrum.set_follows_loudness(false);
                Standing::Active.announce();
                engaged = Some(playing);
            }
            Err(error) => {
                log::warn!("takeover: cannot take the sound over: {error:#}");
                refused = Some(counted(refused, process));
            }
        }
    }
    if let Some(playing) = engaged.take() {
        playing.leave(true);
    }
    Standing::Idle.announce();
    Ok(())
}

fn counted(refused: Option<(u32, u32, Instant)>, process: u32) -> (u32, u32, Instant) {
    let times = refused
        .filter(|(id, _, at)| *id == process && at.elapsed() < FORGIVE)
        .map_or(0, |(_, times, _)| times);
    (process, times + 1, Instant::now())
}

#[cfg(test)]
mod tests {
    use super::super::live::CHANNELS;
    use super::super::{Takeover, allow, standing};
    use super::*;
    use crate::audio::Meter;
    use crate::equalizer::{Curve, EqualizerWriter};
    use crate::spectrum::{Analyzer, Spectrum};

    #[test]
    fn a_lowered_level_still_tells_the_usual_one() {
        for level in [0.01, 0.2, 0.55, 1.] {
            assert!(!hushed(level) && hushed(level * HUSHED));
            assert!((usual(level * HUSHED) - level).abs() < 1e-4);
            assert_eq!(usual(level), level);
        }
        assert!(!hushed(0.) && usual(0.) == 0.);
    }

    #[test]
    fn quiet_music_that_was_lowered_is_still_heard() {
        let quiet = 0.001 * 0.02 * HUSHED;
        assert!(audible(&[0., quiet * RAISE]));
        assert!(!audible(&[0.; 960]));
    }

    #[test]
    fn a_guard_that_was_wrong_lets_the_sound_through_for_a_while() {
        let mut guard = Guard::new(0.05);
        assert!(!guard.passes(&[0.9]));
        guard.trust();
        assert!(guard.passes(&[0.9]) && !guard.passes(&[50.]));
    }

    #[test]
    fn sound_that_was_not_lowered_never_gets_through() {
        let guard = Guard::new(0.12);
        let loud: Vec<f32> = (0..960).map(|at| (at as f32 * 0.05).sin() * 0.05).collect();
        let raised: Vec<f32> = loud.iter().map(|sample| sample * RAISE).collect();
        assert!(guard.passes(&loud));
        assert!(!guard.passes(&raised));
        assert!(guard.limit() < 0.4);
        assert!(Guard::new(1.).limit() <= CEILING);
    }

    #[test]
    fn turning_the_volume_down_does_not_trip_the_guard() {
        let mut guard = Guard::new(1.);
        for _ in 0..10 {
            guard.follow(0.1);
        }
        assert!(guard.passes(&[1.]));
        for _ in 0..2_000 {
            guard.follow(0.1);
        }
        assert!(!guard.passes(&[1.]));
    }

    #[test]
    fn a_level_raised_elsewhere_passes_once_it_is_known() {
        let mut guard = Guard::new(0.125);
        assert!(!guard.passes(&[0.42]));
        guard.follow(0.42);
        assert!(guard.passes(&[0.42]));
    }

    fn level_of(devices: &IMMDeviceEnumerator, process: u32) -> Vec<f32> {
        sessions_of(devices, process)
            .unwrap()
            .iter()
            .map(|session| {
                let volume: ISimpleAudioVolume = session.cast().unwrap();
                unsafe { volume.GetMasterVolume() }.unwrap()
            })
            .collect()
    }

    fn tone(samples: &[f32], rate: f64, hz: f64) -> (f64, f64) {
        let frames = samples.len() / CHANNELS;
        let (mut a, mut b) = (0., 0.);
        for at in 0..frames {
            let angle = std::f64::consts::TAU * hz * at as f64 / rate;
            a += f64::from(samples[at * CHANNELS]) * angle.sin() * 2. / frames as f64;
            b += f64::from(samples[at * CHANNELS]) * angle.cos() * 2. / frames as f64;
        }
        let mut rest = 0.;
        for at in 0..frames {
            let angle = std::f64::consts::TAU * hz * at as f64 / rate;
            let left = f64::from(samples[at * CHANNELS]) - a * angle.sin() - b * angle.cos();
            rest += left * left;
        }
        (a.hypot(b), (rest / frames as f64).sqrt())
    }

    #[test]
    #[ignore = "plays a very quiet tone through ffplay"]
    fn a_playing_program_goes_through_the_equalizer() {
        const HZ: f64 = 60.;
        const SENT: f64 = 0.01;
        const RATE: u32 = 48_000;
        let _apartment = Apartment::enter().unwrap();
        let devices: IMMDeviceEnumerator =
            unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }.unwrap();
        let mut player = std::process::Command::new("ffplay")
            .args(["-nodisp", "-loglevel", "quiet", "-f", "lavfi", "-i"])
            .arg(format!("aevalsrc={SENT}*sin(2*PI*{HZ}*t):s=48000:c=stereo"))
            .spawn()
            .unwrap();
        let id = player.id();
        let mut writer = EqualizerWriter::new(false, false, Curve::bands(&[-12.; 10]));
        let (spectrum, _loudness) = Spectrum::of_loudness(1.);
        let tools = Tools {
            equalizer: writer.reader(),
            effects: Default::default(),
            audition: Default::default(),
            analyzer: Analyzer::default(),
            spectrum: spectrum.clone(),
            meter: Meter::default(),
        };
        allow(true);
        let (takeover, held) = Takeover::start(tools, 1.);
        takeover.set_process(Some(id));
        std::thread::sleep(Duration::from_secs(2));
        println!(
            "equalizer off: {:?} {:?}",
            standing(),
            level_of(&devices, id)
        );
        assert_eq!(standing(), Standing::Idle);
        assert!(level_of(&devices, id).iter().all(|level| *level == 1.));

        let ears = Capture::open(std::process::id(), RATE).unwrap();
        let listen = |seconds: u64| {
            let mut heard = Vec::new();
            let until = Instant::now() + Duration::from_secs(seconds);
            while Instant::now() < until {
                ears.wait(TURN);
                ears.read(|packet| match packet {
                    Heard::Sound(samples) => heard.extend_from_slice(samples),
                    Heard::Silence(samples) => heard.resize(heard.len() + samples, 0.),
                })
                .unwrap();
            }
            heard
        };
        let report = |name: &str, heard: &[f32]| {
            let piece = RATE as usize / 20 * CHANNELS;
            let pieces: Vec<_> = heard
                .chunks_exact(piece)
                .map(|piece| tone(piece, RATE.into(), HZ))
                .collect();
            let least = pieces
                .iter()
                .map(|(level, _)| *level)
                .fold(f64::MAX, f64::min);
            let most = pieces.iter().map(|(level, _)| *level).fold(0., f64::max);
            let rest = pieces.iter().map(|(_, rest)| *rest).fold(0., f64::max);
            println!(
                "{name}: {:.2} s, level {least:.6}..{most:.6}, worst error {:.1} dB",
                heard.len() as f64 / f64::from(RATE) / CHANNELS as f64,
                20. * (rest / (most / 2f64.sqrt())).log10()
            );
            (least, most, rest)
        };
        report("direct", &listen(2));
        writer.set_enabled(true);
        let moving = listen(2);
        let loudest = moving
            .iter()
            .fold(0f32, |most, sample| most.max(sample.abs()));
        println!("switching on: loudest {loudest:.6}");
        println!(
            "equalizer on: {:?} {:?} delay {:?}",
            standing(),
            level_of(&devices, id),
            takeover.delay()
        );
        assert_eq!(standing(), Standing::Active);
        assert!(!spectrum.follows_loudness());
        let (least, most, rest) = report("equalized", &listen(8));
        writer.set_enabled(false);
        let moving = listen(1);
        let back = moving
            .iter()
            .fold(0f32, |most, sample| most.max(sample.abs()));
        println!("switching off: loudest {back:.6}");
        report("direct again", &listen(1));
        println!("after: {:?} {:?}", standing(), level_of(&devices, id));
        assert!(level_of(&devices, id).iter().all(|level| *level == 1.));

        writer.set_enabled(true);
        std::thread::sleep(Duration::from_secs(1));
        assert!(level_of(&devices, id).iter().all(|level| hushed(*level)));
        drop(held);
        let left = level_of(&devices, id);
        player.kill().ok();
        player.wait().ok();
        println!("dropped: {left:?}");
        assert!(left.iter().all(|level| *level == 1.));
        assert!(loudest < SENT as f32 * 2.2 && back < SENT as f32 * 2.2);
        assert!(least > most * 0.98, "the sound wavered");
        assert!(most < SENT * 0.5, "the equalizer did not lower it");
        assert!(rest < most * 0.02, "the sound had gaps");
    }

    #[test]
    #[ignore = "plays very quiet beeps through ffplay"]
    fn the_delay_holds_over_time() {
        const RATE: u32 = 48_000;
        let _apartment = Apartment::enter().unwrap();
        let mut player = std::process::Command::new("ffplay")
            .args(["-nodisp", "-loglevel", "quiet", "-f", "lavfi", "-i"])
            .arg("aevalsrc=if(lt(mod(t\\,0.5)\\,0.1)\\,0.01*sin(2*PI*60*t)\\,0):s=48000:c=stereo")
            .spawn()
            .unwrap();
        let id = player.id();
        let writer = EqualizerWriter::new(true, false, Curve::bands(&[0.; 10]));
        let tools = Tools {
            equalizer: writer.reader(),
            effects: Default::default(),
            audition: Default::default(),
            analyzer: Analyzer::default(),
            spectrum: Spectrum::new(),
            meter: Meter::default(),
        };
        allow(true);
        let (takeover, held) = Takeover::start(tools, 1.);
        takeover.set_process(Some(id));
        std::thread::sleep(Duration::from_secs(2));
        assert_eq!(standing(), Standing::Active);

        let onsets = |process: u32, raise: f32| {
            std::thread::spawn(move || {
                let _apartment = Apartment::enter().unwrap();
                let ears = Capture::open(process, RATE).unwrap();
                let started = Instant::now();
                let mut heard = Vec::new();
                let mut first = None;
                while started.elapsed() < Duration::from_secs(45) {
                    ears.wait(TURN);
                    ears.read(|packet| {
                        first.get_or_insert_with(Instant::now);
                        match packet {
                            Heard::Sound(samples) => {
                                heard.extend(samples.iter().map(|s| s * raise))
                            }
                            Heard::Silence(samples) => heard.resize(heard.len() + samples, 0.),
                        }
                    })
                    .unwrap();
                }
                let mut quiet = 0;
                let mut found = Vec::new();
                for (at, frame) in heard.as_chunks::<CHANNELS>().0.iter().enumerate() {
                    match frame[0].abs() > 0.001 {
                        true => {
                            if quiet > RATE as usize / 5 {
                                found.push(at as f64 * 1_000. / f64::from(RATE));
                            }
                            quiet = 0;
                        }
                        false => quiet += 1,
                    }
                }
                (first.unwrap(), found)
            })
        };
        let sent = onsets(id, RAISE);
        let heard = onsets(std::process::id(), 1.);
        let (sent_from, sent) = sent.join().unwrap();
        let (heard_from, heard) = heard.join().unwrap();
        let expected = takeover.delay();
        drop(held);
        player.kill().ok();
        player.wait().ok();
        let shift = match heard_from >= sent_from {
            true => (heard_from - sent_from).as_secs_f64() * 1_000.,
            false => -(sent_from - heard_from).as_secs_f64() * 1_000.,
        };
        let steps: Vec<f64> = heard.windows(2).map(|pair| pair[1] - pair[0]).collect();
        let delays: Vec<f64> = sent
            .iter()
            .filter_map(|at| {
                heard
                    .iter()
                    .map(|heard| heard + shift - at)
                    .find(|delay| *delay > 0.)
            })
            .collect();
        println!(
            "{} beeps, apart {:.2}..{:.2} ms, first delays {:.1?}, last {:.1?}, reckoned {expected:?}",
            heard.len(),
            steps.iter().copied().fold(f64::MAX, f64::min),
            steps.iter().copied().fold(0., f64::max),
            &delays[..3],
            &delays[delays.len() - 3..],
        );
        assert!(heard.len() > 80);
    }
}
