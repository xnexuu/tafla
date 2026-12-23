use std::f32::consts::PI;

pub(super) type Frame = [f32; 2];

pub(super) const MAX_RATE: f32 = 192_000.;
const TINY: f32 = 1e-15;
const HUGE: f32 = 1e6;
const HIGHEST: f32 = 0.45;

pub(super) trait Sounding: Send {
    fn set_rate(&mut self, rate: f32);
    fn tune(&mut self, strength: f32);
    fn pace(&mut self, _turn: f32) {}
    fn lead(&self) -> u32 {
        0
    }
    fn process(&mut self, frame: Frame) -> Frame;
    fn reset(&mut self);
}

#[inline]
pub(super) fn calm(x: f32) -> f32 {
    let size = x.abs();
    match size > TINY && size < HUGE {
        true => x,
        false => 0.,
    }
}

#[inline]
pub(super) fn blend(from: f32, to: f32, share: f32) -> f32 {
    from + (to - from) * share
}

pub(super) fn swept(from: f32, to: f32, share: f32) -> f32 {
    from * (to / from).powf(share)
}

pub(super) fn eased(share: f32) -> f32 {
    let share = share.clamp(0., 1.);
    share * share * (3. - 2. * share)
}

pub(super) fn frames(seconds: f32, rate: f32) -> f32 {
    seconds * rate.min(MAX_RATE)
}

pub(super) fn settling(seconds: f32, rate: f32) -> f32 {
    1. - (-1. / (seconds * rate)).exp()
}

pub(super) struct Glide {
    value: f32,
    target: f32,
    step: f32,
    left: u32,
}

impl Glide {
    pub(super) fn at(value: f32) -> Self {
        Self {
            value,
            target: value,
            step: 0.,
            left: 0,
        }
    }

    pub(super) fn value(&self) -> f32 {
        self.value
    }

    pub(super) fn aim(&mut self, target: f32, steps: u32) {
        if target != self.target {
            self.target = target;
            self.left = steps.max(1);
            self.step = (target - self.value) / self.left as f32;
        }
    }

    pub(super) fn rests_at(&self, value: f32) -> bool {
        self.left == 0 && self.value == value
    }

    pub(super) fn advance(&mut self) -> bool {
        if self.left == 0 {
            return false;
        }
        self.left -= 1;
        self.value = match self.left {
            0 => self.target,
            _ => self.value + self.step,
        };
        true
    }
}

pub(super) struct Line {
    samples: Box<[f32]>,
    mask: usize,
    next: usize,
}

impl Line {
    const SPARE: usize = 8;

    pub(super) fn new(longest: f32) -> Self {
        let size = Self::size(longest, MAX_RATE);
        Self {
            samples: vec![0.; size].into_boxed_slice(),
            mask: size - 1,
            next: 0,
        }
    }

    fn size(longest: f32, rate: f32) -> usize {
        (frames(longest, rate).ceil() as usize + Self::SPARE).next_power_of_two()
    }

    pub(super) fn fit(&mut self, longest: f32, rate: f32) {
        self.mask = Self::size(longest, rate).min(self.samples.len()) - 1;
        self.next = 0;
    }

    pub(super) fn clear(&mut self) {
        self.samples[..=self.mask].fill(0.);
    }

    #[inline]
    pub(super) fn push(&mut self, sample: f32) {
        self.samples[self.next & self.mask] = calm(sample);
        self.next = self.next.wrapping_add(1);
    }

    #[inline]
    pub(super) fn ago(&self, frames: usize) -> f32 {
        self.samples[self.next.wrapping_sub(frames) & self.mask]
    }

    #[inline]
    fn place(&self, frames: f32) -> (usize, f32) {
        let frames = frames.clamp(2., (self.mask - 3) as f32);
        let whole = frames as usize;
        (whole, frames - whole as f32)
    }

    #[inline]
    pub(super) fn between(&self, frames: f32) -> f32 {
        let (whole, part) = self.place(frames);
        blend(self.ago(whole), self.ago(whole + 1), part)
    }

    #[inline]
    pub(super) fn curved(&self, frames: f32) -> f32 {
        let (whole, part) = self.place(frames);
        let before = self.ago(whole - 1);
        let here = self.ago(whole);
        let after = self.ago(whole + 1);
        let last = self.ago(whole + 2);
        let a = 0.5 * (last - before) + 1.5 * (here - after);
        let b = before - 2.5 * here + 2. * after - 0.5 * last;
        let c = 0.5 * (after - before);
        ((a * part + b) * part + c) * part + here
    }
}

#[derive(Default)]
pub(super) struct Pole {
    pull: f32,
    held: Frame,
}

impl Pole {
    pub(super) fn tune(&mut self, frequency: f32, rate: f32) {
        self.pull = 1. - (-2. * PI * frequency.min(rate * HIGHEST) / rate).exp();
    }

    #[inline]
    pub(super) fn low(&mut self, frame: Frame) -> Frame {
        for (held, sample) in self.held.iter_mut().zip(frame) {
            *held = calm(*held + (sample - *held) * self.pull);
        }
        self.held
    }

    pub(super) fn reset(&mut self) {
        self.held = [0.; 2];
    }
}

