use gpui::{App, Context};
use music::equalizer::{Curve, Edit};

use super::{Equalizer, UNDO_STEPS};

pub(super) struct Step {
    id: u64,
    place: Place,
    curve: Curve,
    unsaved: Option<Curve>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    BuiltIn,
    Dice,
    Unsaved,
    Named(String),
}

/// The playing profile's curves from before each edit and from before each undo, newest last.
/// It is kept in memory only.
#[derive(Default)]
pub(super) struct History {
    undo: Vec<Step>,
    redo: Vec<Step>,
    recorded: u64,
}

impl History {
    /// Remembers `step`, what an edit is about to replace, and forgets what was undone.
    pub(super) fn record(&mut self, step: Step) {
        if self.undo.len() == UNDO_STEPS {
            self.undo.remove(0);
        }
        self.recorded += 1;
        self.undo.push(Step {
            id: self.recorded,
            ..step
        });
        self.redo.clear();
    }

    pub(super) fn latest(&self) -> Option<u64> {
        self.undo.last().map(|step| step.id)
    }

    pub(super) fn open(&self) -> (bool, bool) {
        (!self.undo.is_empty(), !self.redo.is_empty())
    }

    pub(super) fn rename(&mut self, from: &str, to: &str) {
        for step in self.undo.iter_mut().chain(&mut self.redo) {
            if let Place::Named(name) = &mut step.place
                && name == from
            {
                *name = to.to_owned();
            }
        }
    }

    pub(super) fn forget(&mut self, gone: &str) {
        let stays = |step: &Step| !matches!(&step.place, Place::Named(name) if name == gone);
        self.undo.retain(stays);
        self.redo.retain(stays);
    }
}

impl Equalizer {
    pub fn roll(&mut self, cx: &mut Context<Self>) {
        self.store_glided(cx);
        self.history.record(self.step(cx));
        self.picks += 1;
        self.keep_edited(cx);
        let curve = self.dice.roll(self.writer.curve());
        self.settings.update(cx, |settings, cx| {
            settings.play_equalizer_scratch(&curve, true, cx)
        });
        self.hear(curve, cx);
        if !self.enabled() {
            self.set_enabled(true, cx);
        }
    }

    pub fn undo(&mut self, cx: &mut Context<Self>) {
        self.store_glided(cx);
        let Some(step) = self.history.undo.pop() else {
            return;
        };
        let current = Step {
            id: step.id,
            ..self.step(cx)
        };
        self.history.redo.push(current);
        self.restore(step, cx);
    }

    pub(super) fn undo_back_to(&mut self, id: u64, cx: &mut Context<Self>) {
        while self.history.undo.iter().any(|step| step.id == id) {
            self.undo(cx);
        }
    }

    pub fn redo(&mut self, cx: &mut Context<Self>) {
        self.store_glided(cx);
        let Some(step) = self.history.redo.pop() else {
            return;
        };
        let current = Step {
            id: step.id,
            ..self.step(cx)
        };
        self.history.undo.push(current);
        self.restore(step, cx);
    }

    pub(super) fn step(&self, cx: &App) -> Step {
        let settings = self.settings.read(cx);
        Step {
            id: 0,
            place: settings.equalizer_place(),
            curve: self.writer.curve().clone(),
            unsaved: settings
                .equalizer_unsaved()
                .and_then(|index| settings.equalizer_profile_curve(index)),
        }
    }

    fn restore(&mut self, step: Step, cx: &mut Context<Self>) {
        let name = i18n::lookup("settings-equalizer-custom", None);
        if step.place != self.settings.read(cx).equalizer_place() {
            self.picks += 1;
        }
        self.settings.update(cx, |settings, cx| {
            settings.restore_equalizer(&step.place, &step.curve, step.unsaved.as_ref(), &name, cx)
        });
        self.hear(step.curve, cx);
    }

    pub(super) fn hear(&mut self, curve: Curve, cx: &mut Context<Self>) {
        self.glide_store = None;
        self.writer.set_curve(curve, Edit::Replace);
        self.overload.settle(std::time::Instant::now());
        cx.notify();
    }
}
