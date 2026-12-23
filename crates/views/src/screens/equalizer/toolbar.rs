use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, KeyDownEvent, KeyUpEvent, MouseButton, MouseMoveEvent, Window, div,
};
use i18n::t;
use input::HOLD_CONTEXT;
use ui::{ActiveTheme as _, Button};

use super::EqualizerView;

fn holds(key: &str) -> bool {
    matches!(key, "space" | "enter")
}

impl EqualizerView {
    pub(super) fn comparable(&self, cx: &App) -> bool {
        self.equalizer.read(cx).enabled() || self.effects.read(cx).engaged()
    }

    pub(super) fn compare(&mut self, on: bool, cx: &mut Context<Self>) -> bool {
        let was = self.audition.read(cx).comparing();
        let on = on && self.comparable(cx);
        self.keyed &= on;
        if on != was {
            self.audition
                .update(cx, |audition, cx| audition.compare(on, cx));
            cx.notify();
        }
        was
    }

    pub(super) fn watch_hold(&self, window: &mut Window, cx: &mut Context<Self>) {
        cx.on_blur(&self.hold, window, |this, _, cx| {
            this.compare(false, cx);
        })
        .detach();
        cx.observe_window_activation(window, |this, window, cx| {
            if !window.is_window_active() {
                this.compare(false, cx);
            }
        })
        .detach();
    }

    pub(super) fn compare_button(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.theme();
        let held = self.audition.read(cx).comparing();
        let labels = [t!("equalizer-compare"), t!("equalizer-comparing")];
        let button = Button::new("equalizer-compare")
            .small()
            .outline()
            .icon("icons/volume-2.svg")
            .label(labels[usize::from(held)].clone())
            .reserve(labels.clone())
            .name(labels[0].clone())
            .toggled(held)
            .selected(held);
        if !self.comparable(cx) {
            return button
                .disabled(true)
                .reason(t!("equalizer-compare-off"))
                .into_any_element();
        }
        button
            .tooltip("equalizer-compare-detail")
            .track_focus(&self.hold)
            .key_context(HOLD_CONTEXT)
            .focus_visible(move |style| style.border_color(theme.primary))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    window.focus(&this.hold, cx);
                    this.compare(true, cx);
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.compare(false, cx);
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.compare(false, cx);
                }),
            )
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                let stroke = &event.keystroke;
                if holds(&stroke.key) && !stroke.modifiers.modified() {
                    cx.stop_propagation();
                    this.keyed = true;
                    this.compare(true, cx);
                }
            }))
            .on_key_up(cx.listener(|this, event: &KeyUpEvent, _, cx| {
                if holds(&event.keystroke.key) {
                    this.compare(false, cx);
                }
            }))
            .into_any_element()
    }

    pub(super) fn sound_tools(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(self.match_button(cx))
            .into_any_element()
    }

    pub(super) fn let_go(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if !self.keyed && event.pressed_button != Some(MouseButton::Left) {
            self.compare(false, cx);
        }
    }
}
