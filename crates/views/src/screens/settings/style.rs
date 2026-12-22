use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Div, Hsla, Pixels, SharedString, Window, div, px, relative};
use i18n::t;
use state::AppStyle;
use ui::{ActiveTheme as _, Label, OptionCard, Theme};

use super::rows::{Announced as _, grid};
use super::{Group, Row, SettingsView, Slot};

/// The border an option card draws around its miniature.
const CARD_EDGE: Pixels = px(1.);
/// How strongly a miniature's glass, its covers and its lines show against what they lie on.
const PANE: f32 = 0.16;
const COVER: f32 = 0.75;
const FAINT_COVER: f32 = 0.3;
const LINE: f32 = 0.5;
/// The space around the miniature's panels, and how round they are, as shares of its height.
const GAP: f32 = 0.05;
const ROUND: f32 = 0.1;

impl SettingsView {
    /// The group at the top of the Appearance page that picks the app's whole style.
    pub(super) fn style_group() -> Group {
        Group::new("settings-style").cards(Slot::Style)
    }

    /// One card per style, its thumbnail the app drawn in that style in the colours it wears now.
    pub(super) fn style_cards(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let chosen = self.settings.read(cx).style();
        let theme = *cx.theme();
        let height = theme.metrics.list_row * 2.2;
        grid(AppStyle::ALL.len() as u16, window, cx)
            .children(AppStyle::ALL.into_iter().enumerate().map(|(place, style)| {
                let label = i18n::lookup(style.key(), None);
                OptionCard::new(style.id())
                    .choice(label.clone(), style == chosen, place, AppStyle::ALL.len())
                    .thumb_height(height)
                    .thumb(match style {
                        AppStyle::Panels => panels(height, &theme),
                        AppStyle::Capsule => capsule(height, &theme),
                    })
                    .label(label)
                    .detail(match style {
                        AppStyle::Panels => t!("settings-style-panels-detail"),
                        AppStyle::Capsule => t!("settings-style-capsule-detail"),
                    })
                    .selected(style == chosen)
                    // The adaptive theme hears the settings change and dresses the app at once.
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.settings
                            .update(cx, |settings, cx| settings.set_style(style, cx));
                        cx.notify();
                    }))
            }))
            .into_any_element()
    }

    /// The row of a setting that shapes only the panels while the app wears the capsule: its
    /// name, muted, and what holds it.
    pub(super) fn held_row(&self, slot: Slot, cx: &App) -> AnyElement {
        let Some((title, _)) = self.slot_meta(slot, cx) else {
            return div().into_any_element();
        };
        let id = SharedString::from(format!("settings-held-{title}"));
        Row::new(
            title,
            Label::new(t!("settings-style-panels-only")).spoken(id),
        )
        .disabled(true)
        .into_any_element()
    }
}

/// The app as panels, `height` tall: a sidebar down either side of the page and the player bar
/// under them, all glass over the cover's colours.
fn panels(height: Pixels, theme: &Theme) -> Div {
    let ink = theme.foreground;
    let gap = height * GAP;
    let round = height * ROUND;
    let pane = move || div().rounded(round).bg(ink.opacity(PANE));
    let covers = move || {
        div()
            .flex()
            .gap(gap)
            .children([COVER, FAINT_COVER, FAINT_COVER].map(|strength| {
                div()
                    .flex_1()
                    .h(height * 0.22)
                    .rounded(gap)
                    .bg(theme.highlight().opacity(strength))
            }))
    };
    let rows = move |count: usize| {
        div()
            .flex()
            .flex_col()
            .gap(gap)
            .children((0..count).map(move |_| line(relative(1.), height, ink)))
    };

    ground(height, theme)
        .bg(theme.highlight().opacity(PANE))
        .flex()
        .flex_col()
        .gap(gap)
        .p(gap)
        .child(
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .gap(gap)
                .child(pane().w(relative(0.2)).p(gap).child(rows(4)))
                .child(
                    pane()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap(gap)
                        .p(gap * 1.5)
                        .child(line(relative(0.4), height, ink))
                        .child(covers()),
                )
                .child(pane().w(relative(0.2)).p(gap).child(rows(3))),
        )
        .child(pane().h(height * 0.16))
}

/// The app as the capsule, `height` tall: a plain page with three large covers, the capsule that
/// navigates over its top and the round pill that plays over its foot.
fn capsule(height: Pixels, theme: &Theme) -> Div {
    let ink = theme.foreground;
    let gap = height * GAP;
    let page = match theme.is_dark() {
        true => gpui::black(),
        false => gpui::white(),
    };
    let pill = move |width: f32, tall: f32| {
        div()
            .w(relative(width))
            .h(height * tall)
            .rounded_full()
            .bg(ink.opacity(PANE * 1.5))
    };

    ground(height, theme)
        .bg(page)
        .relative()
        .flex()
        .flex_col()
        .gap(gap * 1.5)
        .pt(height * 0.24)
        .px(gap * 2.)
        .child(line(relative(0.3), height, ink))
        .child(
            div()
                .flex()
                .gap(gap)
                .children([COVER, LINE, FAINT_COVER].map(|strength| {
                    div()
                        .flex_1()
                        .h(height * 0.34)
                        .rounded(height * ROUND)
                        .bg(theme.highlight().opacity(strength))
                })),
        )
        .child(
            div()
                .absolute()
                .top(gap * 1.5)
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .gap(gap * 0.6)
                .child(pill(0.34, 0.1))
                .child(
                    div()
                        .size(height * 0.1)
                        .rounded_full()
                        .bg(ink.opacity(PANE * 1.5)),
                ),
        )
        .child(
            div()
                .absolute()
                .bottom(gap * 1.5)
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(pill(0.5, 0.12)),
        )
}

/// The box a miniature is drawn in, which rounds its own corners inside the card's border, since
/// the card does not cut it to them.
fn ground(height: Pixels, theme: &Theme) -> Div {
    div()
        .size_full()
        .h(height)
        .overflow_hidden()
        .rounded((theme.radius - CARD_EDGE).max(Pixels::ZERO))
}

/// A bar standing for a line of text, `width` across.
fn line(width: gpui::DefiniteLength, height: Pixels, ink: Hsla) -> Div {
    div()
        .w(width)
        .h(height * 0.035)
        .rounded_full()
        .bg(ink.opacity(LINE))
}
