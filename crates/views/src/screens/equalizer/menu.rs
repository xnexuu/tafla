use gpui::prelude::*;
use gpui::{AnyElement, Context, Window, div};
use i18n::t;
use ui::{Button, MenuItem, Picker, Switch};

use super::EqualizerView;

const MORE: &str = "equalizer-more";

impl EqualizerView {
    pub(super) fn toolbar(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let on = self.equalizer.read(cx).enabled();
        let (undo, redo) = self.equalizer.read(cx).history();
        let action = |id: &'static str, icon: &'static str, tooltip: &'static str| {
            Button::new(id).ghost().icon(icon).tooltip(tooltip)
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .child(self.compare_button(window, cx))
            .child(self.more(cx))
            .child(
                action("equalizer-undo", "icons/undo-2.svg", "common-undo")
                    .disabled(!undo)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.equalizer
                            .update(cx, |equalizer, cx| equalizer.undo(cx))
                    })),
            )
            .child(
                action("equalizer-redo", "icons/redo-2.svg", "common-redo")
                    .disabled(!redo)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.equalizer
                            .update(cx, |equalizer, cx| equalizer.redo(cx))
                    })),
            )
            .child(
                div().ml_2().child(
                    Switch::new("equalizer-enabled", on)
                        .name(t!("settings-equalizer"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.equalizer
                                .update(cx, |equalizer, cx| equalizer.set_enabled(!on, cx))
                        })),
                ),
            )
            .into_any_element()
    }

    fn more(&self, cx: &mut Context<Self>) -> Picker {
        let settings = self.settings.read(cx);
        let only = settings.equalizer_profiles().count() < 2;
        let built_in = settings.equalizer_scratch() == Some(settings.equalizer_profile());
        let unnamed = built_in || !settings.equalizer_saved();
        let trigger = Button::new("equalizer-more-button")
            .ghost()
            .icon("icons/ellipsis.svg")
            .tooltip("equalizer-more");
        let item =
            |id: &'static str, label, icon: &'static str| MenuItem::new(id, label).icon(icon);

        Picker::face(MORE, &self.popovers, trigger)
            .name(t!("equalizer-more"))
            .large()
            .fit()
            .items([
                item("equalizer-dice", t!("equalizer-dice"), "icons/dice.svg").on_click(
                    cx.listener(|this, _, _, cx| {
                        this.equalizer
                            .update(cx, |equalizer, cx| equalizer.roll(cx))
                    }),
                ),
                item(
                    "equalizer-match",
                    t!("equalizer-match"),
                    "icons/sparkles.svg",
                )
                .on_click(cx.listener(|this, _, _, cx| this.open_match(cx))),
                MenuItem::separator("equalizer-more-sound"),
                item(
                    "equalizer-save-as",
                    t!("equalizer-save-as"),
                    "icons/plus.svg",
                )
                .on_click(cx.listener(|this, _, window, cx| this.open_save(window, cx))),
                item(
                    "equalizer-rename",
                    t!("equalizer-rename"),
                    "icons/pencil.svg",
                )
                .when(unnamed, MenuItem::disabled)
                .on_click(cx.listener(|this, _, window, cx| this.open_rename(window, cx))),
                item(
                    "equalizer-delete",
                    t!("equalizer-delete"),
                    "icons/trash-2.svg",
                )
                .when(only || built_in, MenuItem::disabled)
                .on_click(cx.listener(|this, _, _, cx| this.delete(cx))),
                MenuItem::separator("equalizer-more-codes"),
                item(
                    "equalizer-code-copy",
                    t!("equalizer-code-copy"),
                    "icons/copy.svg",
                )
                .on_click(cx.listener(|this, _, _, cx| this.copy_playing_code(cx))),
                item(
                    "equalizer-code-paste",
                    t!("equalizer-code-paste"),
                    "icons/clipboard-paste.svg",
                )
                .on_click(cx.listener(|this, _, _, cx| this.paste_code(cx))),
                MenuItem::separator("equalizer-more-transfer"),
                item(
                    "equalizer-import-file",
                    t!("equalizer-import-file"),
                    "icons/download.svg",
                )
                .on_click(cx.listener(|this, _, _, cx| this.import_file(cx))),
                item(
                    "equalizer-export-file",
                    t!("equalizer-export-file"),
                    "icons/upload.svg",
                )
                .on_click(cx.listener(|this, _, _, cx| this.export_file(cx))),
                item(
                    "equalizer-paste",
                    t!("equalizer-paste"),
                    "icons/clipboard-paste.svg",
                )
                .on_click(cx.listener(|this, _, _, cx| this.paste(cx))),
                item("equalizer-copy", t!("equalizer-copy"), "icons/copy.svg")
                    .on_click(cx.listener(|this, _, _, cx| this.copy(cx))),
            ])
    }
}
