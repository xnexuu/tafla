use gpui::Context;
use logic::taste::{Side, Taste};
use music::audition::{AuditionWriter, Pick};
use music::equalizer::{Correction, Curve};

#[derive(Default)]
pub struct Audition {
    writer: AuditionWriter,
    trial: Option<Trial>,
}

struct Trial {
    taste: Taste,
    side: Side,
    heard: [bool; 2],
}

impl Audition {
    pub(crate) fn reader(&self) -> music::Audition {
        self.writer.reader()
    }

    pub fn listen(&mut self, on: bool, cx: &mut Context<Self>) {
        self.writer.set_armed(on);
        if !on {
            self.compare(false, cx);
            self.end_trial(cx);
        }
    }

    pub fn comparing(&self) -> bool {
        self.writer.pick() == Pick::Dry
    }

    pub fn compare(&mut self, on: bool, cx: &mut Context<Self>) {
        if on != self.comparing() && self.trial.is_none() {
            self.writer.choose(match on {
                true => Pick::Dry,
                false => Pick::Usual,
            });
            cx.notify();
        }
    }

    pub fn trial(&self) -> Option<&Taste> {
        self.trial.as_ref().map(|trial| &trial.taste)
    }

    pub fn side(&self) -> Option<Side> {
        self.trial.as_ref().map(|trial| trial.side)
    }

    pub fn heard_both(&self) -> bool {
        self.trial
            .as_ref()
            .is_some_and(|trial| trial.heard == [true; 2])
    }

    pub fn correct(&mut self, correction: Option<&Correction>) {
        self.writer.correct(correction);
    }

    pub fn start_trial(&mut self, cx: &mut Context<Self>) {
        self.begin_trial(fastrand::u64(..), cx);
    }

    fn begin_trial(&mut self, seed: u64, cx: &mut Context<Self>) {
        self.compare(false, cx);
        self.trial = Some(Trial {
            taste: Taste::new(seed),
            side: Side::A,
            heard: [true, false],
        });
        self.play_round(cx);
    }

    pub fn hear(&mut self, side: Side, cx: &mut Context<Self>) {
        if let Some(trial) = &mut self.trial {
            trial.side = side;
            trial.heard[side as usize] = true;
            self.writer.choose(pick(side));
            cx.notify();
        }
    }

    pub fn answer(&mut self, chosen: Option<Side>, cx: &mut Context<Self>) {
        if let Some(trial) = &mut self.trial {
            trial.taste.answer(chosen);
            trial.side = Side::A;
            trial.heard = [true, false];
            self.play_round(cx);
        }
    }

    pub fn end_trial(&mut self, cx: &mut Context<Self>) {
        if self.trial.take().is_some() {
            self.writer.finish();
            cx.notify();
        }
    }

    fn play_round(&mut self, cx: &mut Context<Self>) {
        let Some(trial) = &self.trial else {
            return;
        };
        let [first, second] = match trial.taste.finished() {
            true => [trial.taste.result(), Curve::bands(&[])],
            false => [Side::A, Side::B].map(|side| trial.taste.candidate(side)),
        };
        self.writer.try_out(first, second);
        self.writer.choose(pick(trial.side));
        cx.notify();
    }
}

fn pick(side: Side) -> Pick {
    match side {
        Side::A => Pick::First,
        Side::B => Pick::Second,
    }
}

#[cfg(test)]
mod tests {
    use gpui::{AppContext as _, TestAppContext};

    use super::*;

    #[gpui::test]
    fn a_trial_ends_with_the_page_and_compare_waits_for_it(cx: &mut TestAppContext) {
        let audition = cx.new(|_| Audition::default());
        audition.update(cx, |audition, cx| {
            audition.listen(true, cx);
            audition.compare(true, cx);
            assert!(audition.comparing());
            audition.begin_trial(5, cx);
            assert!(!audition.comparing() && !audition.heard_both());
            audition.compare(true, cx);
            assert_eq!(audition.writer.pick(), Pick::First);
            audition.hear(Side::B, cx);
            assert!(audition.heard_both());
            audition.answer(Some(Side::B), cx);
            assert!(!audition.heard_both());
            assert_eq!(audition.trial().map(Taste::round), Some(1));
            audition.listen(false, cx);
            assert!(audition.trial().is_none() && !audition.writer.trying());
            assert_eq!(audition.writer.pick(), Pick::Usual);
        });
    }
}
