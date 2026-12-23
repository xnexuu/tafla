use music::equalizer::Curve;

const BANDS: usize = 10;
const LIMIT: f64 = 8.;
const STEP: f64 = 0.5;
const SHAPES: [[f64; BANDS]; 4] = [
    [1., 1., 0.8, 0.3, 0., 0., 0., 0., 0., 0.],
    [0., 0., 0., 0., 0., 0., 0., 0.3, 0.9, 1.],
    [0., 0., 0., 0., 0., 0.4, 1., 0.9, 0.2, 0.],
    [0., 0., 0.3, 1., 0.9, 0.3, 0., 0., 0., 0.],
];
const REACH: [f64; 2] = [3., 2.];
const MOVE: [f64; 2] = [2.5, 1.25];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    A,
    B,
}

#[derive(Clone, Debug)]
pub struct Taste {
    random: fastrand::Rng,
    levels: [f64; SHAPES.len()],
    round: usize,
    louder: Side,
}

impl Taste {
    pub const ROUNDS: usize = SHAPES.len() * REACH.len();

    pub fn new(seed: u64) -> Self {
        let mut taste = Self {
            random: fastrand::Rng::with_seed(seed),
            levels: [0.; SHAPES.len()],
            round: 0,
            louder: Side::A,
        };
        taste.shuffle();
        taste
    }

    pub fn round(&self) -> usize {
        self.round
    }

    pub fn finished(&self) -> bool {
        self.round >= Self::ROUNDS
    }

    pub fn candidate(&self, side: Side) -> Curve {
        let reach = REACH.get(self.pass()).copied().unwrap_or_default();
        let mut levels = self.levels;
        levels[self.shape()] += match side == self.louder {
            true => reach,
            false => -reach,
        };
        curve(&levels)
    }

    pub fn answer(&mut self, chosen: Option<Side>) {
        let Some(shift) = MOVE.get(self.pass()).copied() else {
            return;
        };
        let level = &mut self.levels[self.shape()];
        *level += match chosen {
            Some(side) if side == self.louder => shift,
            Some(_) => -shift,
            None => -level.signum() * level.abs().min(shift / 2.),
        };
        self.round += 1;
        self.shuffle();
    }

    pub fn result(&self) -> Curve {
        curve(&self.levels)
    }

    pub fn is_flat(&self) -> bool {
        gains(&self.levels).iter().all(|gain| *gain == 0.)
    }

    fn shape(&self) -> usize {
        self.round % SHAPES.len()
    }

    fn pass(&self) -> usize {
        self.round / SHAPES.len()
    }

    fn shuffle(&mut self) {
        self.louder = match self.random.bool() {
            true => Side::A,
            false => Side::B,
        };
    }
}

fn gains(levels: &[f64; SHAPES.len()]) -> [f64; BANDS] {
    std::array::from_fn(|band| {
        let gain: f64 = SHAPES
            .iter()
            .zip(levels)
            .map(|(shape, level)| shape[band] * level)
            .sum();
        ((gain / STEP).round() * STEP).clamp(-LIMIT, LIMIT)
    })
}

fn curve(levels: &[f64; SHAPES.len()]) -> Curve {
    Curve::bands(&gains(levels))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn distance(curve: &Curve, target: &[f64; BANDS]) -> f64 {
        curve
            .filters()
            .iter()
            .zip(target)
            .map(|(filter, wanted)| (filter.gain() - wanted).powi(2))
            .sum::<f64>()
            .sqrt()
    }

    fn listener(random: &mut fastrand::Rng) -> [f64; BANDS] {
        let levels = std::array::from_fn(|_| {
            let level = 2. + random.f64() * 3.;
            match random.bool() {
                true => level,
                false => -level,
            }
        });
        let mut target = gains(&levels);
        for gain in &mut target {
            *gain += random.f64() - 0.5;
        }
        target
    }

    fn run(seed: u64, target: &[f64; BANDS], wrong: &[usize]) -> Taste {
        let mut taste = Taste::new(seed);
        while !taste.finished() {
            let a = distance(&taste.candidate(Side::A), target);
            let b = distance(&taste.candidate(Side::B), target);
            let right = match a < b {
                true => Side::A,
                false => Side::B,
            };
            let other = match right {
                Side::A => Side::B,
                Side::B => Side::A,
            };
            let chosen = match wrong.contains(&taste.round()) {
                true => Some(other),
                false => (a - b).abs().gt(&0.5).then_some(right),
            };
            taste.answer(chosen);
        }
        taste
    }

    #[test]
    fn it_ends_closer_to_what_the_listener_likes_than_a_flat_sound() {
        let flat = Curve::bands(&[]);
        for seed in 0..40 {
            let target = listener(&mut fastrand::Rng::with_seed(seed + 1_000));
            let before = distance(&flat, &target);
            let clear = distance(&run(seed, &target, &[]).result(), &target);
            assert!(clear < before * 0.7, "seed {seed}: {clear} of {before}");
            let slip = seed as usize % SHAPES.len() + SHAPES.len();
            let muddled = distance(&run(seed, &target, &[slip]).result(), &target);
            assert!(muddled < before, "seed {seed}: {muddled} of {before}");
        }
    }

    #[test]
    fn hearing_no_difference_keeps_the_sound_flat() {
        let mut taste = Taste::new(3);
        for _ in 0..Taste::ROUNDS {
            assert!(!taste.finished());
            taste.answer(None);
        }
        assert!(taste.finished() && taste.is_flat());
        taste.answer(Some(Side::A));
        assert!(taste.is_flat());
    }

    #[test]
    fn candidates_stay_gentle_and_change_places() {
        let mut first = Vec::new();
        for seed in 0..64 {
            let mut taste = Taste::new(seed);
            let bass = |side| taste.candidate(side).filters()[0].gain();
            first.push(bass(Side::A) > bass(Side::B));
            while !taste.finished() {
                for side in [Side::A, Side::B] {
                    let curve = taste.candidate(side);
                    assert!(curve.filters().iter().all(|f| f.gain().abs() <= LIMIT));
                }
                let chosen = taste.louder;
                taste.answer(Some(chosen));
            }
        }
        let share = first.iter().filter(|louder| **louder).count();
        assert!((16..=48).contains(&share), "{share}");
    }
}
