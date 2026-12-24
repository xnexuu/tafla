use std::sync::Arc;

use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};

use super::tape::Tape;

const SIZE: usize = 2_048;
const OVERLAP: usize = 4;
const AHEAD: usize = 8;
const SPAN: usize = 2 * AHEAD + 1;
const LEAN: f32 = 6.;
const FAINT: f32 = 1e-12;

pub(super) struct Split {
    size: usize,
    hop: usize,
    window: Box<[f32]>,
    forward: Arc<dyn Fft<f32>>,
    inverse: Arc<dyn Fft<f32>>,
    scratch: Box<[Complex<f32>]>,
    work: Box<[Complex<f32>]>,
    spectra: Box<[Complex<f32>]>,
    levels: Box<[f32]>,
    lasting: Box<[f32]>,
    pairs: usize,
    first: i64,
    taken: usize,
    given: usize,
    steady: Tape,
}

impl Split {
    pub(super) fn new(scale: usize, pairs: usize, planner: &mut FftPlanner<f32>) -> Self {
        let size = SIZE * scale;
        let bins = size / 2 + 1;
        let forward = planner.plan_fft_forward(size);
        let inverse = planner.plan_fft_inverse(size);
        let scratch = forward
            .get_inplace_scratch_len()
            .max(inverse.get_inplace_scratch_len());
        let none = Complex::new(0., 0.);
        Self {
            size,
            hop: size / OVERLAP,
            window: hann(size).map(f32::sqrt).collect(),
            forward,
            inverse,
            scratch: vec![none; scratch].into(),
            work: vec![none; size].into(),
            spectra: vec![none; size * pairs * (AHEAD + 1)].into(),
            levels: vec![0.; bins * SPAN].into(),
            lasting: vec![0.; bins].into(),
            pairs,
            first: 0,
            taken: 0,
            given: 0,
            steady: Tape::new(pairs * 2, size * 12),
        }
    }

    pub(super) fn begin(&mut self, width: usize, from: i64, known: i64) {
        let first = from - (self.size - self.hop) as i64;
        self.first = first.min(known.max(first - (AHEAD * self.hop) as i64));
        self.taken = 0;
        self.given = 0;
        self.pairs = width.div_ceil(2);
        self.steady.restart(width, self.first);
        self.levels.fill(0.);
    }

    pub(super) fn steady(&self) -> &Tape {
        &self.steady
    }

    pub(super) fn done(&self) -> i64 {
        self.first + (self.given * self.hop) as i64
    }

    pub(super) fn needs(&self) -> i64 {
        self.first + (self.taken * self.hop + self.size) as i64
    }

    pub(super) fn trim(&mut self, before: i64) {
        self.steady.trim(before.min(self.done()));
    }

    pub(super) fn advance(&mut self, input: &Tape) {
        self.take(input);
        if self.taken > AHEAD {
            self.give();
        }
    }

    fn place(&self, number: usize, pair: usize) -> std::ops::Range<usize> {
        let first = (number % (AHEAD + 1) * self.pairs + pair) * self.size;
        first..first + self.size
    }

    fn take(&mut self, input: &Tape) {
        let from = self.first + (self.taken * self.hop) as i64;
        let row = self.taken % SPAN;
        for pair in 0..self.pairs {
            let place = self.place(self.taken, pair);
            let spectrum = &mut self.spectra[place];
            load(spectrum, input, pair, from, &self.window);
            self.forward
                .process_with_scratch(spectrum, &mut self.scratch);
            let (levels, _) = self.levels.as_chunks_mut::<SPAN>();
            for (bin, level) in levels.iter_mut().enumerate() {
                let power = power(spectrum, bin);
                match pair {
                    0 => level[row] = power,
                    _ => level[row] += power,
                }
            }
        }
        self.taken += 1;
    }

