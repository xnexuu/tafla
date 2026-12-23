use std::f64::consts::PI;

use music::equalizer::{Curve, Kind};

const BANDS: usize = 10;
const ANCHORS: [usize; 4] = [0, 3, 6, 9];
const REACH: f64 = 6.5;
const JITTER: f64 = 1.;
const LIMIT: f64 = 9.;
const STEP: f64 = 3.5;
const SPREAD: f64 = 5.;
const CHANGE: f64 = 2.5;
const TRIES: usize = 64;
const FALLBACK: [f64; BANDS] = [6., 4., 2., 0., -2., -3., -2., 0., 2., 4.];

pub(super) struct Dice(fastrand::Rng);

impl Dice {
    pub(super) fn new() -> Self {
        Self(fastrand::Rng::new())
    }

    pub(super) fn roll(&mut self, previous: &Curve) -> Curve {
        let previous = gains(previous);
        let rolled = (0..TRIES)
            .map(|_| self.shape())
            .find(|shape| spread(shape) >= SPREAD && distance(shape, &previous) >= CHANGE)
            .unwrap_or_else(|| {
                let turned = FALLBACK.map(|gain| -gain);
                match distance(&FALLBACK, &previous) >= distance(&turned, &previous) {
                    true => FALLBACK,
                    false => turned,
                }
            });
        Curve::bands(&rolled)
    }

    fn shape(&mut self) -> [f64; BANDS] {
        let anchors = ANCHORS.map(|_| self.within(REACH));
        let mut shape = [0.; BANDS];
        for (band, gain) in shape.iter_mut().enumerate() {
            let segment = ANCHORS[1..]
                .iter()
                .position(|end| band <= *end)
                .unwrap_or(0);
            let (start, end) = (ANCHORS[segment], ANCHORS[segment + 1]);
            let along = (band - start) as f64 / (end - start) as f64;
            let share = (1. - (PI * along).cos()) / 2.;
            let between = anchors[segment] + (anchors[segment + 1] - anchors[segment]) * share;
            let jittered = between + self.within(JITTER);
            *gain = ((jittered * 2.).round() / 2.).clamp(-LIMIT, LIMIT);
        }
        for band in 1..BANDS {
            shape[band] = shape[band].clamp(shape[band - 1] - STEP, shape[band - 1] + STEP);
        }
        shape
    }

    fn within(&mut self, reach: f64) -> f64 {
        (self.0.f64() * 2. - 1.) * reach
    }
}

fn gains(curve: &Curve) -> [f64; BANDS] {
    let filters = curve.filters();
    let banded = filters.len() == BANDS && filters.iter().all(|filter| filter.kind() == Kind::Peak);
    let mut gains = [0.; BANDS];
    if banded {
        for (gain, filter) in gains.iter_mut().zip(filters) {
            *gain = filter.gain();
        }
    }
    gains
}

fn spread(shape: &[f64; BANDS]) -> f64 {
    let highest = shape.iter().copied().fold(f64::MIN, f64::max);
    let lowest = shape.iter().copied().fold(f64::MAX, f64::min);
    highest - lowest
}

fn distance(left: &[f64; BANDS], right: &[f64; BANDS]) -> f64 {
    let sum: f64 = left.iter().zip(right).map(|(a, b)| (a - b).abs()).sum();
    sum / BANDS as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    impl Dice {
        fn seeded(seed: u64) -> Self {
            Self(fastrand::Rng::with_seed(seed))
        }
    }

    #[test]
    fn every_roll_is_smooth_in_range_shaped_and_new() {
        let (mut inside, mut all) = (0, 0);
        for seed in 0..200 {
            let mut dice = Dice::seeded(seed);
            let mut previous = Curve::bands(&[]);
            for _ in 0..20 {
                let rolled = dice.roll(&previous);
                let shape = gains(&rolled);
                assert!(shape.iter().all(|gain| gain.abs() <= LIMIT), "{shape:?}");
                assert!(
                    shape.windows(2).all(|two| (two[0] - two[1]).abs() <= STEP),
                    "{shape:?}"
                );
                assert!(spread(&shape) >= SPREAD, "{shape:?}");
                assert!(distance(&shape, &gains(&previous)) >= CHANGE, "{shape:?}");
                inside += shape.iter().filter(|gain| gain.abs() <= 6.).count();
                all += shape.len();
                previous = rolled;
            }
        }
        assert!(inside * 10 >= all * 9, "{inside} of {all}");
    }

    #[test]
    fn a_seed_names_its_rolls() {
        let flat = Curve::bands(&[]);
        let first = Dice::seeded(7).roll(&flat);
        assert_eq!(first, Dice::seeded(7).roll(&flat));
        assert_ne!(first, Dice::seeded(8).roll(&flat));
    }
}
