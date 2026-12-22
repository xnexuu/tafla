mod aside;
mod capsule;
pub(crate) mod comments;
mod downloads;
pub(crate) mod jam;
pub(crate) mod members;
mod next_peek;
mod notice;
mod output_picker;
pub(crate) mod panels;
mod player_bar;
mod session;
mod sessions_button;
mod sheet;
mod sidebar_left;
mod sidebar_right;
mod swipe_cue;
mod theme_invite;
mod timeline;
mod title_bar;
mod toasts;
mod toolbar;
pub(crate) mod tools;
pub(crate) mod wallpaper;

pub(crate) use aside::{Aside, PerchMoved, VerseLook, verse, verse_gap, verse_sizes};
pub(crate) use comments::Comments;
pub(crate) use jam::{JamCode, JamInvite, JamJoin};
pub(crate) use members::Members;
pub(crate) use next_peek::NextPeek;
pub(crate) use notice::AppNotice;
pub(crate) use output_picker::OutputPicker;
pub(crate) use player_bar::{BarParts, COVER_GAP, Held, PlayerBar, Volume};
pub(crate) use session::{SessionCode, SessionJoin};
pub(crate) use sessions_button::SessionsButton;
pub(crate) use sheet::inner_corners;
pub(crate) use sidebar_left::SidebarLeft;
pub(crate) use sidebar_right::SidebarRight;
pub(crate) use swipe_cue::SwipeCue;
pub(crate) use theme_invite::ThemeInvite;
pub(crate) use timeline::{Released, Timeline};
#[cfg(target_os = "macos")]
pub use title_bar::traffic_lights;
pub(crate) use title_bar::{Busy, TitleBar, TitleBarEvent, TitleBarOptions};
pub(crate) use toasts::Footing;
pub use toasts::ToastStack;
pub(crate) use toolbar::{ListSearch, Searchable, Tool, Toolbar, Tooled, WIDEST};
pub(crate) use wallpaper::Wallpaper;

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
use gpui::Decorations;
use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{
    App, Corners, Div, Entity, Global, Hsla, Pixels, SharedString, Window, div, linear_color_stop,
    linear_gradient, px,
};
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
use state::AppSettings;
use state::{PageWidth, Sonora};
use ui::{ActiveTheme as _, Label, MIN_CONTENT, Room, VeilEdge, VeilRamp, veil};

/// How far what passes under a floating control blurs at the foot it floats over.
const FOOT_BLUR: Pixels = px(6.);
/// How far towards its ground colour what passes under a floating control fades at the foot.
const FOOT_HAZE: f32 = 0.5;
/// How many straight pieces the eased fade at a foot is drawn in, since a gradient only runs
/// straight between two stops.
const HAZE_PIECES: usize = 8;

/// How many insets a page keeps beside it on its narrower side when it moves towards the
/// window's centre. A page with less room than that around it stays where it is.
const KEEP_INSETS: f32 = 6.;
/// How far in from the window's sides a page that runs to them stands its content, on top of the
/// inset every page keeps. A narrow window has no room to spare for it.
const FLUSH_EDGE: Pixels = px(32.);

/// The radius every element touching a corner of the window rounds that corner with, or `None`
/// while the window is maximized, fullscreen or framed by the compositor, or under
/// `Rounding::Square`. A compositor without server-side decorations, such as GNOME's, leaves the
/// frame to Sonora even when they were asked for, and then the window takes `Rounding::Rounded`.
/// It never exceeds half the title bar's height, since GPUI clamps a quad's radius to half its
/// shorter side and the title bar would otherwise draw a tighter corner than the rest of the
/// chrome.
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
pub(crate) fn window_radius(settings: &AppSettings, cx: &App, window: &Window) -> Option<Pixels> {
    if window.is_fullscreen()
        || window.is_maximized()
        || matches!(window.window_decorations(), Decorations::Server)
    {
        return None;
    }
    let rounding = match settings.server_side_decorations() {
        true => ui::Rounding::Rounded,
        false => settings.window_rounding(),
    };
    match rounding {
        ui::Rounding::Square => None,
        rounding => Some(rounding.radius().min(cx.theme().metrics.title_bar / 2.)),
    }
}

