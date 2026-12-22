//! The window settings open in: a pane of dense glass in the middle of the app, over the blurred
//! and dimmed page the listener came from. It holds whichever settings destination is current and
//! goes away with the last one, so nothing but the navigation trail says whether it shows.

use std::cell::Cell;
use std::rc::Rc;

use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{
    App, Context, Entity, FocusHandle, MouseButton, NavigationDirection, Pixels, Render, Size,
    StyleRefinement, Window, anchored, div, point, px, size,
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
use crate::chrome::{PlayerBar, panel_radius};
use crate::screens::equalizer::EqualizerView;
use crate::shells::shell_context;

/// How wide the window grows at most.
const WIDTH: Pixels = px(980.);
/// How much of the app's height the window takes where there is plenty of it.
const SHARE: f32 = 0.82;
/// How tall the window still is where that share would leave it too short to read, as far as the
/// app has the height.
const LEAST: Pixels = px(620.);
/// How hard the app under the window blurs.
const BLUR: Pixels = px(28.);
/// How much of the overlay colour dims the blurred app. With the blur off it takes all of it.
const DIM: f32 = 0.6;
/// How much of the popover colour the pane keeps over the blurred app, dense enough that text on
/// it always reads. With the blur off it takes all of it.
const FILL: f32 = 0.9;
/// How much smaller than its size the window starts as it opens.
const ZOOM: f32 = 0.02;

/// The settings window, with every view it shows. The root draws it over the workspace while it
/// is open, under the dialogs, menus and toasts.
pub(crate) struct SettingsWindow {
    settings: Entity<SettingsView>,
    equalizer: Entity<EqualizerView>,
    header: Entity<SettingsHeader>,
    focus: FocusHandle,
    open: bool,
    /// The fade and zoom the window opens with, while it runs.
    entrance: Option<Entrance>,
    /// Whether a menu or the search panel was open as the pointer went down outside the window,
    /// which puts that away and leaves the window open.
    floated: Rc<Cell<bool>>,
}

impl SettingsWindow {
    pub(crate) fn new(
        session: Entity<Session>,
        playback: Entity<Playback>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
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
            floated: Rc::default(),
        }
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    /// Follows a move to `destination`, a settings page or not. The equalizer reads its meters
    /// only while it is the page on show and the previews run only while settings are open, so
    /// every move comes here.
    pub(crate) fn follow(&mut self, destination: &Destination, cx: &mut Context<Self>) {
        let equalizer = matches!(destination, Destination::Equalizer);
        self.equalizer
            .update(cx, |view, cx| view.set_visible(equalizer, cx));
        let open = destination.in_settings();
        if open != self.open {
            self.open = open;
            self.entrance = (open && !cx.reduce_motion()).then(Entrance::start);
            self.settings.update(cx, |view, cx| view.set_open(open, cx));
        }
        if let Destination::Settings(page) = *destination {
            self.settings.update(cx, |view, cx| view.select(page, cx));
        }
        cx.notify();
    }

    pub(crate) fn focus(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.focus, cx);
    }

    pub(crate) fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// The search field, which the keyboard shortcut for the page's filter focuses.
    pub(crate) fn search(&self, cx: &App) -> Entity<Input> {
        self.settings.read(cx).search()
    }

    /// Takes one step back for an Escape nothing inside took: whatever is open over the page
    /// goes first, then the search, then the window itself.
    pub(crate) fn escape(&mut self, cx: &mut Context<Self>) {
        let stepped = match router::trail(cx).read(cx).current() {
            Destination::Equalizer => {
                self.equalizer.update(cx, |view, cx| {
                    let open = view.escape();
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

    /// How much of the window its entrance still hides, asking for the next frame while it runs.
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

/// Lets the mouse's side buttons step through the trail from over the window, whose surfaces
/// keep the pointer from the root's own listeners.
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
        let hidden = self.hidden(window, cx);
        let arriving = hidden > 0.;
        let blurred = blurring(cx) && effects();

        // The pages and the header are cached at rest, so the app moving under the window leaves
        // them be. The equalizer redraws part of itself all the time and caches its own parts.
        // While the window arrives as a layer of its own nothing in it is replayed.
        let page = match router::trail(cx).read(cx).current() {
            Destination::Equalizer => self.equalizer.clone().into_any_element(),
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

        // The blur belongs to the scrim rather than to the pane. The renderer drops a backdrop
        // inside a layer, which the pane is while it arrives, and one blur serves both.
        let scrim = Shield::new("settings-scrim")
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .bottom(bar)
            .bg(match blurred {
                true => theme.overlay.opacity(DIM),
                false => theme.overlay,
            })
            .when(blurred, |scrim| scrim.backdrop_blur(BLUR))
            .when(arriving, |scrim| scrim.opacity(1. - hidden))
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
            // A middle press held to scroll ends on its release, which the root cannot hear from
            // under the window.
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
            // The header comes after the page, so it paints over what scrolls under it.
            .child(div().absolute().top_0().left_0().right_0().child(header))
            // The hairline is drawn over the page and takes no room from its layout.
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

        let viewport = window.viewport_size();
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
                    .child(Linger::new("settings-scrim-leave", stepping(scrim)).fading())
                    .child(Linger::new("settings-window-leave", stepping(panel))),
            )
    }
}

/// The size of the settings window inside the app as it stands now, which everything in settings
/// measures its room by.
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

/// How much of the app's foot the window and its blur leave clear for the player bar, so the
/// music stays at hand and a change to the bar shows on the bar itself. Nothing in an app too
/// narrow or too short to hold both.
fn clear_bar(window: &Window, cx: &App) -> Pixels {
    let viewport = window.viewport_size();
    let bar = PlayerBar::height(window, cx);
    let holds = viewport.height - bar - cx.theme().metrics.inset * 2. >= LEAST;
    match holds && Room::of(viewport.width).fits(Room::Roomy) {
        true => bar,
        false => Pixels::ZERO,
    }
}

/// The settings window's size in an app of `viewport` whose lowest `bar` stays clear, keeping
/// `margin` on every side. A narrow app gives it all the height too, since there it reads as a
/// page rather than a window.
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