#[derive(Default)]
pub(super) struct Allpass {
    pull: f32,
    held: f32,
}

impl Allpass {
    pub(super) fn tune(&mut self, frequency: f32, rate: f32) {
        let g = (PI * frequency.min(rate * HIGHEST) / rate).tan();
        self.pull = g / (1. + g);
    }

    #[inline]
    pub(super) fn process(&mut self, sample: f32) -> f32 {
        let moved = (sample - self.held) * self.pull;
        let low = self.held + moved;
        self.held = calm(low + moved);
        2. * low - sample
    }

    pub(super) fn reset(&mut self) {
        self.held = 0.;
    }
}

#[derive(Default)]
pub(super) struct Filter {
    damping: f32,
    a1: f32,
    a2: f32,
    a3: f32,
    held: [Frame; 2],
}

pub(super) struct Split {
    pub low: Frame,
    pub band: Frame,
    pub high: Frame,
}

impl Filter {
    pub(super) fn tune(&mut self, frequency: f32, q: f32, rate: f32) {
        let g = (PI * frequency.min(rate * HIGHEST) / rate).tan();
        self.damping = 1. / q;
        self.a1 = 1. / (1. + g * (g + self.damping));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }

    #[inline]
    pub(super) fn split(&mut self, frame: Frame) -> Split {
        let mut split = Split {
            low: [0.; 2],
            band: [0.; 2],
            high: [0.; 2],
        };
        for (channel, sample) in frame.into_iter().enumerate() {
            let [first, second] = self.held[channel];
            let rest = sample - second;
            let band = self.a1 * first + self.a2 * rest;
            let low = second + self.a2 * first + self.a3 * rest;
            self.held[channel] = [calm(2. * band - first), calm(2. * low - second)];
            split.low[channel] = low;
            split.band[channel] = band * self.damping;
            split.high[channel] = sample - band * self.damping - low;
        }
        split
    }

    pub(super) fn reset(&mut self) {
        self.held = [[0.; 2]; 2];
    }
}

impl Split {
    #[inline]
    pub(super) fn low_shelf(&self, amount: f32) -> Frame {
        self.shelf(self.low, amount)
    }

    #[inline]
    pub(super) fn high_shelf(&self, amount: f32) -> Frame {
        self.shelf(self.high, amount)
    }

    #[inline]
    fn shelf(&self, end: Frame, amount: f32) -> Frame {
        let bend = amount.sqrt() - 1.;
        std::array::from_fn(|at| end[at] * (amount - 1.) + self.band[at] * bend)
    }
}

const ROOT: (f32, f32) = (38., 115.);
const OVERTONE: (f32, f32) = (80., 300.);
const PLAIN: f32 = 0.707;

#[derive(Default)]
pub(super) struct Overtones {
    floor: Filter,
    ceiling: Filter,
    lift: [Filter; 2],
    smooth: Filter,
}

impl Overtones {
    pub(super) fn tune(&mut self, rate: f32) {
        self.floor.tune(ROOT.0, PLAIN, rate);
        self.ceiling.tune(ROOT.1, PLAIN, rate);
        for lift in &mut self.lift {
            lift.tune(OVERTONE.0, PLAIN, rate);
        }
        self.smooth.tune(OVERTONE.1, PLAIN, rate);
    }

    #[inline]
    pub(super) fn of(&mut self, middle: f32) -> f32 {
        let root = self.floor.split([middle, 0.]).high;
        let root = self.ceiling.split(root).low;
        let mut made = [root[0].abs(), 0.];
        for lift in &mut self.lift {
            made = lift.split(made).high;
        }
        self.smooth.split(made).low[0]
    }

    pub(super) fn reset(&mut self) {
        self.floor.reset();
        self.ceiling.reset();
        self.lift.iter_mut().for_each(Filter::reset);
        self.smooth.reset();
    }
}

pub(super) struct Orbit {
    sin: f64,
    cos: f64,
    turn_sin: f64,
    turn_cos: f64,
}

impl Orbit {
    pub(super) fn new() -> Self {
        Self {
            sin: 0.,
            cos: 1.,
            turn_sin: 0.,
            turn_cos: 1.,
        }
    }

    pub(super) fn tune(&mut self, frequency: f64, rate: f32) {
        let angle = std::f64::consts::TAU * frequency / f64::from(rate);
        (self.turn_sin, self.turn_cos) = angle.sin_cos();
    }

    #[inline]
    pub(super) fn turn(&mut self) -> (f32, f32) {
        let sin = self.sin * self.turn_cos + self.cos * self.turn_sin;
        let cos = self.cos * self.turn_cos - self.sin * self.turn_sin;
        let level = 1.5 - 0.5 * (sin * sin + cos * cos);
        self.sin = sin * level;
        self.cos = cos * level;
        (self.sin as f32, self.cos as f32)
    }
}

pub(super) struct Noise(u32);

impl Noise {
    pub(super) fn new(seed: u32) -> Self {
        Self(seed.max(1))
    }

    #[inline]
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    #[inline]
    pub(super) fn share(&mut self) -> f32 {
        (self.next() >> 8) as f32 / (1 << 24) as f32
    }

    #[inline]
    pub(super) fn signed(&mut self) -> f32 {
        self.share() * 2. - 1.
    }
}
