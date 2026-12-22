use gpui::prelude::*;
use gpui::{App, Context, Entity, Pixels, Render, StyleRefinement, Window, div, px};
use router::Destination;
use state::{AppSettings, AppStyle, Playback, Queue, SideTab, Sonora};
use ui::{ActiveTheme as _, Entrance, Glass as _, MIN_CONTENT, Panel, Room, Side, Veiled as _};

use crate::chrome::aside::friends::FriendsPanel;
use crate::chrome::aside::playing::PlayingPanel;
use crate::chrome::{Aside, Comments, Members};

const MIN_WIDTH: Pixels = px(240.);
const MAX_WIDTH: Pixels = px(560.);
/// How far a tab stands in from the panel's edges, in pads. GPUI does not clip it to the panel's
/// round corners, and this far in its own square ones stay inside their curve.
const TAB_INSET: f32 = 1.25;

fn fills_content(width: Pixels) -> bool {
    !Room::of(width).fits(Room::Wide)
}

/// The right sidebar: what is playing, the queue and the lyrics, which share one view, the
/// members of the session or Jam the listener is in, the comments on the song playing, and what
/// the listener's friends play.
///
/// Under the capsule style the same panel is a sheet that floats over the page. The app starts
/// with it put away there, and whether it shows is kept apart from the sidebar's own state.
pub(crate) struct SidebarRight {
    playing: Entity<PlayingPanel>,
    aside: Entity<Aside>,
    members: Entity<Members>,
    comments: Entity<Comments>,
    friends: Entity<FriendsPanel>,
    settings: Entity<AppSettings>,
    width: Pixels,
    open: bool,
    tab: SideTab,
    resize: super::SidebarResize,
    /// Whether the window has room for the sidebar, as of the last frame.
    roomy: bool,
    /// Whether the workspace is on show, rather than the fullscreen player over it.
    on_show: bool,
    /// The entrance of the tab the open sidebar just switched to, the one a page makes as the
    /// listener moves to it, while it plays.
    entrance: Option<Entrance>,
    /// The style the app wore when the settings last changed.
    style: AppStyle,
}

impl SidebarRight {
    pub(crate) fn new(
        queue: Entity<Queue>,
        playback: Entity<Playback>,
        cx: &mut Context<Self>,
    ) -> Self {
        let settings = Sonora::global(cx).settings.clone();
        let width = px(settings.read(cx).sidebar_right_width()).clamp(MIN_WIDTH, MAX_WIDTH);
        let open = settings.read(cx).sidebar_right_open();
        let tab = settings.read(cx).sidebar_right_tab();
        // the shared view starts on the queue while a tab of its own is what shows
        let shown = match tab {
            SideTab::Playing | SideTab::Members | SideTab::Comments | SideTab::Friends => {
                SideTab::Queue
            }
            tab => tab,
        };
        let playing = cx.new(PlayingPanel::new);
        let aside = cx.new(|cx| Aside::new(queue, playback, shown, true, cx));
        let members = cx.new(Members::new);
        let comments = cx.new(Comments::new);
        let friends = cx.new(FriendsPanel::new);
        let trail = router::trail(cx);
        let on_show = !matches!(trail.read(cx).current(), Destination::Fullscreen);
        cx.observe(&trail, |this, trail, cx| {
            let on_show = !matches!(trail.read(cx).current(), Destination::Fullscreen);
            if std::mem::replace(&mut this.on_show, on_show) != on_show {
                this.attend(cx);
            }
        })
        .detach();
        // a provider that tells nothing about friends takes their tab off the sidebar
        let session = Sonora::global(cx).session.clone();
        cx.observe(&session, |this, _, cx| {
            if this.tab == SideTab::Friends {
                cx.notify();
            }
        })
        .detach();
        cx.observe(&settings, |this, settings, cx| {
            this.follow_style(cx);
            if this.tab != SideTab::Lyrics || settings.read(cx).lyrics_enabled() {
                return;
            }
            this.tab = SideTab::Queue;
            if this.open {
                this.enter(cx);
            }
            this.aside
                .update(cx, |aside, cx| aside.show(SideTab::Queue, cx));
            settings.update(cx, |settings, cx| {
                settings.set_sidebar_right_tab(SideTab::Queue, cx)
            });
            cx.notify();
        })
        .detach();

        let style = settings.read(cx).style();
        let sidebar = Self {
            playing,
            aside,
            members,
            comments,
            friends,
            settings,
            style,
            width,
            open,
            tab,
            resize: Default::default(),
            roomy: true,
            on_show,
            entrance: None,
        };
        sidebar.attend(cx);
        sidebar
    }

