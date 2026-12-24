use std::f32::consts::TAU;
use std::sync::Arc;

use rustfft::num_complex::{Complex32, Complex64};
use rustfft::{Fft, FftPlanner};

const STEPS_PER_SECOND: f64 = 200.;
const WINDOW: f64 = 0.023;
const LOW_BAND: f32 = 160.;
const MID_BAND: f32 = 2_500.;
const TOP_BAND: f32 = 12_000.;
const COMPRESSION: f32 = 30.;
const FLUX_GAP: usize = 2;
const LEAST_FLUX: f64 = 0.001;
const SLOWEST: f64 = 62.;
const FASTEST: f64 = 190.;
const USUAL: f64 = 118.;
const CANDIDATES: usize = 6;
const PARTS: usize = 8;
const UNSURE_PARTS: usize = 2;
const LEAST_PARTS: usize = 4;
const LEAST_BEATS: f64 = 16.;
const PARTS_APART: f64 = 0.018;
const LEAST_CONTRAST: f64 = 4.;
const LEAST_PULSE: f64 = 0.2;
const FAINT_PART: f64 = 0.2;
const CHROMA_WINDOW: f64 = 0.18;
const CHROMA_FLOOR: f32 = 110.;
const CHROMA_CEILING: f32 = 1_760.;
const BAR: usize = 4;
const CLEAR_BAR: f32 = 1.35;

pub(super) type Chroma = [f32; 12];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Grid {
    pub(super) period: f64,
    pub(super) first: f64,
    pub(super) bar: Option<usize>,
}

impl Grid {
    pub(super) fn beat(&self, index: usize) -> f64 {
        self.first + index as f64 * self.period
    }

    pub(super) fn at_or_after(&self, time: f64) -> usize {
        ((time - self.first) / self.period - 1e-6).ceil().max(0.) as usize
    }
}

struct Pulses {
    whole: Vec<f64>,
    low: Vec<f64>,
}

pub(super) fn mono(samples: &[f32], channels: usize) -> Vec<f32> {
    samples
        .chunks_exact(channels)
        .map(|frame| frame.iter().sum::<f32>() / channels as f32)
        .collect()
}

pub(super) fn listen(mono: &[f32], rate: u32) -> Option<Grid> {
    let pulses = pulses(mono, rate);
    let seconds = pulses.whole.len() as f64 / STEPS_PER_SECOND;
    let (period, phase) = periods(&pulses.whole)
        .into_iter()
        .filter(|period| seconds / period >= LEAST_BEATS)
        .filter_map(|period| steady(&pulses.whole, period))
        .max_by(|a, b| a.2.total_cmp(&b.2))
        .map(|(period, phase, _)| (period, phase))?;
    let phase = on_the_beat(&pulses, period, phase);
    let first = phase.rem_euclid(period * STEPS_PER_SECOND) / STEPS_PER_SECOND;
    let mut grid = Grid {
        period,
        first,
        bar: None,
    };
    grid.bar = first_of_bar(mono, rate, &grid);
    Some(grid)
}

fn pulses(mono: &[f32], rate: u32) -> Pulses {
    let hop = f64::from(rate) / STEPS_PER_SECOND;
    let size = ((f64::from(rate) * WINDOW) as usize).next_power_of_two();
    let fft = FftPlanner::<f32>::new().plan_fft_forward(size);
    let shape = window(size);
    let per_bin = rate as f32 / size as f32;
    let edge = |pitch: f32| ((pitch / per_bin).round() as usize).clamp(2, size / 2);
    let bands = [
        1..edge(LOW_BAND),
        edge(LOW_BAND)..edge(MID_BAND),
        edge(MID_BAND)..edge(TOP_BAND),
    ];
    let steps = (mono.len() as f64 / hop) as usize;
    let mut before = vec![vec![0f32; size / 2]; FLUX_GAP];
    let mut flux: [Vec<f64>; 3] = Default::default();
    let mut spectrum = vec![Complex32::default(); size];
    for step in 0..steps {
        let centre = (step as f64 * hop) as isize;
        transform(mono, centre, &shape, &fft, &mut spectrum);
        let level: Vec<f32> = spectrum[..size / 2]
            .iter()
            .map(|bin| (1. + COMPRESSION * bin.norm()).ln())
            .collect();
        let old = &before[step % FLUX_GAP];
        for (band, flux) in bands.iter().zip(&mut flux) {
            let risen: f32 = band
                .clone()
                .map(|bin| (level[bin] - old[bin]).max(0.))
                .sum();
            flux.push(f64::from(risen) / band.len() as f64);
        }
        before[step % FLUX_GAP] = level;
    }
    let flux = flux.map(|band| sharpen(&band));
    let whole = (0..steps)
        .map(|step| flux.iter().map(|band| band[step]).sum())
        .collect();
    let [low, _, _] = flux;
    Pulses { whole, low }
}

