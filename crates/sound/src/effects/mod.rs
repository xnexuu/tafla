mod circling;
mod deck;
mod karaoke;
mod knob;
mod lofi;
mod next_door;
mod night_mode;
mod parts;
mod pump;
mod reverb;
mod shared;
mod stage;
mod subwoofer;
mod tank;

use circling::Circling;
use karaoke::Karaoke;
use lofi::LoFi;
use next_door::NextDoor;
use night_mode::NightMode;
use parts::Sounding;
use pump::Pump;
use reverb::Reverb;
use subwoofer::Subwoofer;

pub(crate) use deck::DeckStage;
pub use shared::{Effects, EffectsWriter};
pub(crate) use stage::EffectsStage;

pub const COUNT: usize = 8;
pub const TURN: f32 = 8.;
pub const TURNS: std::ops::RangeInclusive<f32> = 3. ..=20.;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Effect {
    Circling,
    Reverb,
    NextDoor,
    LoFi,
    Subwoofer,
    NightMode,
    Karaoke,
    Pump,
}

impl Effect {
    pub const ALL: [Self; COUNT] = [
        Self::Circling,
        Self::Reverb,
        Self::NextDoor,
        Self::LoFi,
        Self::Subwoofer,
        Self::NightMode,
        Self::Karaoke,
        Self::Pump,
    ];

    pub const SHOWN: [Self; COUNT] = [
        Self::Subwoofer,
        Self::Circling,
        Self::Reverb,
        Self::NextDoor,
        Self::LoFi,
        Self::Pump,
        Self::Karaoke,
        Self::NightMode,
    ];

