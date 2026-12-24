#[cfg(any(test, feature = "bench"))]
pub mod band;
mod beat;
mod mix;
mod stretch;

use std::borrow::Cow;
use std::f32::consts::FRAC_PI_2;
use std::time::Duration;

pub use mix::{Blended, Unfit, mix};

const SHORTEST_FIT: Duration = Duration::from_millis(500);
const TRAILING_SILENCE: Duration = Duration::from_secs(4);
const MIX_REACH: Duration = Duration::from_secs(45);
const INAUDIBLE: f32 = 0.001;
const EASE: Duration = Duration::from_millis(5);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Transition {
    #[default]
    Off,
    Crossfade(Duration),
    Mix(Duration),
}

impl Transition {
    pub const SECONDS: (u32, u32) = (1, 12);

    pub fn fade(self) -> Option<Duration> {
        match self {
            Self::Off => None,
            Self::Crossfade(fade) | Self::Mix(fade) => Some(fade),
        }
    }

    pub fn mixes(self) -> bool {
        matches!(self, Self::Mix(_))
    }

    pub fn reach(self) -> Duration {
        match self {
            Self::Off => Duration::ZERO,
            Self::Crossfade(fade) => fade + TRAILING_SILENCE,
            Self::Mix(fade) => MIX_REACH.max(fade + TRAILING_SILENCE),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub samples: Vec<f32>,
    pub channels: u16,
    pub rate: u32,
}

impl Clip {
    pub fn frames(&self) -> usize {
        self.samples.len() / usize::from(self.channels).max(1)
    }

    pub fn convert(&self, channels: u16, rate: u32) -> Option<Cow<'_, [f32]>> {
        let widened: Cow<'_, [f32]> = match (self.channels, channels) {
            (from, to) if from == to => Cow::Borrowed(&self.samples),
            (1, 2) => Cow::Owned(widen(&self.samples)),
            _ => return None,
        };
        if self.rate == rate || widened.is_empty() {
            return Some(widened);
        }
        let config = ardftsrc::PRESET_GOOD
            .with_input_rate(self.rate as usize)
            .with_output_rate(rate as usize)
            .with_channels(usize::from(channels));
        let input: Vec<f64> = widened.iter().map(|sample| f64::from(*sample)).collect();
        let planes = ardftsrc::InterleavedResampler::new(config)
            .ok()?
            .process_all(&input)
            .ok()?
            .interleave();
        Some(Cow::Owned(
            planes.iter().map(|sample| *sample as f32).collect(),
        ))
    }
}

pub fn widen(mono: &[f32]) -> Vec<f32> {
    mono.iter().flat_map(|sample| [*sample; 2]).collect()
}

pub fn fit(wanted: Duration, outgoing: Duration, incoming: Option<Duration>) -> Option<Duration> {
    let fade = wanted
        .min(outgoing / 3)
        .min(incoming.map_or(wanted, |length| length / 3));
    (fade >= SHORTEST_FIT).then_some(fade)
}

pub fn audible_frames(samples: &[f32], channels: u16) -> usize {
    samples
        .iter()
        .rposition(|sample| sample.abs() > INAUDIBLE)
        .map_or(0, |at| at / usize::from(channels).max(1) + 1)
}

pub fn crossfade(tail: &[f32], head: &[f32], channels: u16, rate: u32) -> Vec<f32> {
    let channels = usize::from(channels).max(1);
    let frames = tail.len().max(head.len()) / channels;
    let mut mixed = Vec::with_capacity(frames * channels);
    for frame in 0..frames {
        let (falling, rising) = equal_power(frame as f32 / frames as f32);
        for at in frame * channels..(frame + 1) * channels {
            let out = tail.get(at).copied().unwrap_or_default();
            let into = head.get(at).copied().unwrap_or_default();
            mixed.push(out * falling + into * rising);
        }
    }
    let ceiling = loudest(tail).max(loudest(head)).max(1.);
    hold_under(&mut mixed, channels, rate, ceiling);
    mixed
}

fn equal_power(progress: f32) -> (f32, f32) {
    let (rising, falling) = (progress.clamp(0., 1.) * FRAC_PI_2).sin_cos();
    (falling, rising)
}

fn loudest(samples: &[f32]) -> f32 {
    samples
        .iter()
        .fold(0., |peak: f32, sample| peak.max(sample.abs()))
}

fn hold_under(samples: &mut [f32], channels: usize, rate: u32, ceiling: f32) {
    if loudest(samples) <= ceiling {
        return;
    }
    let reach = ((f64::from(rate) * EASE.as_secs_f64()) as usize).max(1);
    let allowed: Vec<f32> = samples
        .chunks(channels)
        .map(|frame| (ceiling / loudest(frame).max(f32::MIN_POSITIVE)).min(1.))
        .collect();
    let lowest = lowest_around(&allowed, reach);
    let mut sum = 0f64;
    let around = |at: usize| (at.saturating_sub(reach), (at + reach + 1).min(lowest.len()));
    let (mut from, mut to) = (0, 0);
    for (at, frame) in samples.chunks_mut(channels).enumerate() {
        let (start, end) = around(at);
        while to < end {
            sum += f64::from(lowest[to]);
            to += 1;
        }
        while from < start {
            sum -= f64::from(lowest[from]);
            from += 1;
        }
        let gain = ((sum / (to - from) as f64) as f32).min(allowed[at]);
        frame.iter_mut().for_each(|sample| *sample *= gain);
    }
}

