use super::parts::{Frame, Pole, Sounding, blend, calm, settling};
use super::tank::{Room, Tank};

const HALL: Room = Room {
    lines: [
        0.0297, 0.0353, 0.0411, 0.0467, 0.0531, 0.0593, 0.0671, 0.0743,
    ],
    diffusers: [0.0061, 0.0107, 0.0173, 0.0271],
    ahead: 0.012,
    decay: 2.4,
    brightness: 4_200.,
    wander: 0.00032,
};
const BASS: f32 = 260.;
const WET: f32 = 0.85;
const YIELD: f32 = 0.12;
const HIDE: f32 = 0.55;
const LOUD: f32 = 0.25;
const RISE: f32 = 0.012;
const FALL: f32 = 0.28;

pub(super) struct Reverb {
    tank: Tank,
    bass: [Pole; 2],
    dry: f32,
    wet: f32,
    rise: f32,
    fall: f32,
    presence: f32,
}

impl Reverb {
    pub(super) fn new() -> Self {
        Self {
            tank: Tank::new(&HALL),
            bass: [Pole::default(), Pole::default()],
            dry: 1.,
            wet: 0.,
            rise: 1.,
            fall: 1.,
            presence: 0.,
        }
    }

    #[inline]
    fn without_bass(&mut self, frame: Frame) -> Frame {
        self.bass.iter_mut().fold(frame, |frame, pole| {
            let low = pole.low(frame);
            [frame[0] - low[0], frame[1] - low[1]]
        })
    }

    #[inline]
    fn room_left(&mut self, frame: Frame) -> f32 {
        let size = frame[0].abs().max(frame[1].abs());
        let pull = match size > self.presence {
            true => self.rise,
            false => self.fall,
        };
        self.presence = calm(blend(self.presence, size, pull));
        1. - HIDE * (self.presence / (self.presence + LOUD))
    }
}

impl Sounding for Reverb {
    fn set_rate(&mut self, rate: f32) {
        self.tank.set_rate(rate);
        for pole in &mut self.bass {
            pole.tune(BASS, rate);
        }
        self.rise = settling(RISE, rate);
        self.fall = settling(FALL, rate);
    }

    fn tune(&mut self, strength: f32) {
        self.dry = 1. - YIELD * strength;
        self.wet = WET * strength * strength.sqrt();
    }

    #[inline]
    fn process(&mut self, frame: Frame) -> Frame {
        let sent = self.without_bass(frame);
        let wet = self.wet * self.room_left(sent);
        let hall = self.tank.process(sent);
        [
            frame[0] * self.dry + hall[0] * wet,
            frame[1] * self.dry + hall[1] * wet,
        ]
    }

    fn reset(&mut self) {
        self.tank.reset();
        for pole in &mut self.bass {
            pole.reset();
        }
        self.presence = 0.;
    }
}