/// The radius the ground under the workspace's floating panels rounds the window's bottom corners
/// with. The panels themselves never reach the window's edge.
pub(crate) fn foot_radius(window: &Window, cx: &App) -> Pixels {
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    let radius = window_radius(Sonora::global(cx).settings.read(cx), cx, window);
    #[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
    let radius: Option<Pixels> = {
        let _ = (window, cx);
        None
    };
    radius.unwrap_or_default()
}

/// How round the workspace's floating panels are: the sidebars, the page and the player bar.
pub(crate) fn panel_radius(cx: &App) -> Pixels {
    softened(cx.theme().metrics.panel_radius, cx)
}

/// How round the rows and the larger covers inside a floating panel are.
pub(crate) fn row_radius(cx: &App) -> Pixels {
    softened(cx.theme().metrics.row_radius, cx)
}

/// `radius`, or none at all under square corners.
pub(crate) fn softened(radius: Pixels, cx: &App) -> Pixels {
    match cx.theme().radius > Pixels::ZERO {
        true => radius,
        false => Pixels::ZERO,
    }
}

/// How tall the band along the window's top stands that moves the window and holds the title
/// bar's buttons, for what covers the page but leaves those in reach.
pub(crate) fn title_band(cx: &App) -> Pixels {
    match Chrome::flush(cx) {
        true => capsule::band(cx),
        false => cx.theme().metrics.title_bar,
    }
}

pub(crate) fn section_label(key: &'static str, cx: &App) -> gpui::Stateful<Div> {
    div()
        .id(SharedString::from(format!("queue-section-{key}")))
        .role(Role::Heading)
        .aria_label(i18n::lookup(key, None))
        .flex()
        .flex_none()
        .items_end()
        .h(cx.theme().metrics.list_row)
        .px_2()
        .pb_1()
        .child(Label::new(i18n::lookup(key, None)).eyebrow())
}

/// The band `band` tall at the foot of a surface that controls float over, the island over the
/// sheet or the comment field over its list. What scrolls under it blurs and fades part of the
/// way into the surface's `ground` colour towards the foot, both easing in and out, so it passes
/// behind the controls rather than through them. A see-through window only blurs, since the
/// colour laid over the surface's own fill would darken the foot into a shadow. The bottom
/// `guard` of it takes no hover or click, so nothing lights up around what floats there, though
/// what is under it still scrolls. The band rounds its bottom corners with `corners`, where they
/// meet the window's own.
pub(crate) fn foot_fade(
    band: Pixels,
    guard: Pixels,
    ground: Hsla,
    corners: Corners<Pixels>,
    window: &Window,
    cx: &App,
) -> Div {
    let theme = cx.theme();
    let mut edges: Vec<Pixels> = (0..=HAZE_PIECES)
        .map(|piece| ui::snapped(band * (piece as f32 / HAZE_PIECES as f32), window))
        .collect();
    // A piece clamps its radius to half its own height, so the pieces along the foot merge into
    // one tall enough to carry the corner.
    let radius = corners.bottom_left.max(corners.bottom_right);
    if radius > Pixels::ZERO {
        let merged = ui::snapped(radius * 2., window).min(band);
        edges.retain(|at| *at <= band - merged || *at == band);
        edges.insert(edges.len() - 1, band - merged);
    }
    let last = edges.len() - 2;
    let haze = |at: Pixels| ground.opacity(FOOT_HAZE * VeilRamp::Gentle.at(at / band));
    div()
        .absolute()
        .left_0()
        .right_0()
        .bottom_0()
        .h(band)
        .child(veil(
            VeilEdge::Bottom,
            VeilRamp::Gentle,
            band,
            FOOT_BLUR,
            ground,
            corners,
            window,
        ))
        .when(!theme.transparent, |this| {
            this.child(div().absolute().inset_0().flex().flex_col().children(
                edges.windows(2).enumerate().map(|(piece, span)| {
                    div()
                        .flex_none()
                        .w_full()
                        .h(span[1] - span[0])
                        .when(piece == last, |this| {
                            this.rounded_bl(corners.bottom_left)
                                .rounded_br(corners.bottom_right)
                        })
                        .bg(linear_gradient(
                            180.,
                            linear_color_stop(haze(span[0]), 0.),
                            linear_color_stop(haze(span[1]), 1.),
                        ))
                }),
            ))
        })
        .child(
            div()
                .id("foot-guard")
                .absolute()
                .left_0()
                .right_0()
                .bottom_0()
                .h(guard)
                .block_mouse_except_scroll(),
        )
}

