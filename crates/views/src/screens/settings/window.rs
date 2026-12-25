use std::cell::Cell;
use std::rc::Rc;

use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{
    App, Context, Div, Entity, FocusHandle, Global, MouseButton, NavigationDirection, Pixels,
    Render, Size, StyleRefinement, Window, anchored, div, point, px, size,
};
use i18n::t;
use input::WORKSPACE_CONTEXT;
use router::Destination;
use state::{Playback, Session, Sonora};
use ui::{
    ActiveTheme as _, Entrance, Input, Linger, MiddleScroll, Room, Shield, blurring, effects,
    snapped,
};

use super::{Layout, SettingsHeader, SettingsView};
use crate::chrome::{PlayerBar, foot_radius, panel_radius};
use crate::screens::equalizer::EqualizerView;
use crate::shells::shell_context;

const WIDTH: Pixels = px(980.);
const SHARE: f32 = 0.82;
const LEAST: Pixels = px(620.);
const BLUR: Pixels = px(28.);
const DIM: f32 = 0.6;
const FILL: f32 = 0.9;
const ZOOM: f32 = 0.02;

pub(crate) struct SettingsWindow {
    settings: Entity<SettingsView>,
    equalizer: Entity<EqualizerView>,
    header: Entity<SettingsHeader>,
    focus: FocusHandle,
    open: bool,
    entrance: Option<Entrance>,
    leaving: Option<Entrance>,
    floated: Rc<Cell<bool>>,
}

impl SettingsWindow {
    pub(crate) fn new(
        session: Entity<Session>,
        playback: Entity<Playback>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.set_global(BarRaised(false));
        let settings = cx.new(|cx| SettingsView::new(session, playback, cx));
        let equalizer = Sonora::global(cx).equalizer.clone();
        let equalizer = cx.new(|cx| EqualizerView::new(equalizer, window, cx));
        let header = cx.new(|cx| SettingsHeader::new(settings.clone(), equalizer.clone(), cx));
        Self {
            settings,
            equalizer,
            header,
            focus: cx.focus_handle(),
            open: false,
            entrance: None,
            leaving: None,
            floated: Rc::default(),
        }
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    pub(crate) fn is_shown(&self) -> bool {
        self.open || self.leaving.is_some()
    }

    pub(crate) fn follow(&mut self, destination: &Destination, cx: &mut Context<Self>) {
        let equalizer = match *destination {
            Destination::Equalizer(page) => Some(page),
            _ => None,
        };
        self.equalizer
            .update(cx, |view, cx| view.follow(equalizer, cx));
        let open = destination.in_settings();
        if open != self.open {
            self.open = open;
            let moving = (!cx.reduce_motion()).then(Entrance::start);
            self.entrance = moving.filter(|_| open);
            self.leaving = moving.filter(|_| !open);
            cx.set_global(BarRaised(self.is_shown()));
            self.settings.update(cx, |view, cx| view.set_open(open, cx));
        }
        if let Destination::Settings(page) = *destination {
            self.settings.update(cx, |view, cx| view.select(page, cx));
        } else {
            self.settings.update(cx, |view, cx| view.step_aside(cx));
        }
        cx.notify();
    }

    pub(crate) fn focus(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.focus, cx);
    }

