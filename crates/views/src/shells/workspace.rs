use std::time::Duration;

use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{
    AnyElement, AnyView, App, Context, Div, Entity, FocusHandle, Pixels, Render, SpringConfig,
    Stateful, StyleRefinement, px,
};
use gpui::{Window, deferred, div};
use input::WORKSPACE_CONTEXT;
use router::{Destination, LibraryTab, navigate};
use state::{AppSettings, AppStyle, Playback, Queue, SideTab, Sonora};
use ui::{
    Activate, ActiveTheme as _, Deselect, Entrance, Listing, PageDown, PageUp, Panes, Remove,
    SelectAllRows, SelectFirst, SelectLast, SelectNext, SelectPrevious, Sprung, Veiled as _,
    shown_listing,
};

use crate::chrome::{
    AppNotice, Chrome, Footing, Held, PlayerBar, Question, SidebarLeft, SidebarRight, SwipeCue,
    TitleBarOptions, foot_radius, panel_radius,
};
use crate::screens::settings::{BarRaised, bar_raised};
use crate::shells::Shell;

/// How close in pixels a sliding sidebar has to come to its width to count as landed.
const SLIDE_REST: f32 = 0.5;
/// How long a sidebar takes to slide out and back at the default animation speed.
const SLIDE: Duration = Duration::from_millis(200);
/// How close the island's shift between the sheet's centre and the window's, or its glide on
/// from where the pointer held it, has to come to its end to count as landed.
const SHIFT_REST: f32 = 0.002;
const PAGE_FILL: f32 = 0.4;
const RAISED: usize = 1;

pub(crate) struct Workspace {
    sidebar: Entity<SidebarLeft>,
    pub(super) player_bar: Entity<PlayerBar>,
    settings: Entity<AppSettings>,
    pub(super) sidebar_right: Entity<SidebarRight>,
    notice: Entity<AppNotice>,
    #[cfg(windows)]
    apple: Entity<crate::chrome::AppleStrip>,
    question: Entity<Question>,
    swipe_cue: Entity<SwipeCue>,
    content: AnyView,
    transition: Option<Entrance>,
    focus: FocusHandle,
    left_slide: Slide,
    pub(super) right_slide: Slide,
    /// Where the island stands between the sheet's centre, at 0, and the window's, at 1. It
    /// springs there when the island stops or starts fitting on the sheet.
    island_shift: Option<Sprung>,
    /// Where the island stood last frame, as its left edge and its width with clear space.
    island_at: Option<(Pixels, Pixels)>,
    /// Where the island stood when the pointer left it, and how far it has glided on from there
    /// to where it belongs, 0 to 1.
    island_glide: Option<((Pixels, Pixels), Sprung)>,
}

/// How far a sidebar beside the page has slid out. It springs when the listener opens or closes
/// the sidebar or a drag snaps it across a midpoint, and follows any other change of width at
/// once.
#[derive(Default)]
pub(super) struct Slide {
    spring: Option<Sprung>,
    /// The sidebar's count of slides as last seen.
    slides: usize,
}

impl Slide {
    /// Steps towards `width` and answers how wide the sidebar shows this frame. A new count in
    /// `slides` starts a slide from where the last one is, so a reversal turns back mid-flight.
    /// The first call lands at once, so the window opens with its sidebars already out.
    pub(super) fn follow(
        &mut self,
        width: Pixels,
        slides: usize,
        window: &Window,
        cx: &App,
    ) -> Pixels {
        let target = width / px(1.);
        let spring = self.spring.get_or_insert_with(|| Sprung::at(target));
        if slides == self.slides && spring.resting() {
            spring.jump(target);
        }
        self.slides = slides;
        px(spring
            .follow(target, slide(), SLIDE_REST, window, cx)
            .max(0.))
    }
}

