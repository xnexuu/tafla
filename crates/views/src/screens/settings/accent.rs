use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, Hsla, Pixels, Window, div, px};
use i18n::t;
use state::AppStyle;
use ui::{
    ActiveTheme as _, Button, CONTROL_CONTEXT, CoverStrength, Look, Swatch, Theme, read_hex,
    write_hex,
};

use super::rows::Announced as _;
use super::{Row, SettingsView};

pub(super) const PRESETS: [(&str, &str); 10] = [
    ("accent-raspberry", "#e84a7f"),
    ("accent-coral", "#f4694c"),
    ("accent-orange", "#f08a24"),
    ("accent-yellow", "#e8b91c"),
    ("accent-green", "#3fa95b"),
    ("accent-teal", "#17a398"),
    ("accent-sky", "#2f9be0"),
    ("accent-blue", "#4a6cf0"),
    ("accent-violet", "#8a5cf0"),
    ("accent-grey", "#8a8f98"),
];
const DOT: Pixels = px(12.);

impl SettingsView {
    pub(super) fn repaint(&self, fade: bool, cx: &mut Context<Self>) {
        let look = self.look(cx);
        let overrides = self.settings.read(cx).theme_overrides();
        match fade {
            true => Theme::fade(look, &overrides, cx),
            false => Theme::set(look, &overrides, cx),
        }
    }

    pub(super) fn wear_accent(&mut self, accent: Option<Hsla>, fade: bool, cx: &mut Context<Self>) {
        self.settings
            .update(cx, |settings, cx| settings.set_accent(accent, cx));
        self.repaint(fade, cx);
        cx.notify();
    }

    fn accent_shown(&self, accent: Hsla, cx: &Context<Self>) -> Hsla {
        let look = self.look(cx);
        let overrides = self.settings.read(cx).theme_overrides();
        Theme::for_look(
            Look {
                kind: look.kind.resolved(cx),
                accent: Some(accent),
                ..look
            },
            &overrides,
        )
        .primary
    }

    pub(super) fn accent_row(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.theme();
        let (chosen, covered) = {
            let settings = self.settings.read(cx);
            (
                settings.accent(),
                settings.adaptive_theme() && settings.style() == AppStyle::Panels,
            )
        };
        let written = chosen.map(write_hex);
        let preset = |hex: &str| written.as_deref() == Some(hex);
        let own = chosen.is_some() && !PRESETS.iter().any(|(_, hex)| preset(hex));
        let open = self.accent_open;
        let count = PRESETS.len();

        let from_theme = self.reachable(
            "accent-from-theme",
            Button::new("accent-from-theme")
                .label(t!("settings-accent-from-theme"))
                .small()
                .outline()
                .selected(chosen.is_none())
                .toggled(chosen.is_none())
                .on_click(cx.listener(|this, _, _, cx| {
                    this.accent_open = false;
                    this.remeasure(cx);
                    this.wear_accent(None, true, cx);
                })),
            window,
            cx,
        );
        let custom = self.reachable(
            "accent-custom",
            Button::new("accent-custom")
                .label(t!("settings-accent-custom"))
                .leading(dot(chosen.unwrap_or(theme.primary), theme.border))
                .small()
                .outline()
                .selected(own)
                .expanded(open)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.accent_open = !this.accent_open;
                    if this.accent_open {
                        let now = this
                            .settings
                            .read(cx)
                            .accent()
                            .unwrap_or_else(|| cx.theme().primary);
                        this.accent_picker
                            .update(cx, |picker, cx| picker.set_color(now, cx));
                    }
                    this.remeasure(cx);
                })),
            window,
            cx,
        );
        let swatches = PRESETS
            .iter()
            .enumerate()
            .filter_map(|(place, &(key, hex))| {
                let color = read_hex(hex)?;
                let name = i18n::lookup(key, None);
                Some(
                    self.reachable(
                        key,
                        Swatch::new(key, self.accent_shown(color, cx), name.clone())
                            .chosen(preset(hex))
                            .choice(name, preset(hex), place, count)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.accent_picker
                                    .update(cx, |picker, cx| picker.set_color(color, cx));
                                this.wear_accent(Some(color), true, cx);
                            })),
                        window,
                        cx,
                    ),
                )
            })
            .collect::<Vec<_>>();

        div()
            .flex()
            .flex_col()
            .child(
                Row::new(
                    t!("settings-accent"),
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(from_theme)
                        .child(custom),
                )
                .detail(t!("settings-accent-hint"))
                .when_some(
                    (covered && chosen.is_some()).then(|| t!("settings-accent-covered")),
                    Row::status,
                ),
            )
            .child(
                div()
                    .id("accent-presets")
                    .role(Role::RadioGroup)
                    .aria_label(t!("settings-accent"))
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .py_1()
                    .mb_1()
                    .children(swatches),
            )
            .when(open, |this| {
                this.child(framed(cx).child(self.accent_picker.clone()))
            })
            .into_any_element()
    }

    pub(super) fn cover_strength_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let (strength, works) = {
            let settings = self.settings.read(cx);
            (settings.cover_strength(), settings.cover_tint(false))
        };
        let choices = ui::TabBar::segmented(
            "cover-strength",
            CoverStrength::ALL.map(|choice| (choice, choice.label())),
            strength,
            cx.listener(move |this, choice: &CoverStrength, _, cx| {
                if !works {
                    return;
                }
                let choice = *choice;
                this.settings
                    .update(cx, |settings, cx| settings.set_cover_strength(choice, cx));
                this.repaint(true, cx);
                cx.notify();
            }),
        )
        .flex_none()
        .when(!works, |bar| bar.opacity(0.4));

        Row::tabs(t!("settings-cover-strength"), choices)
            .detail(t!("settings-cover-strength-detail"))
            .disabled(!works)
            .when_some(
                (!works).then(|| t!("settings-cover-strength-off")),
                Row::status,
            )
            .into_any_element()
    }

    pub(super) fn reachable<E>(
        &self,
        key: &str,
        element: E,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div
    where
        E: InteractiveElement + IntoElement,
    {
        let handle = self.stop(key, cx);
        let keyed = window.last_input_was_keyboard();
        let focused = keyed && handle.is_focused(window);
        let theme = *cx.theme();

        div()
            .relative()
            .flex_none()
            .child(
                element
                    .track_focus(&handle)
                    .when(keyed, |element| element.key_context(CONTROL_CONTEXT)),
            )
            .children(focused.then(|| {
                div()
                    .absolute()
                    .top(-FOCUS_GAP)
                    .left(-FOCUS_GAP)
                    .right(-FOCUS_GAP)
                    .bottom(-FOCUS_GAP)
                    .rounded(theme.radius + FOCUS_GAP)
                    .border_2()
                    .border_color(theme.primary)
            }))
            .children(self.following(key, focused, cx))
    }
}

const FOCUS_GAP: Pixels = px(4.);

pub(super) fn dot(color: Hsla, edge: Hsla) -> Div {
    div()
        .size(DOT)
        .flex_none()
        .rounded_full()
        .border_1()
        .border_color(edge)
        .bg(color)
}

pub(super) fn framed(cx: &Context<SettingsView>) -> Div {
    let theme = cx.theme();
    div()
        .w_full()
        .mt_1()
        .mb_2()
        .p_3()
        .rounded(theme.radius)
        .border_1()
        .border_color(theme.border)
}
