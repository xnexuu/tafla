use std::sync::Arc;

use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};

use super::split::{Split, hann, lay, load, power};
use super::tape::Tape;

const SIZE: usize = 4_096;
const OVERLAP: usize = 4;
const GRAIN: usize = 512;
const KNOTS: usize = 8;
const LEAD: i64 = 2;
const NEAR: usize = 2;
const FAINT: f32 = 1e-20;

pub(super) struct Stretcher {
    size: usize,
    hop: usize,
    grain: usize,
    window: Box<[f32]>,
    grained: Box<[f32]>,
    split: Split,
    forward: Arc<dyn Fft<f32>>,
    inverse: Arc<dyn Fft<f32>>,
    scratch: Box<[Complex<f32>]>,
    before: Box<[Complex<f32>]>,
    now: Box<[Complex<f32>]>,
    last: Box<[Complex<f32>]>,
    power: Box<[f32]>,
    turns: Box<[Complex<f32>]>,
    out: Tape,
    centre: i64,
    place: f64,
    knots: [(i64, f64); KNOTS],
    fresh: bool,
}

impl Stretcher {
    pub(super) fn new(scale: usize, width: usize) -> Self {
        let mut planner = FftPlanner::new();
        let pairs = width.div_ceil(2);
        let size = SIZE * scale;
        let forward = planner.plan_fft_forward(size);
        let inverse = planner.plan_fft_inverse(size);
        let scratch = forward
            .get_inplace_scratch_len()
            .max(inverse.get_inplace_scratch_len());
        let none = Complex::new(0., 0.);
        let bins = size / 2 + 1;
        Self {
            size,
            hop: size / OVERLAP,
            grain: GRAIN * scale,
            window: hann(size).collect(),
            grained: hann(GRAIN * scale).collect(),
            split: Split::new(scale, pairs, &mut planner),
            forward,
            inverse,
            scratch: vec![none; scratch].into(),
            before: vec![none; size].into(),
            now: vec![none; size * pairs].into(),
            last: vec![none; size * pairs].into(),
            power: vec![0.; bins].into(),
            turns: vec![none; bins].into(),
            out: Tape::new(pairs * 2, size * 6),
            centre: 0,
            place: 0.,
            knots: [(0, 0.); KNOTS],
            fresh: true,
        }
    }

    pub(super) fn room(&self) -> usize {
        self.now.len() / self.size * 2
    }

    pub(super) fn history(&self) -> i64 {
        (self.size * 3) as i64
    }

    pub(super) fn attend(&mut self, width: usize, place: i64, pace: f64, known: i64) {
        let lead = (LEAD * self.hop as i64) as f64;
        let first = place - (lead * pace.max(1.)).ceil() as i64;
        self.split
            .begin(width, first - (self.size / 2) as i64 - 1, known);
    }

    pub(super) fn attends(&self, place: i64) -> bool {
        self.split.done() >= place + (LEAD * self.hop as i64) + (self.size / 2) as i64
    }

    pub(super) fn begin(&mut self, width: usize, place: i64, pace: f64) {
        let lead = LEAD * self.hop as i64;
        self.centre = -lead;
        self.place = place as f64 - lead as f64 * pace;
        self.knots = [(self.centre, self.place); KNOTS];
        self.fresh = true;
        self.out.restart(width, self.centre - self.size as i64);
    }

    pub(super) fn out(&self) -> &Tape {
        &self.out
    }

    pub(super) fn ready(&self) -> i64 {
        match self.fresh {
            true => i64::MIN,
            false => self.centre + (self.hop as i64) - (self.size / 2) as i64,
        }
    }

    pub(super) fn position(&self, at: f64) -> f64 {
        let mut later = self.knots[0];
        for &earlier in &self.knots[1..] {
            if at >= earlier.0 as f64 && later.0 > earlier.0 {
                let share = (at - earlier.0 as f64) / (later.0 - earlier.0) as f64;
                return earlier.1 + (later.1 - earlier.1) * share;
            }
            later = earlier;
        }
        later.1 + at - later.0 as f64
    }

    fn next_place(&self, pace: f64) -> f64 {
        match self.fresh {
            true => self.place,
            false => self.place + pace * self.hop as f64,
        }
    }

    pub(super) fn waits(&self, pace: f64) -> bool {
        self.split.done() < self.next_place(pace).round() as i64 + (self.size / 2) as i64
    }

    pub(super) fn needs(&self) -> i64 {
        self.split.needs()
    }

    pub(super) fn listen(&mut self, input: &Tape) {
        self.split.advance(input);
    }

