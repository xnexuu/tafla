use super::parts::{Frame, Pole, Sounding, calm, eased, settling};

const DEEP: f32 = 60.;
const SHAVED: f32 = 0.45;
const SLOPE: f32 = 0.6;
const PRESSED_FROM: f32 = -20.;
const KNEE: f32 = 16.;
const BLOCK: f32 = 0.0003;
const HEARING: f32 = 0.005;
const RISE: f32 = 0.004;
const FALL: f32 = 12.;
const QUIETEST: f32 = -90.;
const LIFTED: (f32, f32) = (-50., -36.);
const OPENING: f32 = 0.25;
const REMEMBERED: f32 = 10.;
const RESTORED: f32 = 0.9;
const MOST: f32 = 10.;
const SPARE: f32 = 1.;
const LOUDEST: f32 = 16.;
const NOTHING: f32 = 1e-12;

pub(super) struct NightMode {
    deep: Pole,
    shaved: f32,
    slope: f32,
    hearing: f32,
    heard: f32,
    block: u32,
    left: u32,
    rise: f32,
    fall: f32,
    opening: f32,
    remembering: f32,
    spare: f32,
    level: f32,
    open: f32,
    known: f32,
    before: f32,
    after: f32,
    saved: f64,
    came: f32,
    went: f32,
    gain: f32,
    step: f32,
}

impl NightMode {
    pub(super) fn new() -> Self {
        Self {
            deep: Pole::default(),
            shaved: 0.,
            slope: 0.,
            hearing: 1.,
            heard: 0.,
            block: 1,
            left: 1,
            rise: 1.,
            fall: 0.,
            opening: 1.,
            remembering: 1.,
            spare: 1.,
            level: QUIETEST,
            open: 0.,
            known: 0.,
            before: 0.,
            after: 0.,
            saved: 0.,
            came: 0.,
            went: 0.,
            gain: 1.,
            step: 0.,
        }
    }

    fn turn(&mut self) {
        let now = decibels(self.heard).max(QUIETEST);
        self.level = match now > self.level {
            true => self.level + (now - self.level) * self.rise,
            false => now.max(self.level - self.fall),
        };
        let usual = decibels(self.before / self.known.max(self.remembering));
        let pressed = self.slope * over(self.level - usual);
        let share = eased((now - usual - LIFTED.0) / (LIFTED.1 - LIFTED.0));
        self.open += (share - self.open) * self.opening;

        let came = self.came / self.block as f32;
        let went = self.went / self.block as f32;
        let quieted = came * 10f32.powf(-pressed / 10.);
        self.known += (1. - self.known) * self.remembering;
        self.before = calm(self.before + (came - self.before) * self.remembering);
        self.after = calm(self.after + (quieted - self.after) * self.remembering);
        self.saved += f64::from(came - went);
        let lost = decibels(self.before) - decibels(self.after);
        let afforded = match self.before > NOTHING {
            true => (self.saved as f32 / (self.before * self.spare)).clamp(0., 1.),
            false => 0.,
        };
        let lift = (lost * RESTORED).clamp(0., MOST) * self.open * afforded;

        let wanted = 10f32.powf((lift - pressed) / 20.);
        self.step = (wanted - self.gain) / self.block as f32;
        self.left = self.block;
        self.came = 0.;
        self.went = 0.;
    }
}

impl Sounding for NightMode {
    fn set_rate(&mut self, rate: f32) {
        self.deep.tune(DEEP, rate);
        self.hearing = settling(HEARING, rate);
        self.block = (BLOCK * rate).round().max(1.) as u32;
        self.left = self.block;
        let turns = rate / self.block as f32;
        self.rise = settling(RISE, turns);
        self.fall = FALL / turns;
        self.opening = settling(OPENING, turns);
        self.remembering = settling(REMEMBERED, turns);
        self.spare = SPARE * turns;
    }

    fn tune(&mut self, strength: f32) {
        self.slope = SLOPE * strength;
        self.shaved = SHAVED * strength;
    }

    #[inline]
    fn process(&mut self, frame: Frame) -> Frame {
        let deep = self.deep.low(frame);
        let kept: Frame = std::array::from_fn(|at| frame[at] - deep[at] * self.shaved);
        let louder = (kept[0] * kept[0]).max(kept[1] * kept[1]).min(LOUDEST);
        self.heard = calm(self.heard + (louder - self.heard) * self.hearing);
        self.gain += self.step;
        let played = kept.map(|sample| sample * self.gain);
        self.came += power(frame);
        self.went += power(played);
        self.left -= 1;
        if self.left == 0 {
            self.turn();
        }
        played
    }

    fn reset(&mut self) {
        self.deep.reset();
        self.heard = 0.;
        self.left = self.block;
        self.level = QUIETEST;
        self.open = 0.;
        self.known = 0.;
        self.before = 0.;
        self.after = 0.;
        self.saved = 0.;
        self.came = 0.;
        self.went = 0.;
        self.gain = 1.;
        self.step = 0.;
    }
}

#[inline]
fn power([left, right]: Frame) -> f32 {
    ((left * left + right * right) / 2.).min(LOUDEST)
}

fn decibels(power: f32) -> f32 {
    10. * power.max(NOTHING).log10()
}

fn over(level: f32) -> f32 {
    let past = level - PRESSED_FROM;
    match past.abs() * 2. < KNEE {
        true => (past + KNEE / 2.).powi(2) / (2. * KNEE),
        false => past.max(0.),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{RATES, decibels, noise, only, power};
    use super::super::{Effect, render};

    #[test]
    fn loud_and_quiet_come_closer_and_nothing_gets_louder_overall() {
        for rate in RATES {
            let passage = rate as usize * 3;
            let part = passage * 2;
            let dry: Vec<f32> = noise(passage * 5, 5)
                .into_iter()
                .enumerate()
                .map(|(at, sample)| {
                    sample
                        * match at / part {
                            4 => 1e-4,
                            loud if loud % 2 == 0 => 0.4,
                            _ => 0.03,
                        }
                })
                .collect();
            for strength in [0.6, 1.] {
                let mut wet = dry.clone();
                render(&mut wet, rate, 2, only(Effect::NightMode, strength));
                let late = |samples: &[f32], at: usize| {
                    let end = part * (at + 1);
                    decibels(power(&samples[end - rate as usize..end]))
                };
                let gap = |samples: &[f32]| late(samples, 2) - late(samples, 3);
                assert!(
                    gap(&wet) < gap(&dry) - 10. * strength,
                    "{rate} Hz: {} from {}",
                    gap(&wet),
                    gap(&dry)
                );
                assert!(late(&wet, 3) > late(&dry, 3) + 1.);
                assert!(late(&wet, 4) <= late(&dry, 4), "the hiss came up");
                assert!(power(&wet) <= power(&dry));
            }
        }
    }

    #[test]
    fn quiet_music_alone_is_not_made_louder() {
        for level in [0.003, 0.03, 0.3] {
            let dry: Vec<f32> = noise(48_000 * 6, 8).iter().map(|it| it * level).collect();
            let mut wet = dry.clone();
            render(&mut wet, 48_000, 2, only(Effect::NightMode, 1.));
            assert!(power(&wet) <= power(&dry));
        }
    }
}
