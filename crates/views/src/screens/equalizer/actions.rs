use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{AnyElement, Context, div};
use i18n::t;
use ui::Button;

use super::EqualizerView;

impl EqualizerView {
    pub(super) fn sound_actions(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .id("equalizer-sound-actions")
            .role(Role::Group)
            .aria_label(t!("equalizer-sound-actions"))
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(
                Button::new("equalizer-dice")
                    .small()
                    .outline()
                    .icon("icons/shuffle.svg")
                    .label(t!("equalizer-dice"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.equalizer
                            .update(cx, |equalizer, cx| equalizer.roll(cx))
                    })),
            )
            .into_any_element()
    }
}
