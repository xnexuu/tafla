use super::Curve;
use crate::weighting::Ear;

const RATE: u32 = 48_000;
const PER_OCTAVE: usize = 12;
const MUSIC: [(f64, f64); 10] = [
    (31.25, -5.),
    (62.5, 0.),
    (125., -0.25),
    (250., -1.25),
    (500., -2.),
    (1_000., -2.75),
    (2_000., -3.5),
    (4_000., -4.5),
    (8_000., -7.),
    (16_000., -12.),
];
const REACH: f64 = 0.5;
const LEAN: f64 = 4.;
const MOST_RAISED: f64 = 3.;

fn music() -> impl Iterator<Item = (f64, f64)> {
    MUSIC.windows(2).flat_map(|pair| {
        let ((hz, from), (_, to)) = (pair[0], pair[1]);
        (0..PER_OCTAVE).map(move |step| {
            let part = step as f64 / PER_OCTAVE as f64;
            (hz * part.exp2(), from + (to - from) * part)
        })
    })
}

fn power(db: f64) -> f64 {
    10f64.powf(db / 10.)
}

impl Curve {
    pub(super) fn level_db(&self, limiter: bool) -> f64 {
        let (loudness, reach) = self.heard();
        let highest = match limiter {
            true => MOST_RAISED.min(LEAN - reach),
            false => MOST_RAISED,
        };
        let level = (0. - loudness).min(highest);
        (level * 10.).round() / 10. + 0.
    }

    fn heard(&self) -> (f64, f64) {
        let response = self.response(RATE);
        let ear = Ear::at(f64::from(RATE));
        let (mut plain, mut shaped, mut reach) = (0., 0., f64::NEG_INFINITY);
        for (hz, level) in music() {
            let gain = response.db(hz);
            let weighted = power(level) * ear.power(hz / f64::from(RATE));
            plain += weighted;
            shaped += weighted * power(gain);
            reach = f64::max(reach, gain + level * REACH);
        }
        (10. * f64::log10(shaped / plain), reach)
    }
}

#[cfg(test)]
mod tests;