    fn give(&mut self) {
        let number = self.given;
        let rows = number.saturating_sub(AHEAD)..self.taken;
        let mut near = [0f32; SPAN];
        let (levels, _) = self.levels.as_chunks::<SPAN>();
        for (level, lasting) in levels.iter().zip(self.lasting.iter_mut()) {
            let count = rows.len().min(SPAN);
            for (near, row) in near.iter_mut().zip(rows.clone()) {
                *near = level[row % SPAN];
            }
            let (_, middle, _) = near[..count].select_nth_unstable_by(count / 2, f32::total_cmp);
            *lasting = *middle;
        }

        let row = number % SPAN;
        let bins = self.lasting.len();
        let level = |bin: usize| self.levels[bin * SPAN + row];
        let mut sorted = Sorted::default();
        (0..AHEAD.min(bins)).for_each(|bin| sorted.put(level(bin)));
        for bin in 0..bins {
            if bin + AHEAD < bins {
                sorted.put(level(bin + AHEAD));
            }
            if let Some(gone) = bin.checked_sub(AHEAD + 1) {
                sorted.drop(level(gone));
            }
            let (steady, sudden) = (self.lasting[bin] * LEAN, sorted.middle());
            let (steady, sudden) = (steady * steady, sudden * sudden);
            self.lasting[bin] = (steady + FAINT * FAINT) / (steady + sudden + FAINT * FAINT);
        }

        let from = self.first + (number * self.hop) as i64;
        self.steady.reach(from + self.size as i64);
        let level = 2. / (OVERLAP * self.size) as f32;
        for pair in 0..self.pairs {
            let place = self.place(number, pair);
            self.work.copy_from_slice(&self.spectra[place]);
            for (bin, share) in self.lasting.iter().enumerate() {
                self.work[bin] *= *share;
                if bin > 0 && bin < bins - 1 {
                    self.work[self.size - bin] *= *share;
                }
            }
            self.inverse
                .process_with_scratch(&mut self.work, &mut self.scratch);
            lay(
                &self.work,
                &mut self.steady,
                pair,
                from,
                &self.window,
                level,
            );
        }
        self.given += 1;
    }
}

#[derive(Default)]
struct Sorted {
    held: [f32; SPAN + 1],
    count: usize,
}

impl Sorted {
    fn put(&mut self, value: f32) {
        let at = self.held[..self.count].partition_point(|held| held.total_cmp(&value).is_lt());
        self.held.copy_within(at..self.count, at + 1);
        self.held[at] = value;
        self.count += 1;
    }

    fn drop(&mut self, value: f32) {
        let at = self.held[..self.count].partition_point(|held| held.total_cmp(&value).is_lt());
        self.held.copy_within(at + 1..self.count, at);
        self.count -= 1;
    }

    fn middle(&self) -> f32 {
        self.held[self.count / 2]
    }
}

pub(super) fn hann(size: usize) -> impl Iterator<Item = f32> {
    (0..size).map(move |at| {
        let turn = std::f64::consts::TAU * at as f64 / size as f64;
        (0.5 - 0.5 * turn.cos()) as f32
    })
}

#[inline]
pub(super) fn power(spectrum: &[Complex<f32>], bin: usize) -> f32 {
    let mirrored = (spectrum.len() - bin) % spectrum.len();
    (spectrum[bin].norm_sqr() + spectrum[mirrored].norm_sqr()) / 2.
}

pub(super) fn load(
    frame: &mut [Complex<f32>],
    tape: &Tape,
    pair: usize,
    from: i64,
    window: &[f32],
) {
    let (left, right) = (pair * 2, pair * 2 + 1);
    let stereo = right < tape.width();
    for (at, (slot, shape)) in frame.iter_mut().zip(window).enumerate() {
        let place = from + at as i64;
        let side = match stereo {
            true => tape.get(place, right),
            false => 0.,
        };
        *slot = Complex::new(tape.get(place, left) * shape, side * shape);
    }
}

pub(super) fn lay(
    frame: &[Complex<f32>],
    tape: &mut Tape,
    pair: usize,
    from: i64,
    window: &[f32],
    level: f32,
) {
    let (left, right) = (pair * 2, pair * 2 + 1);
    let stereo = right < tape.width();
    for (at, (slot, shape)) in frame.iter().zip(window).enumerate() {
        let place = from + at as i64;
        tape.add(place, left, slot.re * shape * level);
        if stereo {
            tape.add(place, right, slot.im * shape * level);
        }
    }
}
