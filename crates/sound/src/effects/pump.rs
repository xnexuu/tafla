use super::parts::{Filter, Frame, Pole, Sounding, calm, settling};

const KICK: (f32, f32) = (30., 130.);
const EVEN: f32 = 0.707;
const STEEP: [f32; 2] = [0.541, 1.307];
const BLOCK: f32 = 0.0015;
const HEARING: f32 = 0.008;
const LOOKBACK: usize = 40;
const QUIETEST: f32 = -75.;
const AUDIBLE: f32 = -60.;
const IN_THE_MIX: f32 = 16.;
const NEAR_PEAK: f32 = 14.;
const PEAK_FALL: f32 = 2.;
const LEAST_RISE: f32 = 4.;
const MOST_RISE: f32 = 24.;
const TIMES_USUAL: f32 = 2.;
const USUAL_OVER: f32 = 1.5;
const APART: f32 = 0.25;
const PERIOD: (f32, f32) = (0.24, 2.2);
const LOOSE: f32 = 0.03;
const REPEATS: (u32, u32) = (2, 3);
const SHARP: f32 = 8.;
const REMEMBERED: usize = 32;
const TRUSTED: f32 = 4.;
const DEPTH: f32 = 0.85;
const DOWN: f32 = 0.005;
const HELD: f32 = 0.05;
const UP: f32 = 0.12;
const KEPT: f32 = 110.;
const KICK_KEPT: f32 = 0.5;
const RESTED: f32 = 0.9995;

pub(super) struct Pump {
    floor: Filter,
    ceiling: [Filter; 2],
    hearing: f32,
    heard: f32,
    whole: f32,
    block: u32,
    left: u32,
    beat: Beat,
    kept: Pole,
    depth: f32,
    held: u32,
    holding: u32,
    down: f32,
    up: f32,
    gain: f32,
}

struct Beat {
    turns: f32,
    now: u32,
    powers: [f32; LOOKBACK],
    overall: f32,
    peak: f32,
    fall: f32,
    usual: f32,
    learning: f32,
    kicks: [u32; REMEMBERED],
    count: usize,
    trusted: u32,
}

impl Beat {
    fn new() -> Self {
        Self {
            turns: 1.,
            now: 0,
            powers: [0.; LOOKBACK],
            overall: 0.,
            peak: QUIETEST,
            fall: 0.,
            usual: 0.,
            learning: 1.,
            kicks: [0; REMEMBERED],
            count: 0,
            trusted: 0,
        }
    }

    fn set_rate(&mut self, turns: f32) {
        self.turns = turns;
        self.fall = PEAK_FALL / turns;
        self.learning = settling(USUAL_OVER, turns);
    }

    fn blocks(&self, seconds: f32) -> u32 {
        (seconds * self.turns).round() as u32
    }

    fn kicked(&mut self, power: f32, whole: f32) -> bool {
        self.now = self.now.saturating_add(1);
        self.trusted = self.trusted.saturating_sub(1);
        let level = decibels(power);
        let before = self.powers.iter().sum::<f32>() / LOOKBACK as f32;
        self.powers[self.now as usize % LOOKBACK] = power;
        let rise = (level - decibels(before)).clamp(0., MOST_RISE);
        let wanted = (self.usual * TIMES_USUAL).clamp(LEAST_RISE, MOST_RISE * 0.75);
        self.usual += (rise - self.usual) * self.learning;
        self.overall = calm(self.overall + (whole - self.overall) * self.learning);
        self.peak = level.max(self.peak - self.fall);

        let rested = self.count == 0 || self.now - self.ago(1) >= self.blocks(APART);
        let clear = rise > wanted
            && level > AUDIBLE
            && level > self.peak - NEAR_PEAK
            && level > decibels(self.overall) - IN_THE_MIX;
        if !(rested && clear) {
            return false;
        }
        let repeats = match rise > SHARP {
            true => REPEATS.0,
            false => REPEATS.1,
        };
        if self.steady(repeats) {
            self.trusted = self.blocks(TRUSTED);
        }
        self.kicks[self.count % REMEMBERED] = self.now;
        self.count += 1;
        self.trusted > 0
    }

    fn ago(&self, back: usize) -> u32 {
        self.kicks[(self.count - back) % REMEMBERED]
    }

    fn steady(&self, repeats: u32) -> bool {
        let known = self.count.min(REMEMBERED);
        let loose = self.blocks(LOOSE);
        (1..=known)
            .map(|back| self.now - self.ago(back))
            .take_while(|period| *period <= self.blocks(PERIOD.1))
            .filter(|period| *period >= self.blocks(PERIOD.0))
            .any(|period| {
                (2..=repeats).all(|times| {
                    (1..=known).any(|back| {
                        (self.now - self.ago(back)).abs_diff(period * times) <= loose * times / 2
                    })
                })
            })
    }

    fn reset(&mut self) {
        self.now = 0;
        self.powers = [0.; LOOKBACK];
        self.overall = 0.;
        self.peak = QUIETEST;
        self.usual = 0.;
        self.count = 0;
        self.trusted = 0;
    }
}

impl Pump {
    pub(super) fn new() -> Self {
        Self {
            floor: Filter::default(),
            ceiling: Default::default(),
            hearing: 1.,
            heard: 0.,
            whole: 0.,
            block: 1,
            left: 1,
            beat: Beat::new(),
            kept: Pole::default(),
            depth: 0.,
            held: 0,
            holding: 0,
            down: 1.,
            up: 1.,
            gain: 1.,
        }
    }

