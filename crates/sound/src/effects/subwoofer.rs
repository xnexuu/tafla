use super::parts::{Allpass, Filter, Frame, Sounding};

const HEARD: (f32, f32) = (45., 118.);
const QUARTER: [f32; 2] = [30.7, 178.6];
const MADE: (f32, f32) = (24., 60.);
const EVEN: f32 = 0.707;
const STEEP: [f32; 2] = [0.541, 1.307];
const GAIN: f32 = 1.5;
const YIELD: f32 = 0.08;
const FAINT: f32 = 1e-6;

pub(super) struct Subwoofer {
    floor: Filter,
    ceiling: [Filter; 2],
    turned: [Allpass; 2],
    half: Frame,
    rumble: Filter,
    smooth: [Filter; 2],
    gain: f32,
    level: f32,
}

impl Subwoofer {
    pub(super) fn new() -> Self {
        Self {
            floor: Filter::default(),
            ceiling: Default::default(),
            turned: Default::default(),
            half: [1., 0.],
            rumble: Filter::default(),
            smooth: Default::default(),
            gain: 0.,
            level: 1.,
        }
    }

    #[inline]
    fn octave_below(&mut self, sample: f32) -> f32 {
        let across = self.turned[0].process(sample);
        let along = self.turned[1].process(sample);
        let size = (across * across + along * along).sqrt();
        if size < FAINT {
            return 0.;
        }
        let cos = (across / size).clamp(-1., 1.);
        let half = [
            ((1. + cos) / 2.).sqrt(),
            ((1. - cos) / 2.).sqrt().copysign(along),
        ];
        let agrees = half[0] * self.half[0] + half[1] * self.half[1] >= 0.;
        self.half = match agrees {
            true => half,
            false => [-half[0], -half[1]],
        };
        self.half[0] * size
    }
}

impl Sounding for Subwoofer {
    fn set_rate(&mut self, rate: f32) {
        self.floor.tune(HEARD.0, EVEN, rate);
        self.rumble.tune(MADE.0, EVEN, rate);
        for (at, q) in STEEP.into_iter().enumerate() {
            self.ceiling[at].tune(HEARD.1, q, rate);
            self.smooth[at].tune(MADE.1, q, rate);
            self.turned[at].tune(QUARTER[at], rate);
        }
    }

    fn tune(&mut self, strength: f32) {
        self.gain = GAIN * strength;
        self.level = 1. - YIELD * strength;
    }

    #[inline]
    fn process(&mut self, [left, right]: Frame) -> Frame {
        let mut bass = self.floor.split([(left + right) / 2., 0.]).high;
        for filter in &mut self.ceiling {
            bass = filter.split(bass).low;
        }
        let mut deep = [self.octave_below(bass[0]), 0.];
        deep = self.rumble.split(deep).high;
        for filter in &mut self.smooth {
            deep = filter.split(deep).low;
        }
        let deep = deep[0] * self.gain;
        [left * self.level + deep, right * self.level + deep]
    }

    fn reset(&mut self) {
        self.floor.reset();
        self.rumble.reset();
        for at in 0..2 {
            self.ceiling[at].reset();
            self.smooth[at].reset();
            self.turned[at].reset();
        }
        self.half = [1., 0.];
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{RATES, channel, only, sine, tone};
    use super::super::{Effect, render};

    fn made(rate: u32, hz: f32) -> Vec<f32> {
        let mut wet = sine(rate, hz, 0.25, 3.);
        render(&mut wet, rate, 2, only(Effect::Subwoofer, 1.));
        channel(&wet, 0).split_off(rate as usize)
    }

    #[test]
    fn a_low_note_gains_a_clean_octave_and_a_high_one_gains_nothing() {
        for rate in RATES {
            let low = made(rate, 80.);
            let octave = tone(&low, rate, 40.);
            assert!(octave > 0.15, "{rate} Hz: {octave}");
            for stray in [20., 60., 100., 120., 160., 200.] {
                let growl = tone(&low, rate, stray);
                assert!(growl < octave * 0.05, "{rate} Hz, {stray}: {growl}");
            }
            let steady = low.iter().sum::<f32>() / low.len() as f32;
            assert!(steady.abs() < 1e-3, "{rate} Hz: {steady}");
            let high = made(rate, 1_000.);
            for below in [25., 40., 60., 500.] {
                assert!(tone(&high, rate, below) < 1e-4, "{rate} Hz, {below}");
            }
        }
    }
}