/// The edge drag and slide state of one sidebar. A drag snaps to closed, to the icon rail
/// when there is one, or to any width from the minimum up.
#[derive(Default)]
struct SidebarResize {
    /// The snapped width the held grip asks for. It is cleared when the drag ends and the
    /// sidebar saves it.
    drag: Option<Pixels>,
    /// The width the panel lays out at while a drag or slide moves it, never below the minimum,
    /// so its rows keep their layout while the workspace clips them. It is cleared at rest.
    panel: Option<Pixels>,
    /// How wide the workspace showed the sidebar on the last frame, its gutter included.
    shown: Pixels,
    /// How many slides a toggle or a snap has started. The workspace springs only when this
    /// moves.
    slides: usize,
}

impl SidebarResize {
    /// Snaps the grip at `width` and starts a slide when the snap crosses a midpoint. Widths
    /// above the minimum follow the pointer without a slide.
    fn drag_to(&mut self, width: Pixels, rest: Pixels, rail: Pixels, minimum: Pixels) {
        let target = if width < rail / 2. {
            Pixels::ZERO
        } else if width < (rail + minimum) / 2. {
            rail
        } else {
            width.max(minimum)
        };
        if self.drag.unwrap_or(rest).min(minimum) != target.min(minimum) {
            self.slides += 1;
        }
        self.drag = Some(target);
    }

    /// Records the width the workspace shows this frame and answers whether the panel has to
    /// redraw. `shown` and `target` count the `gutter` between the panel and the window's edge,
    /// which the panel's own width leaves out.
    fn present(&mut self, shown: Pixels, target: Pixels, minimum: Pixels, gutter: Pixels) -> bool {
        let previous = (self.panel, self.shown > Pixels::ZERO);
        let moving = self.drag.is_some() || (self.panel.is_some() && shown != target);
        self.panel = moving.then(|| (shown - gutter).max(minimum));
        self.shown = shown;
        previous != (self.panel, shown > Pixels::ZERO)
    }
}

pub(crate) fn cap(min: Pixels, max: Pixels, keep: Pixels, window: &Window) -> Pixels {
    let room = window.viewport_size().width - keep;
    max.min(room.max(min))
}

/// How much of the window's width a sidebar's panel `width` wide takes: the panel and the
/// `gutter` between it and the window's edge, or nothing while it is closed. The gap on its other
/// side belongs to the page, which keeps one on either side whatever stands beside it.
fn sidebar_slot(width: Pixels, gutter: Pixels) -> Pixels {
    match width > Pixels::ZERO {
        true => width + gutter,
        false => Pixels::ZERO,
    }
}

/// The page's width in a window `viewport` wide between the slots of two sidebars, with a
/// `gutter` on either side of it.
fn content_beside(left: Pixels, right: Pixels, gutter: Pixels, viewport: Pixels) -> Pixels {
    (viewport - left - right - gutter * 2.).max(MIN_CONTENT)
}

/// The width a page takes out of a content area of `content` under the chosen page width.
/// This is the one place the choice is read.
fn page_of(content: Pixels, cx: &App) -> Pixels {
    let width = Sonora::global(cx).settings.read(cx).page_width();
    let room = match Chrome::flush(cx) {
        true => flush_room(content),
        false => content,
    };
    page_fit(room, cx.theme().metrics.page, width)
}

/// What a page that runs to the window's sides lays its content out in, of the `content` it
/// covers.
fn flush_room(content: Pixels) -> Pixels {
    match Room::of(content).fits(Room::Wide) {
        true => content - FLUSH_EDGE * 2.,
        false => content,
    }
}

/// The width a page takes out of a content area of `content`. The centred layout stops at
/// `page`, and the wide layout takes the whole of `content`.
fn page_fit(content: Pixels, page: Pixels, width: PageWidth) -> Pixels {
    match width {
        PageWidth::Centered => content.min(page),
        PageWidth::Wide => content,
    }
}

/// The padding on either side of a page, which differs when the page stands centred on the
/// window rather than on the content area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sides {
    pub(crate) left: Pixels,
    pub(crate) right: Pixels,
}

impl Sides {
    /// Pads `element` on its left and right.
    pub(crate) fn pad<E: Styled>(self, element: E) -> E {
        element.pl(self.left).pr(self.right)
    }
}

