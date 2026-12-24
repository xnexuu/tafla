use std::f32::consts::{FRAC_PI_4, SQRT_2};

use super::TURN;
use super::parts::{Filter, Frame, Line, Orbit, Pole, Sounding, blend, frames};
use super::tank::{Room, Tank};

const DEPTH: f32 = 0.75;
const NARROWING: f32 = 0.7;
const LAG: f32 = 0.0006;
const SHADOW: f32 = 1_800.;
const SHADE: f32 = 0.8;
const HEADROOM: f32 = 0.2;
const LINGER: f32 = 0.45;
const HASTE: f32 = 1.5;
const BEHIND: f32 = 2_600.;
const DULLING: f32 = 0.72;
const FACE: (f32, f32) = (3_400., 0.7);
const FACING: f32 = 0.42;
const AVERTED: f32 = 0.4;
const NAPE: (f32, f32) = (1_050., 0.8);
const NAPED: f32 = 0.3;
const SCOOPED: f32 = 0.15;
const CLOSER: f32 = 0.1;
const FARTHER: f32 = 0.24;
const THIN: f32 = 220.;
const NEAR_ROOM: f32 = 0.07;
const FAR_ROOM: f32 = 0.3;
const FRONT_ROOM: f32 = 0.22;
const ECHOES: [(f32, f32); 4] = [
    (0.0041, 0.3),
    (0.0067, -0.28),
    (0.0113, 0.22),
    (0.0173, -0.17),
];
const LAST_ECHO: f32 = ECHOES[ECHOES.len() - 1].0;
const ECHO_FLOOR: f32 = 400.;
const ECHO_CEILING: f32 = 6_500.;
const SPREAD: f32 = 1.6;
const EASING: f32 = 0.11;
const WEIGHT: f32 = 0.12;
const CHAMBER: Room = Room {
    lines: [
        0.0131, 0.0157, 0.0181, 0.0203, 0.0229, 0.0251, 0.0277, 0.0307,
    ],
    diffusers: [0.0023, 0.0037, 0.0053, 0.0079],
    ahead: 0.006,
    decay: 0.5,
    brightness: 3_800.,
    wander: 0.0001,
};

pub(super) struct Circling {
    orbit: Orbit,
    rate: f32,
    turn: f32,
    ears: [Line; 2],
    shadow: Pole,
    behind: Pole,
    face: Filter,
    nape: Filter,
    thin: Pole,
    echoes: Line,
    echo_frames: [usize; ECHOES.len()],
    echo_floor: Pole,
    echo_ceiling: Pole,
    chamber: Tank,
    lag: f32,
    strength: f32,
}

impl Circling {
    pub(super) fn new() -> Self {
        Self {
            orbit: Orbit::new(),
            rate: 48_000.,
            turn: TURN,
            ears: std::array::from_fn(|_| Line::new(LAG)),
            shadow: Pole::default(),
            behind: Pole::default(),
            face: Filter::default(),
            nape: Filter::default(),
            thin: Pole::default(),
            echoes: Line::new(LAST_ECHO),
            echo_frames: [1; ECHOES.len()],
            echo_floor: Pole::default(),
            echo_ceiling: Pole::default(),
            chamber: Tank::new(&CHAMBER),
            lag: 0.,
            strength: 0.,
        }
    }

    #[inline]
    fn echo(&mut self, middle: f32) -> f32 {
        let heard: f32 = self
            .echo_frames
            .iter()
            .zip(ECHOES)
            .map(|(&frames, (_, level))| self.echoes.ago(frames) * level)
            .sum();
        let bass = self.echo_floor.low([middle, heard]);
        self.echoes.push(middle - bass[0]);
        self.echo_ceiling.low([heard - bass[1], 0.])[0]
    }
}