    const IN_ORDER: [Self; COUNT] = [
        Self::Karaoke,
        Self::Subwoofer,
        Self::NightMode,
        Self::Pump,
        Self::LoFi,
        Self::NextDoor,
        Self::Circling,
        Self::Reverb,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Circling => "circling",
            Self::Reverb => "reverb",
            Self::NextDoor => "next_door",
            Self::LoFi => "lofi",
            Self::Subwoofer => "subwoofer",
            Self::NightMode => "night_mode",
            Self::Karaoke => "karaoke",
            Self::Pump => "pump",
        }
    }

    pub const fn usual_strength(self) -> f32 {
        match self {
            Self::Circling => 0.8,
            Self::Reverb => 0.4,
            Self::NextDoor => 0.8,
            Self::LoFi => 0.6,
            Self::Subwoofer => 0.4,
            Self::NightMode => 0.6,
            Self::Karaoke => 0.9,
            Self::Pump => 0.45,
        }
    }

    fn needs_stereo(self) -> bool {
        matches!(self, Self::Circling | Self::Karaoke)
    }

    fn sound(self) -> Box<dyn Sounding> {
        match self {
            Self::Circling => Box::new(Circling::new()),
            Self::Reverb => Box::new(Reverb::new()),
            Self::NextDoor => Box::new(NextDoor::new()),
            Self::LoFi => Box::new(LoFi::new()),
            Self::Subwoofer => Box::new(Subwoofer::new()),
            Self::NightMode => Box::new(NightMode::new()),
            Self::Karaoke => Box::new(Karaoke::new()),
            Self::Pump => Box::new(Pump::new()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dose {
    on: bool,
    strength: f32,
}

impl Dose {
    pub const fn off(effect: Effect) -> Self {
        Self {
            on: false,
            strength: effect.usual_strength(),
        }
    }

    pub fn new(on: bool, strength: f32) -> Self {
        Self {
            on,
            strength: match strength.is_finite() {
                true => strength.clamp(0., 1.),
                false => 0.,
            },
        }
    }

    pub fn on(self) -> bool {
        self.on
    }

    pub fn strength(self) -> f32 {
        self.strength
    }

    pub fn heard(self) -> bool {
        self.on && self.strength > 0.
    }

    fn amount(self) -> f32 {
        match self.heard() {
            true => self.strength,
            false => 0.,
        }
    }
}

pub type Doses = [Dose; COUNT];

pub const SILENT: Doses = [
    Dose::off(Effect::Circling),
    Dose::off(Effect::Reverb),
    Dose::off(Effect::NextDoor),
    Dose::off(Effect::LoFi),
    Dose::off(Effect::Subwoofer),
    Dose::off(Effect::NightMode),
    Dose::off(Effect::Karaoke),
    Dose::off(Effect::Pump),
];

pub fn render(samples: &mut [f32], rate: u32, channels: u16, doses: Doses) {
    render_turned(samples, rate, channels, doses, 0.);
}

pub fn render_turned(samples: &mut [f32], rate: u32, channels: u16, doses: Doses, knob: f32) {
    let mut writer = EffectsWriter::new(doses);
    writer.turn_knob(knob);
    let mut stage = EffectsStage::new(writer.reader());
    stage.set_format(rate, channels);
    for frame in samples.chunks_mut(usize::from(channels).max(1)) {
        stage.begin();
        for (channel, sample) in frame.iter_mut().enumerate() {
            *sample = stage.process(channel, *sample);
        }
    }
}

pub fn render_scratched(
    samples: &mut [f32],
    rate: u32,
    channels: u16,
    mut hand: impl FnMut(usize, &mut EffectsWriter),
) {
    let mut writer = EffectsWriter::new(SILENT);
    let mut stage = DeckStage::new(writer.reader(), rate);
    stage.set_format(rate, channels);
    for (at, frame) in samples.chunks_mut(usize::from(channels).max(1)).enumerate() {
        hand(at, &mut writer);
        stage.begin();
        for (channel, sample) in frame.iter_mut().enumerate() {
            *sample = stage.process(channel, *sample);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::TAU;

    use super::*;

    pub(super) const RATES: [u32; 4] = [44_100, 48_000, 96_000, 192_000];

    pub(super) fn only(effect: Effect, strength: f32) -> Doses {
        let mut doses = SILENT;
        doses[effect as usize] = Dose::new(true, strength);
        doses
    }

    pub(super) fn sine(rate: u32, hz: f32, amplitude: f32, seconds: f32) -> Vec<f32> {
        (0..(seconds * rate as f32) as usize)
            .flat_map(|at| {
                let turns = (f64::from(hz) * at as f64 / f64::from(rate)).fract() as f32;
                let sample = amplitude * (TAU * turns).sin();
                [sample, sample]
            })
            .collect()
    }

    pub(super) fn noise(frames: usize, seed: u32) -> Vec<f32> {
        let mut noise = parts::Noise::new(seed);
        (0..frames * 2).map(|_| noise.signed()).collect()
    }

    pub(super) fn power(samples: &[f32]) -> f32 {
        samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len() as f32
    }

    pub(super) fn decibels(ratio: f32) -> f32 {
        10. * ratio.log10()
    }

    pub(super) fn channel(samples: &[f32], channel: usize) -> Vec<f32> {
        samples.iter().skip(channel).step_by(2).copied().collect()
    }

    pub(super) fn tone(samples: &[f32], rate: u32, hz: f32) -> f32 {
        let turn = std::f64::consts::TAU * f64::from(hz) / f64::from(rate);
        let (mut a, mut b) = (0f64, 0f64);
        for (at, sample) in samples.iter().enumerate() {
            let (sin, cos) = (turn * at as f64).sin_cos();
            a += f64::from(*sample) * sin;
            b += f64::from(*sample) * cos;
        }
        (a.hypot(b) * 2. / samples.len() as f64) as f32
    }

    fn passed(effect: Effect, hz: f32) -> f32 {
        let dry = sine(48_000, hz, 0.25, 2.);
        let mut wet = dry.clone();
        render(&mut wet, 48_000, 2, only(effect, 1.));
        let half = dry.len() / 2;
        decibels(power(&wet[half..]) / power(&dry[half..]))
    }

    #[test]
    fn nothing_changes_while_every_effect_is_off() {
        let dry: Vec<f32> = noise(4_800, 7)
            .into_iter()
            .chain([0., -0., f32::MIN_POSITIVE / 2., 3.])
            .collect();
        for channels in [1, 2, 6] {
            for doses in [SILENT, only(Effect::Reverb, 0.)] {
                let mut wet = dry.clone();
                render(&mut wet, 48_000, channels, doses);
                assert!(
                    wet.iter()
                        .zip(&dry)
                        .all(|(a, b)| a.to_bits() == b.to_bits())
                );
            }
        }
    }

    #[test]
    fn switching_and_dragging_never_step_further_than_the_music() {
        let dry = sine(48_000, 220., 0.5, 2.);
        let steepest = |samples: &[f32]| {
            samples
                .windows(3)
                .fold(0f32, |most, pair| most.max((pair[2] - pair[0]).abs()))
        };
        for effect in Effect::ALL {
            let own = [0.2, 0.4, 0.9, 1.]
                .map(|strength| {
                    let mut steady = dry.clone();
                    render(&mut steady, 48_000, 2, only(effect, strength));
                    steepest(&steady[48_000..])
                })
                .into_iter()
                .fold(steepest(&dry), f32::max);
            let mut writer = EffectsWriter::new(SILENT);
            let mut stage = EffectsStage::new(writer.reader());
            stage.set_format(48_000, 2);
            let mut last = [0.; 2];
            let mut most = 0f32;
            for (at, frame) in dry.chunks(2).enumerate() {
                match at {
                    12_000 => writer.set(effect, Dose::new(true, 1.)),
                    24_000 => writer.set(effect, Dose::new(true, 0.2)),
                    36_000 => writer.set(effect, Dose::new(true, 0.9)),
                    36_500 => writer.set(effect, Dose::new(true, 0.4)),
                    48_000 => writer.set(effect, Dose::new(false, 0.4)),
                    49_000 => writer.set(effect, Dose::new(true, 1.)),
                    60_000 => writer.set(effect, Dose::new(false, 1.)),
                    _ => {}
                }
                stage.begin();
                for channel in 0..2 {
                    let out = stage.process(channel, frame[channel]);
                    most = most.max((out - last[channel]).abs());
                    last[channel] = out;
                    if at > 60_000 + 4_800 {
                        assert_eq!(out.to_bits(), frame[channel].to_bits());
                    }
                }
            }
            assert!(!stage.active());
            assert!(most < own * 1.5, "{effect:?} stepped {most} over {own}");
        }
    }

    #[test]
    fn everything_at_full_strength_stays_finite_and_bounded() {
        let all = SILENT.map(|_| Dose::new(true, 1.));
        for rate in RATES {
            for channels in [1, 2] {
                let mut loud = sine(rate, 90., 1., 1.);
                loud.extend(noise(rate as usize, 3));
                loud.extend([f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::MAX]);
                loud.extend(sine(rate, 90., 1., 1.));
                render_turned(&mut loud, rate, channels, all, -0.4);
                let most = loud.iter().fold(0f32, |most, sample| {
                    assert!(sample.is_finite());
                    most.max(sample.abs())
                });
                assert!(most < 4., "{rate} Hz, {channels} channels: {most}");
                let end = loud.len() - rate as usize / 2;
                assert!(power(&loud[end..]) > 1e-4, "it went silent");
            }
        }
    }

    #[test]
    fn channels_past_the_second_are_left_alone() {
        let dry = noise(9_600, 5);
        let mut wet = dry.clone();
        render(&mut wet, 48_000, 6, SILENT.map(|_| Dose::new(true, 1.)));
        for (wet, dry) in wet.as_chunks::<6>().0.iter().zip(dry.as_chunks::<6>().0) {
            assert_eq!(wet[2..], dry[2..]);
        }
        assert_ne!(wet, dry);
    }

    #[test]
    fn the_circling_moves_around_and_holds_its_loudness() {
        let rate = 48_000;
        let mut wet: Vec<f32> = noise(rate as usize * 8, 11)
            .as_chunks::<2>()
            .0
            .iter()
            .scan([0f32; 3], |held, pair| {
                let [both, left, right] = held;
                *both += (pair[0] - *both) * 0.05;
                *left += (pair[1] - *left) * 0.05;
                *right += (pair[0] * pair[1] * 3. - *right) * 0.05;
                Some([*both + *left * 0.4, *both + *right * 0.4])
            })
            .flatten()
            .collect();
        let before = power(&wet);
        render(&mut wet, rate, 2, only(Effect::Circling, 1.));
        let pieces: Vec<(f32, f32)> = wet
            .chunks_exact(rate as usize * 2)
            .map(|piece| (power(&channel(piece, 0)), power(&channel(piece, 1))))
            .collect();
        let totals: Vec<f32> = pieces
            .iter()
            .map(|(left, right)| decibels((left + right) / 2. / before))
            .collect();
        let most = totals.iter().copied().fold(f32::MIN, f32::max);
        let least = totals.iter().copied().fold(f32::MAX, f32::min);
        assert!(most - least < 5., "{totals:?}");
        let crispness: Vec<f32> = wet
            .chunks_exact(rate as usize * 2)
            .map(|piece| {
                let steps: Vec<f32> = piece.iter().zip(&piece[2..]).map(|(a, b)| b - a).collect();
                decibels(power(&steps) / power(piece))
            })
            .collect();
        let (front, back) = (
            crispness[0].min(crispness[7]),
            crispness[3].max(crispness[4]),
        );
        assert!(front - back > 3., "{crispness:?}");
        assert!(totals[0] - totals[4] > 1.5, "{totals:?}");
        let leans: Vec<f32> = pieces
            .iter()
            .map(|(left, right)| decibels(right / left))
            .collect();
        assert!(leans[1] > 8. && leans[2] > 8., "{leans:?}");
        assert!(leans[5] < -8. && leans[6] < -8., "{leans:?}");
    }

    #[test]
    fn next_door_keeps_the_bass_and_loses_the_rest() {
        assert!(passed(Effect::NextDoor, 60.) > -1.);
        assert!(passed(Effect::NextDoor, 1_000.) < -40.);
        assert!(passed(Effect::NextDoor, 6_000.) < -60.);
    }

    #[test]
    fn the_hall_rings_on_and_then_falls_silent() {
        for rate in [44_100, 192_000] {
            let second = rate as usize * 2;
            let mut wet = noise(rate as usize / 10, 21);
            wet.resize(second * 60, 0.);
            render(&mut wet, rate, 2, only(Effect::Reverb, 1.));
            let early = power(&wet[second / 2..second]);
            let later = power(&wet[second * 3 / 2..second * 2]);
            let fell = decibels(early / later);
            assert!(early > 1e-6 && (12. ..45.).contains(&fell), "{fell}");
            let left = channel(&wet[second / 2..second], 0);
            let right = channel(&wet[second / 2..second], 1);
            let shared: f32 = left.iter().zip(&right).map(|(a, b)| a * b).sum();
            let alike = shared / left.len() as f32 / (power(&left) * power(&right)).sqrt();
            assert!(alike.abs() < 0.3, "{alike}");
            assert!(wet[second * 59..].iter().all(|sample| *sample == 0.));
        }
    }

    #[test]
    fn lofi_adds_its_surface_only_to_music() {
        let rate = 48_000;
        let mut quiet = vec![0.; rate * 2];
        render(&mut quiet, rate as u32, 2, only(Effect::LoFi, 1.));
        assert!(quiet.iter().all(|sample| *sample == 0.));

        let mut wet = sine(rate as u32, 200., 0.01, 1.);
        wet.resize(rate * 2 * 5, 0.);
        render(&mut wet, rate as u32, 2, only(Effect::LoFi, 1.));
        let mut dry = sine(rate as u32, 200., 0.01, 1.);
        render(&mut dry, rate as u32, 2, only(Effect::LoFi, 0.01));
        let rough = |samples: &[f32]| {
            power(
                &samples[rate..rate * 2]
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|pair| pair[0] - pair[1])
                    .collect::<Vec<_>>(),
            )
        };
        assert!(rough(&wet) > rough(&dry) * 100.);
        assert!(wet[rate * 2 * 4..].iter().all(|sample| *sample == 0.));
        assert!(passed(Effect::LoFi, 12_000.) < -25.);
        assert!(passed(Effect::LoFi, 30.) < -10.);
    }

    #[test]
    fn a_new_format_starts_from_silence() {
        let writer = EffectsWriter::new(SILENT.map(|_| Dose::new(true, 1.)));
        let mut stage = EffectsStage::new(writer.reader());
        for rate in [48_000, 192_000, 44_100] {
            stage.set_format(rate, 2);
            for _ in 0..rate / 4 {
                stage.begin();
                for channel in 0..2 {
                    assert_eq!(stage.process(channel, 0.), 0.);
                }
            }
            for sample in noise(rate as usize / 4, 9).as_chunks::<2>().0 {
                stage.begin();
                stage.process(0, sample[0]);
                stage.process(1, sample[1]);
            }
        }
    }
}
