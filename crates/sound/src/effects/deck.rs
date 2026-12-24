use std::f64::consts::PI;

use super::parts::{Filter, Frame, Glide, MAX_RATE, Pole, blend, calm, eased, settling};
use super::shared::{Effects, Grip, Touch};
use crate::equalizer::MAX_CHANNELS;

const HISTORY: f64 = 10.;
const SLACK: f64 = 0.3;
const LEAST_RATE: f32 = 8_000.;
const HALF: usize = 4;
const FINENESS: usize = 512;
const FASTEST: f64 = 3.;
const OPEN: f64 = 18_000.;
const DARKER: f64 = 2.5;
const SHADING: u32 = 16;
const CLEARING: f64 = 0.015;
const WIDER: f64 = 1.25;
const WIDEST: f64 = 1. + WIDER * (FASTEST - 1.);
const REACH: usize = HALF * WIDEST.ceil() as usize + 2;
const LIFT: f64 = 0.6;
const LIFTED_FROM: f64 = 0.06;
const HASTIEST: f64 = 6.5;
const FOLLOWING: f64 = 0.02;
const FOLLOWING_SLOWLY: f64 = 0.06;
const UNHURRIED: f64 = 1.6;
const RESTING: f64 = 0.035;
const LONGEST_REST: f64 = 0.09;
const STOPPING: f64 = 0.01;
const SHORTEST_STEP: f64 = 0.002;
const LONGEST_STEP: f64 = 0.05;
const BRAKING: f64 = 0.045;
const SPIN_UP: f64 = 0.28;
const TAKING: f64 = 0.006;
const JOINING: f64 = 0.02;
const LEAVING: f64 = 0.01;
const QUIETING: f32 = 0.012;
const WIDENING: f32 = 0.001;
const KNEE: f64 = 0.1;
const UNHEARD: f32 = 40.;
const EVEN: f32 = 0.707;
const LONGEST_QUIET: f64 = 0.05;
const STILL: f64 = 1e-6;

pub(crate) struct DeckStage {
    reader: Effects,
    seen: u64,
    width: usize,
    rate: f64,
    ring: Ring,
    kernel: Kernel,
    motion: Motion,
    hand: Hand,
    lag: f64,
    speed: f64,
    coast: f64,
    braking: f64,
    gain: f32,
    quieting: f32,
    stretch: f32,
    widening: f32,
    shade: [Pole; 2],
    shading: u32,
    pace: f64,
    clearing: f64,
    floor: Filter,
    share: Glide,
    wet: Frame,
    fresh: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Motion {
    Idle,
    Held,
    Spinning { from: f64, done: f64 },
    Joining,
    Leaving,
}

impl DeckStage {
    pub(crate) fn new(reader: Effects, rate: u32) -> Self {
        Self {
            seen: reader.deck(),
            reader,
            width: 0,
            rate: 48_000.,
            ring: Ring::new(rate as f32),
            kernel: Kernel::new(),
            motion: Motion::Idle,
            hand: Hand::at(0., 48_000.),
            lag: REACH as f64,
            speed: 1.,
            coast: 0.,
            braking: 0.,
            gain: 0.,
            quieting: 1.,
            stretch: 1.,
            widening: 1.,
            shade: Default::default(),
            shading: 0,
            pace: 1.,
            clearing: 1.,
            floor: Filter::default(),
            share: Glide::at(0.),
            wet: [0.; 2],
            fresh: false,
        }
    }

    pub(crate) fn set_format(&mut self, rate: u32, channels: u16) {
        self.width = match usize::from(channels) {
            channels @ 1..=MAX_CHANNELS => channels.min(2),
            _ => 0,
        };
        let rate = rate.max(1);
        self.rate = f64::from(rate);
        self.braking = (-1. / (BRAKING * self.rate)).exp();
        self.quieting = settling(QUIETING, rate as f32);
        self.widening = settling(WIDENING, rate as f32);
        self.floor.tune(UNHEARD, EVEN, rate as f32);
        self.clearing = 1. - (-f64::from(SHADING) / (CLEARING * self.rate)).exp();
        self.reset();
    }