impl Workspace {
    pub fn new(
        playback: Entity<Playback>,
        queue: Entity<Queue>,
        content: AnyView,
        cx: &mut Context<Self>,
    ) -> Self {
        let sidebar = cx.new(SidebarLeft::new);
        let sidebar_right = cx.new(|cx| SidebarRight::new(queue.clone(), playback.clone(), cx));
        let player_bar = cx.new(|cx| PlayerBar::new(playback.clone(), queue, cx));
        // The island holds still under the pointer and moves on once it leaves.
        cx.subscribe(&player_bar, |_, _, _: &Held, cx| cx.notify())
            .detach();
        cx.observe(&sidebar, |_, _, cx| cx.notify()).detach();
        cx.observe(&sidebar_right, |_, _, cx| cx.notify()).detach();
        let settings = Sonora::global(cx).settings.clone();
        cx.observe(&settings, |_, _, cx| cx.notify()).detach();
        cx.observe_global::<BarRaised>(|_, cx| cx.notify()).detach();

        Self {
            sidebar,
            player_bar,
            settings,
            sidebar_right,
            notice: cx.new(AppNotice::new),
            #[cfg(windows)]
            apple: cx.new(crate::chrome::AppleStrip::new),
            question: cx.new(Question::new),
            swipe_cue: cx.new(SwipeCue::new),
            content,
            transition: None,
            focus: cx.focus_handle(),
            left_slide: Slide::default(),
            right_slide: Slide::default(),
            island_shift: None,
            island_at: None,
            island_glide: None,
        }
    }

