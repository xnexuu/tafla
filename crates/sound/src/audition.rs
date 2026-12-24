use std::f64::consts::PI;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use crate::equalizer::{
    Correction, Curve, Edit, Equalizer, EqualizerWriter, FilterStage, MAX_CHANNELS,
};

const FADE: Duration = Duration::from_millis(30);
const SPAN: Duration = Duration::from_secs(3);
const FIRST: Duration = Duration::from_millis(50);
const EASE: Duration = Duration::from_millis(60);
const FORGET: Duration = Duration::from_secs(4);
const LEAST: f64 = 0.25;
const MOST: f64 = 4.;
const CEILING: f64 = 0.98;
const HEARD: f64 = 1e-13;
const EVERY: u32 = 32;
const WAYS: usize = 4;
const HEARD_CHANNELS: usize = 2;

const PICK: u32 = 0b11;
const ARMED: u32 = 1 << 2;
const TRYING: u32 = 1 << 3;
const ROUND: u32 = 1 << 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pick {
    #[default]
    Usual,
    Dry,
    First,
    Second,
}

pub struct AuditionWriter {
    word: Arc<AtomicU32>,
    pick: Pick,
    armed: bool,
    trying: bool,
    round: u32,
    candidates: [EqualizerWriter; 2],
}

#[derive(Clone)]
pub struct Audition {
    word: Arc<AtomicU32>,
    candidates: [Equalizer; 2],
}

pub(crate) struct AuditionStage {
    reader: Audition,
    seen: u32,
    candidates: [FilterStage; 2],
    channels: usize,
    ways: [Way; WAYS],
    fade: f32,
    ease: f64,
    forget: f64,
    first: u32,
    span: u32,
    frame: u32,
    mixing: bool,
    late: bool,
    resting: bool,
    held: [f32; HEARD_CHANNELS],
}

struct Way {
    weight: f32,
    gain: f64,
    target: f64,
    ears: [Ear; HEARD_CHANNELS],
    energy: f64,
    own: f64,
    usual: f64,
    frames: u32,
    peak: f64,
}

#[derive(Clone, Copy, Default)]
struct Ear {
    shelf: Section,
    floor: Section,
}

#[derive(Clone, Copy, Default)]
struct Section {
    b: [f64; 3],
    a: [f64; 2],
    held: [f64; 2],
}

impl AuditionWriter {
    pub fn new() -> Self {
        let flat = || EqualizerWriter::new(true, false, Curve::bands(&[]));
        Self {
            word: Arc::new(AtomicU32::new(0)),
            pick: Pick::Usual,
            armed: false,
            trying: false,
            round: 0,
            candidates: [flat(), flat()],
        }
    }

    pub fn reader(&self) -> Audition {
        Audition {
            word: self.word.clone(),
            candidates: [self.candidates[0].reader(), self.candidates[1].reader()],
        }
    }

    pub fn pick(&self) -> Pick {
        self.pick
    }

    pub fn trying(&self) -> bool {
        self.trying
    }

    pub fn set_armed(&mut self, armed: bool) {
        self.armed = armed;
        self.publish();
    }

    pub fn choose(&mut self, pick: Pick) {
        self.pick = pick;
        self.publish();
    }

    pub fn correct(&mut self, correction: Option<&Correction>) {
        for candidate in &mut self.candidates {
            candidate.set_correction(correction.cloned());
        }
    }

    pub fn try_out(&mut self, first: Curve, second: Curve) {
        for (candidate, curve) in self.candidates.iter_mut().zip([first, second]) {
            candidate.set_curve(curve, Edit::Replace);
        }
        self.trying = true;
        self.round = self.round.wrapping_add(1);
        self.publish();
    }

    pub fn finish(&mut self) {
        self.trying = false;
        self.pick = Pick::Usual;
        self.publish();
    }

    fn publish(&self) {
        let mut word = self.pick as u32 | self.round.wrapping_mul(ROUND);
        if self.armed {
            word |= ARMED;
        }
        if self.trying {
            word |= TRYING;
        }
        self.word.store(word, Ordering::Release);
    }
}

impl Default for AuditionWriter {
    fn default() -> Self {
        Self::new()
    }
}

impl Audition {
    #[cfg(any(windows, test))]
    pub(crate) fn trying(&self) -> bool {
        self.word.load(Ordering::Relaxed) & TRYING != 0
    }
}

impl Default for Audition {
    fn default() -> Self {
        AuditionWriter::new().reader()
    }
}

impl std::fmt::Debug for Audition {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Audition").finish_non_exhaustive()
    }
}

