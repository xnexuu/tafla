use gpui::prelude::*;
use gpui::{
    Context, Corners, Entity, Pixels, Render, Window, div, linear_color_stop, linear_gradient, px,
};
use i18n::t;
use router::{SettingsTab, navigate};
use state::Sonora;
use ui::{ActiveTheme as _, Button, Label, Room, TabBar, VeilEdge, VeilRamp, veil};

use super::{Layout, SettingsView};
use crate::chrome::panel_radius;
use crate::screens::equalizer::EqualizerView;

/// How far the rows are blurred where they pass under the header. One blur pass serves every
/// strip, so this is also the widest the haze gets.
const BLUR: Pixels = px(1.);
const SOLID: f32 = 0.84;

pub struct SettingsHeader {
    view: Entity<SettingsView>,
    /// The equalizer page, which starts below the header too and has to hear when it moves.
    equalizer: Entity<EqualizerView>,
    /// The tab clicked last, kept free of the hover shade until the pointer leaves it, so the
    /// change of selection never flashes.
    calm: Option<SettingsTab>,
}

impl SettingsHeader {
    pub fn new(
        view: Entity<SettingsView>,
        equalizer: Entity<EqualizerView>,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&view, |_, _, cx| cx.notify()).detach();
        let soloist = Sonora::global(cx).soloist.clone();
        cx.observe(&soloist, |_, _, cx| cx.notify()).detach();
        cx.observe(&router::trail(cx), |_, _, cx| cx.notify())
            .detach();
        Self {
            view,
            equalizer,
            calm: None,
        }
    }
}

impl Render for SettingsHeader {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let layout = Layout::of(window, cx);
        let theme = *cx.theme();
        let search = self
            .view
            .update(cx, |view, cx| view.search_field(window, cx));
        let view = self.view.read(cx);
        // a search lights no tab, since its results come from all of them
        let chosen = match view.searching() {
            true => None,
            false => router::trail(cx).read(cx).current().settings_tab(),
        };
        let calm = self.calm;
        // a narrow column keeps the icons and leaves the names to the tooltips
        let named = layout.room().fits(Room::Roomy);
        let bypassed = Sonora::global(cx).soloist.read(cx).bypasses_equalizer(cx);
        let offered: Vec<SettingsTab> = SettingsTab::ALL
            .into_iter()
            .filter(|tab| *tab != SettingsTab::Equalizer || !bypassed || chosen == Some(*tab))
            .collect();
        let shown = chosen.and_then(|chosen| offered.iter().position(|tab| *tab == chosen));

        let tabs = TabBar::new("settings-tabs")
            .name(i18n::lookup("nav-settings", None))
            .max_w_full()
            .blurred()
            .reveal(shown)
            .items(offered.into_iter().map(|tab| {
                Button::new(tab.id())
                    .icon(tab.icon())
                    .map(|button| match named {
                        true => button.label(i18n::lookup(tab.key(), None)),
                        false => button.tooltip(tab.key()),
                    })
                    .small()
                    .ghost()
                    .selected(chosen == Some(tab))
                    .when(calm == Some(tab), Button::hoverless)
                    .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                        if !hovered && this.calm == Some(tab) {
                            this.calm = None;
                            cx.notify();
                        }
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.calm = Some(tab);
                        this.view.update(cx, |view, cx| view.clear_search(cx));
                        navigate(tab.destination(), cx);
                    }))
            }));

        let view = self.view.clone();
        let equalizer = self.equalizer.clone();

        div()
            .relative()
            .w_full()
            .flex()
            .justify_center()
            .px(layout.margin)
            // the veil is absolute and takes the header's own size, so the last child, the
            // column, is the one to measure
            .on_children_prepainted(move |bounds, _, cx| {
                let Some(height) = bounds.last().map(|bounds| bounds.size.height) else {
                    return;
                };
                if Layout::set_header(height, cx) {
                    view.update(cx, |_, cx| cx.notify());
                    equalizer.update(cx, |_, cx| cx.notify());
                }
            })
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(layout.top)
                    .rounded_t(panel_radius(cx))
                    .bg(linear_gradient(
                        180.,
                        linear_color_stop(theme.popover, SOLID),
                        linear_color_stop(theme.popover.opacity(0.), 1.),
                    )),
            )
            .child(veil(
                VeilEdge::Top,
                VeilRamp::Steep,
                layout.top,
                BLUR,
                theme.popover,
                Corners::all(panel_radius(cx)),
                window,
            ))
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .items_center()
                    .w_full()
                    .gap_2()
                    .pt(theme.metrics.pad * 2.)
                    .pb(theme.metrics.inset)
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_4()
                            .child(
                                Label::new(t!("nav-settings"))
                                    .title()
                                    .min_w_0()
                                    .truncate()
                                    .heading("settings-window-title", 1),
                            )
                            .child(
                                div().flex_none().block_mouse_except_scroll().child(
                                    Button::new("settings-close")
                                        .icon("icons/x.svg")
                                        .ghost()
                                        .tooltip("settings-close")
                                        .on_click(|_, _, cx| router::close_settings(cx)),
                                ),
                            ),
                    )
                    // The field and the pill keep the pointer from the rows passing under them,
                    // which still take the wheel. The block sits on wrappers, since a blocking
                    // hitbox also hides the listeners of the element's own ancestors.
                    .child(
                        div()
                            .w(layout.width)
                            .block_mouse_except_scroll()
                            .child(search),
                    )
                    .child(
                        div().flex().justify_center().w(layout.span).child(
                            div()
                                .flex()
                                .min_w_0()
                                .max_w_full()
                                .block_mouse_except_scroll()
                                .child(tabs),
                        ),
                    ),
            )
    }
}
