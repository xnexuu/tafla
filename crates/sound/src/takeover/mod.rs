use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread::{JoinHandle, Thread};
use std::time::{Duration, Instant};

use crate::audio::Meter;
use crate::audition::Audition;
use crate::effects::Effects;
use crate::equalizer::Equalizer;
use crate::spectrum::{Analyzer, Spectrum};

#[cfg(windows)]
mod capture;
#[cfg(any(windows, test))]
mod live;
#[cfg(windows)]
mod worker;

static ALLOWED: AtomicBool = AtomicBool::new(false);
static STANDING: AtomicU8 = AtomicU8::new(Standing::Idle as u8);

const FADED: Duration = Duration::from_millis(500);

pub const SUPPORTED: bool = cfg!(windows);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Standing {
    Idle,
    Active,
    Failed,
}

impl Standing {
    #[cfg(windows)]
    fn announce(self) {
        STANDING.store(self as u8, Ordering::Relaxed);
    }
}

pub fn allow(on: bool) {
    ALLOWED.store(on && SUPPORTED, Ordering::Relaxed);
}

pub fn standing() -> Standing {
    match STANDING.load(Ordering::Relaxed) {
        1 => Standing::Active,
        2 => Standing::Failed,
        _ => Standing::Idle,
    }
}

pub struct Tools {
    pub equalizer: Equalizer,
    pub effects: Effects,
    pub audition: Audition,
    pub analyzer: Analyzer,
    pub spectrum: Spectrum,
    pub meter: Meter,
}

impl Tools {
    #[cfg(any(windows, test))]
    fn shape(&self) -> bool {
        self.equalizer.enabled() || self.effects.engaged() || self.audition.trying()
    }
}

#[derive(Clone)]
pub struct Takeover(Arc<State>);

struct State {
    process: AtomicU32,
    gain: AtomicU32,
    delay: AtomicU32,
    caught: Mutex<Option<Instant>>,
    over: AtomicBool,
    thread: OnceLock<Thread>,
}

pub struct Held {
    state: Arc<State>,
    worker: Option<JoinHandle<()>>,
}

impl Drop for Held {
    fn drop(&mut self) {
        self.state.over.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            worker.thread().unpark();
            worker.join().ok();
        }
    }
}

impl Takeover {
    pub fn start(tools: Tools, gain: f32) -> (Self, Held) {
        let state = Arc::new(State {
            process: AtomicU32::new(0),
            gain: AtomicU32::new(gain.to_bits()),
            delay: AtomicU32::new(0),
            caught: Mutex::new(None),
            over: AtomicBool::new(false),
            thread: OnceLock::new(),
        });
        let worker = spawn(state.clone(), tools);
        if let Some(worker) = &worker {
            state.thread.set(worker.thread().clone()).ok();
        }
        (Self(state.clone()), Held { state, worker })
    }

    pub fn set_process(&self, process: Option<u32>) {
        self.0
            .process
            .store(process.unwrap_or_default(), Ordering::Relaxed);
        if let Some(thread) = self.0.thread.get() {
            thread.unpark();
        }
    }

    pub fn set_gain(&self, gain: f32) {
        self.0.gain.store(gain.to_bits(), Ordering::Relaxed);
    }

    pub fn delay(&self) -> Duration {
        Duration::from_millis(self.0.delay.load(Ordering::Relaxed).into())
    }

    pub fn hears(&self) -> Option<bool> {
        let caught = *self.0.caught.lock().unwrap_or_else(PoisonError::into_inner);
        caught.map(|at| at.elapsed() < FADED)
    }
}

#[cfg(windows)]
impl State {
    fn process(&self) -> Option<u32> {
        Some(self.process.load(Ordering::Relaxed)).filter(|process| *process != 0)
    }

    fn gain(&self) -> f32 {
        f32::from_bits(self.gain.load(Ordering::Relaxed)).clamp(0., 1.)
    }

    fn over(&self) -> bool {
        self.over.load(Ordering::Relaxed)
    }

    fn set_delay(&self, delay: Duration) {
        self.delay
            .store(delay.as_millis() as u32, Ordering::Relaxed);
    }

    fn set_caught(&self, at: Option<Instant>) {
        *self.caught.lock().unwrap_or_else(PoisonError::into_inner) = at;
    }
}

#[cfg(windows)]
fn spawn(state: Arc<State>, tools: Tools) -> Option<JoinHandle<()>> {
    std::thread::Builder::new()
        .name("takeover".to_owned())
        .spawn(move || worker::run(&state, &tools))
        .inspect_err(|error| log::error!("takeover: cannot spawn its thread: {error}"))
        .ok()
}

#[cfg(not(windows))]
fn spawn(_state: Arc<State>, _tools: Tools) -> Option<JoinHandle<()>> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audition::{AuditionWriter, Pick};
    use crate::effects::{Dose, Effect, EffectsWriter, SILENT};
    use crate::equalizer::{Curve, EqualizerWriter};

    #[test]
    fn an_effect_alone_is_reason_enough_to_take_the_sound_over() {
        let mut equalizer = EqualizerWriter::new(false, false, Curve::bands(&[]));
        let mut effects = EffectsWriter::new(SILENT);
        let mut audition = AuditionWriter::new();
        let tools = Tools {
            equalizer: equalizer.reader(),
            effects: effects.reader(),
            audition: audition.reader(),
            analyzer: Analyzer::default(),
            spectrum: Spectrum::new(),
            meter: Meter::default(),
        };
        assert!(!tools.shape());
        effects.set(Effect::Reverb, Dose::new(true, 0.));
        assert!(tools.shape());
        effects.set(Effect::Reverb, Dose::new(false, 0.5));
        assert!(!tools.shape());
        effects.set(Effect::Reverb, Dose::new(true, 0.5));
        assert!(tools.shape());
        effects.set(Effect::Reverb, Dose::new(false, 0.5));
        effects.turn_knob(-0.4);
        assert!(tools.shape());
        effects.return_knob();
        assert!(!tools.shape());
        effects.grab_deck();
        assert!(tools.shape());
        effects.release_deck();
        assert!(!tools.shape());
        effects.stand_by(true);
        assert!(tools.shape());
        effects.stand_by(false);
        assert!(!tools.shape());
        equalizer.set_enabled(true);
        assert!(tools.shape());
        audition.choose(Pick::Dry);
        assert!(tools.shape());
        equalizer.set_enabled(false);
        assert!(!tools.shape());
        audition.try_out(Curve::bands(&[3.]), Curve::bands(&[]));
        assert!(tools.shape());
    }
}