    /// Takes up the state the sidebar has in the style the app just put on: the sheet put away,
    /// or the sidebar as the listener left it.
    fn follow_style(&mut self, cx: &mut Context<Self>) {
        let style = self.settings.read(cx).style();
        if std::mem::replace(&mut self.style, style) == style {
            return;
        }
        self.open = self.settings.read(cx).sidebar_right_open();
        // The count of slides stays, so the change of width lands at once rather than sliding.
        self.resize = super::SidebarResize {
            slides: self.resize.slides,
            ..Default::default()
        };
        self.entrance = None;
        self.attend(cx);
        cx.notify();
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    pub(crate) fn slides(&self) -> usize {
        self.resize.slides
    }

    /// How wide the sidebar is when it shows, whether or not it shows now.
    pub(crate) fn breadth(&self) -> Pixels {
        self.resize.panel.unwrap_or(self.width)
    }

    /// Takes the width the workspace shows this frame, so the sidebar keeps drawing until a
    /// slide or drag is over. Both widths count the gutter beside the panel.
    pub(crate) fn present(&mut self, shown: Pixels, target: Pixels, cx: &mut Context<Self>) {
        let gutter = cx.theme().metrics.gutter;
        if self.resize.present(shown, target, MIN_WIDTH, gutter) {
            cx.notify();
        }
    }

    pub(crate) fn available(window: &Window) -> bool {
        !fills_content(window.viewport_size().width)
    }

    pub(crate) fn covers_content(&self, _window: &Window) -> bool {
        false
    }

    /// How much of the window's width the sidebar takes, the gutter beside it included.
    pub(crate) fn occupied_width(&self, window: &Window, cx: &App) -> Pixels {
        match Self::available(window) {
            false => Pixels::ZERO,
            true => self.reserved_width(cx),
        }
    }

    /// The width the left sidebar has to leave free for this one. It counts an open sidebar
    /// even while the window is too narrow to show it, so the left sidebar collapses first and
    /// stays collapsed when this one hides in turn.
    pub(crate) fn reserved_width(&self, cx: &App) -> Pixels {
        let width = match self.open {
            false => Pixels::ZERO,
            true => self.resize.drag.unwrap_or(self.width),
        };
        super::sidebar_slot(width, cx.theme().metrics.gutter)
    }

    /// Ends an edge drag. One let go of at zero closes the sidebar and keeps its saved width,
    /// and any other width is saved.
    pub(crate) fn settle(&mut self, cx: &mut Context<Self>) {
        let Some(width) = self.resize.drag.take() else {
            return;
        };
        if width == Pixels::ZERO {
            self.close(cx);
        } else {
            self.width = width;
            self.persist(cx);
            cx.notify();
        }
        cx.refresh_windows();
    }

    pub(crate) fn toggle(&mut self, cx: &mut Context<Self>) {
        self.open = !self.open;
        self.resize.slides += 1;
        if self.open && matches!(self.tab, SideTab::Queue | SideTab::Lyrics) {
            let tab = self.tab;
            self.aside.update(cx, |aside, cx| aside.show(tab, cx));
        }
        self.remember(cx);
        cx.notify();
    }

    /// Shows `tab`. Asking for the tab already on show puts it away again: any other tab gives way
    /// to what is playing, which no button of its own opens, and that one closes the sidebar. The
    /// sheet over the page just closes.
    pub(crate) fn show(&mut self, tab: SideTab, cx: &mut Context<Self>) {
        if tab == SideTab::Lyrics && !self.settings.read(cx).lyrics_enabled() {
            return;
        }
        let tab = match self.open && self.tab == tab {
            true if tab == SideTab::Playing || self.style == AppStyle::Capsule => {
                self.close(cx);
                return;
            }
            true => SideTab::Playing,
            false => tab,
        };
        if self.tab != tab {
            self.settings
                .update(cx, |settings, cx| settings.set_sidebar_right_tab(tab, cx));
        }
        if matches!(tab, SideTab::Queue | SideTab::Lyrics) {
            self.aside.update(cx, |aside, cx| aside.show(tab, cx));
        }
        // A sidebar that opens on the tab slides out with it instead.
        if self.open && self.tab != tab {
            self.enter(cx);
        }
        self.tab = tab;
        if !self.open {
            self.resize.slides += 1;
        }
        self.open = true;
        self.remember(cx);
        cx.notify();
    }

    /// Shows `tab`, and leaves it be when the sidebar already shows it, where `show` would put it
    /// away.
    pub(crate) fn reveal(&mut self, tab: SideTab, cx: &mut Context<Self>) {
        if self.open && self.tab == tab {
            return;
        }
        self.show(tab, cx);
    }

    pub(crate) fn close(&mut self, cx: &mut Context<Self>) {
        self.aside.update(cx, |aside, cx| aside.dismiss(cx));
        if self.open {
            self.resize.slides += 1;
        }
        self.open = false;
        self.remember(cx);
        cx.notify();
    }

    /// Starts the entrance over the tab just switched to, unless the listener reduces motion.
    fn enter(&mut self, cx: &App) {
        self.entrance = (!cx.reduce_motion()).then(Entrance::start);
    }

    /// How much of the tab just switched to is still hidden, from 1 as the switch starts to 0
    /// once its entrance ends. It asks for another frame while the entrance runs.
    fn hidden(&mut self, window: &mut Window, cx: &App) -> f32 {
        let Some(entrance) = self.entrance else {
            return 0.;
        };
        if cx.reduce_motion() || !entrance.running() {
            self.entrance = None;
            return 0.;
        }
        window.request_animation_frame();
        entrance.hidden()
    }

    fn remember(&self, cx: &mut Context<Self>) {
        let open = self.open;
        self.settings
            .update(cx, |settings, cx| settings.set_sidebar_right_open(open, cx));
        self.attend(cx);
    }

    /// The tab the sidebar draws: the one chosen, or what is playing in place of the friends of
    /// a provider that tells nothing about them.
    fn drawn(&self, cx: &App) -> SideTab {
        match self.tab {
            SideTab::Friends if !Sonora::global(cx).friends.read(cx).available(cx) => {
                SideTab::Playing
            }
            tab => tab,
        }
    }

    /// Tells the comments and the friends whether their panels show, so they load only while
    /// they do.
    fn attend(&self, cx: &mut App) {
        let friends = self.open && self.roomy && self.on_show && self.tab == SideTab::Friends;
        self.friends
            .update(cx, |panel, cx| panel.set_shown(friends, cx));
        let shown = self.open && self.tab == SideTab::Comments;
        Sonora::global(cx)
            .comments
            .clone()
            .update(cx, |comments, cx| comments.want(shown, cx));
    }

    fn persist(&self, cx: &mut Context<Self>) {
        let width = self.width / px(1.);
        self.settings.update(cx, |settings, cx| {
            settings.set_sidebar_right_width(width, cx)
        });
    }
}

impl Render for SidebarRight {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let roomy = Self::available(window);
        if std::mem::replace(&mut self.roomy, roomy) != roomy {
            self.attend(cx);
        }
        if !(self.open && roomy) && self.resize.shown == Pixels::ZERO {
            return div().into_any_element();
        }