fn window(size: usize) -> Vec<f32> {
    (0..size)
        .map(|at| (0.5 - 0.5 * (TAU * at as f32 / size as f32).cos()) * 2. / size as f32)
        .collect()
}

fn transform(
    mono: &[f32],
    centre: isize,
    shape: &[f32],
    fft: &Arc<dyn Fft<f32>>,
    spectrum: &mut [Complex32],
) {
    let start = centre - shape.len() as isize / 2;
    for (at, (bin, weight)) in spectrum.iter_mut().zip(shape).enumerate() {
        let sample = usize::try_from(start + at as isize)
            .ok()
            .and_then(|at| mono.get(at))
            .copied()
            .unwrap_or_default();
        *bin = Complex32::new(sample * weight, 0.);
    }
    fft.process(spectrum);
}

fn sharpen(band: &[f64]) -> Vec<f64> {
    let reach = (STEPS_PER_SECOND * 0.25) as usize;
    let sums: Vec<f64> = std::iter::once(0.)
        .chain(band.iter().scan(0., |sum, value| {
            *sum += value;
            Some(*sum)
        }))
        .collect();
    let peaks: Vec<f64> = band
        .iter()
        .enumerate()
        .map(|(at, value)| {
            let (from, to) = (at.saturating_sub(reach), (at + reach).min(band.len()));
            (value - (sums[to] - sums[from]) / (to - from).max(1) as f64).max(0.)
        })
        .collect();
    let mean = peaks.iter().sum::<f64>() / peaks.len().max(1) as f64;
    match mean > LEAST_FLUX {
        true => peaks.into_iter().map(|value| value / mean).collect(),
        false => vec![0.; peaks.len()],
    }
}

fn periods(whole: &[f64]) -> Vec<f64> {
    let mean = whole.iter().sum::<f64>() / whole.len().max(1) as f64;
    let level: Vec<f64> = whole.iter().map(|value| value - mean).collect();
    let energy: f64 = level.iter().map(|value| value * value).sum();
    let (least, most) = (
        (60. / FASTEST * STEPS_PER_SECOND) as usize,
        (60. / SLOWEST * STEPS_PER_SECOND) as usize,
    );
    if energy <= 0. || whole.len() < most * 5 {
        return Vec::new();
    }
    let alike: Vec<f64> = (0..most * 4 + 4)
        .map(|lag| {
            level
                .iter()
                .zip(&level[lag.min(level.len())..])
                .map(|(a, b)| a * b)
                .sum::<f64>()
                / energy
        })
        .collect();
    let near = |lag: usize| {
        alike[lag.saturating_sub(1)..(lag + 2).min(alike.len())]
            .iter()
            .copied()
            .fold(f64::MIN, f64::max)
    };
    let worth = |lag: usize| {
        let octaves = (60. * STEPS_PER_SECOND / lag as f64 / USUAL).log2();
        let comb = near(lag) + 0.7 * near(lag * 2) + 0.4 * near(lag * 3) + 0.5 * near(lag * 4);
        comb * (-0.5 * (octaves / 0.8).powi(2)).exp()
    };
    let mut peaks: Vec<(usize, f64)> = (least..=most)
        .map(|lag| (lag, worth(lag)))
        .collect::<Vec<_>>()
        .windows(3)
        .filter(|three| three[1].1 >= three[0].1 && three[1].1 >= three[2].1 && three[1].1 > 0.)
        .map(|three| three[1])
        .collect();
    peaks.sort_by(|a, b| b.1.total_cmp(&a.1));
    peaks.truncate(CANDIDATES);
    let Some(best) = peaks.first().map(|(_, worth)| *worth) else {
        return Vec::new();
    };
    peaks
        .into_iter()
        .filter(|(_, worth)| *worth > best * 0.6)
        .map(|(lag, _)| refine(whole, lag as f64 / STEPS_PER_SECOND))
        .collect()
}