/// What the chrome leaves the page. Each sidebar's width counts the gutter between it and the
/// window's edge, and the page's own gutters are taken off once, in `content_beside`.
#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) struct Chrome {
    sidebar_left: Pixels,
    sidebar_right: Pixels,
    /// How wide each sidebar beside the page will be once its slide lands.
    rest_left: Pixels,
    rest_right: Pixels,
    /// The width the left sidebar leaves free for an open right sidebar, counted even while
    /// the window is too narrow to show it.
    reserved_right: Pixels,
    /// The part of the page panel's foot covered by the player bar while it floats as an island.
    player_bottom: Pixels,
    /// Whether the bar is an island standing over the page clear of both sidebars.
    island_clear: bool,
    /// Whether the page runs to the window's edges, with no panel under it, no gutter beside it
    /// and no round corners, as it does in the capsule style.
    flush: bool,
    /// How far down the page the chrome floating over its top reaches, nothing where the title
    /// bar has a strip of its own.
    head: Pixels,
}

struct Installed(Entity<Chrome>);

impl Global for Installed {}

impl Chrome {
    pub fn entity(cx: &mut App) -> Entity<Chrome> {
        if cx.try_global::<Installed>().is_none() {
            let chrome = cx.new(|_| Chrome::default());
            cx.set_global(Installed(chrome));
        }
        cx.global::<Installed>().0.clone()
    }

    /// Publishes each sidebar beside the page as how wide it shows this frame and how wide it
    /// lands once its slide ends.
    pub(crate) fn publish(
        (left, rest_left): (Pixels, Pixels),
        (right, rest_right): (Pixels, Pixels),
        reserved_right: Pixels,
        cx: &mut App,
    ) {
        let next = Self {
            sidebar_left: left,
            sidebar_right: right,
            rest_left,
            rest_right,
            reserved_right,
            ..Self::get(cx)
        };
        let chrome = Self::entity(cx);
        chrome.update(cx, |chrome, cx| {
            if *chrome != next {
                *chrome = next;
                cx.notify();
            }
        });
    }

    pub fn get(cx: &App) -> Self {
        cx.try_global::<Installed>()
            .map(|installed| *installed.0.read(cx))
            .unwrap_or_default()
    }

    pub fn reserved_right(cx: &App) -> Pixels {
        Self::get(cx).reserved_right
    }

    /// How round each corner of the panel the page lies on is. GPUI does not clip a page to it, so
    /// whatever a page paints up to its edges rounds itself with these. A page with no panel has
    /// square ones.
    pub fn sheet_corners(cx: &App) -> Corners<Pixels> {
        match Self::flush(cx) {
            true => Corners::default(),
            false => Corners::all(panel_radius(cx)),
        }
    }

    /// Whether the page runs to the window's edges under chrome that floats over it, rather than
    /// lying on a panel between the sidebars.
    pub fn flush(cx: &App) -> bool {
        Self::get(cx).flush
    }

    /// How far down the page the chrome floating over its top reaches. A page starts its content
    /// below it and lets it scroll on under it, and whatever a page pins stands at its foot.
    pub fn top(cx: &App) -> Pixels {
        Self::get(cx).head
    }

    /// The open space between the page and what stands beside it.
    fn gutter(cx: &App) -> Pixels {
        match Self::flush(cx) {
            true => Pixels::ZERO,
            false => cx.theme().metrics.gutter,
        }
    }

    /// Publishes how the page stands in the window: whether it is `flush` with its edges, and how
    /// far down it the floating chrome reaches. The root sets both before a shell draws.
    pub(crate) fn set_frame(flush: bool, head: Pixels, cx: &mut App) {
        Self::entity(cx).update(cx, |chrome, cx| {
            if (chrome.flush, chrome.head) != (flush, head) {
                (chrome.flush, chrome.head) = (flush, head);
                cx.notify();
                cx.refresh_windows();
            }
        });
    }

    /// The extra scroll space needed to bring a page's last item above the player bar.
    pub fn bottom(cx: &App) -> Pixels {
        Self::get(cx).player_bottom
    }

    /// How much of a sidebar's foot the player bar covers: what it covers of a page when it runs
    /// under the sidebar, nothing while it stands as an island clear of it.
    pub fn sidebar_bottom(cx: &App) -> Pixels {
        let chrome = Self::get(cx);
        match chrome.island_clear {
            true => Pixels::ZERO,
            false => chrome.player_bottom,
        }
    }