impl AuditionStage {
    pub(crate) fn new(reader: Audition) -> Self {
        Self {
            seen: 0,
            candidates: reader.candidates.clone().map(FilterStage::new),
            reader,
            channels: 0,
            ways: std::array::from_fn(|_| Way::new()),
            fade: 1.,
            ease: 1.,
            forget: 1.,
            first: 1,
            span: 1,
            frame: 0,
            mixing: false,
            late: false,
            resting: false,
            held: [0.; HEARD_CHANNELS],
        }
    }

    pub(crate) fn set_format(&mut self, rate: u32, channels: u16) {
        self.channels = match usize::from(channels) {
            channels @ 1..=MAX_CHANNELS => channels,
            _ => 0,
        };
        let rate = f64::from(rate.max(1));
        self.fade = (1. / (FADE.as_secs_f64() * rate)).min(1.) as f32;
        self.ease = 1. - (-1. / (EASE.as_secs_f64() * rate)).exp();
        self.forget = (-1. / (FORGET.as_secs_f64() * rate)).exp();
        self.first = (FIRST.as_secs_f64() * rate) as u32;
        self.span = (SPAN.as_secs_f64() * rate) as u32;
        for candidate in &mut self.candidates {
            candidate.set_format(rate as u32, channels);
        }
        for way in &mut self.ways {
            way.ears = [Ear::at(rate); HEARD_CHANNELS];
            way.restart();
        }
        self.frame = 0;
    }

    pub(crate) fn reset(&mut self) {
        for candidate in &mut self.candidates {
            candidate.reset();
        }
        for ear in self.ways.iter_mut().flat_map(|way| &mut way.ears) {
            ear.rest();
        }
    }

    pub(crate) fn rest_ears(&mut self, rest: bool) {
        self.resting = rest;
    }

    pub(crate) fn begin(&mut self, late: bool) {
        self.late = late;
        let word = match self.channels {
            0 => 0,
            _ => self.reader.word.load(Ordering::Acquire),
        };
        if word == self.seen && word & (PICK | ARMED | TRYING) == 0 && !self.mixing {
            return;
        }
        if word != self.seen {
            if word / ROUND != self.seen / ROUND || word & TRYING != self.seen & TRYING {
                self.ways[Pick::First as usize].restart();
                self.ways[Pick::Second as usize].restart();
            }
            if word & ARMED != 0 && self.seen & ARMED == 0 {
                self.ways[Pick::Dry as usize].restart();
            }
            self.seen = word;
        }
        let chosen = (word & PICK) as usize;
        self.mixing = false;
        for (at, way) in self.ways.iter_mut().enumerate() {
            way.weight = match at == chosen {
                true => (way.weight + self.fade).min(1.),
                false => (way.weight - self.fade).max(0.),
            };
            self.mixing |= at != 0 && way.weight > 0.;
        }
        if !self.mixing {
            self.ways[0].weight = 1.;
        }
        if self.trying() {
            for candidate in &mut self.candidates {
                candidate.begin();
            }
        }
        if self.listening() && !self.resting {
            self.frame = self.frame.wrapping_add(1);
            self.measure();
        }
    }

    pub(crate) fn sounding(&self) -> bool {
        self.mixing
    }

    #[inline]
    pub(crate) fn process(&mut self, channel: usize, dry: f32, usual: f32) -> f32 {
        if !self.listening() || channel >= self.channels {
            return usual;
        }
        let dry = match self.held.get_mut(channel) {
            Some(held) => {
                let before = std::mem::replace(held, dry);
                match self.late {
                    true => before,
                    false => dry,
                }
            }
            None => dry,
        };
        let mut heard = [usual, dry, 0., 0.];
        if self.trying() {
            for (at, candidate) in self.candidates.iter_mut().enumerate() {
                heard[Pick::First as usize + at] = candidate.process(channel, dry);
            }
        }
        if channel < HEARD_CHANNELS && !self.resting {
            for (way, sample) in self.ways.iter_mut().zip(heard) {
                way.hear(channel, sample);
            }
        }
        if !self.mixing {
            return usual;
        }
        let total: f32 = self.ways.iter().map(|way| way.weight).sum();
        let mixed: f64 = self
            .ways
            .iter()
            .zip(heard)
            .map(|(way, sample)| f64::from(sample * way.weight) * way.gain)
            .sum();
        mixed as f32 / total
    }

    fn trying(&self) -> bool {
        self.seen & TRYING != 0 || self.ways[2].weight > 0. || self.ways[3].weight > 0.
    }

    fn listening(&self) -> bool {
        self.mixing || self.seen & (ARMED | TRYING) != 0
    }