    pub(crate) fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }

    pub(crate) fn search(&self, cx: &App) -> Entity<Input> {
        self.settings.read(cx).search()
    }

    pub(crate) fn escape(&mut self, cx: &mut Context<Self>) {
        let stepped = match router::trail(cx).read(cx).current() {
            Destination::Equalizer(_) => {
                self.equalizer.update(cx, |view, cx| {
                    let open = view.escape(cx);
                    if open {
                        cx.notify();
                    }
                    open
                }) || self.settings.update(cx, |view, cx| view.escape(cx))
            }
            _ => self.settings.update(cx, |view, cx| view.escape(cx)),
        };
        if !stepped {
            router::close_settings(cx);
        }
    }

    fn departing(&mut self, window: &Window, cx: &mut Context<Self>) -> f32 {
        match self.leaving.filter(|leaving| leaving.running()) {
            Some(leaving) => {
                window.request_animation_frame();
                leaving.hidden()
            }
            None => {
                self.leaving = None;
                let me = cx.weak_entity();
                window.on_next_frame(move |window, cx| {
                    let shown = me.upgrade().is_some_and(|me| me.read(cx).is_shown());
                    cx.set_global(BarRaised(shown));
                    window.refresh();
                });
                cx.notify();
                0.
            }
        }
    }

    fn hidden(&mut self, window: &Window, cx: &Context<Self>) -> f32 {
        let Some(entrance) = self.entrance.filter(|_| !cx.reduce_motion()) else {
            self.entrance = None;
            return 0.;
        };
        if !entrance.running() {
            self.entrance = None;
            return 0.;
        }
        window.request_animation_frame();
        entrance.hidden()
    }
}

pub(crate) struct BarRaised(bool);

impl Global for BarRaised {}

pub(crate) fn bar_raised(window: &Window, cx: &App) -> bool {
    cx.try_global::<BarRaised>().is_some_and(|raised| raised.0)
        && clear_bar(window, cx) > Pixels::ZERO
}

fn stepping<E: InteractiveElement>(element: E) -> E {
    element
        .on_mouse_down(
            MouseButton::Navigate(NavigationDirection::Back),
            |_, _, cx| router::back(cx),
        )
        .on_mouse_down(
            MouseButton::Navigate(NavigationDirection::Forward),
            |_, _, cx| router::forward(cx),
        )
}

impl Render for SettingsWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let pane = extent(window, cx);
        let bar = clear_bar(window, cx);
        let radius = panel_radius(cx);
        let corner = foot_radius(window, cx);
        let blurred = blurring(cx) && effects();
        let viewport = window.viewport_size();
        let shade = |scrim: Div| {
            scrim
                .absolute()
                .inset_0()
                .rounded(corner)
                .bg(match blurred {
                    true => theme.overlay.opacity(DIM),
                    false => theme.overlay,
                })
                .when(blurred, |scrim| scrim.backdrop_blur(BLUR))
        };
        if !self.open {
            let left = self.departing(window, cx);
            return anchored()
                .position(point(Pixels::ZERO, Pixels::ZERO))
                .child(
                    div()
                        .relative()
                        .w(viewport.width)
                        .h(viewport.height)
                        .child(shade(div()).opacity(left)),
                );
        }
        let hidden = self.hidden(window, cx);
        let arriving = hidden > 0.;

        let page = match router::trail(cx).read(cx).current() {
            Destination::Equalizer(_) => self.equalizer.clone().into_any_element(),
            _ if arriving => self.settings.clone().into_any_element(),
            _ => self
                .settings
                .clone()
                .cached(StyleRefinement::default().size_full())
                .into_any_element(),
        };
        let layout = Layout::of(window, cx);
        let header = match layout.measured && !arriving {
            true => self
                .header
                .clone()
                .cached(StyleRefinement::default().w_full().h(layout.top))
                .into_any_element(),
            false => self.header.clone().into_any_element(),
        };

        let scrim = Shield::new("settings-scrim")
            .absolute()
            .inset_0()
            .capture_any_mouse_down(cx.listener(|this, _, _, cx| {
                this.floated
                    .set(this.settings.read(cx).floats() || this.equalizer.read(cx).menu_open());
            }))
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    if !this.floated.take() {
                        router::close_settings(cx);
                    }
                }),
            );

        let panel = div()
            .id("settings-window")
            .role(Role::Dialog)
            .aria_label(t!("nav-settings"))
            .key_context(shell_context(WORKSPACE_CONTEXT))
            .track_focus(&self.focus)
            .relative()
            .occlude()
            .flex_none()
            .w(pane.width)
            .h(pane.height)
            .rounded(radius)
            .bg(match blurred {
                true => theme.popover.opacity(FILL),
                false => theme.popover,
            })
            .text_color(theme.popover_foreground)
            .shadow_lg()
            .capture_any_mouse_up(|event, window, cx| {
                if event.button == MouseButton::Middle && MiddleScroll::release(event.position, cx)
                {
                    window.refresh();
                }
            })
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .overflow_hidden()
                    .rounded(radius)
                    .child(page),
            )
            .child(div().absolute().top_0().left_0().right_0().child(header))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(radius)
                    .border_1()
                    .border_color(theme.panel_edge()),
            )
            .when(arriving, |panel| {
                panel
                    .layer_opacity(1. - hidden)
                    .layer_scale(1. - ZOOM * hidden)
            });

        anchored()
            .position(point(Pixels::ZERO, Pixels::ZERO))
            .child(
                div()
                    .relative()
                    .w(viewport.width)
                    .h(viewport.height)
                    .flex()
                    .items_center()
                    .justify_center()
                    .pb(bar)
                    .child(shade(div()).when(arriving, |shade| shade.opacity(1. - hidden)))
                    .child(stepping(scrim))
                    .child(Linger::new("settings-window-leave", stepping(panel))),
            )
    }
}

