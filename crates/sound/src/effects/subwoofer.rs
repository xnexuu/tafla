use super::parts::{Allpass, Filter, Frame, Overtones, Sounding};

const HEARD: (f32, f32) = (66., 150.);
const QUARTER: [f32; 2] = [30.7, 178.6];
const MADE: (f32, f32) = (32., 78.);
const EVEN: f32 = 0.707;
const STEEP: [f32; 2] = [0.541, 1.307];
const GAIN: f32 = 1.3;
const SHELF: f32 = 92.;
const RAISED: f32 = 11.;
const PUNCH: f32 = 1.1;
const ROOM: f32 = 0.6;
const YIELD: f32 = 0.08;
const FAINT: f32 = 1e-6;

pub(super) struct Subwoofer {
    floor: Filter,
    ceiling: [Filter; 2],
    turned: [Allpass; 2],
    half: Frame,
    rumble: Filter,
    smooth: [Filter; 2],
    shelf: Filter,
    raised: f32,
    overtones: Overtones,
    punch: f32,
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
            shelf: Filter::default(),
            raised: 1.,
            overtones: Overtones::default(),
            punch: 0.,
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
        self.shelf.tune(SHELF, EVEN, rate);
        self.overtones.tune(rate);
        for (at, q) in STEEP.into_iter().enumerate() {
            self.ceiling[at].tune(HEARD.1, q, rate);
            self.smooth[at].tune(MADE.1, q, rate);
            self.turned[at].tune(QUARTER[at], rate);
        }
    }

    fn tune(&mut self, strength: f32) {
        self.gain = GAIN * strength;
        self.raised = 10f32.powf(RAISED * strength / 20.);
        self.punch = PUNCH * strength;
        self.level = 1. - YIELD * strength;
    }

    #[inline]
    fn process(&mut self, [left, right]: Frame) -> Frame {
        let middle = (left + right) / 2.;
        let mut bass = self.floor.split([middle, 0.]).high;
        for filter in &mut self.ceiling {
            bass = filter.split(bass).low;
        }
        let mut deep = [self.octave_below(bass[0]), 0.];
        deep = self.rumble.split(deep).high;
        for filter in &mut self.smooth {
            deep = filter.split(deep).low;
        }
        let made = deep[0] * self.gain + self.overtones.of(middle) * self.punch;
        let raised = self.shelf.split([left, right]).low_shelf(self.raised);
        [
            left * self.level + held(raised[0] + made),
            right * self.level + held(raised[1] + made),
        ]
    }

    fn reset(&mut self) {
        self.floor.reset();
        self.rumble.reset();
        self.shelf.reset();
        self.overtones.reset();
        for at in 0..2 {
            self.ceiling[at].reset();
            self.smooth[at].reset();
            self.turned[at].reset();
        }
        self.half = [1., 0.];
    }
}

#[inline]
fn held(added: f32) -> f32 {
    ROOM * (added / ROOM).tanh()
}

#[cfg(test)]
mod tests {
    use super::super::tests::{RATES, channel, decibels, only, sine, tone};
    use super::super::{Effect, render};

    fn made(rate: u32, hz: f32, strength: f32) -> Vec<f32> {
        let mut wet = sine(rate, hz, 0.1, 3.);
        render(&mut wet, rate, 2, only(Effect::Subwoofer, strength));
        channel(&wet, 0).split_off(rate as usize)
    }

    fn gained(samples: &[f32], rate: u32, hz: f32) -> f32 {
        2. * decibels(tone(samples, rate, hz) / 0.1)
    }

    #[test]
    fn bass_rises_clearly_even_at_a_modest_strength() {
        for rate in RATES {
            for hz in [40., 50., 60.] {
                let some = gained(&made(rate, hz, 0.4), rate, hz);
                let most = gained(&made(rate, hz, 1.), rate, hz);
                assert!(some > 2.5, "{rate} Hz, {hz}: {some} dB");
                assert!(most > 7., "{rate} Hz, {hz}: {most} dB");
            }
            let voice = gained(&made(rate, 1_000., 1.), rate, 1_000.);
            assert!(voice.abs() < 1., "{rate} Hz: {voice} dB");
        }
    }

    #[test]
    fn small_speakers_hear_the_bass_through_its_overtones() {
        for rate in RATES {
            let low = made(rate, 50., 1.);
            let overtone = tone(&low, rate, 100.);
            assert!(overtone > 0.02, "{rate} Hz: {overtone}");
        }
    }

    #[test]
    fn a_bass_line_gains_an_octave_that_headphones_can_play() {
        for rate in RATES {
            let octave = tone(&made(rate, 100., 1.), rate, 50.);
            assert!(octave > 0.05, "{rate} Hz: {octave}");
            let high = made(rate, 1_000., 1.);
            for below in [40., 60., 500.] {
                assert!(tone(&high, rate, below) < 1e-3, "{rate} Hz, {below}");
            }
        }
    }

    #[test]
    fn loud_bass_is_held_back_instead_of_flooding_the_limiter() {
        let mut wet = sine(48_000, 50., 0.9, 2.);
        render(&mut wet, 48_000, 2, only(Effect::Subwoofer, 1.));
        let most = wet.iter().fold(0f32, |most, sample| most.max(sample.abs()));
        assert!(most < 1.55, "{most}");
    }
}