fn turn(whole: &[f64], frequency: f64) -> Complex64 {
    let step = Complex64::from_polar(1., -std::f64::consts::TAU * frequency / STEPS_PER_SECOND);
    let mut spin = Complex64::new(1., 0.);
    let mut sum = Complex64::default();
    for value in whole {
        sum += spin * *value;
        spin *= step;
    }
    sum
}

fn refine(whole: &[f64], rough: f64) -> f64 {
    let strength = |frequency: f64| {
        turn(whole, frequency).norm()
            + turn(whole, frequency * 2.).norm()
            + 0.5 * turn(whole, frequency * 4.).norm()
    };
    let mut frequency = 1. / rough;
    let mut reach = frequency * 0.02;
    while reach > frequency * 2e-5 {
        frequency = (-4..=4)
            .map(|at| frequency + reach * f64::from(at) / 4.)
            .map(|candidate| (candidate, strength(candidate)))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(frequency, |(candidate, _)| candidate);
        reach *= 0.4;
    }
    1. / frequency
}

fn fold(pulses: &[f64], from: usize, period: f64) -> Vec<f64> {
    let length = period * STEPS_PER_SECOND;
    let bins = length.round().max(1.) as usize;
    let mut folded = vec![0.; bins];
    for (at, value) in pulses.iter().enumerate() {
        let phase = ((from + at) as f64 / length).fract();
        folded[(phase * bins as f64) as usize % bins] += value;
    }
    (0..bins)
        .map(|at| {
            let near = |by: usize| folded[(at + by) % bins] + folded[(at + bins - by) % bins];
            folded[at] + 0.7 * near(1) + 0.3 * near(2)
        })
        .collect()
}

fn summit(folded: &[f64]) -> (f64, f64) {
    let bins = folded.len();
    let (at, top) = folded
        .iter()
        .copied()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap_or_default();
    let (left, right) = (folded[(at + bins - 1) % bins], folded[(at + 1) % bins]);
    let bend = left - 2. * top + right;
    let lean = match bend < 0. {
        true => 0.5 * (left - right) / bend,
        false => 0.,
    };
    let mean = folded.iter().sum::<f64>() / bins as f64;
    let contrast = match mean > 0. {
        true => top / mean,
        false => 0.,
    };
    (at as f64 + 0.5 + lean, contrast)
}

fn apart(a: f64, b: f64, length: f64) -> f64 {
    let gap = (a - b).rem_euclid(length);
    gap.min(length - gap)
}

fn steady(whole: &[f64], period: f64) -> Option<(f64, f64, f64)> {
    let length = period * STEPS_PER_SECOND;
    let folded = fold(whole, 0, period);
    let scale = length / folded.len() as f64;
    let (at, contrast) = summit(&folded);
    let phase = at * scale;
    let total: f64 = whole.iter().sum();
    let pulse = turn(whole, 1. / period)
        .norm()
        .max(turn(whole, 2. / period).norm())
        / total.max(f64::MIN_POSITIVE);
    if contrast < LEAST_CONTRAST || pulse < LEAST_PULSE {
        return None;
    }
    let size = whole.len() / PARTS;
    let (mut sure, mut unsure) = (0, 0);
    for (index, part) in whole.chunks_exact(size).enumerate() {
        if part.iter().sum::<f64>() < total * FAINT_PART / PARTS as f64 {
            continue;
        }
        let folded = fold(part, index * size, period);
        let near = (PARTS_APART * STEPS_PER_SECOND / scale) as isize;
        let bins = folded.len() as isize;
        let expected = at as isize;
        let around = (expected - near..=expected + near)
            .map(|bin| folded[bin.rem_euclid(bins) as usize])
            .fold(0., f64::max);
        let (summit_at, _) = summit(&folded);
        let top = folded.iter().copied().fold(0., f64::max);
        let close = apart(summit_at * scale, phase, length) <= PARTS_APART * STEPS_PER_SECOND;
        match close {
            true => sure += 1,
            false if around >= top * 0.75 => unsure += 1,
            false => return None,
        }
    }
    (sure >= LEAST_PARTS && unsure <= UNSURE_PARTS).then_some((period, phase, contrast * pulse))
}