impl Sounding for Circling {
    fn set_rate(&mut self, rate: f32) {
        self.rate = rate;
        self.orbit.tune(1. / f64::from(self.turn), rate);
        for ear in &mut self.ears {
            ear.fit(LAG, rate);
        }
        self.shadow.tune(SHADOW, rate);
        self.behind.tune(BEHIND, rate);
        self.face.tune(FACE.0, FACE.1, rate);
        self.nape.tune(NAPE.0, NAPE.1, rate);
        self.thin.tune(THIN, rate);
        self.echoes.fit(LAST_ECHO, rate);
        self.echo_frames = ECHOES.map(|(delay, _)| (frames(delay, rate) as usize).max(1));
        self.echo_floor.tune(ECHO_FLOOR, rate);
        self.echo_ceiling.tune(ECHO_CEILING, rate);
        self.chamber.set_rate(rate);
        self.lag = frames(LAG, rate);
    }

    fn tune(&mut self, strength: f32) {
        self.strength = strength;
    }

    fn pace(&mut self, turn: f32) {
        self.turn = turn;
        self.orbit.tune(1. / f64::from(turn), self.rate);
    }

    #[inline]
    fn process(&mut self, [left, right]: Frame) -> Frame {
        let (sin, cos) = self.orbit.turn();
        let facing = cos.max(0.);
        let linger = LINGER * (1. - HASTE * facing * facing);
        let side = sin * (1. - linger * (1. - sin * sin)) * DEPTH * self.strength;
        let front = facing * self.strength;
        let ahead = facing * front;
        let back = (-cos).max(0.) * self.strength;

        let middle = (left + right) / 2.;
        let width = (left - right) / 2. * (1. - NARROWING * side * side);
        let placed = [middle + width, middle - width];
        let face = self.face.split(placed).band;
        let nape = self.nape.split(placed).band;
        let dull = self.behind.low(placed);

        let away = [side.max(0.), (-side).max(0.)];
        let bright = FACING * front - AVERTED * back;
        let hollow = NAPED * back - SCOOPED * ahead;
        let turned: Frame = std::array::from_fn(|channel| {
            blend(placed[channel], dull[channel], back * DULLING)
                + face[channel] * bright
                + nape[channel] * hollow
        });
        let spread = self.echo((turned[0] + turned[1]) / 2.) * SPREAD * ahead;
        let spaced = [turned[0] + spread, turned[1] - spread];
        let mut near = [0.; 2];
        for channel in 0..2 {
            let ear = &mut self.ears[channel];
            ear.push(spaced[channel]);
            near[channel] = ear.curved(2. + away[channel] * self.lag);
        }
        let shaded = self.shadow.low(near);
        let (to_right, to_left) = (FRAC_PI_4 * (1. + side)).sin_cos();
        let distance = 1. + CLOSER * front - FARTHER * back - EASING * ahead;
        let level = SQRT_2 * (1. - HEADROOM * self.strength) * distance;
        let heard = [
            blend(near[0], shaded[0], away[0] * SHADE) * to_left * level,
            blend(near[1], shaded[1], away[1] * SHADE) * to_right * level,
        ];

        let bass = self.thin.low(heard);
        let room = self
            .chamber
            .process([heard[0] - bass[0], heard[1] - bass[1]]);
        let wet = NEAR_ROOM * self.strength + FAR_ROOM * back + FRONT_ROOM * ahead;
        let weight = WEIGHT * ahead;
        std::array::from_fn(|ear| heard[ear] + bass[ear] * weight + room[ear] * wet)
    }

    fn reset(&mut self) {
        for ear in &mut self.ears {
            ear.clear();
        }
        self.shadow.reset();
        self.behind.reset();
        self.face.reset();
        self.nape.reset();
        self.thin.reset();
        self.echoes.clear();
        self.echo_floor.reset();
        self.echo_ceiling.reset();
        self.chamber.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{RATES, channel, decibels, noise, only, power, sine, tone};
    use super::super::{Dose, Effect, EffectsStage, EffectsWriter, TURNS};
    use super::*;

    const RATE: u32 = 48_000;
    const FRONT_ALIKE_BEFORE: f32 = 0.998;
    const HEARD_BEFORE: [(f32, [f32; 2], f32); 9] = [
        (60., [-9.59, 2.12], 0.976),
        (90., [-16.10, 0.94], 0.947),
        (120., [-13.04, -2.28], 0.927),
        (150., [-8.89, -4.88], 0.925),
        (180., [-6.56, -6.55], 0.925),
        (210., [-4.86, -8.94], 0.926),
        (240., [-2.27, -13.14], 0.931),
        (270., [0.94, -16.11], 0.948),
        (300., [2.12, -9.60], 0.976),
    ];

    fn standing(degrees: f64, rate: u32) -> Circling {
        let mut circling = Circling::new();
        circling.set_rate(rate as f32);
        circling.tune(1.);
        let rate = rate as f32;
        circling.orbit.tune(f64::from(rate) * degrees / 360., rate);
        circling.orbit.turn();
        circling.orbit.tune(0., rate);
        circling
    }

    fn mono(rate: u32) -> Vec<f32> {
        let mut floor = Filter::default();
        let mut ceiling = Filter::default();
        floor.tune(400., 0.7, rate as f32);
        ceiling.tune(5_000., 0.7, rate as f32);
        noise(rate as usize, 17)
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|pair| ceiling.split(floor.split([pair[0]; 2]).high).low)
            .collect()
    }