    /// Where the island stands this frame, given the `span` it belongs at. While the pointer rests
    /// on it the island holds where it stood, so its buttons stay under the pointer as a sidebar
    /// comes or goes, and once the pointer leaves it glides on to where it belongs. A window
    /// narrowed under a held island still keeps it inside.
    fn hold_island(
        &mut self,
        span: (Pixels, Pixels),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Pixels, Pixels) {
        let viewport = window.viewport_size().width;
        let held = self.player_bar.read(cx).held();
        let shown = match (held, self.island_at) {
            (true, Some((left, width))) => {
                let width = width.min(viewport);
                let at = (left.clamp(Pixels::ZERO, viewport - width), width);
                self.island_glide = Some((at, Sprung::at(0.)));
                at
            }
            _ => match self.island_glide.as_mut() {
                Some((from, glide)) if *from != span => {
                    let progress = glide.follow(1., slide(), SHIFT_REST, window, cx);
                    let between = |from: Pixels, to: Pixels| from + (to - from) * progress;
                    let shown = (between(from.0, span.0), between(from.1, span.1));
                    if glide.resting() {
                        self.island_glide = None;
                    }
                    shown
                }
                _ => {
                    self.island_glide = None;
                    span
                }
            },
        };
        // Root reads where the island stood for the toasts before this frame lays it out, so a
        // move with nothing else animating draws once more to bring them along.
        if self.island_at != Some(shown) {
            window.request_animation_frame();
        }
        self.island_at = Some(shown);
        shown
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.focus, cx);
    }

    pub fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }

    fn capsuled(&self, cx: &App) -> bool {
        self.settings.read(cx).style() == AppStyle::Capsule
    }

    pub fn toggle_sidebar(&self, cx: &mut Context<Self>) {
        match self.capsuled(cx) {
            true => navigate(Destination::Library(LibraryTab::Playlists), cx),
            false => self.sidebar.update(cx, |sidebar, cx| sidebar.toggle(cx)),
        }
    }

    pub fn dismiss_sheet(&self, cx: &mut Context<Self>) -> bool {
        let open = self.capsuled(cx) && self.sidebar_right.read(cx).is_open();
        if open {
            self.sidebar_right.update(cx, |panel, cx| panel.close(cx));
        }
        open
    }

    pub fn toggle_sidebar_right(&self, cx: &mut Context<Self>) {
        self.sidebar_right.update(cx, |panel, cx| panel.toggle(cx));
    }

    pub fn show_side(&self, tab: SideTab, window: &Window, cx: &mut Context<Self>) {
        if !SidebarRight::available(window) {
            return;
        }
        self.sidebar_right
            .update(cx, |panel, cx| panel.show(tab, cx));
    }

    /// Opens the right sidebar on `tab` without closing it when it already shows there.
    pub fn reveal_side(&self, tab: SideTab, window: &Window, cx: &mut Context<Self>) {
        if !SidebarRight::available(window) {
            return;
        }
        self.sidebar_right
            .update(cx, |panel, cx| panel.reveal(tab, cx));
    }

    pub fn set_content(&mut self, content: AnyView, cx: &mut Context<Self>) {
        self.content = content;
        cx.notify();
    }

    pub fn reveal_content(&mut self, cx: &mut Context<Self>) -> Duration {
        if cx.reduce_motion() {
            self.transition = None;
            return Duration::ZERO;
        }

        let entrance = Entrance::start();
        self.transition = Some(entrance);
        cx.notify();
        entrance.span()
    }

    pub fn finish_transition(&mut self, cx: &mut Context<Self>) {
        if self.transition.take().is_some() {
            cx.notify();
        }
    }

    fn hidden(&mut self, window: &mut Window, cx: &Context<Self>) -> f32 {
        if cx.reduce_motion() {
            self.transition = None;
            return 0.;
        }
        let Some(transition) = self.transition else {
            return 0.;
        };
        if transition.running() {
            window.request_animation_frame();
        }
        transition.hidden()
    }

    pub(super) fn frame(&self) -> Stateful<Div> {
        div()
            .id("workspace")
            .role(Role::Main)
            .relative()
            .flex()
            .flex_col()
            .w_full()
            .h_full()
            .flex_1()
            .min_h_0()
            .key_context(super::shell_context(WORKSPACE_CONTEXT))
            .track_focus(&self.focus)
            .on_action(on_listing_focus::<SelectNext>(Listing::select_next))
            .on_action(on_listing_focus::<SelectPrevious>(Listing::select_previous))
            .on_action(on_listing_focus::<PageDown>(Listing::page_down))
            .on_action(on_listing_focus::<PageUp>(Listing::page_up))
            .on_action(on_listing_focus::<SelectFirst>(Listing::select_first))
            .on_action(on_listing_focus::<SelectLast>(Listing::select_last))
            .on_action(on_listing_focus::<SelectAllRows>(Listing::select_all))
            .on_action(on_listing::<Deselect>(Listing::deselect))
            .on_action(on_listing::<Activate>(Listing::activate))
            .on_action(on_listing::<Remove>(Listing::remove))
    }

    pub(super) fn page(
        &mut self,
        sliding: bool,
        round: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let hidden = self.hidden(window, cx);
        let dissolving = cx.theme().transparent;
        let scrim = match dissolving {
            true => 0.,
            false => hidden,
        };
        let content = match (dissolving && hidden > 0.) || sliding {
            true => self.content.clone().into_any_element(),
            false => self
                .content
                .clone()
                .cached(StyleRefinement::default().size_full())
                .island()
                .into_any_element(),
        };
        let backdrop = cx.theme().background;
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .when(hidden > 0., |this| this.overflow_hidden())
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .flex_col()
                    .map(|this| match dissolving {
                        true => this.entering(hidden),
                        false => this.veiled(hidden),
                    })
                    .child(content),
            )
            .when(scrim > 0., |this| {
                this.child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded(round)
                        .bg(backdrop)
                        .opacity(scrim),
                )
            })
    }

    pub(super) fn island(
        &mut self,
        (start, sheet): (Pixels, Pixels),
        page: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<(Pixels, Pixels)> {
        let island = PlayerBar::floating(window, cx).then(|| {
            let target = match page && PlayerBar::island_fits(sheet, window, cx) {
                true => 0.,
                false => 1.,
            };
            let shift = self
                .island_shift
                .get_or_insert_with(|| Sprung::at(target))
                .follow(target, slide(), SHIFT_REST, window, cx);
            let span = PlayerBar::island_span(start, sheet, shift, window, cx);
            self.hold_island(span, window, cx)
        });
        if island.is_none() {
            self.island_shift = None;
            self.island_at = None;
            self.island_glide = None;
        }
        self.player_bar
            .update(cx, |bar, cx| bar.stand(island.map(|(_, width)| width), cx));
        island
    }

    pub(super) fn right_panel(&self, shown: Pixels, cx: &App) -> AnyElement {
        let breadth = self.sidebar_right.read(cx).breadth();
        let panel = self
            .sidebar_right
            .clone()
            .cached(StyleRefinement::default().flex_none().w(breadth).h_full());
        slid(
            panel.into_any_element(),
            panel_radius(cx),
            shown,
            breadth,
            cx.theme().metrics.gutter,
            false,
        )
    }

    pub(super) fn bar(
        &self,
        island: Option<(Pixels, Pixels)>,
        window: &Window,
        cx: &App,
    ) -> AnyElement {
        let raised = bar_raised(window, cx);
        let gutter = cx.theme().metrics.gutter;
        let bar = div()
            .relative()
            .when(!PlayerBar::floating(window, cx), |bar| {
                bar.child(
                    div()
                        .absolute()
                        .top_0()
                        .left(gutter)
                        .right(gutter)
                        .bottom(gutter)
                        .child(Panes::track(panel_radius(cx))),
                )
            })
            .map(|bar| match island {
                Some((left, width)) => bar.absolute().bottom_0().left(left).w(width),
                None => bar,
            })
            .map(|bar| match raised {
                true => bar.child(self.player_bar.clone()),
                false => bar.child(
                    self.player_bar
                        .clone()
                        .cached(
                            StyleRefinement::default()
                                .w_full()
                                .h(PlayerBar::height(window, cx)),
                        )
                        .island(),
                ),
            });
        match raised {
            true => deferred(bar).with_priority(RAISED).into_any_element(),
            false => bar.into_any_element(),
        }
    }

    pub(super) fn cue(&self) -> Entity<SwipeCue> {
        self.swipe_cue.clone()
    }

    pub(super) fn notice(&self) -> impl IntoElement {
        deferred(self.notice.clone())
    }

    #[cfg(windows)]
    pub(super) fn apple(&self) -> Option<AnyElement> {
        Some(self.apple.clone().into_any_element())
    }

    #[cfg(not(windows))]
    pub(super) fn apple(&self) -> Option<AnyElement> {
        None
    }

    pub(super) fn question(&self) -> Entity<Question> {
        self.question.clone()
    }
}