pub(super) fn extent(window: &Window, cx: &App) -> Size<Pixels> {
    let metrics = cx.theme().metrics;
    let viewport = window.viewport_size();
    let margin = match Room::of(viewport.width).fits(Room::Roomy) {
        true => metrics.inset,
        false => metrics.gutter,
    };
    let pane = fitted(viewport, clear_bar(window, cx), margin);
    size(snapped(pane.width, window), snapped(pane.height, window))
}

pub(crate) fn clear_bar(window: &Window, cx: &App) -> Pixels {
    let viewport = window.viewport_size();
    let bar = PlayerBar::height(window, cx);
    let holds = viewport.height - bar - cx.theme().metrics.inset * 2. >= LEAST;
    match holds && Room::of(viewport.width).fits(Room::Roomy) {
        true => bar,
        false => Pixels::ZERO,
    }
}

fn fitted(viewport: Size<Pixels>, bar: Pixels, margin: Pixels) -> Size<Pixels> {
    let room = size(
        (viewport.width - margin * 2.).max(Pixels::ZERO),
        (viewport.height - bar - margin * 2.).max(Pixels::ZERO),
    );
    let height = match Room::of(viewport.width).fits(Room::Roomy) {
        true => (viewport.height * SHARE).max(LEAST).min(room.height),
        false => room.height,
    };
    size(room.width.min(WIDTH), height)
}

#[cfg(test)]
mod tests {
    use gpui::{px, size};

    use super::fitted;

    #[test]
    fn a_large_app_leaves_the_window_its_own_size() {
        let pane = fitted(size(px(1600.), px(1000.)), px(0.), px(24.));
        assert_eq!(pane, size(px(980.), px(820.)));
    }

    #[test]
    fn a_short_app_keeps_the_window_readable_inside_its_margin() {
        assert_eq!(
            fitted(size(px(1200.), px(700.)), px(0.), px(24.)).height,
            px(620.)
        );
        assert_eq!(
            fitted(size(px(1200.), px(500.)), px(0.), px(24.)).height,
            px(452.)
        );
    }

    #[test]
    fn the_player_bar_keeps_its_room_under_the_window() {
        let pane = fitted(size(px(1600.), px(900.)), px(108.), px(24.));
        assert_eq!(pane.height, px(738.));
        let pane = fitted(size(px(1600.), px(800.)), px(108.), px(24.));
        assert_eq!(pane.height, px(644.));
    }

    #[test]
    fn a_narrow_app_is_nearly_filled() {
        let pane = fitted(size(px(380.), px(800.)), px(0.), px(12.));
        assert_eq!(pane, size(px(356.), px(776.)));
    }
}