    pub(crate) fn reset(&mut self) {
        self.ring.restart(self.rate);
        self.seen = self.reader.deck();
        let touch = Touch::read(self.seen);
        let held = touch.grip == Grip::Held && self.width > 0;
        self.motion = match held {
            true => Motion::Held,
            false => Motion::Idle,
        };
        self.hand = Hand::at(f64::from(touch.seconds) * self.rate, self.rate);
        self.lag = REACH as f64;
        self.speed = 0.;
        self.coast = 0.;
        self.gain = 0.;
        self.stretch = 1.;
        self.shade.iter_mut().for_each(Pole::reset);
        self.floor.reset();
        self.shading = 0;
        self.pace = 1.;
        self.share = Glide::at(f32::from(u8::from(held)));
        self.wet = [0.; 2];
        self.fresh = false;
    }

    pub(crate) fn active(&self) -> bool {
        self.motion != Motion::Idle
    }

    #[inline]
    pub(crate) fn begin(&mut self) {
        let word = self.reader.deck();
        if word != self.seen {
            self.take(word);
        }
        if self.active() {
            self.advance();
        }
    }

    #[inline]
    pub(crate) fn process(&mut self, channel: usize, sample: f32) -> f32 {
        self.hear(channel, sample);
        if !self.active() {
            return sample;
        }
        let share = eased(self.share.value());
        match self.wet.get(channel).filter(|_| channel < self.width) {
            Some(wet) if share == 1. => *wet,
            Some(wet) => blend(calm(sample), *wet, share),
            None => calm(sample) * (1. - share),
        }
    }

    #[inline]
    pub(crate) fn hear(&mut self, channel: usize, sample: f32) {
        if channel >= self.width {
            return;
        }
        self.ring.put(channel, calm(sample));
        if channel + 1 == self.width {
            self.ring.turn(self.active());
        }
    }

    fn take(&mut self, word: u64) {
        let touch = Touch::read(word);
        let moved = Touch::read(self.seen).count == touch.count;
        self.seen = word;
        let place = f64::from(touch.seconds) * self.rate;
        if moved {
            self.hand.aim(place, self.rate);
            return;
        }
        match touch.grip {
            Grip::Held => self.grab(place),
            Grip::Free => self.release(),
            Grip::Dropped => self.leave(),
            Grip::Renewed => {
                self.leave();
                self.fresh = true;
                self.renew();
            }
        }
    }

    fn grab(&mut self, place: f64) {
        if self.width == 0 {
            return;
        }
        if !self.active() {
            self.lag = REACH as f64;
            self.speed = 1.;
            self.gain = 1.;
            self.stretch = 1.;
            self.shade.iter_mut().for_each(Pole::reset);
            self.floor.reset();
            self.shading = 0;
            self.pace = 1.;
            self.share = Glide::at(0.);
        }
        self.coast = self.speed;
        self.hand = Hand::at(0., self.rate);
        self.hand.aim(place, self.rate);
        self.motion = Motion::Held;
        self.share.aim(1., self.steps(TAKING));
    }

    fn release(&mut self) {
        if self.motion == Motion::Held {
            self.motion = Motion::Spinning {
                from: self.speed,
                done: 0.,
            };
        }
    }

    fn leave(&mut self) {
        if self.active() {
            self.motion = Motion::Leaving;
            self.share.aim(0., self.steps(LEAVING));
        }
    }

    fn renew(&mut self) {
        if self.fresh && !self.active() {
            self.fresh = false;
            self.ring.restart(self.rate);
        }
    }

    fn steps(&self, seconds: f64) -> u32 {
        (seconds * self.rate).round().max(1.) as u32
    }

