use gpui::{App, Context};
use music::equalizer::{Curve, Edit};

use super::Equalizer;

pub(super) struct Step {
    curve: Curve,
    place: Place,
}

enum Place {
    Playing,
    Dice,
    Named(String),
}

impl Equalizer {
    pub fn roll(&mut self, cx: &mut Context<Self>) {
        self.store_glided(cx);
        let settings = self.settings.read(cx);
        let on_scratch = settings.equalizer_scratch() == Some(settings.equalizer_profile());
        let elsewhere = (!on_scratch).then(|| self.step(true, cx));
        self.keep_edited(cx);
        let before = elsewhere.unwrap_or_else(|| self.step(true, cx));
        let curve = self.dice.roll(self.writer.curve());
        self.history.record(before);
        self.play_roll(curve, cx);
        if !self.enabled() {
            self.set_enabled(true, cx);
        }
    }

    pub fn undo(&mut self, cx: &mut Context<Self>) {
        let Some(step) = self.history.undo.pop() else {
            return;
        };
        let current = self.step(!matches!(step.place, Place::Playing), cx);
        self.history.redo.push(current);
        self.restore(step, cx);
    }

    pub fn redo(&mut self, cx: &mut Context<Self>) {
        let Some(step) = self.history.redo.pop() else {
            return;
        };
        let current = self.step(!matches!(step.place, Place::Playing), cx);
        self.history.undo.push(current);
        self.restore(step, cx);
    }

    pub(super) fn step(&self, switching: bool, cx: &App) -> Step {
        let settings = self.settings.read(cx);
        let on_scratch = settings.equalizer_scratch() == Some(settings.equalizer_profile());
        let place = match on_scratch && settings.equalizer_dice() {
            true => Place::Dice,
            false if switching => Place::Named(settings.equalizer_profile_name().to_owned()),
            false => Place::Playing,
        };
        Step {
            curve: self.writer.curve().clone(),
            place,
        }
    }

    fn restore(&mut self, step: Step, cx: &mut Context<Self>) {
        let Step { curve, place } = step;
        match place {
            Place::Playing => self.replace_curve(curve, cx),
            Place::Dice => self.play_roll(curve, cx),
            Place::Named(name) => match self.settings.read(cx).equalizer_profile_named(&name) {
                Some(index) => {
                    self.settings.update(cx, |settings, cx| {
                        settings.select_equalizer_profile(index, cx)
                    });
                    let curve = self.settings.read(cx).equalizer_curve();
                    self.hear(curve, cx);
                }
                None => {
                    self.settings.update(cx, |settings, cx| {
                        settings.select_equalizer_scratch(&curve, cx);
                        settings.set_equalizer_curve(&curve, cx);
                    });
                    self.hear(curve, cx);
                }
            },
        }
    }

    fn play_roll(&mut self, curve: Curve, cx: &mut Context<Self>) {
        self.settings
            .update(cx, |settings, cx| settings.play_equalizer_dice(&curve, cx));
        self.hear(curve, cx);
    }

    fn hear(&mut self, curve: Curve, cx: &mut Context<Self>) {
        self.glide_store = None;
        self.writer.set_curve(curve, Edit::Replace);
        self.overload.settle(std::time::Instant::now());
        cx.notify();
    }
}
