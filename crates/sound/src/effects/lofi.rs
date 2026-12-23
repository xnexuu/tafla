use super::parts::{
    Filter, Frame, Line, Noise, Orbit, Pole, Sounding, blend, calm, frames, settling, swept,
};

const REACH: f32 = 0.006;
const REST: f32 = 0.0025;
const WOW: (f64, f32) = (0.55, 0.0009);
const DRIFT: (f64, f32) = (0.21, 0.0007);
const FLUTTER: (f64, f32) = (6.3, 0.00005);
const TOP: (f32, f32) = (17_000., 3_800.);
const BOTTOM: (f32, f32) = (18., 110.);
const TOP_Q: [f32; 2] = [0.541, 1.307];
const BOTTOM_Q: f32 = 0.707;
const WARMTH: (f32, f32) = (260., 0.35);
const DRIVE: (f32, f32) = (0.25, 1.9);
const LEAN: f32 = 0.12;
const MAKEUP: f32 = 0.15;
const NARROWING: f32 = 0.3;
const AUDIBLE: f32 = 3e-4;
const LINGER: f32 = 0.15;
const OPENING: f32 = 0.05;
const MEMORY: f32 = 1.2;
const CLOSED: f32 = 1e-3;
const HISS: f32 = 0.0009;
const HISS_BAND: (f32, f32) = (600., 7_000.);
const POPS: f32 = 5.;
const POP: f32 = 0.06;
const POP_LENGTH: f32 = 0.0004;
const NOISE_RATE: f32 = 48_000.;
const SEED: u32 = 0x9e37_79b9;

pub(super) struct LoFi {
    rate: f32,
    strength: f32,
    tape: [Line; 2],
    rest: f32,
    sways: [(Orbit, f32); 3],
    top: [Filter; 2],
    bottom: Filter,
    warmth: Pole,
    drive: f32,
    record: Record,
}

struct Record {
    noise: Noise,
    loudest: f32,
    level: f32,
    forget: f32,
    fall: f32,
    gate: f32,
    opening: f32,
    chance: f32,
    pops: Frame,
    fading: f32,
    lift: f32,
    rumble: Pole,
    air: Pole,
}

impl LoFi {
    pub(super) fn new() -> Self {
        Self {
            rate: 48_000.,
            strength: 0.,
            tape: std::array::from_fn(|_| Line::new(REACH)),
            rest: 0.,
            sways: std::array::from_fn(|_| (Orbit::new(), 0.)),
            top: Default::default(),
            bottom: Filter::default(),
            warmth: Pole::default(),
            drive: DRIVE.0,
            record: Record {
                noise: Noise::new(SEED),
                loudest: 0.,
                level: 0.,
                forget: 0.,
                fall: 0.,
                gate: 0.,
                opening: 0.,
                chance: 0.,
                pops: [0.; 2],
                fading: 0.,
                lift: 1.,
                rumble: Pole::default(),
                air: Pole::default(),
            },
        }
    }
}

impl Sounding for LoFi {
    fn set_rate(&mut self, rate: f32) {
        self.rate = rate;
        self.rest = frames(REST, rate);
        for line in &mut self.tape {
            line.fit(REACH, rate);
        }
        for ((orbit, depth), (frequency, sway)) in self.sways.iter_mut().zip([WOW, DRIFT, FLUTTER])
        {
            orbit.tune(frequency, rate);
            *depth = frames(sway, rate);
        }
        self.warmth.tune(WARMTH.0, rate);
        self.record.set_rate(rate);
    }

    fn tune(&mut self, strength: f32) {
        self.strength = strength;
        let top = swept(TOP.0, TOP.1, strength);
        for (filter, q) in self.top.iter_mut().zip(TOP_Q) {
            filter.tune(top, q, self.rate);
        }
        self.bottom
            .tune(swept(BOTTOM.0, BOTTOM.1, strength), BOTTOM_Q, self.rate);
        self.drive = blend(DRIVE.0, DRIVE.1, strength);
    }

    #[inline]
    fn process(&mut self, frame: Frame) -> Frame {
        let sway: f32 = self
            .sways
            .iter_mut()
            .map(|(orbit, depth)| orbit.turn().0 * *depth)
            .sum();
        let delay = self.rest + sway * self.strength;
        let played: Frame = std::array::from_fn(|channel| {
            let line = &mut self.tape[channel];
            line.push(frame[channel]);
            line.curved(delay)
        });

        let half = self.top[0].split(played).low;
        let banded = self.top[1].split(half).low;
        let warmth = self.warmth.low(banded);
        let pressed: Frame = std::array::from_fn(|channel| {
            let warm = banded[channel] + warmth[channel] * WARMTH.1 * self.strength;
            pressed(warm, self.drive, LEAN * self.strength)
        });
        let [left, right] = self.bottom.split(pressed).high;

        let middle = (left + right) / 2.;
        let side = (left - right) / 2. * (1. - NARROWING * self.strength);
        let level = 1. + MAKEUP * self.strength;
        let surface = self.record.surface(frame);
        [
            (middle + side) * level + surface[0] * self.strength,
            (middle - side) * level + surface[1] * self.strength,
        ]
    }

    fn reset(&mut self) {
        for line in &mut self.tape {
            line.clear();
        }
        for filter in &mut self.top {
            filter.reset();
        }
        self.bottom.reset();
        self.warmth.reset();
        self.record.reset();
    }
}

impl Record {
    fn set_rate(&mut self, rate: f32) {
        self.fall = 1. - settling(LINGER, rate);
        self.forget = settling(MEMORY, rate);
        self.opening = settling(OPENING, rate);
        self.chance = POPS / rate;
        self.fading = 1. - settling(POP_LENGTH, rate);
        self.lift = (rate / NOISE_RATE).sqrt();
        self.rumble.tune(HISS_BAND.0, rate);
        self.air.tune(HISS_BAND.1, rate);
    }

    #[inline]
    fn surface(&mut self, [left, right]: Frame) -> Frame {
        self.loudest = calm(left.abs().max(right.abs()).max(self.loudest * self.fall));
        self.level = calm(self.level + (self.loudest.min(1.) - self.level) * self.forget);
        let playing = self.loudest > AUDIBLE;
        self.gate += (f32::from(u8::from(playing)) - self.gate) * self.opening;
        if !playing && self.gate < CLOSED {
            self.gate = 0.;
            self.level = 0.;
            return [0.; 2];
        }
        if self.noise.share() < self.chance {
            let size = POP * self.noise.share().powi(4);
            let place = self.noise.share();
            self.pops = [size * (1. - place), size * place];
        }
        let grain: Frame = std::array::from_fn(|channel| {
            let loud = HISS + self.pops[channel];
            self.pops[channel] = calm(self.pops[channel] * self.fading);
            self.noise.signed() * loud * self.lift
        });
        let air = self.air.low(grain);
        let rumble = self.rumble.low(air);
        [
            (air[0] - rumble[0]) * self.gate * self.level,
            (air[1] - rumble[1]) * self.gate * self.level,
        ]
    }

    fn reset(&mut self) {
        self.loudest = 0.;
        self.level = 0.;
        self.gate = 0.;
        self.pops = [0.; 2];
        self.rumble.reset();
        self.air.reset();
    }
}

#[inline]
fn pressed(sample: f32, drive: f32, lean: f32) -> f32 {
    (soft(sample * drive + lean) - soft(lean)) / drive
}

#[inline]
fn soft(sample: f32) -> f32 {
    let sample = sample.clamp(-3., 3.);
    let square = sample * sample;
    sample * (27. + square) / (27. + 9. * square)
}