    pub(super) fn step(&mut self, input: &Tape, pace: f64, heard: i64) {
        let from = self.place;
        let place = self.next_place(pace);
        if !self.fresh {
            self.centre += self.hop as i64;
        }
        self.place = place;
        self.knots.rotate_right(1);
        self.knots[0] = (self.centre, self.place);
        self.out.trim(heard);
        self.out.reach(self.centre + (self.size / 2) as i64);
        if !self.fresh {
            self.scatter(input, from, pace);
        }
        self.sing();
        self.fresh = false;
        self.split
            .trim(self.place as i64 - (self.size + self.hop) as i64);
    }

    fn scatter(&mut self, input: &Tape, from: f64, pace: f64) {
        let half = (self.grain / 2) as i64;
        let steady = self.split.steady();
        for step in 1..=(self.hop as i64 / half) {
            let source = (from + pace * (step * half) as f64).round() as i64 - half;
            let target = self.centre - self.hop as i64 + (step - 1) * half;
            for (at, shape) in self.grained.iter().enumerate() {
                let at = at as i64;
                for channel in 0..input.width() {
                    let sudden = input.get(source + at, channel) - steady.get(source + at, channel);
                    self.out.add(target + at, channel, sudden * shape);
                }
            }
        }
    }

    fn sing(&mut self) {
        let half = (self.size / 2) as i64;
        let place = self.place.round() as i64 - half;
        let pairs = self.out.width().div_ceil(2);
        self.power.fill(0.);
        self.turns.fill(Complex::new(0., 0.));
        for pair in 0..pairs {
            let range = pair * self.size..(pair + 1) * self.size;
            let steady = self.split.steady();
            let now = &mut self.now[range.clone()];
            load(now, steady, pair, place, &self.window);
            self.forward.process_with_scratch(now, &mut self.scratch);
            for (bin, level) in self.power.iter_mut().enumerate() {
                *level += power(now, bin);
            }
            if self.fresh {
                continue;
            }
            load(
                &mut self.before,
                steady,
                pair,
                place - self.hop as i64,
                &self.window,
            );
            self.forward
                .process_with_scratch(&mut self.before, &mut self.scratch);
            let last = &self.last[range];
            for (bin, turn) in self.turns.iter_mut().enumerate() {
                let mirrored = (self.size - bin) % self.size;
                *turn += last[bin] * self.before[bin].conj()
                    + last[mirrored].conj() * self.before[mirrored];
            }
        }
        self.lock();
        let bins = self.turns.len();
        let level = 1. / (1.5 * self.size as f32);
        for pair in 0..pairs {
            let range = pair * self.size..(pair + 1) * self.size;
            let now = &mut self.now[range.clone()];
            for (bin, turn) in self.turns.iter().enumerate() {
                now[bin] *= *turn;
                if bin > 0 && bin < bins - 1 {
                    now[self.size - bin] *= turn.conj();
                }
            }
            self.last[range].copy_from_slice(now);
            self.inverse.process_with_scratch(now, &mut self.scratch);
            lay(
                now,
                &mut self.out,
                pair,
                self.centre - half,
                &self.window,
                level,
            );
        }
    }

    fn lock(&mut self) {
        let bins = self.turns.len();
        let still = Complex::new(1., 0.);
        let power = &self.power;
        let is_peak = |bin: usize| {
            let level = power[bin];
            let low = bin.saturating_sub(NEAR);
            let high = (bin + NEAR).min(bins - 1);
            (low..bin).all(|near| power[near] < level)
                && (bin + 1..=high).all(|near| power[near] <= level)
        };
        let turned = |turns: &[Complex<f32>], bin: usize| {
            let low = bin.saturating_sub(1);
            let high = (bin + 1).min(bins - 1);
            let sum: Complex<f32> = turns[low..=high].iter().sum();
            match sum.norm() {
                length if length > FAINT => sum / length,
                _ => still,
            }
        };
        let mut start = 0;
        let mut held = None::<(usize, Complex<f32>)>;
        for bin in 0..bins {
            if !is_peak(bin) {
                continue;
            }
            let turn = turned(&self.turns, bin);
            if let Some((peak, before)) = held {
                let valley = (peak..bin)
                    .min_by(|a, b| power[*a].total_cmp(&power[*b]))
                    .unwrap_or(bin);
                let end = valley.max(peak + 1).min(bin.saturating_sub(1)).max(start);
                self.turns[start..end].fill(before);
                start = end;
            }
            held = Some((bin, turn));
        }
        let turn = held.map_or(still, |(_, turn)| turn);
        self.turns[start..].fill(turn);
        let last = bins - 1;
        for edge in [0, last] {
            let side = match self.turns[edge].re < 0. {
                true => -1.,
                false => 1.,
            };
            self.turns[edge] = Complex::new(side, 0.);
        }
    }
}