    /// How far above a page's foot its scrollbar ends: clear of a floating island, or of the page
    /// panel's rounded bottom corner.
    pub fn track_bottom(cx: &App) -> Pixels {
        Self::bottom(cx).max(Self::sheet_corners(cx).bottom_right)
    }

    /// Places a button perched over a sidebar's rows. Beside an island standing clear of the
    /// sidebar it lines up with the island's middle. Over a bar that runs under the sidebar it
    /// stands above that bar, and with no bar there it keeps its own place at the foot.
    pub fn sidebar_perch(perch: Div, cx: &App) -> Div {
        let chrome = Self::get(cx);
        let metrics = cx.theme().metrics;
        match (chrome.island_clear, chrome.player_bottom > Pixels::ZERO) {
            (true, _) => {
                let pill = chrome.player_bottom - PlayerBar::clear(cx);
                perch.bottom((pill - metrics.control_small) / 2.)
            }
            (false, true) => perch.bottom(chrome.player_bottom + metrics.pad * 1.5),
            (false, false) => perch,
        }
    }

    /// Publishes whether the island stands over the page clear of both sidebars.
    pub(crate) fn set_island_clear(clear: bool, cx: &mut App) {
        Self::entity(cx).update(cx, |chrome, cx| {
            if chrome.island_clear != clear {
                chrome.island_clear = clear;
                cx.notify();
            }
        });
    }

    /// Publishes the player bar's overlap after its responsive height has been resolved.
    pub(crate) fn set_bottom(bottom: Pixels, cx: &mut App) {
        Self::entity(cx).update(cx, |chrome, cx| {
            if chrome.player_bottom != bottom {
                chrome.player_bottom = bottom;
                cx.notify();
                cx.refresh_windows();
            }
        });
    }

    pub fn content(window: &Window, cx: &App) -> Pixels {
        let chrome = Self::get(cx);
        content_beside(
            chrome.sidebar_left,
            chrome.sidebar_right,
            Self::gutter(cx),
            window.viewport_size().width,
        )
    }

    /// How much wider the page will be once every sliding sidebar has landed, negative while one
    /// slides out over it and nothing at rest. A layout that packs by width reads it to pack once
    /// for where the page is going rather than again on every frame of the slide.
    pub fn landing(window: &Window, cx: &App) -> Pixels {
        let chrome = Self::get(cx);
        let landed = content_beside(
            chrome.rest_left,
            chrome.rest_right,
            Self::gutter(cx),
            window.viewport_size().width,
        );
        page_of(landed, cx) - Self::page(window, cx)
    }

    pub fn room(window: &Window, cx: &App) -> Room {
        Room::of(Self::content(window, cx))
    }

    /// The width a page lays itself out in. The centred layout stops it at `metrics.page`, and
    /// the wide layout lets it fill the content area.
    pub fn page(window: &Window, cx: &App) -> Pixels {
        page_of(Self::content(window, cx), cx)
    }

    /// How much wider than its page the content area is on each side. A page adds it to its
    /// side padding, so on a wide window it stands centred while its scrollbar and any
    /// background it bleeds still reach the edges.
    pub fn margin(window: &Window, cx: &App) -> Pixels {
        ((Self::content(window, cx) - Self::page(window, cx)) / 2.).max(Pixels::ZERO)
    }

    /// How far right of the content area's centre a column with `slack` free on either side
    /// stands. On a window wide enough for the island it moves towards the window's centre, so
    /// it lines up with the player bar, but only as far as keeps `KEEP_INSETS` insets free on
    /// its narrower side. A page with little room beside it stays centred on the content area.
    /// It stays put too while the bar is an island centred on the page.
    pub fn shift(slack: Pixels, window: &Window, cx: &App) -> Pixels {
        let page = Sonora::global(cx)
            .settings
            .read(cx)
            .player_bar_island_page();
        let on_window = Self::window_room(window).fits(Room::Grand)
            && !(page && PlayerBar::floating(window, cx));
        if !on_window {
            return Pixels::ZERO;
        }
        let chrome = Self::get(cx);
        let slack = (slack - cx.theme().metrics.inset * KEEP_INSETS).max(Pixels::ZERO);
        window
            .pixel_snap((chrome.sidebar_right - chrome.sidebar_left) / 2.)
            .clamp(-slack, slack)
    }

