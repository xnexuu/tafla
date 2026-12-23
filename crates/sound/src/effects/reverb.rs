use super::parts::{Frame, Pole, Sounding};
use super::tank::{Room, Tank};

const HALL: Room = Room {
    lines: [
        0.0437, 0.0523, 0.0599, 0.0671, 0.0749, 0.0833, 0.0929, 0.1037,
    ],
    diffusers: [0.0047, 0.0083, 0.0127, 0.0191],
    ahead: 0.022,
    decay: 2.8,
    brightness: 5_200.,
    wander: 0.00018,
};
const MUD: f32 = 140.;
const WET: f32 = 0.95;
const YIELD: f32 = 0.5;

pub(super) struct Reverb {
    tank: Tank,
    mud: Pole,
    dry: f32,
    wet: f32,
}

impl Reverb {
    pub(super) fn new() -> Self {
        Self {
            tank: Tank::new(&HALL),
            mud: Pole::default(),
            dry: 1.,
            wet: 0.,
        }
    }
}

impl Sounding for Reverb {
    fn set_rate(&mut self, rate: f32) {
        self.tank.set_rate(rate);
        self.mud.tune(MUD, rate);
    }

    fn tune(&mut self, strength: f32) {
        self.dry = 1. - YIELD * strength;
        self.wet = WET * strength;
    }

    #[inline]
    fn process(&mut self, frame: Frame) -> Frame {
        let mud = self.mud.low(frame);
        let hall = self.tank.process([frame[0] - mud[0], frame[1] - mud[1]]);
        [
            frame[0] * self.dry + hall[0] * self.wet,
            frame[1] * self.dry + hall[1] * self.wet,
        ]
    }

    fn reset(&mut self) {
        self.tank.reset();
        self.mud.reset();
    }
}
