use gpui::prelude::*;
use gpui::{AnyElement, Context, SharedString, Window, div};
use i18n::t;
use router::{Destination, EqualizerPage, navigate};
use state::Fetch;
use ui::{ActiveTheme as _, Button};

use super::{EqualizerView, effect_name, surface};
use crate::shared::row_button::RowButton as _;

pub(super) const INDENT: f32 = 3.5;

impl EqualizerView {
    pub(super) fn links(&mut self, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let link = |page: EqualizerPage, icon: &'static str, detail: SharedString| {
            Button::new(page.key())
                .icon(icon)
                .label(i18n::lookup(page.key(), None))
                .detail(detail)
                .drill(cx)
                .on_click(move |_, _, cx| navigate(Destination::Equalizer(page), cx))
        };
        let headphones = link(
            EqualizerPage::Headphones,
            "icons/headphones.svg",
            self.headphones_said(cx),
        );
        let effects = link(
            EqualizerPage::Effects,
            "icons/audio-lines.svg",
            self.effects_said(cx),
        );
        let rules = link(
            EqualizerPage::Rules,
            "icons/monitor-speaker.svg",
            match self.settings.read(cx).equalizer_rules().len() {
                0 => t!("equalizer-rules-none"),
                count => t!("equalizer-rules-count", count = count),
            },
        );
        let offer = self
            .offer(cx)
            .map(|offer| offer.pl(cx.theme().metrics.pad * INDENT).pb_3());
        surface(cx)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(headphones)
                    .children(offer)
                    .child(effects)
                    .children(self.spotify_row(cx))
                    .child(rules),
            )
            .into_any_element()
    }

    fn headphones_said(&self, cx: &Context<Self>) -> SharedString {
        let equalizer = self.equalizer.read(cx);
        if let Some((model, Fetch::Loading)) = equalizer.picking() {
            return model.name().to_owned().into();
        }
        match equalizer.headphones(cx) {
            Some(worn) if worn.on => worn.model.into(),
            Some(worn) => t!("equalizer-headphones-off-short", model = worn.model),
            None => t!("equalizer-headphones-unset"),
        }
    }

    fn effects_said(&self, cx: &Context<Self>) -> SharedString {
        let effects = self.effects.read(cx);
        let on: Vec<String> = music::effects::Effect::SHOWN
            .into_iter()
            .filter(|effect| effects.dose(*effect).on())
            .map(effect_name)
            .chain(effects.knob_parked().then(|| t!("equalizer-knob")))
            .chain(effects.tempo().changes().then(|| t!("equalizer-tempo")))
            .map(String::from)
            .collect();
        match on.is_empty() {
            true => t!("equalizer-effects-none"),
            false => on.join(", ").into(),
        }
    }
}