        let theme = *cx.theme();
        let radius = super::panel_radius(cx);
        let shown = self.drawn(cx);
        // What is playing pads itself, since its pictures follow the panel's own corners.
        let inset = match shown {
            SideTab::Playing => Pixels::ZERO,
            _ => theme.metrics.pad * TAB_INSET,
        };
        // The tab switched to enters the way a page does: a scrim of the ground's own colour
        // fades off it, so the queue and lyrics stay cached. A see-through window has no such
        // colour, so there the tab carries the fade itself and is drawn uncached while it runs,
        // since a cached view replays the opacity it was first painted with.
        let hidden = self.hidden(window, cx);
        let dissolving = theme.transparent && hidden > 0.;
        let tab = match shown {
            SideTab::Playing => self.playing.clone().into_any_element(),
            SideTab::Members => self.members.clone().into_any_element(),
            SideTab::Comments => self.comments.clone().into_any_element(),
            SideTab::Friends => self.friends.clone().into_any_element(),
            _ if dissolving => self.aside.clone().into_any_element(),
            // The lyrics sheet redraws on its own while a song plays, which leaves the sidebar
            // and the workspace around it be.
            _ => self
                .aside
                .clone()
                .cached(StyleRefinement::default().size_full())
                .when(self.tab == SideTab::Lyrics, |this| this.island())
                .into_any_element(),
        };

        Panel::new("sidebar-right", Side::Right, self.breadth())
            .limits(Pixels::ZERO, MAX_WIDTH)
            // The page keeps a gutter on either side and the panel one beside the window's edge.
            .reach(super::cap(
                MIN_WIDTH,
                MAX_WIDTH,
                MIN_CONTENT + theme.metrics.gutter * 3.,
                window,
            ))
            .grip_above(super::Chrome::bottom(cx))
            .on_resize(cx.listener(|this, width: &Pixels, _, cx| {
                this.resize
                    .drag_to(*width, this.width, Pixels::ZERO, MIN_WIDTH);
                cx.notify();
            }))
            .rounded(radius)
            .panel_surface(cx)
            .p(inset)
            .child(
                div()
                    .relative()
                    .size_full()
                    .min_h_0()
                    .when(hidden > 0., |this| this.overflow_hidden())
                    .child(
                        div()
                            .size_full()
                            // At rest the tab is drawn bare, outside any layer, so whatever
                            // frosts in it keeps its backdrop.
                            .when(hidden > 0., |this| match theme.transparent {
                                true => this.entering(hidden),
                                false => this.veiled(hidden),
                            })
                            .child(tab),
                    )
                    .when(hidden > 0. && !theme.transparent, |this| {
                        this.child(
                            div()
                                .absolute()
                                .inset_0()
                                .rounded(radius)
                                .bg(theme.background)
                                .opacity(hidden),
                        )
                    }),
            )
            .into_any_element()
    }
}
