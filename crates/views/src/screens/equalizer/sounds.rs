use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, MouseButton, MouseDownEvent, Window, div};
use ui::{ActiveTheme as _, Button, Label};

use super::{EqualizerView, surface};
use crate::shared::equalizer::{OwnSound, sound_chips};

impl EqualizerView {
    pub(super) fn sounds(&mut self, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let mut own = Vec::new();
        let mut built_in = Vec::new();
        for (chip, sound) in sound_chips(&self.equalizer, &self.settings, cx) {
            match sound {
                Some(sound) => own.push(self.own_chip(chip, sound, cx)),
                None => built_in.push(chip.into_any_element()),
            }
        }
        surface(cx)
            .gap(cx.theme().metrics.pad * 2.)
            .when(!own.is_empty(), |card| {
                card.child(group("equalizer-sounds-own", own))
            })
            .child(group("equalizer-sounds-built-in", built_in))
            .into_any_element()
    }

    fn own_chip(&self, chip: Button, own: OwnSound, cx: &mut Context<Self>) -> AnyElement {
        div()
            .max_w_full()
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    window.prevent_default();
                    cx.stop_propagation();
                    this.sound_menu = Some((own.clone(), event.position));
                    cx.notify();
                }),
            )
            .child(chip.max_w_full())
            .into_any_element()
    }
}

fn group(key: &'static str, chips: Vec<AnyElement>) -> Div {
    let label = i18n::lookup(key, None);
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(Label::new(label.clone()).eyebrow().heading(key, 2))
        .child(
            div()
                .id((key, 0_usize))
                .role(Role::Group)
                .aria_label(label)
                .flex()
                .flex_wrap()
                .gap_2()
                .children(chips),
        )
}
