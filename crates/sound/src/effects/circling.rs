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
const BEHIND: f32 = 2_600.;
const DULLING: f32 = 0.72;
const FACE: (f32, f32) = (3_400., 0.7);
const FACING: f32 = 0.42;
const AVERTED: f32 = 0.4;
const NAPE: (f32, f32) = (1_050., 0.8);
const NAPED: f32 = 0.3;
const CLOSER: f32 = 0.1;
const FARTHER: f32 = 0.24;
const THIN: f32 = 220.;
const NEAR_ROOM: f32 = 0.07;
const FAR_ROOM: f32 = 0.3;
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
            chamber: Tank::new(&CHAMBER),
            lag: 0.,
            strength: 0.,
        }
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
        let side = sin * (1. - LINGER * (1. - sin * sin)) * DEPTH * self.strength;
        let front = cos.max(0.) * self.strength;
        let back = (-cos).max(0.) * self.strength;

        let middle = (left + right) / 2.;
        let width = (left - right) / 2. * (1. - NARROWING * side * side);
        let placed = [middle + width, middle - width];
        let face = self.face.split(placed).band;
        let nape = self.nape.split(placed).band;
        let dull = self.behind.low(placed);

        let away = [side.max(0.), (-side).max(0.)];
        let bright = FACING * front - AVERTED * back;
        let mut near = [0.; 2];
        for channel in 0..2 {
            let turned = blend(placed[channel], dull[channel], back * DULLING)
                + face[channel] * bright
                + nape[channel] * NAPED * back;
            let ear = &mut self.ears[channel];
            ear.push(turned);
            near[channel] = ear.curved(2. + away[channel] * self.lag);
        }
        let shaded = self.shadow.low(near);
        let (to_right, to_left) = (FRAC_PI_4 * (1. + side)).sin_cos();
        let distance = 1. + CLOSER * front - FARTHER * back;
        let level = SQRT_2 * (1. - HEADROOM * self.strength) * distance;
        let heard = [
            blend(near[0], shaded[0], away[0] * SHADE) * to_left * level,
            blend(near[1], shaded[1], away[1] * SHADE) * to_right * level,
        ];

        let bass = self.thin.low(heard);
        let room = self
            .chamber
            .process([heard[0] - bass[0], heard[1] - bass[1]]);
        let wet = NEAR_ROOM * self.strength + FAR_ROOM * back;
        [heard[0] + room[0] * wet, heard[1] + room[1] * wet]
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
        self.chamber.reset();
    }
}