    fn advance(&mut self) {
        self.share.advance();
        if matches!(self.motion, Motion::Joining | Motion::Leaving) && self.share.rests_at(0.) {
            self.motion = Motion::Idle;
            self.renew();
            return;
        }
        let mut allowed = HISTORY;
        let driven = match &mut self.motion {
            Motion::Held => {
                self.coast *= self.braking;
                if self.coast.abs() < STILL {
                    self.coast = 0.;
                }
                (self.coast + lifted(self.hand.advance())).clamp(-FASTEST, FASTEST)
            }
            Motion::Spinning { from, done } => {
                *done += 1. / (SPIN_UP * self.rate);
                allowed += SLACK;
                *from + (1. - *from) * f64::from(eased(*done as f32))
            }
            Motion::Joining => {
                allowed += SLACK;
                1.
            }
            Motion::Leaving | Motion::Idle => self.speed,
        };
        if matches!(self.motion, Motion::Spinning { done, .. } if done >= 1.) {
            self.motion = Motion::Joining;
            self.share.aim(0., self.steps(JOINING));
        }
        self.speed = driven;

        let nearest = REACH as f64;
        let furthest = self.ring.furthest(allowed * self.rate);
        let wanted = self.lag + 1. - driven;
        let lag = wanted.clamp(nearest, furthest);
        let travelled = (self.lag + 1. - lag).abs().clamp(1., FASTEST);
        let wide = (1. + WIDER * (travelled - 1.)) as f32;
        self.lag = lag;

        let moving = match self.motion {
            Motion::Held => self.coast.abs() + self.hand.speed.abs(),
            _ => driven.abs(),
        };
        let sounding = match wanted > furthest {
            true => 0.,
            false => eased((moving / KNEE) as f32),
        };
        self.gain += (sounding - self.gain) * self.quieting;
        if sounding == 0. && self.gain < STILL as f32 {
            self.gain = 0.;
        }
        self.stretch += (wide - self.stretch) * self.widening;
        self.wet = match self.gain == 0. {
            true => [0.; 2],
            false => {
                let heard = self.ring.read(self.lag, self.stretch, &self.kernel);
                self.darken(travelled);
                let [near, far] = &mut self.shade;
                self.floor
                    .split(far.low(near.low(heard)))
                    .high
                    .map(|sample| sample * self.gain)
            }
        };
    }
}

impl DeckStage {
    fn darken(&mut self, travelled: f64) {
        if self.shading == 0 {
            self.shading = SHADING;
            self.pace += (travelled - self.pace) * self.clearing;
            let cutoff = OPEN / self.pace.powf(DARKER);
            for pole in &mut self.shade {
                pole.tune(cutoff as f32, self.rate as f32);
            }
        }
        self.shading -= 1;
    }
}

fn lifted(speed: f64) -> f64 {
    let size = speed.hypot(LIFTED_FROM) / LIFTED_FROM.hypot(1.);
    speed * size.powf(LIFT - 1.)
}

struct Hand {
    path: f64,
    goal: f64,
    step: f64,
    left: u32,
    since: u32,
    rough: f64,
    speed: f64,
    quick: f64,
    slow: f64,
    stopping: f64,
    resting: f64,
}

impl Hand {
    fn at(place: f64, rate: f64) -> Self {
        Self {
            path: place,
            goal: place,
            step: 0.,
            left: 0,
            since: 0,
            rough: 0.,
            speed: 0.,
            quick: 1. / (FOLLOWING * rate),
            slow: 1. / (FOLLOWING_SLOWLY * rate),
            stopping: 1. / (STOPPING * rate),
            resting: RESTING * rate,
        }
    }

    fn aim(&mut self, goal: f64, rate: f64) {
        let steps = f64::from(self.since)
            .clamp(SHORTEST_STEP * rate, LONGEST_STEP * rate)
            .max(1.) as u32;
        self.resting = (f64::from(self.since) * 1.5).clamp(RESTING * rate, LONGEST_REST * rate);
        self.since = 0;
        self.goal = goal;
        self.left = steps;
        self.step = (goal - self.path) / f64::from(steps);
    }

    fn advance(&mut self) -> f64 {
        self.since = self.since.saturating_add(1);
        let mut passed = 0.;
        if self.left > 0 {
            self.left -= 1;
            passed = self.step;
            self.path = match self.left {
                0 => self.goal,
                _ => self.path + self.step,
            };
        }
        let pull = match f64::from(self.since) > self.resting {
            true => self.stopping,
            false => {
                let haste = passed.abs().max(self.rough.abs()) / UNHURRIED;
                self.slow + (self.quick - self.slow) * haste.min(1.)
            }
        };
        self.rough += (passed.clamp(-HASTIEST, HASTIEST) - self.rough) * pull;
        self.speed += (self.rough - self.speed) * pull;
        if self.left == 0 && self.rough.abs().max(self.speed.abs()) < STILL {
            self.rough = 0.;
            self.speed = 0.;
        }
        self.speed
    }
}

struct Ring {
    frames: Box<[Frame]>,
    mask: usize,
    next: usize,
    filled: usize,
    quiet: u32,
    longest_quiet: u32,
}

impl Ring {
    fn new(rate: f32) -> Self {
        let rate = f64::from(rate.clamp(LEAST_RATE, MAX_RATE));
        let wanted = ((HISTORY + SLACK) * rate).ceil() as usize + 2 * REACH;
        let size = wanted.next_power_of_two();
        Self {
            frames: vec![[0.; 2]; size].into_boxed_slice(),
            mask: size - 1,
            next: 0,
            filled: 2 * REACH,
            quiet: 0,
            longest_quiet: 0,
        }
    }