fn on_the_beat(pulses: &Pulses, period: f64, phase: f64) -> f64 {
    let length = period * STEPS_PER_SECOND;
    let folded = fold(&pulses.low, 0, period);
    let scale = length / folded.len() as f64;
    let reach = (0.03 * STEPS_PER_SECOND / scale).ceil() as isize;
    let bins = folded.len() as isize;
    let weight = |phase: f64| {
        let centre = (phase / scale) as isize;
        (centre - reach..=centre + reach)
            .map(|bin| folded[bin.rem_euclid(bins) as usize])
            .fold(0., f64::max)
    };
    let whole = fold(&pulses.whole, 0, period);
    let other = phase + length / 2.;
    match weight(other) > weight(phase) * 1.4 {
        true => {
            let centre = (other / scale) as isize;
            let bins = whole.len() as isize;
            (centre - reach..=centre + reach)
                .max_by(|a, b| {
                    whole[a.rem_euclid(bins) as usize]
                        .total_cmp(&whole[b.rem_euclid(bins) as usize])
                })
                .map_or(other, |bin| (bin as f64 + 0.5) * scale)
        }
        false => phase,
    }
}

fn first_of_bar(mono: &[f32], rate: u32, grid: &Grid) -> Option<usize> {
    let beats = (((mono.len() as f64 / f64::from(rate)) - grid.first) / grid.period) as usize;
    if beats < BAR * 4 {
        return None;
    }
    let colours = colours(mono, rate, grid, 0..beats);
    let mut change = [0f32; BAR];
    for (index, pair) in colours.windows(2).enumerate() {
        change[(index + 1) % BAR] += 1. - likeness(&pair[0], &pair[1]);
    }
    let (at, most) = change
        .iter()
        .copied()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(&b.1))?;
    let next = change
        .iter()
        .enumerate()
        .filter(|(index, _)| *index != at)
        .fold(0f32, |next, (_, value)| next.max(*value));
    (most > next * CLEAR_BAR && most > 0.05).then_some(at)
}

fn colours(mono: &[f32], rate: u32, grid: &Grid, beats: std::ops::Range<usize>) -> Vec<Chroma> {
    let size = ((f64::from(rate) * CHROMA_WINDOW) as usize).next_power_of_two();
    let fft = FftPlanner::<f32>::new().plan_fft_forward(size);
    let shape = window(size);
    let per_bin = rate as f32 / size as f32;
    let mut spectrum = vec![Complex32::default(); size];
    beats
        .map(|beat| {
            let centre = (grid.beat(beat) + grid.period / 2.) * f64::from(rate);
            transform(mono, centre as isize, &shape, &fft, &mut spectrum);
            let mut chroma = [0f32; 12];
            for (bin, value) in spectrum[..size / 2].iter().enumerate() {
                let pitch = bin as f32 * per_bin;
                if (CHROMA_FLOOR..CHROMA_CEILING).contains(&pitch) {
                    let note = (12. * (pitch / 440.).log2()).round() as i32;
                    chroma[note.rem_euclid(12) as usize] += value.norm();
                }
            }
            chroma
        })
        .collect()
}

