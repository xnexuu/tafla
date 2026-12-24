use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, OnceLock, PoisonError, Weak};
use std::thread::Thread;
use std::time::{Duration, Instant};

use super::{FALLEN, HUSH, Lane, N_BANDS, Spectrum};

const TICK: Duration = Duration::from_millis(20);
const YIELD: Duration = Duration::from_millis(100);
const RETRY: Duration = Duration::from_secs(2);
const STEP: f32 = 0.01;
const ATTACK: f32 = 0.04;
const RELEASE: f32 = 0.18;
const HUSHED: f32 = 0.2;
const STEPS: usize = 6;
const PER_BAND: f32 = STEP * STEPS as f32;
const REACH: usize = N_BANDS / 2;
const TRAIL: usize = STEPS * (REACH + 1) + 2;
const EDGE: f32 = 0.45;
const CURVE: f32 = 1.7;
const CEILING: f32 = 0.92;

#[derive(Clone)]
pub struct Loudness(Arc<Source>);

struct Source {
    process: AtomicU32,
    gain: AtomicU32,
    thread: OnceLock<Thread>,
}

impl Drop for Source {
    fn drop(&mut self) {
        if let Some(thread) = self.thread.get() {
            thread.unpark();
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outlet {
    pub open: bool,
    pub sounding: bool,
}

impl Loudness {
    pub fn outlet(&self) -> Option<Outlet> {
        sessions::outlet(self.process()?)
    }

    pub(super) fn process(&self) -> Option<u32> {
        Some(self.0.process.load(Ordering::Relaxed)).filter(|process| *process != 0)
    }

    pub fn set_process(&self, process: Option<u32>) {
        self.0
            .process
            .store(process.unwrap_or_default(), Ordering::Relaxed);
    }

    pub fn set_gain(&self, gain: f32) {
        self.0.gain.store(gain.to_bits(), Ordering::Relaxed);
    }
}

impl Spectrum {
    pub fn of_loudness(gain: f32) -> (Self, Loudness) {
        let spectrum = Self {
            loudness: Arc::new(AtomicBool::new(true)),
            ..Self::new()
        };
        let source = Arc::new(Source {
            process: AtomicU32::new(0),
            gain: AtomicU32::new(gain.to_bits()),
            thread: OnceLock::new(),
        });
        let (target, followed) = (spectrum.clone(), Arc::downgrade(&source));
        let spawned = std::thread::Builder::new()
            .name("loudness".to_owned())
            .spawn(move || follow(&followed, &target));
        match spawned {
            Ok(follower) => {
                source.thread.set(follower.thread().clone()).ok();
                spectrum
                    .analyzers
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(follower);
            }
            Err(error) => log::error!("spectrum: cannot spawn loudness thread: {error}"),
        }
        (spectrum, Loudness(source))
    }

    pub fn follows_loudness(&self) -> bool {
        self.loudness.load(Ordering::Relaxed)
    }

    #[cfg(windows)]
    pub(crate) fn set_follows_loudness(&self, follows: bool) {
        self.loudness.store(follows, Ordering::Relaxed);
    }
}

fn follow(source: &Weak<Source>, spectrum: &Spectrum) {
    while source.strong_count() > 0 {
        if spectrum.listeners.load(Ordering::Relaxed) == 0 {
            std::thread::park();
            continue;
        }
        if let Err(error) = ride(source, spectrum) {
            log::warn!("spectrum: cannot read the loudness: {error}");
            std::thread::park_timeout(RETRY);
        }
    }
}

fn ride(source: &Weak<Source>, spectrum: &Spectrum) -> sessions::Result<()> {
    let mut meters = sessions::Meters::open()?;
    let mut waves = [Wave::new(), Wave::new()];
    let lanes = [&spectrum.left, &spectrum.right];
    let mut last = Instant::now();
    while spectrum.listeners.load(Ordering::Relaxed) > 0 {
        let Some(source) = source.upgrade() else {
            break;
        };
        if !spectrum.follows_loudness() {
            drop(source);
            waves = [Wave::new(), Wave::new()];
            last = Instant::now();
            std::thread::sleep(YIELD);
            continue;
        }
        let process = source.process.load(Ordering::Relaxed);
        let gain = f32::from_bits(source.gain.load(Ordering::Relaxed));
        drop(source);
        let absolute = spectrum.absolute.load(Ordering::Relaxed);
        let peaks = meters.read((process != 0).then_some(process));
        let elapsed = last.elapsed();
        last += elapsed;
        for ((wave, lane), peak) in waves.iter_mut().zip(lanes).zip(peaks) {
            wave.advance(height(peak, gain, absolute), elapsed);
            wave.publish(lane);
        }
        std::thread::sleep(TICK);
    }
    if spectrum.follows_loudness() {
        for lane in lanes {
            Wave::new().publish(lane);
        }
    }
    Ok(())
}

fn height(peak: f32, gain: f32, absolute: bool) -> f32 {
    if !peak.is_finite() || peak <= HUSH {
        return 0.;
    }
    let own = peak.min(1.).powf(CURVE) * CEILING;
    match absolute {
        true => own,
        false => own * gain.clamp(0., 1.).sqrt(),
    }
}

fn sides(peaks: &[f32]) -> [f32; 2] {
    let loudest = |start: usize| {
        peaks
            .iter()
            .skip(start)
            .step_by(2)
            .copied()
            .fold(0., f32::max)
    };
    match peaks.len() {
        0 | 1 => [loudest(0); 2],
        _ => [loudest(0), loudest(1)],
    }
}

struct Wave {
    level: f32,
    trail: VecDeque<f32>,
    owed: f32,
}

impl Wave {
    fn new() -> Self {
        Self {
            level: 0.,
            trail: VecDeque::from(vec![0.; TRAIL]),
            owed: 0.,
        }
    }

    fn advance(&mut self, target: f32, elapsed: Duration) {
        self.owed = (self.owed + elapsed.as_secs_f32()).min(STEP * TRAIL as f32);
        while self.owed >= STEP {
            self.owed -= STEP;
            self.step(target);
        }
    }

    fn step(&mut self, target: f32) {
        let settle = match target > self.level {
            true => ATTACK,
            false => RELEASE,
        };
        self.level += (target - self.level) * share(settle);
        if target <= 0. {
            self.level = settled(self.level);
            for past in &mut self.trail {
                *past = settled(*past * (1. - share(HUSHED)));
            }
        }
        self.trail.pop_back();
        self.trail.push_front(self.level);
    }

    fn at(&self, age: f32) -> f32 {
        let place = ((age - self.owed) / STEP).max(0.);
        let index = place as usize;
        let past = |index: usize| self.trail.get(index).copied().unwrap_or_default();
        past(index) + (past(index + 1) - past(index)) * place.fract()
    }

    fn bands(&self) -> [f32; N_BANDS] {
        std::array::from_fn(|band| {
            let out = match band < REACH {
                true => REACH - 1 - band,
                false => band - REACH,
            };
            let far = out as f32 / (REACH - 1) as f32;
            let age = out as f32 * PER_BAND;
            let near = self.at(age - PER_BAND) + self.at(age + PER_BAND);
            (near + self.at(age) * 2.) / 4. * (1. - EDGE * far * far)
        })
    }

    fn publish(&self, lane: &Lane) {
        for (band, level) in self.bands().into_iter().enumerate() {
            lane.set(band, level);
        }
    }
}

fn share(settle: f32) -> f32 {
    1. - (-STEP / settle).exp()
}

fn settled(level: f32) -> f32 {
    match level < FALLEN {
        true => 0.,
        false => level,
    }
}

#[cfg(windows)]
#[path = "sessions.rs"]
pub(crate) mod sessions;

#[cfg(not(windows))]
pub(crate) mod sessions {
    pub(super) type Result<T> = std::result::Result<T, &'static str>;

    pub(crate) struct Meters;

    impl Meters {
        pub(crate) fn open() -> Result<Self> {
            Err("no session meters on this system")
        }

        pub(crate) fn listen(&mut self, _process: u32) -> Option<super::super::Sound> {
            None
        }

        pub(super) fn read(&mut self, _process: Option<u32>) -> [f32; 2] {
            super::sides(&[])
        }
    }

    pub(super) fn outlet(_process: u32) -> Option<super::Outlet> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: Duration = Duration::from_secs(1);

    fn heard(target: f32, elapsed: Duration) -> Wave {
        let mut wave = Wave::new();
        wave.advance(target, elapsed);
        wave
    }

    #[test]
    fn ignoring_the_volume_draws_the_same_height_at_any_volume() {
        for gain in [0., 1e-6, 0.1, 1.] {
            assert_eq!(height(0.5, gain, true), height(0.5, 1., true));
        }
    }

    #[test]
    fn following_the_volume_lowers_the_wave_without_flattening_it() {
        let full = height(0.8, 1., false);
        let half = height(0.8, 0.125, false);
        assert_eq!(full, height(0.8, 1., true));
        assert!(half < full * 0.5 && half > full * 0.25);
        assert_eq!(height(0.8, 0., false), 0.);
    }

    #[test]
    fn a_height_stays_between_the_floor_and_the_ceiling() {
        for absolute in [true, false] {
            assert_eq!(height(0., 1., absolute), 0.);
            assert_eq!(height(HUSH, 1., absolute), 0.);
            assert_eq!(height(f32::NAN, 1., absolute), 0.);
            assert_eq!(height(4., 9., absolute), CEILING);
        }
        assert!(height(0.1, 1., true) < 0.1);
    }

    #[test]
    fn a_mono_session_moves_both_sides_and_extra_channels_fold() {
        assert_eq!(sides(&[]), [0., 0.]);
        assert_eq!(sides(&[0.4]), [0.4, 0.4]);
        assert_eq!(sides(&[0.4, 0.2]), [0.4, 0.2]);
        assert_eq!(sides(&[0.1, 0.2, 0.7, 0., 0.3, 0.6]), [0.7, 0.6]);
    }

    #[test]
    fn loudness_enters_in_the_middle_and_travels_to_the_edges() {
        let early = heard(1., Duration::from_millis(200)).bands();
        assert!(early[REACH] > 0.9 && early[REACH - 1] == early[REACH]);
        assert_eq!(early[0], 0.);
        assert_eq!(early[N_BANDS - 1], 0.);
        let late = heard(1., SECOND * 2).bands();
        assert!(late[0] > 0.5 && late[0] < late[REACH]);
    }

    #[test]
    fn a_jump_in_loudness_is_eased_in_and_out() {
        let mut wave = heard(1., TICK);
        assert!(wave.level > 0.2 && wave.level < 0.6);
        wave.advance(1., SECOND);
        wave.advance(0.2, TICK);
        assert!(wave.level > 0.8 && wave.level < 1.);
    }

    #[test]
    fn the_wave_moves_the_same_however_often_it_is_read() {
        let mut often = Wave::new();
        for _ in 0..50 {
            often.advance(0.7, Duration::from_millis(12));
        }
        let rarely = heard(0.7, Duration::from_millis(600));
        for (often, rarely) in often.bands().into_iter().zip(rarely.bands()) {
            assert!((often - rarely).abs() < 0.02);
        }
    }

    #[test]
    fn silence_brings_every_band_to_rest() {
        let mut wave = heard(1., SECOND * 2);
        wave.advance(0., SECOND);
        wave.advance(0., SECOND);
        assert_eq!(wave.bands(), [0.; N_BANDS]);
    }

    #[test]
    fn dropping_the_source_ends_the_thread() {
        let (spectrum, loudness) = Spectrum::of_loudness(1.);
        assert!(spectrum.follows_loudness() && !Spectrum::new().follows_loudness());
        drop(loudness);
        let follower = spectrum.analyzers.lock().unwrap().pop().unwrap();
        follower.join().unwrap();
    }
}