impl Shell for Workspace {
    fn title_bar(&self, content: Option<AnyView>, cx: &App) -> TitleBarOptions {
        TitleBarOptions {
            navigation: true,
            sidebar_open: self.sidebar.read(cx).is_open(),
            sidebar_right: Some(self.sidebar_right.read(cx).is_open()),
            border: false,
            sheet: true,
            content,
            transparent: false,
            floating: self.capsuled(cx),
        }
    }

    /// The player bar, or the island's pill while the bar floats. The island can stand off the
    /// window's centre over the sheet, so the toasts centre on it and slide out from under it
    /// whole. Root asks before the workspace renders, so that is where the island stood last
    /// frame.
    fn footing(&self, window: &Window, cx: &App) -> Footing {
        let footing = Footing::bar(PlayerBar::top(window, cx));
        match (PlayerBar::floating(window, cx), self.island_at) {
            (true, Some((left, width))) => footing.across(left, width),
            _ => footing,
        }
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Panes::clear(cx);
        if self.capsuled(cx) {
            return self.capsule(window, cx).into_any_element();
        }
        if !cx.has_active_drag() {
            self.sidebar.update(cx, |sidebar, cx| sidebar.settle(cx));
            self.sidebar_right
                .update(cx, |sidebar, cx| sidebar.settle(cx));
        }
        let reserved = self.sidebar_right.read(cx).reserved_width(cx);
        self.sidebar
            .update(cx, |sidebar, cx| sidebar.adapt(reserved, window, cx));
        // Each sidebar beside the page slides out and back, and the page gives way as it goes.
        let left_target = self.sidebar.read(cx).occupied_width(cx);
        let right_target = self.sidebar_right.read(cx).occupied_width(window, cx);
        let left_slides = self.sidebar.read(cx).slides();
        let right_slides = self.sidebar_right.read(cx).slides();
        let left = self.left_slide.follow(left_target, left_slides, window, cx);
        let right = self
            .right_slide
            .follow(right_target, right_slides, window, cx);
        self.sidebar
            .update(cx, |sidebar, cx| sidebar.present(left, left_target, cx));
        self.sidebar_right
            .update(cx, |sidebar, cx| sidebar.present(right, right_target, cx));
        // In narrow windows the same spring moves the overlay without resizing the page.
        let overlay = self.sidebar.read(cx).overlays();
        let (left, left_target, overlay_width) = match overlay {
            true => (Pixels::ZERO, Pixels::ZERO, left),
            false => (left, left_target, Pixels::ZERO),
        };
        let left_breadth = self.sidebar.read(cx).breadth();
        let theme = *cx.theme();
        let gutter = theme.metrics.gutter;

        Chrome::publish((left, left_target), (right, right_target), reserved, cx);
        let covered = self.sidebar_right.read(cx).covers_content(window);
        let bar_height = PlayerBar::height(window, cx);
        let floating = PlayerBar::floating(window, cx);
        let bottom = match floating {
            true => bar_height - gutter,
            false => Pixels::ZERO,
        };
        Chrome::set_bottom(bottom, cx);
        let round = panel_radius(cx);
        // A cached view is laid out from the style given here and its own root
        // style is never consulted, so it can only be cached while it is in the
        // flow at a width this knows: an overlaid sidebar places itself, and a
        // closed one hides itself and takes no space at all. A sliding one keeps its
        // full width and moves in from past the window's edge, and is cached on either side so
        // a slide never rebuilds what it moves.
        let sidebar = match overlay || (left == Pixels::ZERO && !self.sidebar.read(cx).is_open()) {
            true => self.sidebar.clone().into_any_element(),
            false => slid(
                self.sidebar
                    .clone()
                    .cached(StyleRefinement::default().w(left_breadth).h_full())
                    .into_any_element(),
                round,
                left,
                left_breadth,
                gutter,
                true,
            ),
        };
        let sidebar_right = match right == Pixels::ZERO && !self.sidebar_right.read(cx).is_open() {
            true => self.sidebar_right.clone().into_any_element(),
            false => self.right_panel(right, cx),
        };
        let viewport = window.viewport_size().width;
        let page = self.settings.read(cx).player_bar_island_page();
        let sheet = match page {
            true => (
                overlay_width + left,
                viewport - overlay_width - left - right,
            ),
            false => (Pixels::ZERO, viewport),
        };
        let island = self.island(sheet, page, window, cx);
        // While the island stands over the page clear of the sidebars, their floating buttons
        // stand at their foot rather than above a bar that is not there.
        let (start, end) = (overlay_width + left, viewport - right);
        let over = island.is_some_and(|(at, width)| at < start || at + width > end);
        Chrome::set_island_clear(island.is_some() && !over, cx);
        let sliding = left != left_target || right != right_target;
        let page = self.page(sliding, round, window, cx);

        self.frame()
            .bg(theme.background)
            .rounded_b(foot_radius(window, cx))
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .when(!overlay, |this| this.child(sidebar))
                    .child(
                        div()
                            .relative()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .mx(gutter)
                            .mb(gutter)
                            .rounded(round)
                            .bg(theme.panel_fill().opacity(PAGE_FILL))
                            .when(covered, |this| this.hidden())
                            // A two-finger swipe across the page steps through its history,
                            // as in a browser.
                            .on_scroll({
                                let cue = self.swipe_cue.clone();
                                move |event, window, cx| {
                                    cue.update(cx, |cue, cx| cue.follow(event, window, cx));
                                }
                            })
                            .child(page)
                            .child(self.swipe_cue.clone())
                            .child(
                                div()
                                    .absolute()
                                    .inset_0()
                                    .rounded(round)
                                    .border_1()
                                    .border_color(theme.panel_edge()),
                            ),
                    )
                    .child(sidebar_right)
                    .when(overlay, |this| this.child(self.sidebar.clone())),
            )
            .children(self.apple())
            .child(self.bar(island, window, cx))
            .child(self.question())
            .child(self.notice())
            .into_any_element()
    }
}