    /// The side padding of a page that keeps `pad` of its own inside the margin, shifted as
    /// [`shift`](Self::shift) moves the page.
    pub fn sides(pad: Pixels, window: &Window, cx: &App) -> Sides {
        let margin = Self::margin(window, cx);
        let shift = Self::shift(margin, window, cx);
        Sides {
            left: pad + margin + shift,
            right: pad + margin - shift,
        }
    }

    /// Like [`sides`](Self::sides), with the padding either side of the shift on whole pixels.
    pub fn snapped_sides(pad: Pixels, window: &Window, cx: &App) -> Sides {
        let margin = Self::margin(window, cx);
        let shift = Self::shift(margin, window, cx);
        let pad = window.pixel_snap(pad + margin);
        Sides {
            left: pad + shift,
            right: pad - shift,
        }
    }

    /// Classifies chrome that spans the whole window, including the space under sidebars.
    pub fn window_room(window: &Window) -> Room {
        Room::of(window.viewport_size().width)
    }
}

#[cfg(test)]
mod tests {
    use gpui::px;
    use state::PageWidth;

    use super::{SidebarResize, content_beside, flush_room, page_fit, sidebar_slot};

    #[test]
    fn the_grip_springs_across_each_midpoint_before_release() {
        let mut resize = SidebarResize::default();
        let (rail, full) = (px(60.), px(160.));
        for (width, target, slides) in [
            (200., 200., 0),
            (120., 160., 0),
            (109., 60., 1),
            (31., 60., 1),
            (29., 0., 2),
            (0., 0., 2),
            (30., 60., 3),
            (110., 160., 4),
        ] {
            resize.drag_to(px(width), full, rail, full);
            assert_eq!((resize.drag, resize.slides), (Some(px(target)), slides));
        }
    }

    #[test]
    fn a_panel_without_a_rail_slides_shut_at_its_minimum_width() {
        let mut resize = SidebarResize::default();
        let full = px(240.);
        resize.drag_to(px(119.), full, px(0.), full);
        assert_eq!(resize.drag, Some(px(0.)));
        resize.present(px(90.), px(0.), full, px(12.));
        assert_eq!(resize.panel, Some(full));
        resize.drag = None;
        resize.present(px(8.), px(0.), full, px(12.));
        assert_eq!(resize.panel, Some(full));
        resize.present(px(0.), px(0.), full, px(12.));
        assert_eq!(resize.panel, None);
    }

    #[test]
    fn a_dragged_panel_leaves_its_gutter_out_of_its_width() {
        let mut resize = SidebarResize {
            drag: Some(px(300.)),
            ..Default::default()
        };
        let slot = sidebar_slot(px(300.), px(12.));
        resize.present(slot, slot, px(240.), px(12.));
        assert_eq!((resize.panel, resize.shown), (Some(px(300.)), px(312.)));
    }

    #[test]
    fn the_page_counts_every_gutter_once() {
        let gutter = px(12.);
        let beside = |left: f32, right: f32| {
            let (left, right) = (
                sidebar_slot(px(left), gutter),
                sidebar_slot(px(right), gutter),
            );
            content_beside(left, right, gutter, px(1440.))
        };
        assert_eq!(beside(292., 304.), px(796.));
        assert_eq!(beside(292., 0.), px(1112.));
        assert_eq!(beside(0., 0.), px(1416.));
    }

    #[test]
    fn a_flush_page_keeps_its_edges_only_where_there_is_room() {
        assert_eq!(flush_room(px(1440.)), px(1376.));
        assert_eq!(flush_room(px(700.)), px(700.));
    }

    #[test]
    fn centred_pages_stop_at_the_page_width_on_a_wide_window() {
        assert_eq!(
            page_fit(px(2400.), px(1600.), PageWidth::Centered),
            px(1600.)
        );
    }

    #[test]
    fn centred_pages_fill_a_window_narrower_than_the_page_width() {
        assert_eq!(
            page_fit(px(1200.), px(1600.), PageWidth::Centered),
            px(1200.)
        );
    }

    #[test]
    fn wide_pages_fill_the_content_area_even_past_the_page_width() {
        assert_eq!(page_fit(px(2400.), px(1600.), PageWidth::Wide), px(2400.));
    }
}