pub(super) fn colour(
    mono: &[f32],
    rate: u32,
    grid: &Grid,
    beats: std::ops::Range<usize>,
) -> Chroma {
    colours(mono, rate, grid, beats)
        .iter()
        .fold([0.; 12], |mut sum, chroma| {
            sum.iter_mut()
                .zip(chroma)
                .for_each(|(sum, value)| *sum += value);
            sum
        })
}

pub(super) fn likeness(a: &Chroma, b: &Chroma) -> f32 {
    let level = |chroma: &Chroma| {
        let mean = chroma.iter().sum::<f32>() / 12.;
        chroma.map(|value| value - mean)
    };
    let (a, b) = (level(a), level(b));
    let both: f32 = a.iter().zip(&b).map(|(a, b)| a * b).sum();
    let size = |chroma: &Chroma| chroma.iter().map(|value| value * value).sum::<f32>().sqrt();
    match size(&a) * size(&b) {
        product if product > 0. => both / product,
        _ => 0.,
    }
}

#[cfg(test)]
mod tests {
    use super::super::band::{Noise, Song};
    use super::*;

    fn heard(song: Song) -> Option<Grid> {
        listen(&mono(&song.play(), 2), song.rate)
    }

    fn furthest(song: &Song, grid: &Grid) -> f64 {
        song.beats()
            .iter()
            .map(|beat| apart(*beat, grid.first, grid.period))
            .fold(0., f64::max)
    }

    #[test]
    fn a_steady_beat_is_found_to_a_few_milliseconds() {
        for (bpm, rate, pickup) in [
            (78., 44_100, 0.3),
            (92.5, 48_000, 0.),
            (110., 44_100, 0.12),
            (124., 44_100, 0.4),
            (128., 48_000, 0.),
            (140., 44_100, 0.21),
            (174., 44_100, 0.),
        ] {
            let song = Song {
                bpm,
                rate,
                pickup,
                seconds: 40.,
                ..Song::default()
            };
            let grid = heard(song).unwrap_or_else(|| panic!("no beat at {bpm}"));
            let found = 60. / grid.period;
            let octave = [0.5, 1., 2.]
                .into_iter()
                .find(|times| (found / bpm - times).abs() < 0.002 * times);
            assert!(octave.is_some(), "{found} for {bpm}");
            if octave == Some(1.) {
                let off = furthest(&song, &grid);
                assert!(off < 0.015, "{bpm}: off by {off}");
                let bar = grid.beat(grid.bar.expect("a bar"));
                assert!(
                    apart(bar, pickup, grid.period * 4.) < 0.03,
                    "{bpm}: bar at {bar}"
                );
            }
        }
    }

    #[test]
    fn swung_and_quiet_intros_keep_their_beat() {
        for song in [
            Song {
                bpm: 104.,
                swing: 0.12,
                seconds: 40.,
                ..Song::default()
            },
            Song {
                bpm: 126.,
                drumless_bars: 4,
                seconds: 40.,
                ..Song::default()
            },
        ] {
            let grid = heard(song).expect("a beat");
            assert!((60. / grid.period / song.bpm - 1.).abs() < 0.002);
            assert!(furthest(&song, &grid) < 0.015, "{}", furthest(&song, &grid));
        }
    }

    #[test]
    fn music_without_a_steady_beat_is_left_alone() {
        for wander in [0.02, 0.05, 0.12] {
            for seed in 1..9 {
                let song = Song {
                    wander,
                    seed,
                    seconds: 40.,
                    ..Song::default()
                };
                assert_eq!(heard(song), None, "wander {wander}, seed {seed}");
            }
        }
        let mut noise = Noise::new(3);
        let hiss: Vec<f32> = (0..44_100 * 40)
            .map(|_| noise.sample() as f32 * 0.2)
            .collect();
        assert_eq!(listen(&hiss, 44_100), None);
        assert_eq!(listen(&vec![0.; 44_100 * 40], 44_100), None);
        let drone: Vec<f32> = (0..44_100 * 40)
            .map(|at| (at as f32 * 0.02).sin() * 0.3 * (1. + (at as f32 * 1e-5).sin()))
            .collect();
        assert_eq!(listen(&drone, 44_100), None);
    }
}