fn slid(
    sidebar: AnyElement,
    round: Pixels,
    shown: Pixels,
    breadth: Pixels,
    gutter: Pixels,
    leading: bool,
) -> AnyElement {
    div()
        .relative()
        .flex_none()
        .h_full()
        .w(shown)
        .child(
            div()
                .absolute()
                .top_0()
                .bottom(gutter)
                .w(breadth)
                .map(|this| match leading {
                    true => this.right_0(),
                    false => this.left_0(),
                })
                .child(Panes::track(round))
                .child(sidebar),
        )
        .into_any_element()
}

fn on_listing_focus<A: gpui::Action>(
    run: fn(&(dyn Listing + 'static), &mut Window, &mut App),
) -> impl Fn(&A, &mut Window, &mut App) {
    move |_, window, cx| {
        if let Some(table) = shown_listing(cx) {
            table.focus(window, cx);
            run(table.as_ref(), window, cx);
            cx.stop_propagation();
        }
    }
}

fn on_listing<A: gpui::Action>(
    run: fn(&(dyn Listing + 'static), &mut App),
) -> impl Fn(&A, &mut Window, &mut App) {
    move |_, _, cx| {
        if let Some(table) = shown_listing(cx) {
            run(table.as_ref(), cx);
            cx.stop_propagation();
        }
    }
}

/// The spring a sidebar slides out and back on, and the island moves beside it on: quick,
/// without overshoot and stretched by the listener's animation speed.
fn slide() -> SpringConfig {
    ui::spring(ui::paced(SLIDE).as_secs_f32(), 0.)
}
