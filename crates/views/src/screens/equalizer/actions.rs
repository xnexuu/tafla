use gpui::{ClipboardItem, Context};
use i18n::t;
use music::equalizer::Curve;
use state::{BadCode, Outcome, SoundCode, Toast, Toasts};

use super::{EqualizerView, effect_name};
use crate::shared::equalizer::{OwnSound, sound_name};

impl EqualizerView {
    pub(super) fn copy_playing_code(&mut self, cx: &mut Context<Self>) {
        let name = sound_name(self.settings.read(cx));
        let curve = self.equalizer.read(cx).curve().clone();
        self.copy_code(&name, curve, cx);
    }

    pub(super) fn copy_own_code(&mut self, own: &OwnSound, cx: &mut Context<Self>) {
        let settings = self.settings.read(cx);
        if own.index == settings.equalizer_profile() {
            self.copy_playing_code(cx);
            return;
        }
        let stored = settings.equalizer_profiles().nth(own.index);
        if stored != Some(own.stored.as_str()) {
            return;
        }
        if let Some(curve) = settings.equalizer_profile_curve(own.index) {
            self.copy_code(&own.label, curve, cx);
        }
    }

    fn copy_code(&mut self, name: &str, curve: Curve, cx: &mut Context<Self>) {
        let effects = self.effects.read(cx);
        let code = SoundCode::new(
            name,
            curve,
            effects.doses(),
            effects.turn(),
            effects.tempo(),
        )
        .write();
        cx.write_to_clipboard(ClipboardItem::new_string(code));
        Toasts::show(Outcome::Done, "equalizer-code-copied", cx);
    }

    pub(super) fn paste_code(&mut self, cx: &mut Context<Self>) {
        let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            Toasts::show(Outcome::Failed, "equalizer-paste-empty", cx);
            return;
        };
        let sound = match SoundCode::read(&text) {
            Ok(sound) => sound,
            Err(bad) => {
                let key = match bad {
                    BadCode::Missing => "equalizer-code-missing",
                    BadCode::Newer => "equalizer-code-newer",
                    BadCode::Damaged => "equalizer-code-damaged",
                };
                Toasts::show(Outcome::Failed, key, cx);
                return;
            }
        };
        let name = match sound.name.is_empty() {
            true => t!("equalizer-profile-pasted").to_string(),
            false => sound.name,
        };
        self.equalizer.update(cx, |equalizer, cx| {
            equalizer.add_profile(&name, sound.curve, cx);
            if !equalizer.enabled() {
                equalizer.set_enabled(true, cx);
            }
        });
        self.effects.update(cx, |effects, cx| {
            effects.take(&sound.effects, sound.turn, sound.tempo, cx)
        });
        let shown = self.settings.read(cx).equalizer_profile_name().to_owned();
        let toast = match sound.effects.is_empty() && sound.tempo.is_none() {
            true => Toast::new(Outcome::Done, "equalizer-code-pasted").name(shown),
            false => {
                let effects: Vec<String> = sound
                    .effects
                    .iter()
                    .map(|(effect, _)| effect_name(*effect))
                    .chain(sound.tempo.map(|_| t!("equalizer-tempo")))
                    .map(|name| name.to_string())
                    .collect();
                Toast::new(Outcome::Done, "equalizer-code-pasted-effects")
                    .name(shown)
                    .detail(effects.join(", "))
            }
        };
        Toasts::post(toast, cx);
    }
}
