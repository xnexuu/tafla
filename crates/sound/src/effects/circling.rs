use std::f32::consts::{FRAC_PI_4, SQRT_2};

use super::parts::{Frame, Line, Orbit, Pole, Sounding, blend, frames};

const TURN: f64 = 8.;
const DEPTH: f32 = 0.75;
const NARROWING: f32 = 0.7;
const LAG: f32 = 0.0006;
const SHADOW: f32 = 1_800.;
const SHADE: f32 = 0.8;
const BEHIND: f32 = 4_000.;
const DULLING: f32 = 0.45;
const HEADROOM: f32 = 0.2;

pub(super) struct Circling {
    orbit: Orbit,
    ears: [Line; 2],
    shadow: Pole,
    behind: Pole,
    lag: f32,
    strength: f32,
}

impl Circling {
    pub(super) fn new() -> Self {
        Self {
            orbit: Orbit::new(),
            ears: std::array::from_fn(|_| Line::new(LAG)),
            shadow: Pole::default(),
            behind: Pole::default(),
            lag: 0.,
            strength: 0.,
        }
    }
}

impl Sounding for Circling {
    fn set_rate(&mut self, rate: f32) {
        self.orbit.tune(1. / TURN, rate);
        for ear in &mut self.ears {
            ear.fit(LAG, rate);
        }
        self.shadow.tune(SHADOW, rate);
        self.behind.tune(BEHIND, rate);
        self.lag = frames(LAG, rate);
    }

    fn tune(&mut self, strength: f32) {
        self.strength = strength;
    }

    #[inline]
    fn process(&mut self, [left, right]: Frame) -> Frame {
        let (sin, cos) = self.orbit.turn();
        let side = sin * DEPTH * self.strength;
        let back = (1. - cos) / 2. * DULLING * self.strength;

        let middle = (left + right) / 2.;
        let width = (left - right) / 2. * (1. - NARROWING * side * side);
        let placed = [middle + width, middle - width];
        let dull = self.behind.low(placed);

        let away = [side.max(0.), (-side).max(0.)];
        let mut near = [0.; 2];
        for channel in 0..2 {
            let ear = &mut self.ears[channel];
            ear.push(blend(placed[channel], dull[channel], back));
            near[channel] = ear.curved(2. + away[channel] * self.lag);
        }
        let shaded = self.shadow.low(near);
        let (to_right, to_left) = (FRAC_PI_4 * (1. + side)).sin_cos();
        let level = SQRT_2 * (1. - HEADROOM * self.strength);
        [
            blend(near[0], shaded[0], away[0] * SHADE) * to_left * level,
            blend(near[1], shaded[1], away[1] * SHADE) * to_right * level,
        ]
    }

    fn reset(&mut self) {
        for ear in &mut self.ears {
            ear.clear();
        }
        self.shadow.reset();
        self.behind.reset();
    }
}