    fn restart(&mut self, rate: f64) {
        for _ in 0..2 * REACH {
            self.frames[self.next & self.mask] = [0.; 2];
            self.next = self.next.wrapping_add(1);
        }
        self.filled = 2 * REACH;
        self.quiet = 0;
        self.longest_quiet = (LONGEST_QUIET * rate) as u32;
    }

    #[inline]
    fn put(&mut self, channel: usize, sample: f32) {
        self.frames[self.next & self.mask][channel] = sample;
    }

    #[inline]
    fn turn(&mut self, always: bool) {
        self.quiet = match self.frames[self.next & self.mask] == [0.; 2] {
            true => self.quiet.saturating_add(1),
            false => 0,
        };
        if always || self.quiet <= self.longest_quiet {
            self.next = self.next.wrapping_add(1);
            self.filled = (self.filled + 1).min(self.frames.len());
        }
    }

    fn furthest(&self, allowed: f64) -> f64 {
        allowed.clamp(REACH as f64, (self.filled - REACH) as f64)
    }

    #[inline]
    fn read(&self, lag: f64, stretch: f32, kernel: &Kernel) -> Frame {
        let whole = lag as usize;
        let part = (lag - whole as f64) as f32;
        let newer = self.next.wrapping_sub(whole);
        let taps = (HALF as f32 * stretch).ceil() as usize + 1;
        let narrow = FINENESS as f32 / stretch;
        let mut sum = [0f32; 2];
        let mut weights = 0.;
        for tap in 0..taps.min(REACH) {
            let sides = [
                (newer.wrapping_add(tap), part + tap as f32),
                (newer.wrapping_sub(tap + 1), 1. - part + tap as f32),
            ];
            for (index, distance) in sides {
                let weight = kernel.at(distance * narrow);
                let [left, right] = self.frames[index & self.mask];
                sum[0] += left * weight;
                sum[1] += right * weight;
                weights += weight;
            }
        }
        [sum[0] / weights, sum[1] / weights]
    }
}

struct Kernel(Box<[f32]>);

impl Kernel {
    fn new() -> Self {
        let last = HALF * FINENESS;
        Self(
            (0..=last + 1)
                .map(|at| {
                    let x = at as f64 / FINENESS as f64;
                    match at {
                        0 => 1.,
                        _ if at >= last => 0.,
                        _ => {
                            let sinc = (PI * x).sin() / (PI * x);
                            let window = 0.5 + 0.5 * (PI * x / HALF as f64).cos();
                            (sinc * window) as f32
                        }
                    }
                })
                .collect(),
        )
    }