    #[inline]
    fn listen(&mut self, [left, right]: Frame) {
        let mut low = self.floor.split([(left + right) / 2., 0.]).high;
        for filter in &mut self.ceiling {
            low = filter.split(low).low;
        }
        self.heard = calm(self.heard + (low[0] * low[0] - self.heard) * self.hearing);
        self.whole += left * left + right * right;
        self.left -= 1;
        if self.left == 0 {
            let whole = std::mem::take(&mut self.whole) / (2. * self.block as f32);
            self.left = self.block;
            if self.beat.kicked(self.heard, whole) {
                self.held = self.holding;
            }
        }
    }
}

impl Sounding for Pump {
    fn set_rate(&mut self, rate: f32) {
        self.floor.tune(KICK.0, EVEN, rate);
        for (filter, q) in self.ceiling.iter_mut().zip(STEEP) {
            filter.tune(KICK.1, q, rate);
        }
        self.kept.tune(KEPT, rate);
        self.hearing = settling(HEARING, rate);
        self.block = (BLOCK * rate).round().max(1.) as u32;
        self.left = self.block;
        self.beat.set_rate(rate / self.block as f32);
        self.holding = (HELD * rate) as u32;
        self.down = settling(DOWN, rate);
        self.up = settling(UP, rate);
    }

    fn tune(&mut self, strength: f32) {
        self.depth = DEPTH * strength;
    }

    #[inline]
    fn process(&mut self, frame: Frame) -> Frame {
        self.listen(frame);
        let kick = self.kept.low(frame);
        if self.held > 0 {
            self.held -= 1;
            self.gain += (1. - self.depth - self.gain) * self.down;
        } else if self.gain != 1. {
            self.gain += (1. - self.gain) * self.up;
            if self.gain > RESTED {
                self.gain = 1.;
            }
        }
        if self.gain == 1. {
            return frame;
        }
        let back = (1. - self.gain) * KICK_KEPT;
        [
            frame[0] * self.gain + kick[0] * back,
            frame[1] * self.gain + kick[1] * back,
        ]
    }

    fn reset(&mut self) {
        self.floor.reset();
        for filter in &mut self.ceiling {
            filter.reset();
        }
        self.kept.reset();
        self.heard = 0.;
        self.whole = 0.;
        self.left = self.block;
        self.beat.reset();
        self.held = 0;
        self.gain = 1.;
    }
}

fn decibels(power: f32) -> f32 {
    (10. * power.max(1e-9).log10()).max(QUIETEST)
}

#[cfg(test)]
mod tests {
    use std::f32::consts::TAU;

    use super::super::tests::{RATES, channel, noise, only, sine};
    use super::super::{Effect, render};

    const PAD: f32 = 0.1;

    fn beaten(rate: u32, seconds: f32, spacing: f32) -> Vec<f32> {
        sine(rate, 2_000., PAD, seconds)
            .as_chunks::<2>()
            .0
            .iter()
            .enumerate()
            .flat_map(|(at, pair)| {
                let since = (at as f32 / rate as f32) % spacing;
                let kick = 0.6 * (TAU * 55. * since).sin() * (-since * 14.).exp();
                [pair[0] + kick, pair[1] + kick]
            })
            .collect()
    }

    fn ducks(rate: u32, dry: &[f32]) -> (usize, f32) {
        let mut wet = dry.to_vec();
        render(&mut wet, rate, 2, only(Effect::Pump, 1.));
        let piece = rate as usize / 200;
        let pad = |samples: &[f32]| {
            samples
                .windows(3)
                .map(|near| (near[0] - 2. * near[1] + near[2]).powi(2))
                .sum::<f32>()
        };
        let (left, was) = (channel(&wet, 0), channel(dry, 0));
        let gains: Vec<f32> = left
            .chunks_exact(piece)
            .zip(was.chunks_exact(piece))
            .map(|(wet, dry)| (pad(wet) / pad(dry).max(1e-30)).sqrt())
            .collect();
        let count = gains
            .windows(2)
            .filter(|pair| pair[0] >= 0.5 && pair[1] < 0.5)
            .count();
        (count, gains.iter().copied().fold(1., f32::min))
    }

    #[test]
    fn it_ducks_with_a_beat_and_no_faster_than_four_a_second() {
        for rate in RATES {
            let (count, deepest) = ducks(rate, &beaten(rate, 8., 0.5));
            assert!((12..=16).contains(&count), "{rate} Hz: {count}");
            assert!((0.1..0.3).contains(&deepest), "{rate} Hz: {deepest}");
        }
        let (count, _) = ducks(48_000, &beaten(48_000, 8., 0.15));
        assert!(count <= 32, "{count}");
    }

    #[test]
    fn it_stays_still_without_a_beat() {
        for seed in 1..6 {
            for channels in [1, 2] {
                let dry = noise(48_000 * 20, seed);
                let mut wet = dry.clone();
                render(&mut wet, 48_000, channels, only(Effect::Pump, 1.));
                let late = usize::from(channels);
                assert!(wet[late..] == dry[..dry.len() - late], "noise {seed}");
            }
        }
        for dry in [vec![0.; 96_000], sine(48_000, 55., 0.5, 5.)] {
            let mut wet = dry.clone();
            render(&mut wet, 48_000, 2, only(Effect::Pump, 1.));
            assert!(wet[2..] == dry[..dry.len() - 2]);
        }
    }
}