    fn music_like(rate: u32) -> Vec<f32> {
        let mut poles = [18., 288., 4_295.].map(|hz| {
            let mut pole = Pole::default();
            pole.tune(hz, rate as f32);
            pole
        });
        noise(rate as usize, 31)
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|pair| {
                let sample = pair[0] * 0.05;
                let [deep, warm, bright] = std::array::from_fn(|at| poles[at].low([sample, 0.])[0]);
                [deep * 42. + warm * 8. + bright * 2.45 + sample * 0.18; 2]
            })
            .collect()
    }

    fn heard_at(degrees: f64, rate: u32, dry: &[f32]) -> Vec<f32> {
        let mut circling = standing(degrees, rate);
        let wet: Vec<f32> = dry
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|frame| circling.process(*frame))
            .collect();
        wet[wet.len() / 8 * 2..].to_vec()
    }

    fn alike(samples: &[f32], rate: u32) -> f32 {
        let (left, right) = (channel(samples, 0), channel(samples, 1));
        let reach = rate as usize / 1_000;
        let both = (power(&left) * power(&right)).sqrt() * left.len() as f32;
        let shared = |early: &[f32], late: &[f32], lag: usize| {
            early[lag..]
                .iter()
                .zip(late)
                .map(|(a, b)| a * b)
                .sum::<f32>()
        };
        (0..reach)
            .step_by((rate / 44_100) as usize)
            .flat_map(|lag| [shared(&left, &right, lag), shared(&right, &left, lag)])
            .fold(f32::MIN, f32::max)
            / both
    }

    fn loudness(samples: &[f32], dry: &[f32]) -> f32 {
        decibels(power(samples) / power(dry))
    }

    #[test]
    fn the_front_never_sounds_alike_in_both_ears() {
        for rate in RATES {
            let alike = alike(&heard_at(0., rate, &mono(rate)), rate);
            assert!(alike < FRONT_ALIKE_BEFORE - 0.25, "{rate} Hz: {alike}");
            assert!(alike > 0.3, "{rate} Hz: {alike}");
        }
    }

    #[test]
    fn the_sides_and_the_back_sound_as_before() {
        let dry = mono(RATE);
        for (degrees, levels, same) in HEARD_BEFORE {
            let wet = heard_at(f64::from(degrees), RATE, &dry);
            let ears = [0, 1].map(|ear| loudness(&channel(&wet, ear), &dry));
            let now = alike(&wet, RATE);
            let (slack, likeness_slack) = match (90. ..=270.).contains(&degrees) {
                true => (0.1, 0.01),
                false => (1., 0.1),
            };
            for (ear, level) in ears.into_iter().zip(levels) {
                assert!((ear - level).abs() < slack, "{degrees}: {ears:?}");
            }
            assert!((now - same).abs() < likeness_slack, "{degrees}: {now}");
        }
    }

    #[test]
    fn the_front_half_holds_its_loudness() {
        for rate in RATES {
            let dry = music_like(rate);
            let levels: Vec<f32> = (-6..=6)
                .map(|step| loudness(&heard_at(f64::from(step) * 15., rate, &dry), &dry))
                .collect();
            let most = levels.iter().copied().fold(f32::MIN, f32::max);
            let least = levels.iter().copied().fold(f32::MAX, f32::min);
            assert!(most - least < 1.8, "{rate} Hz: {levels:?}");
        }
    }

    #[test]
    fn a_voice_in_front_keeps_its_colour_and_survives_in_mono() {
        let mut click = vec![0.; RATE as usize * 2];
        click[..2].fill(1.);
        let mut circling = standing(0., RATE);
        let ring: Vec<f32> = click
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|frame| circling.process(*frame))
            .collect();
        let sides = [channel(&ring, 0), channel(&ring, 1)];
        let sum: Vec<f32> = ring
            .as_chunks::<2>()
            .0
            .iter()
            .map(|[left, right]| (left + right) / 2.)
            .collect();
        let gain = |samples: &[f32], hz: f32| {
            let size = samples.len() as f32 / 2.;
            (tone(samples, RATE, hz) * size).powi(2)
        };
        for band in 0..14 {
            let centre = 200. * 2f32.powf(band as f32 / 3.);
            let steps = (-8..=8).map(|step| centre * 2f32.powf(step as f32 / 48.));
            let (mut both, mut mono) = (0., 0.);
            for hz in steps {
                both += (gain(&sides[0], hz) + gain(&sides[1], hz)) / 34.;
                mono += gain(&sum, hz) / 17.;
            }
            let (both, mono) = (decibels(both), decibels(mono));
            assert!((-3. ..3.).contains(&both), "{centre} Hz: {both}");
            assert!((-3. ..3.).contains(&mono), "{centre} Hz in mono: {mono}");
        }
    }

    #[test]
    fn the_bass_stays_in_the_middle_in_front() {
        for hz in [45., 80., 120.] {
            let dry = sine(RATE, hz, 0.25, 1.);
            let wet = heard_at(0., RATE, &dry);
            let lean = decibels(power(&channel(&wet, 1)) / power(&channel(&wet, 0)));
            let level = loudness(&wet, &dry);
            assert!(lean.abs() < 0.8, "{hz} Hz leans {lean}");
            assert!(level > -1.8, "{hz} Hz: {level}");
        }
    }

    #[test]
    fn loud_music_stays_bounded_all_the_way_round() {
        for rate in RATES {
            let loud: Vec<f32> = noise(rate as usize / 4, 23)
                .into_iter()
                .map(f32::signum)
                .chain(sine(rate, 3_400., 1., 0.25))
                .collect();
            for step in 0..12 {
                let wet = heard_at(f64::from(step) * 30., rate, &loud);
                let most = wet.iter().fold(0f32, |most, sample| most.max(sample.abs()));
                assert!(most.is_finite() && most < 4., "{rate} Hz: {most}");
            }
        }
    }

    #[test]
    fn dragging_the_tempo_and_the_strength_in_front_never_clicks() {
        let dry = sine(RATE, 440., 0.5, 2.);
        let steepest = |samples: &[f32]| {
            samples
                .windows(5)
                .map(|at| (at[4] - 2. * at[2] + at[0]).abs())
                .fold(0f32, f32::max)
        };
        let render = |dragged: bool| {
            let mut writer = EffectsWriter::new(only(Effect::Circling, 1.));
            writer.set_turn(*TURNS.end());
            let mut stage = EffectsStage::new(writer.reader());
            stage.set_format(RATE, 2);
            let mut wet = Vec::with_capacity(dry.len());
            for (at, frame) in dry.as_chunks::<2>().0.iter().enumerate() {
                if dragged && at % 480 == 0 {
                    let share = (at / 480 % 10) as f32 / 9.;
                    writer.set_turn(blend(*TURNS.start(), *TURNS.end(), share));
                    writer.set(Effect::Circling, Dose::new(true, share));
                }
                stage.begin();
                wet.extend([stage.process(0, frame[0]), stage.process(1, frame[1])]);
            }
            wet
        };
        let (steady, dragged) = (
            steepest(&render(false)[9_600..]),
            steepest(&render(true)[9_600..]),
        );
        assert!(dragged < steady * 1.5, "stepped {dragged} over {steady}");
    }
}