    #[inline]
    fn at(&self, place: f32) -> f32 {
        let whole = place as usize;
        match self.0.get(whole..whole + 2) {
            Some(&[here, after]) => blend(here, after, place - whole as f32),
            _ => 0.,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{RATES, channel, noise, sine, tone};
    use super::super::{EffectsWriter, SILENT, render_scratched};
    use super::*;

    fn steepest(samples: &[f32], channels: usize) -> f32 {
        samples
            .iter()
            .zip(&samples[channels..])
            .fold(0f32, |most, (was, is)| most.max((is - was).abs()))
    }

    fn loudest(samples: &[f32]) -> f32 {
        samples
            .iter()
            .fold(0f32, |most, sample| most.max(sample.abs()))
    }

    fn seconds(rate: u32, seconds: f32) -> usize {
        (rate as f32 * seconds) as usize
    }

    #[test]
    fn an_untouched_deck_passes_every_bit() {
        for rate in RATES {
            for channels in [1, 2, 6, 9] {
                let mut dry = noise(9_600, 3);
                dry.extend([0., -0., f32::MIN_POSITIVE / 2., 3., f32::NAN, f32::INFINITY]);
                dry.extend(vec![0.; rate as usize / 5]);
                dry.extend(noise(9_600, 4));
                let mut wet = dry.clone();
                render_scratched(&mut wet, rate, channels, |at, writer| {
                    if at.is_multiple_of(100) {
                        writer.move_deck(at as f32);
                        writer.release_deck();
                    }
                });
                assert!(
                    wet.iter()
                        .zip(&dry)
                        .all(|(wet, dry)| wet.to_bits() == dry.to_bits())
                );
            }
        }
    }

    #[test]
    fn a_held_record_falls_silent_without_a_click_and_comes_back_to_the_song() {
        for rate in RATES {
            for channels in [1u16, 2] {
                let width = usize::from(channels);
                let mut dry = sine(rate, 220., 0.5, 4.);
                if width == 1 {
                    dry = channel(&dry, 0);
                }
                let mut wet = dry.clone();
                let (grabbed, released) = (seconds(rate, 1.), seconds(rate, 2.5));
                render_scratched(&mut wet, rate, channels, |at, writer| {
                    if at == grabbed {
                        writer.grab_deck();
                    }
                    if at == released {
                        writer.release_deck();
                    }
                });
                assert_eq!(wet[..grabbed * width], dry[..grabbed * width]);
                let quiet = grabbed + seconds(rate, 0.3);
                assert!(loudest(&wet[quiet * width..released * width]) < 1e-3);
                let silent = grabbed + seconds(rate, 0.8);
                assert_eq!(loudest(&wet[silent * width..released * width]), 0.);
                let moving = &wet[grabbed * width..(grabbed + seconds(rate, 0.03)) * width];
                assert!(loudest(moving) > 0.3, "it stopped at once");
                assert!(steepest(&wet, width) < steepest(&dry, width) * 1.6);
                let spinning = released + seconds(rate, 0.25);
                assert_ne!(
                    wet[released * width..spinning * width],
                    dry[released * width..spinning * width]
                );
                let back = released + seconds(rate, 0.305);
                assert_eq!(wet[back * width..], dry[back * width..]);
            }
        }
    }

    #[test]
    fn a_steady_pull_back_plays_the_music_reversed_at_that_speed() {
        const SPEED: f32 = 1.;
        for rate in RATES {
            let song = |at: f64| {
                let time = at / f64::from(rate);
                let bend = (time * 9.).sin() * 14.;
                (0.5 * (time * 2_100. + bend).sin()) as f32
            };
            let mut wet: Vec<f32> = (0..rate as usize * 4)
                .flat_map(|at| [song(at as f64), -song(at as f64)])
                .collect();
            let grabbed = rate as usize * 3;
            let block = rate as usize / 100;
            render_scratched(&mut wet, rate, 2, |at, writer| {
                if at == grabbed {
                    writer.grab_deck();
                }
                if at > grabbed && at.is_multiple_of(block) {
                    writer.move_deck(-SPEED * (at - grabbed) as f32 / rate as f32);
                }
            });
            let from = grabbed + seconds(rate, 0.6);
            let heard = &channel(&wet, 0)[from..from + seconds(rate, 0.2)];
            let other = &channel(&wet, 1)[from..from + seconds(rate, 0.2)];
            assert!(heard.iter().zip(other).all(|(a, b)| (a + b).abs() < 1e-6));
            let guess = grabbed as f64 - f64::from(SPEED) * 0.6 * f64::from(rate);
            let miss = |start: f64| {
                heard
                    .iter()
                    .enumerate()
                    .step_by(7)
                    .map(|(at, heard)| (heard - song(start - f64::from(SPEED) * at as f64)).abs())
                    .fold(0f32, f32::max)
            };
            let (start, least) = (0..rate / 5)
                .map(|step| guess + f64::from(step) * 0.5)
                .map(|start| (start, miss(start)))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .unwrap();
            assert!(least < 0.03, "{rate} Hz: {least}");
            let late = (start - guess) / f64::from(rate) / f64::from(SPEED);
            assert!(late < 0.11, "{rate} Hz is {late} s behind the hand");
        }
    }

    #[test]
    fn both_ends_hold_without_a_click() {
        for rate in RATES {
            let dry = sine(rate, 150., 0.5, 5.);
            let mut wet = dry.clone();
            let second = rate as usize;
            render_scratched(&mut wet, rate, 2, |at, writer| {
                let time = at as f32 / rate as f32;
                match time {
                    _ if at == second => writer.grab_deck(),
                    1. ..2. => writer.move_deck((time - 1.) * 5.),
                    2. ..3.5 => writer.move_deck(5. - (time - 2.) * 5.),
                    3.5..4. => writer.move_deck(-2.5 + (time - 3.5) * 1.),
                    _ => {}
                }
            });
            let pushed = &wet[seconds(rate, 1.3) * 2..seconds(rate, 1.9) * 2];
            let pitch = tone(&channel(pushed, 0), rate, 150.);
            assert!(pitch > 0.48, "{rate} Hz pushed into the end: {pitch}");
            let ended = &wet[seconds(rate, 3.2) * 2..seconds(rate, 3.45) * 2];
            assert!(loudest(ended) < 1e-3, "{rate} Hz: {}", loudest(ended));
            let returned = &wet[seconds(rate, 3.7) * 2..seconds(rate, 3.95) * 2];
            assert!(loudest(returned) > 0.45);
            let (jump, at) = wet
                .iter()
                .zip(&wet[2..])
                .enumerate()
                .map(|(at, (was, is))| ((is - was).abs(), at / 2))
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .unwrap();
            assert!(
                jump < steepest(&dry, 2) * 5. * 1.6,
                "{rate} Hz jumped {jump} at {} s, the music steps {}",
                at as f32 / rate as f32,
                steepest(&dry, 2)
            );
        }
    }

    #[test]
    fn a_long_hold_stays_silent_past_the_end_of_its_memory() {
        let rate = 44_100;
        let dry = sine(rate, 200., 0.5, 14.);
        let mut wet = dry.clone();
        let released = seconds(rate, 13.);
        render_scratched(&mut wet, rate, 2, |at, writer| {
            if at == rate as usize / 2 {
                writer.grab_deck();
            }
            if at == released {
                writer.release_deck();
            }
        });
        assert_eq!(loudest(&wet[seconds(rate, 1.5) * 2..released * 2]), 0.);
        assert!(steepest(&wet, 2) < steepest(&dry, 2) * 1.6);
        let back = seconds(rate, 13.31) * 2;
        assert_eq!(wet[back..], dry[back..]);
    }

    #[test]
    fn fast_moves_keep_what_cannot_be_heard_out() {
        for rate in RATES {
            let hz = rate as f32 * 0.75 / 7.;
            let mut wet = sine(rate, hz, 0.5, 2.);
            render_scratched(&mut wet, rate, 2, |at, writer| {
                if at == rate as usize {
                    writer.grab_deck();
                }
                if at > rate as usize && at.is_multiple_of(rate as usize / 200) {
                    writer.move_deck(-7. * (at as f32 / rate as f32 - 1.));
                }
            });
            let fast = &wet[seconds(rate, 1.15) * 2..seconds(rate, 1.22) * 2];
            assert!(loudest(fast) < 0.01, "{rate} Hz: {}", loudest(fast));
        }
    }

    #[test]
    fn a_fast_scratch_growls_instead_of_squealing() {
        let rate = 48_000;
        let mut wet = sine(rate, 2_000., 0.5, 2.);
        render_scratched(&mut wet, rate, 2, |at, writer| {
            if at == rate as usize {
                writer.grab_deck();
            }
            if at > rate as usize && at.is_multiple_of(800) {
                writer.move_deck(-6. * (at as f32 / rate as f32 - 1.));
            }
        });
        let fast = &wet[seconds(rate, 1.1) * 2..seconds(rate, 1.25) * 2];
        assert!(loudest(fast) < 0.08, "{}", loudest(fast));
    }

    #[test]
    fn a_slow_drag_in_mouse_steps_flows_instead_of_stuttering() {
        let rate = 48_000;
        let mut wet = sine(rate, 1_000., 0.5, 3.);
        render_scratched(&mut wet, rate, 2, |at, writer| {
            if at == rate as usize {
                writer.grab_deck();
            }
            if at > rate as usize && at.is_multiple_of(800) {
                let place = -0.3 * (at as f32 / rate as f32 - 1.);
                writer.move_deck((place / 0.0025).round() * 0.0025);
            }
        });
        let levels: Vec<f32> = wet[seconds(rate, 1.6) * 2..seconds(rate, 2.8) * 2]
            .chunks_exact(seconds(rate, 0.01) * 2)
            .map(loudest)
            .collect();
        let quietest = levels.iter().copied().fold(f32::MAX, f32::min);
        assert!(quietest > loudest(&levels) * 0.6, "{levels:?}");
    }

    fn uneven_drag(rate: u32, speed: f32, end: f32) -> impl FnMut(usize, &mut EffectsWriter) {
        let block = rate as usize / 100;
        let mut shakes = noise(4_096, 5).into_iter().cycle();
        let (mut moved, mut next) = (0f32, 0f32);
        let grabbed = rate as usize * 3;
        move |at, writer| {
            if at == grabbed {
                writer.grab_deck();
            }
            if at < grabbed || !at.is_multiple_of(block) {
                return;
            }
            let now = (at - grabbed) as f32 / rate as f32;
            while next <= now {
                moved = next.min(end) * speed;
                next += match shakes.next().unwrap() {
                    shake if shake > 0.92 => 0.026,
                    shake => 0.008 * (1. + 0.3 * shake),
                };
            }
            writer.move_deck((moved / 0.0045).round() * 0.0045);
        }
    }

    fn heard_hertz(samples: &[f32], rate: u32) -> f32 {
        let left = channel(samples, 0);
        let rises = left.windows(2).filter(|pair| pair[0] < 0. && pair[1] >= 0.);
        rises.count() as f32 * rate as f32 / left.len() as f32
    }

    #[test]
    fn a_slow_drag_stays_near_the_pitch_of_the_song() {
        for rate in RATES {
            let pitch = |speed: f32| {
                let mut wet = sine(rate, 600., 0.5, 4.3);
                render_scratched(&mut wet, rate, 2, uneven_drag(rate, speed, 9.));
                heard_hertz(&wet[seconds(rate, 3.5) * 2..], rate) / 600.
            };
            let paces = [-0.36, -0.9, -2.3].map(pitch);
            assert!(paces[0] > 0.5 && paces[2] < 2., "{rate} Hz: {paces:?}");
            assert!(
                paces[0] < paces[1] * 0.8 && paces[1] < paces[2] * 0.8,
                "{paces:?}"
            );
        }
    }

    #[test]
    fn uneven_mouse_steps_do_not_shake_the_speed() {
        let rate = 48_000;
        for speed in [-0.36, -0.9] {
            let mut writer = EffectsWriter::new(SILENT);
            let mut stage = DeckStage::new(writer.reader(), rate);
            stage.set_format(rate, 2);
            let mut hand = uneven_drag(rate, speed, 9.);
            let mut paces = Vec::new();
            for at in 0..seconds(rate, 6.) {
                hand(at, &mut writer);
                stage.begin();
                stage.process(0, 0.1);
                stage.process(1, 0.1);
                if at > seconds(rate, 3.5) {
                    paces.push(stage.speed);
                }
            }
            let usual = paces.iter().sum::<f64>() / paces.len() as f64;
            let stray = paces.iter().map(|pace| (pace / usual - 1.).powi(2));
            let shaken = (stray.sum::<f64>() / paces.len() as f64).sqrt();
            assert!(shaken < 0.06, "{speed}: {shaken}");
        }
    }

    #[test]
    fn a_creeping_hand_is_heard_until_it_stops() {
        let rate = 48_000;
        let mut wet = sine(rate, 1_000., 0.5, 6.);
        render_scratched(&mut wet, rate, 2, uneven_drag(rate, -0.12, 2.));
        let creeping = loudest(&wet[seconds(rate, 4.) * 2..seconds(rate, 4.9) * 2]);
        assert!(creeping > 0.45, "{creeping}");
        let stopped = loudest(&wet[seconds(rate, 5.2) * 2..]);
        assert!(stopped < 1e-3, "{stopped}");
    }

    #[test]
    fn a_wild_hand_stays_finite_and_bounded() {
        for rate in RATES {
            for channels in [1, 2, 6] {
                let width = usize::from(channels);
                let mut wet = noise(rate as usize * width * 2, 7);
                for (at, sample) in wet.iter_mut().enumerate() {
                    *sample = match at % 9_001 {
                        0 => f32::NAN,
                        1 => f32::INFINITY,
                        2 => f32::MAX,
                        _ => sample.clamp(-1., 1.),
                    };
                }
                let mut places = noise(4_096, 21).into_iter().cycle();
                let start = rate as usize / 2;
                render_scratched(&mut wet, rate, channels, |at, writer| {
                    if at < start || !at.is_multiple_of(rate as usize / 125) {
                        return;
                    }
                    let place = places.next().unwrap();
                    match (at / (rate as usize / 125)) % 40 {
                        0 => writer.grab_deck(),
                        30 => writer.release_deck(),
                        36 => writer.renew_deck(),
                        5 => writer.move_deck(f32::NAN),
                        _ => writer.move_deck(place * 9.),
                    }
                });
                let held = &wet[(start + 1) * width..];
                for frame in held.chunks(width) {
                    for sample in &frame[..width.min(2)] {
                        assert!(!sample.is_finite() || sample.abs() < 2.2 || *sample == f32::MAX);
                    }
                }
            }
        }
    }

    #[test]
    fn a_new_format_and_a_seek_start_the_record_afresh() {
        let mut writer = EffectsWriter::new(SILENT);
        let mut stage = DeckStage::new(writer.reader(), 192_000);
        let play = |stage: &mut DeckStage, samples: &[f32]| -> Vec<f32> {
            samples
                .as_chunks::<2>()
                .0
                .iter()
                .flat_map(|frame| {
                    stage.begin();
                    [stage.process(0, frame[0]), stage.process(1, frame[1])]
                })
                .collect()
        };
        for rate in [48_000, 192_000, 44_100, 96_000] {
            stage.set_format(rate, 2);
            assert!(!stage.active());
            let music = noise(rate as usize, 9);
            assert_eq!(play(&mut stage, &music), music);
            writer.grab_deck();
            writer.move_deck(-0.2);
            play(&mut stage, &music);
            assert!(stage.active());
            for again in [0, 1] {
                match again {
                    0 => stage.set_format(rate, 2),
                    _ => stage.reset(),
                }
                assert!(stage.active(), "the hand is still on it");
                writer.move_deck(-3.);
                let after = play(&mut stage, &vec![0.; rate as usize]);
                assert_eq!(loudest(&after), 0., "the old music came back");
            }
            writer.drop_deck();
            play(&mut stage, &music);
            assert!(!stage.active());
            assert_eq!(play(&mut stage, &music), music);
        }
    }

    #[test]
    fn a_dropped_record_gives_way_at_once_and_a_new_one_forgets_the_last() {
        let rate = 48_000;
        let mut wet = sine(rate, 300., 0.5, 3.);
        wet.resize(rate as usize * 2 * 5, 0.);
        let dry = wet.clone();
        render_scratched(&mut wet, rate, 2, |at, writer| {
            let time = at as f32 / rate as f32;
            match at {
                48_000 => writer.grab_deck(),
                96_000 => writer.drop_deck(),
                144_000 => writer.renew_deck(),
                168_000 => writer.grab_deck(),
                _ if at > 168_000 => writer.move_deck((3.5 - time) * 3.),
                _ => {}
            }
        });
        let back = seconds(rate, 2.011) * 2;
        assert_eq!(wet[back..rate as usize * 6], dry[back..rate as usize * 6]);
        assert!(loudest(&wet[rate as usize * 6..]) < 1e-6);
    }

    #[test]
    fn only_a_held_deck_counts_as_engaged() {
        let mut writer = EffectsWriter::new(SILENT);
        assert!(!writer.engaged());
        writer.grab_deck();
        assert!(writer.engaged() && writer.reader().engaged());
        writer.release_deck();
        assert!(!writer.engaged() && !writer.reader().engaged());
        writer.renew_deck();
        assert!(!writer.engaged());
        for count in [0, 1, Touch::COUNTS] {
            let touch = Touch {
                count,
                grip: Grip::Held,
                seconds: -7.25,
            };
            assert_eq!(Touch::read(touch.word()), touch);
        }
    }
}