fn lowest_around(values: &[f32], reach: usize) -> Vec<f32> {
    let mut candidates: std::collections::VecDeque<usize> = Default::default();
    let mut lowest = Vec::with_capacity(values.len());
    let mut next = 0;
    for at in 0..values.len() {
        while next < values.len() && next <= at + reach {
            while candidates
                .back()
                .is_some_and(|last| values[*last] >= values[next])
            {
                candidates.pop_back();
            }
            candidates.push_back(next);
            next += 1;
        }
        while candidates.front().is_some_and(|first| first + reach < at) {
            candidates.pop_front();
        }
        lowest.push(candidates.front().map_or(1., |first| values[*first]));
    }
    lowest
}

#[cfg(test)]
mod tests {
    use super::band::Noise;
    use super::*;

    const RATE: u32 = 44_100;

    fn noise(seed: u64, frames: usize, level: f32) -> Vec<f32> {
        let mut noise = Noise::new(seed);
        (0..frames * 2)
            .map(|_| noise.sample() as f32 * level)
            .collect()
    }

    fn decibels(samples: &[f32]) -> f32 {
        let power = samples.iter().map(|sample| sample * sample).sum::<f32>();
        10. * (power / samples.len() as f32).log10()
    }

    #[test]
    fn loudness_stays_the_same_all_through_the_fade() {
        let frames = RATE as usize * 6;
        let (tail, head) = (noise(1, frames, 0.3), noise(2, frames, 0.3));
        let mixed = crossfade(&tail, &head, 2, RATE);
        assert_eq!(mixed.len(), tail.len());
        let usual = decibels(&tail);
        for (at, stretch) in mixed.chunks(RATE as usize / 2).enumerate() {
            let off = decibels(stretch) - usual;
            assert!(off.abs() < 0.3, "part {at} is {off} dB off");
        }
    }

    #[test]
    fn the_fade_starts_as_one_song_and_ends_as_the_other() {
        let frames = RATE as usize;
        let (tail, head) = (noise(1, frames, 0.3), noise(2, frames, 0.3));
        let mixed = crossfade(&tail, &head, 2, RATE);
        assert_eq!(mixed[..2], tail[..2]);
        let last = frames * 2 - 2;
        for at in last..frames * 2 {
            assert!((mixed[at] - head[at]).abs() < 1e-4);
        }
    }

    #[test]
    fn two_loud_songs_never_go_over_full_scale_and_make_no_click() {
        let tone = |pitch: f32| -> Vec<f32> {
            (0..RATE as usize * 4)
                .flat_map(|at| [(at as f32 * pitch * std::f32::consts::TAU / RATE as f32).sin(); 2])
                .collect()
        };
        let mixed = crossfade(&tone(200.), &tone(301.), 2, RATE);
        assert!(loudest(&mixed) <= 1.0001, "{}", loudest(&mixed));
        let steepest = (200. + 301.) * std::f32::consts::TAU / RATE as f32;
        for frames in mixed.windows(3).step_by(2) {
            assert!((frames[2] - frames[0]).abs() <= steepest * 1.05);
        }
    }

    #[test]
    fn a_fade_never_takes_more_than_a_third_of_a_song() {
        let secs = Duration::from_secs;
        assert_eq!(fit(secs(6), secs(200), Some(secs(180))), Some(secs(6)));
        assert_eq!(fit(secs(12), secs(200), Some(secs(9))), Some(secs(3)));
        assert_eq!(fit(secs(12), secs(9), None), Some(secs(3)));
        assert_eq!(fit(secs(12), secs(1), None), None);
        assert_eq!(fit(secs(12), secs(200), Some(secs(1))), None);
    }

    #[test]
    fn silence_after_the_music_is_not_part_of_it() {
        assert_eq!(audible_frames(&[0.5, 0.5, 0.2, 0., 0., 0., 0., 0.], 2), 2);
        assert_eq!(audible_frames(&[0.0001; 8], 2), 0);
    }

    #[test]
    fn a_clip_takes_on_another_format() {
        let clip = Clip {
            samples: vec![0.25; RATE as usize],
            channels: 1,
            rate: RATE,
        };
        assert_eq!(clip.convert(1, RATE).unwrap().len(), RATE as usize);
        let wide = clip.convert(2, 48_000).unwrap();
        assert!(wide.len().abs_diff(96_000) <= 4, "{}", wide.len());
        assert!((wide[48_000] - 0.25).abs() < 1e-3);
        let surround = Clip {
            channels: 6,
            ..clip
        };
        assert_eq!(surround.convert(2, RATE), None);
    }
}