    fn measure(&mut self) {
        let usual = std::mem::take(&mut self.ways[0].energy);
        let settle = self.frame.is_multiple_of(EVERY);
        for way in &mut self.ways[1..] {
            let own = std::mem::take(&mut way.energy);
            way.frames = way.frames.saturating_add(1).min(self.span);
            let share = 1. / f64::from(way.frames);
            way.own += (own - way.own) * share;
            way.usual += (usual - way.usual) * share;
            way.peak *= self.forget;
            if settle && way.frames >= self.first && way.own > HEARD && way.usual > HEARD {
                way.target = (way.usual / way.own).sqrt().clamp(LEAST, MOST);
            }
            let roof = CEILING / way.peak.max(CEILING / MOST);
            way.gain += (way.target.min(roof) - way.gain) * self.ease;
            if way.weight == 0. && settle {
                way.gain = way.target.min(roof);
            }
        }
    }
}

impl Way {
    fn new() -> Self {
        Self {
            weight: 0.,
            gain: 1.,
            target: 1.,
            ears: [Ear::default(); HEARD_CHANNELS],
            energy: 0.,
            own: 0.,
            usual: 0.,
            frames: 0,
            peak: 0.,
        }
    }

    fn restart(&mut self) {
        self.energy = 0.;
        self.own = 0.;
        self.usual = 0.;
        self.frames = 0;
        self.peak = 0.;
    }

    #[inline]
    fn hear(&mut self, channel: usize, sample: f32) {
        let sample = match sample.is_finite() {
            true => f64::from(sample),
            false => 0.,
        };
        self.peak = self.peak.max(sample.abs());
        let weighted = self.ears[channel].hear(sample);
        self.energy += weighted * weighted;
    }
}

impl Ear {
    fn at(rate: f64) -> Self {
        let k = (PI * 1_681.974_450_955_533 / rate).tan();
        let q = 0.707_175_236_955_419_6;
        let high = 10f64.powf(3.999_843_853_973_347 / 20.);
        let band = high.powf(0.499_666_774_154_541_6);
        let over = 1. + k / q + k * k;
        let shelf = Section {
            b: [
                (high + band * k / q + k * k) / over,
                2. * (k * k - high) / over,
                (high - band * k / q + k * k) / over,
            ],
            a: [2. * (k * k - 1.) / over, (1. - k / q + k * k) / over],
            held: [0.; 2],
        };
        let k = (PI * 38.135_470_876_024_44 / rate).tan();
        let q = 0.500_327_037_323_877_3;
        let over = 1. + k / q + k * k;
        let floor = Section {
            b: [1., -2., 1.],
            a: [2. * (k * k - 1.) / over, (1. - k / q + k * k) / over],
            held: [0.; 2],
        };
        Self { shelf, floor }
    }

    #[inline]
    fn hear(&mut self, sample: f64) -> f64 {
        let shelved = self.shelf.run(sample);
        self.floor.run(shelved)
    }

    fn rest(&mut self) {
        self.shelf.held = [0.; 2];
        self.floor.held = [0.; 2];
    }
}

impl Section {
    #[inline]
    fn run(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.held[0];
        self.held[0] = quiet(self.b[1] * x - self.a[0] * y + self.held[1]);
        self.held[1] = quiet(self.b[2] * x - self.a[1] * y);
        y
    }
}

