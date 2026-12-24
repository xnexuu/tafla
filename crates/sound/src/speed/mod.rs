mod kernel;
mod motor;
mod shared;
mod split;
mod stage;
mod stretch;
mod tape;
#[cfg(test)]
mod tests;

use std::ops::RangeInclusive;

pub use shared::{Speed, SpeedWriter};
pub(crate) use stage::SpeedStage;

use motor::{Fed, Motor};

use crate::audio::Format;
use crate::equalizer::MAX_CHANNELS;

pub const SPEEDS: RangeInclusive<f32> = 0.5..=1.5;
pub const PITCHES: RangeInclusive<f32> = -6. ..=6.;
pub const FASTER: f32 = 1.25;
pub const SLOWER: f32 = 0.8;

const SEMITONES: f32 = 12.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tempo {
    speed: f32,
    pitch: f32,
    tied: bool,
}

impl Tempo {
    pub const USUAL: Self = Self {
        speed: 1.,
        pitch: 0.,
        tied: true,
    };

    pub fn tied(speed: f32) -> Self {
        Self::USUAL.at_speed(speed)
    }

    pub fn apart(speed: f32, pitch: f32) -> Self {
        Self::USUAL.tie(false).at_speed(speed).at_pitch(pitch)
    }

    pub fn is_tied(self) -> bool {
        self.tied
    }

    pub fn speed(self) -> f32 {
        self.speed
    }

    pub fn pitch(self) -> f32 {
        match self.tied {
            true => SEMITONES * self.speed.log2(),
            false => self.pitch,
        }
    }

    pub fn own_pitch(self) -> f32 {
        self.pitch
    }

    pub fn changes(self) -> bool {
        self.speed != 1. || (!self.tied && self.pitch != 0.)
    }

    pub fn tie(self, tied: bool) -> Self {
        Self { tied, ..self }
    }

    pub fn at_speed(self, speed: f32) -> Self {
        Self {
            speed: within(speed, SPEEDS, 100., 1.),
            ..self
        }
    }

    pub fn at_pitch(self, pitch: f32) -> Self {
        let pitch = within(pitch, PITCHES, 10., 0.);
        match self.tied {
            true => self.at_speed((pitch / SEMITONES).exp2()),
            false => Self { pitch, ..self },
        }
    }

    pub fn plain(self) -> Self {
        Self::USUAL.tie(self.tied)
    }

    fn ratios(self) -> Ratios {
        let speed = f64::from(self.speed);
        Ratios {
            speed,
            pitch: match self.tied {
                true => speed,
                false => f64::from((self.pitch / SEMITONES).exp2()),
            },
        }
    }
}

fn within(value: f32, range: RangeInclusive<f32>, steps: f32, usual: f32) -> f32 {
    match value.is_finite() {
        true => (value.clamp(*range.start(), *range.end()) * steps).round() / steps,
        false => usual,
    }
}

impl Default for Tempo {
    fn default() -> Self {
        Self::USUAL
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Ratios {
    speed: f64,
    pitch: f64,
}

const STILL: Ratios = Ratios {
    speed: 1.,
    pitch: 1.,
};

impl Ratios {
    fn tied(self) -> bool {
        self.speed == self.pitch
    }

    fn pace(self) -> f64 {
        self.speed / self.pitch
    }

    fn word(self) -> u64 {
        u64::from((self.speed as f32).to_bits()) << 32 | u64::from((self.pitch as f32).to_bits())
    }

    fn read(word: u64) -> Self {
        Self {
            speed: f64::from(f32::from_bits((word >> 32) as u32)),
            pitch: f64::from(f32::from_bits(word as u32)),
        }
    }
}

pub fn render(samples: &[f32], rate: u32, channels: u16, tempo: Tempo) -> Vec<f32> {
    let width = usize::from(channels).clamp(1, MAX_CHANNELS);
    let format = Format::played(rate, channels);
    let mut frames = samples.chunks_exact(width).map(|heard| {
        let mut frame = [0.; MAX_CHANNELS];
        frame[..width].copy_from_slice(heard);
        frame
    });
    let Some(first) = frames.next() else {
        return Vec::new();
    };
    let ratios = tempo.ratios();
    let mut motor = Motor::new(rate, width);
    let mut out = Vec::new();
    motor.start(format, first, ratios);
    motor.hurry();
    while motor.turn(ratios, || match frames.next() {
        Some(frame) => Fed::Frame(format, frame),
        None => Fed::Dry,
    }) {
        out.extend_from_slice(motor.out());
    }
    out
}
