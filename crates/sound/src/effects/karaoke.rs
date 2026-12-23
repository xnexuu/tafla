use std::sync::{Arc, OnceLock};

use rustfft::num_complex::Complex32;
use rustfft::{Fft, FftPlanner};

use super::parts::{Frame, Sounding, eased};

const USUAL: (f32, f32) = (2_048., 48_000.);
const SMALLEST: usize = 512;
const LARGEST: usize = 8_192;
const SIZES: usize = 5;
const OVERLAP: usize = 4;
const BOTTOM: (f32, f32) = (130., 200.);
const TOP: (f32, f32) = (7_500., 10_500.);
const FOLLOWING: f32 = 0.035;
const LEANING: (f32, f32) = (0.25, 0.65);
const WIDE: f32 = 3e-4;
const AUDIBLE: f32 = 1e-9;
const KEPT_WIDE: f32 = 15.;
const OPENING: f32 = 0.06;
const FLAT: f32 = 1e-20;

type Plan = Arc<dyn Fft<f32>>;

static PLANS: OnceLock<[[Plan; 2]; SIZES]> = OnceLock::new();

fn plans() -> &'static [[Plan; 2]; SIZES] {
    PLANS.get_or_init(|| {
        let mut planner = FftPlanner::new();
        std::array::from_fn(|at| {
            let size = SMALLEST << at;
            [
                planner.plan_fft_forward(size),
                planner.plan_fft_inverse(size),
            ]
        })
    })
}

#[derive(Clone, Copy, Default)]
struct Bin {
    left: f32,
    right: f32,
    shared: f32,
}

pub(super) struct Karaoke {
    plans: &'static [[Plan; 2]; SIZES],
    chosen: usize,
    size: usize,
    hop: usize,
    heard: Box<[Frame]>,
    centre: Box<[f32]>,
    window: Box<[f32]>,
    edges: Box<[f32]>,
    bins: Box<[Bin]>,
    middles: Box<[Complex32]>,
    spectrum: Box<[Complex32]>,
    scratch: Box<[Complex32]>,
    low: usize,
    high: usize,
    place: usize,
    waited: usize,
    following: f32,
    opening: f32,
    lasting: u32,
    wide: u32,
    open: f32,
    strength: f32,
}

impl Karaoke {
    pub(super) fn new() -> Self {
        let plans = plans();
        let scratch = plans
            .iter()
            .flatten()
            .map(|plan| plan.get_inplace_scratch_len())
            .max()
            .unwrap_or_default();
        let blank = Complex32::default();
        Self {
            plans,
            chosen: 0,
            size: SMALLEST,
            hop: SMALLEST / OVERLAP,
            heard: vec![[0.; 2]; LARGEST].into_boxed_slice(),
            centre: vec![0.; LARGEST].into_boxed_slice(),
            window: vec![0.; LARGEST].into_boxed_slice(),
            edges: vec![0.; LARGEST / 2].into_boxed_slice(),
            bins: vec![Bin::default(); LARGEST / 2].into_boxed_slice(),
            middles: vec![blank; LARGEST / 2].into_boxed_slice(),
            spectrum: vec![blank; LARGEST].into_boxed_slice(),
            scratch: vec![blank; scratch].into_boxed_slice(),
            low: 1,
            high: 1,
            place: 0,
            waited: 0,
            following: 1.,
            opening: 1.,
            lasting: 0,
            wide: 0,
            open: 0.,
            strength: 0.,
        }
    }

    fn turn(&mut self) {
        let size = self.size;
        let level = 1. / size as f32;
        for at in 0..size {
            let [left, right] = self.heard[(self.place + at) & (size - 1)];
            let share = self.window[at] * level;
            self.spectrum[at] = Complex32::new(left * share, right * share);
        }
        let [forward, inverse] = &self.plans[self.chosen];
        forward.process_with_scratch(&mut self.spectrum[..size], &mut self.scratch);

        let (mut middle, mut side) = (0., 0.);
        for at in self.low..self.high {
            let ahead = self.spectrum[at];
            let behind = self.spectrum[size - at].conj();
            let left = (ahead + behind) * 0.5;
            let turned = (ahead - behind) * 0.5;
            let right = Complex32::new(turned.im, -turned.re);
            self.middles[at] = (left + right) * 0.5;
            middle += self.middles[at].norm_sqr();
            side += ((left - right) * 0.5).norm_sqr();
            let bin = &mut self.bins[at];
            let follow = |held: &mut f32, now: f32| {
                *held += (now - *held) * self.following;
                if held.abs() < FLAT {
                    *held = 0.;
                }
            };
            follow(&mut bin.left, left.norm_sqr());
            follow(&mut bin.right, right.norm_sqr());
            follow(&mut bin.shared, (left * right.conj()).re);
        }
        if middle + side > AUDIBLE {
            self.wide = match side > middle * WIDE {
                true => self.lasting,
                false => self.wide.saturating_sub(1),
            };
        }
        self.open = match self.wide > 0 {
            true => (self.open + self.opening).min(1.),
            false => (self.open - self.opening).max(0.),
        };
        if self.open == 0. {
            return;
        }

        self.spectrum[..size].fill(Complex32::default());
        for at in self.low..self.high {
            let share = centred(&self.bins[at - 1..=at + 1]) * self.edges[at] * self.open;
            let taken = self.middles[at] * share;
            self.spectrum[at] = taken;
            self.spectrum[size - at] = taken.conj();
        }
        inverse.process_with_scratch(&mut self.spectrum[..size], &mut self.scratch);
        for at in 0..size {
            self.centre[(self.place + at) & (size - 1)] +=
                self.spectrum[at].re * self.window[at] * 2. / OVERLAP as f32;
        }
    }
}