#[inline]
fn quiet(x: f64) -> f64 {
    match x.abs() > 1e-25 {
        true => x,
        false => 0.,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::equalizer::{Filter, Kind, Width};

    const RATE: usize = 48_000;

    fn music(frames: usize, level: f32) -> Vec<f32> {
        (0..frames)
            .map(|at| {
                let time = at as f64 / RATE as f64;
                let wave = |hz: f64| (2. * PI * hz * time).sin();
                (wave(80.) * 0.5 + wave(440.) * 0.3 + wave(3_100.) * 0.2) as f32 * level
            })
            .collect()
    }

    fn loudness(samples: &[f32]) -> f64 {
        let mut ear = Ear::at(RATE as f64);
        let sum: f64 = samples
            .iter()
            .map(|sample| ear.hear(f64::from(*sample)).powi(2))
            .sum();
        10. * (sum / samples.len() as f64).log10()
    }

    fn steepest(samples: &[f32]) -> f32 {
        samples
            .windows(2)
            .fold(0., |most, pair| most.max((pair[1] - pair[0]).abs()))
    }

    fn play(
        stage: &mut AuditionStage,
        dry: &[f32],
        shape: impl Fn(f32) -> f32,
        out: &mut Vec<f32>,
    ) {
        for &sample in dry {
            stage.begin(false);
            out.push(stage.process(0, sample, shape(sample)));
        }
    }

    #[test]
    fn comparing_plays_the_original_as_loud_as_the_shaped_sound() {
        for (boost, level) in [(0.5, 0.2), (2.5, 0.2), (2.5, 0.0002)] {
            let dry = music(RATE * 6, level);
            let mut writer = AuditionWriter::new();
            let mut stage = AuditionStage::new(writer.reader());
            stage.set_format(RATE as u32, 1);
            let shape = |sample: f32| -sample * boost;
            let mut out = Vec::new();
            play(&mut stage, &dry[..RATE], shape, &mut out);
            assert!(out.iter().zip(&dry).all(|(out, dry)| *out == shape(*dry)));
            writer.set_armed(true);
            play(&mut stage, &dry[RATE..RATE * 3], shape, &mut out);
            assert!(out.iter().zip(&dry).all(|(out, dry)| *out == shape(*dry)));
            writer.choose(Pick::Dry);
            play(&mut stage, &dry[RATE * 3..RATE * 5], shape, &mut out);
            writer.choose(Pick::Usual);
            play(&mut stage, &dry[RATE * 5..], shape, &mut out);

            let compared = &out[RATE * 7 / 2..RATE * 9 / 2];
            let own = &out[RATE..RATE * 2];
            assert!((loudness(compared) - loudness(own)).abs() < 0.5);
            assert!(compared[1] * dry[RATE * 7 / 2 + 1] > 0.);
            assert!(steepest(&out) < steepest(own) * 1.2);
            let after = RATE * 5 + RATE / 10;
            assert!(
                out[after..]
                    .iter()
                    .zip(&dry[after..])
                    .all(|(out, dry)| *out == shape(*dry))
            );
        }
    }

    #[test]
    fn the_original_waits_for_effects_that_run_a_frame_late() {
        let dry = music(RATE * 2, 0.2);
        let mut writer = AuditionWriter::new();
        writer.set_armed(true);
        let mut stage = AuditionStage::new(writer.reader());
        stage.set_format(RATE as u32, 1);
        for (at, pair) in dry.windows(2).enumerate() {
            if at == RATE {
                writer.choose(Pick::Dry);
            }
            stage.begin(true);
            let heard = stage.process(0, pair[1], pair[0]);
            assert!((heard - pair[0]).abs() < 1e-5);
        }
    }

    #[test]
    fn the_original_is_never_raised_past_full_scale() {
        let dry = music(RATE * 4, 0.95);
        let mut writer = AuditionWriter::new();
        writer.set_armed(true);
        writer.choose(Pick::Dry);
        let mut stage = AuditionStage::new(writer.reader());
        stage.set_format(RATE as u32, 1);
        let mut out = Vec::new();
        play(&mut stage, &dry, |sample| sample * 3., &mut out);
        assert!(out[RATE..].iter().all(|sample| sample.abs() <= 1.));
    }

    #[test]
    fn candidates_are_heard_on_top_of_the_correction() {
        let low = Filter::new(Kind::LowShelf, 200., 6., Width::Q(0.7), true).unwrap();
        let correction = Correction::new(vec![low]).unwrap();
        let mut writer = AuditionWriter::new();
        writer.correct(Some(&correction));
        writer.try_out(Curve::bands(&[3.; 10]), Curve::bands(&[]));
        for candidate in &writer.candidates {
            assert_eq!(candidate.correction(), Some(&correction));
            assert_eq!(candidate.played().filters()[0], low);
        }
        writer.correct(None);
        assert!(
            writer
                .candidates
                .iter()
                .all(|one| one.correction().is_none())
        );
    }

    #[test]
    fn two_candidates_sound_equally_loud_and_leave_no_trace() {
        let dry = music(RATE * 10, 0.2);
        let mut writer = AuditionWriter::new();
        let mut stage = AuditionStage::new(writer.reader());
        stage.set_format(RATE as u32, 1);
        writer.try_out(
            Curve::bands(&[8., 8., 6., 0., 0., 0., 0., 0., 0., 0.]),
            Curve::bands(&[0., 0., 0., 0., 0., 4., 8., 8., 8., 8.]),
        );
        let same = |sample: f32| sample;
        let mut out = Vec::new();
        for (at, pick) in [Pick::First, Pick::Second, Pick::First, Pick::Second]
            .into_iter()
            .enumerate()
        {
            writer.choose(pick);
            play(
                &mut stage,
                &dry[RATE * at * 2..][..RATE * 2],
                same,
                &mut out,
            );
        }
        let first = loudness(&out[RATE * 9 / 2..RATE * 11 / 2]);
        let second = loudness(&out[RATE * 13 / 2..RATE * 15 / 2]);
        assert!((first - second).abs() < 0.5, "{first} {second}");
        assert!((first - loudness(&dry[RATE..RATE * 2])).abs() < 0.5);
        writer.finish();
        assert!(!writer.reader().trying());
        play(&mut stage, &dry[RATE * 8..], same, &mut out);
        assert_eq!(out[RATE * 9..], dry[RATE * 9..]);
        assert!(!stage.listening());
    }
}
