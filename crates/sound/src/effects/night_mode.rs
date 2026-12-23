use super::parts::{Filter, Frame, Overtones, Pole, Sounding, calm, eased, settling};

const DEEP: f32 = 105.;
const SHAVED: f32 = -11.;
const BRIGHT: f32 = 4_800.;
const SOFTENED: f32 = -6.;
const EVEN: f32 = 0.707;
const STANDING_IN: f32 = 0.55;
const BETWEEN: f32 = 700.;
const CLOSER: f32 = 0.45;
const SLOPE: f32 = 0.72;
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
const MOST: f32 = 13.;
const SPARE: f32 = 1.;
const LOUDEST: f32 = 16.;
const NOTHING: f32 = 1e-12;

pub(super) struct NightMode {
    deep: Filter,
    shaved: f32,
    bright: Filter,
    softened: f32,
    overtones: Overtones,
    standing_in: f32,
    between: Pole,
    closer: f32,
    strength: f32,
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
            deep: Filter::default(),
            shaved: 1.,
            bright: Filter::default(),
            softened: 1.,
            overtones: Overtones::default(),
            standing_in: 0.,
            between: Pole::default(),
            closer: 0.,
            strength: 0.,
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
        let full = SLOPE * over(self.level - usual);
        let pressed = full * self.strength;
        let share = eased((now - usual - LIFTED.0) / (LIFTED.1 - LIFTED.0));
        self.open += (share - self.open) * self.opening;

        let came = self.came / self.block as f32;
        let went = self.went / self.block as f32;
        let quieted = came * 10f32.powf(-full / 10.);
        self.known += (1. - self.known) * self.remembering;
        self.before = calm(self.before + (came - self.before) * self.remembering);
        self.after = calm(self.after + (quieted - self.after) * self.remembering);
        self.saved += f64::from(came - went);
        let lost = decibels(self.before) - decibels(self.after);
        let afforded = match self.before > NOTHING {
            true => (self.saved as f32 / (self.before * self.spare)).clamp(0., 1.),
            false => 0.,
        };
        let lift = (lost * RESTORED).clamp(0., MOST) * self.strength * self.open * afforded;

        let wanted = 10f32.powf((lift - pressed) / 20.);
        self.step = (wanted - self.gain) / self.block as f32;
        self.left = self.block;
        self.came = 0.;
        self.went = 0.;
    }
}

impl NightMode {
    #[inline]
    fn mellowed(&mut self, frame: Frame) -> Frame {
        let middle = (frame[0] + frame[1]) / 2.;
        let side = (frame[0] - frame[1]) / 2.;
        let side = side - self.between.low([side, 0.])[0] * self.closer;
        let near = [middle + side, middle - side];
        let deep = self.deep.split(near).low_shelf(self.shaved);
        let bright = self.bright.split(near).high_shelf(self.softened);
        let stand_in = self.overtones.of(middle) * self.standing_in;
        std::array::from_fn(|at| near[at] + deep[at] + bright[at] + stand_in)
    }
}

impl Sounding for NightMode {
    fn set_rate(&mut self, rate: f32) {
        self.deep.tune(DEEP, EVEN, rate);
        self.bright.tune(BRIGHT, EVEN, rate);
        self.overtones.tune(rate);
        self.between.tune(BETWEEN, rate);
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
        self.strength = strength;
        self.shaved = 10f32.powf(SHAVED * strength / 20.);
        self.softened = 10f32.powf(SOFTENED * strength / 20.);
        self.standing_in = STANDING_IN * strength;
        self.closer = CLOSER * strength;
    }

    #[inline]
    fn process(&mut self, frame: Frame) -> Frame {
        let kept = self.mellowed(frame);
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
        self.bright.reset();
        self.overtones.reset();
        self.between.reset();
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
    use super::super::tests::{RATES, channel, decibels, noise, only, power, sine, tone};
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
    fn deep_bass_and_sharp_treble_soften_while_voices_stay() {
        for rate in RATES {
            let change = |hz: f32| {
                let mut wet = sine(rate, hz, 0.02, 3.);
                render(&mut wet, rate, 2, only(Effect::NightMode, 1.));
                let late = channel(&wet, 0).split_off(rate as usize * 2);
                2. * decibels(tone(&late, rate, hz) / 0.02)
            };
            let voice = change(900.);
            assert!(change(45.) < voice - 7., "{rate} Hz: {}", change(45.));
            assert!(
                change(11_000.) < voice - 4.,
                "{rate} Hz: {}",
                change(11_000.)
            );
            assert!(voice.abs() < 2., "{rate} Hz: {voice}");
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
