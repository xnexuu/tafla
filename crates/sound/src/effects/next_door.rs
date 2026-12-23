use super::parts::{Filter, Frame, Sounding, swept};
use super::tank::{Room, Tank};

const CORRIDOR: Room = Room {
    lines: [
        0.0113, 0.0137, 0.0163, 0.0189, 0.0211, 0.0239, 0.0263, 0.0293,
    ],
    diffusers: [0.0019, 0.0031, 0.0043, 0.0067],
    ahead: 0.004,
    decay: 0.55,
    brightness: 2_500.,
    wander: 0.0001,
};
const OPEN: f32 = 12_000.;
const SHUT: f32 = 150.;
const SOONER: f32 = 0.6;
const FIRST_Q: f32 = 0.541;
const SECOND_Q: f32 = 1.307;
const RING: f32 = 0.5;
const BOOM: f32 = 72.;
const BOOM_Q: f32 = 0.9;
const BOOMING: f32 = 0.45;
const NARROWING: f32 = 0.8;
const ECHO: f32 = 0.3;

pub(super) struct NextDoor {
    rate: f32,
    corridor: Tank,
    boom: Filter,
    wall: [Filter; 2],
    width: f32,
    echo: f32,
    booming: f32,
}

impl NextDoor {
    pub(super) fn new() -> Self {
        Self {
            rate: 48_000.,
            corridor: Tank::new(&CORRIDOR),
            boom: Filter::default(),
            wall: Default::default(),
            width: 1.,
            echo: 0.,
            booming: 0.,
        }
    }
}

impl Sounding for NextDoor {
    fn set_rate(&mut self, rate: f32) {
        self.rate = rate;
        self.corridor.set_rate(rate);
        self.boom.tune(BOOM, BOOM_Q, rate);
    }

    fn tune(&mut self, strength: f32) {
        let cutoff = swept(OPEN, SHUT, strength.powf(SOONER));
        self.wall[0].tune(cutoff, FIRST_Q, self.rate);
        self.wall[1].tune(cutoff, SECOND_Q + RING * strength, self.rate);
        self.width = 1. - NARROWING * strength;
        self.echo = ECHO * strength;
        self.booming = BOOMING * strength;
    }

    #[inline]
    fn process(&mut self, [left, right]: Frame) -> Frame {
        let middle = (left + right) / 2.;
        let side = (left - right) / 2. * self.width;
        let inside = [middle + side, middle - side];
        let corridor = self.corridor.process(inside);
        let sound = [
            inside[0] + corridor[0] * self.echo,
            inside[1] + corridor[1] * self.echo,
        ];
        let boom = self.boom.split(sound).band;
        let full = [
            sound[0] + boom[0] * self.booming,
            sound[1] + boom[1] * self.booming,
        ];
        let half = self.wall[0].split(full).low;
        self.wall[1].split(half).low
    }

    fn reset(&mut self) {
        self.corridor.reset();
        self.boom.reset();
        for filter in &mut self.wall {
            filter.reset();
        }
    }
}
