use std::time::Duration;

use gpui::{Context, Entity, Subscription, Task};
use music::effects::{Dose, Doses, Effect, EffectsWriter};

use crate::{AppSettings, Reloaded};

const GLIDE_STORE: Duration = Duration::from_millis(300);

pub struct Effects {
    settings: Entity<AppSettings>,
    writer: EffectsWriter,
    store: Option<Task<()>>,
    _reloaded: Subscription,
}

impl Effects {
    pub fn new(settings: Entity<AppSettings>, cx: &mut Context<Self>) -> Self {
        let reloaded = cx.subscribe(&settings, |this, settings, _: &Reloaded, cx| {
            this.store = None;
            this.writer.set_all(settings.read(cx).effects());
            this.writer.set_turn(settings.read(cx).circling_turn());
            cx.notify();
        });
        let mut writer = EffectsWriter::new(settings.read(cx).effects());
        writer.set_turn(settings.read(cx).circling_turn());
        Self {
            writer,
            settings,
            store: None,
            _reloaded: reloaded,
        }
    }

    pub(crate) fn reader(&self) -> music::Effects {
        self.writer.reader()
    }

    pub fn dose(&self, effect: Effect) -> Dose {
        self.writer.dose(effect)
    }

    pub fn doses(&self) -> &Doses {
        self.writer.doses()
    }

    pub fn heard(&self) -> impl Iterator<Item = Effect> {
        Effect::ALL
            .into_iter()
            .filter(|effect| self.dose(*effect).heard())
    }

    pub fn on_count(&self) -> usize {
        self.doses().iter().filter(|dose| dose.on()).count()
    }

    pub fn engaged(&self) -> bool {
        self.on_count() > 0
    }

    pub fn set_on(&mut self, effect: Effect, on: bool, cx: &mut Context<Self>) {
        let strength = self.dose(effect).strength();
        self.writer.set(effect, Dose::new(on, strength));
        self.save(cx);
    }

    pub fn take(&mut self, carried: &[(Effect, f32)], cx: &mut Context<Self>) {
        if carried.is_empty() {
            return;
        }
        for &(effect, strength) in carried {
            self.writer.set(effect, Dose::new(true, strength));
        }
        self.save(cx);
    }

    pub fn glide_strength(&mut self, effect: Effect, strength: f32, cx: &mut Context<Self>) {
        let dose = self.dose(effect);
        let glided = Dose::new(dose.on(), strength);
        if glided == dose {
            return;
        }
        self.writer.set(effect, glided);
        self.save_later(cx);
    }

    pub fn turn(&self) -> f32 {
        self.writer.turn()
    }

    pub fn glide_turn(&mut self, turn: f32, cx: &mut Context<Self>) {
        if turn == self.turn() {
            return;
        }
        self.writer.set_turn(turn);
        self.save_later(cx);
    }

    fn save_later(&mut self, cx: &mut Context<Self>) {
        self.store = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(GLIDE_STORE).await;
            this.update(cx, |this, cx| this.save(cx)).ok();
        }));
        cx.notify();
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        self.store = None;
        let (doses, turn) = (*self.writer.doses(), self.writer.turn());
        self.settings
            .update(cx, |settings, cx| settings.set_effects(&doses, turn, cx));
        cx.notify();
    }
}