impl Sounding for Karaoke {
    fn set_rate(&mut self, rate: f32) {
        let wanted = (USUAL.0 * rate / USUAL.1) as usize;
        self.size = wanted.next_power_of_two().clamp(SMALLEST, LARGEST);
        self.chosen = (self.size / SMALLEST).trailing_zeros() as usize;
        self.hop = self.size / OVERLAP;
        for (at, share) in self.window[..self.size].iter_mut().enumerate() {
            *share = (std::f32::consts::PI * at as f32 / self.size as f32).sin();
        }
        let width = rate / self.size as f32;
        let half = self.size / 2;
        self.low = ((BOTTOM.0 / width) as usize).clamp(2, half - 2);
        self.high = ((TOP.1 / width).ceil() as usize).clamp(self.low, half - 1);
        for (at, edge) in self.edges[..half].iter_mut().enumerate() {
            let frequency = at as f32 * width;
            *edge = eased((frequency - BOTTOM.0) / (BOTTOM.1 - BOTTOM.0))
                * eased((TOP.1 - frequency) / (TOP.1 - TOP.0));
        }
        let hop = self.hop as f32 / rate;
        self.following = 1. - (-hop / FOLLOWING).exp();
        self.opening = (hop / OPENING).min(1.);
        self.lasting = (KEPT_WIDE / hop) as u32;
        self.place = 0;
        self.waited = 0;
    }

    fn tune(&mut self, strength: f32) {
        self.strength = strength;
    }

    fn lead(&self) -> u32 {
        self.size as u32
    }

    #[inline]
    fn process(&mut self, frame: Frame) -> Frame {
        let [left, right] = std::mem::replace(&mut self.heard[self.place], frame);
        let centre = std::mem::take(&mut self.centre[self.place]) * self.strength;
        self.place = (self.place + 1) & (self.size - 1);
        self.waited += 1;
        if self.waited == self.hop {
            self.waited = 0;
            self.turn();
        }
        [left - centre, right - centre]
    }

    fn reset(&mut self) {
        self.heard.fill([0.; 2]);
        self.centre.fill(0.);
        self.bins.fill(Bin::default());
        self.place = 0;
        self.waited = 0;
        self.wide = 0;
        self.open = 0.;
    }
}

#[inline]
fn centred(around: &[Bin]) -> f32 {
    let (mut left, mut right, mut shared) = (0., 0., 0.);
    for bin in around {
        left += bin.left;
        right += bin.right;
        shared += bin.shared;
    }
    let both = left + right;
    let middle = (both + 2. * shared) / 4.;
    if middle <= FLAT || shared <= 0. {
        return 0.;
    }
    let voice = (shared / middle).min(1.);
    let leaning = (left - right).abs() / both;
    let near = 1. - eased((leaning - LEANING.0) / (LEANING.1 - LEANING.0));
    voice * (2. - voice) * near
}

#[cfg(test)]
mod tests {
    use super::super::tests::{RATES, channel, only, sine, tone};
    use super::super::{Effect, render};

    fn over(parts: &[(Vec<f32>, [f32; 2])]) -> Vec<f32> {
        (0..parts[0].0.len())
            .map(|at| parts.iter().map(|(part, pan)| part[at] * pan[at % 2]).sum())
            .collect()
    }

    #[test]
    fn a_centred_voice_goes_and_the_bass_and_the_sides_stay() {
        for rate in RATES {
            let tones = [
                (sine(rate, 1_000., 0.2, 3.), [1., 1.]),
                (sine(rate, 60., 0.2, 3.), [1., 1.]),
                (sine(rate, 3_000., 0.1, 3.), [1., -1.]),
                (sine(rate, 2_000., 0.1, 3.), [1., 0.]),
                (sine(rate, 14_000., 0.1, 3.), [1., 1.]),
            ];
            let dry = over(&tones);
            let mut wet = dry.clone();
            render(&mut wet, rate, 2, only(Effect::Karaoke, 1.));
            let late = rate as usize * 2;
            let kept = |at: usize, hz: f32| {
                tone(&channel(&wet, at)[late..], rate, hz)
                    / tone(&channel(&dry, at)[late..], rate, hz)
            };
            for at in 0..2 {
                assert!(kept(at, 1_000.) < 0.05, "{rate} Hz: {}", kept(at, 1_000.));
                for hz in [60., 3_000., 14_000.] {
                    let kept = kept(at, hz);
                    assert!((kept - 1.).abs() < 0.05, "{rate} Hz, {hz}: {kept}");
                }
            }
            assert!((kept(0, 2_000.) - 1.).abs() < 0.05);
            assert!(tone(&channel(&wet, 1)[late..], rate, 2_000.) < 0.005);
        }
    }

    #[test]
    fn a_mono_recording_passes_untouched() {
        for rate in RATES {
            let dry = sine(rate, 1_000., 0.5, 1.);
            let mut wet = dry.clone();
            render(&mut wet, rate, 2, only(Effect::Karaoke, 1.));
            let behind = (1..=16_384)
                .find(|frames| wet[frames * 2..] == dry[..dry.len() - frames * 2])
                .expect("the music comes out as it went in");
            assert!(behind as f32 / (rate as f32) < 0.05);
            let mut single = dry.clone();
            render(&mut single, rate, 1, only(Effect::Karaoke, 1.));
            assert_eq!(single, dry);
        }
    }
}
