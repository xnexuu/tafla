mod greeting;
mod quick;
mod rails;
mod showcase;

use std::rc::Rc;

use crate::chrome::Chrome;
use crate::shared::menus::{Item, ItemMenu};
use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Entity, MouseDownEvent, Pixels, Point, Render, ScrollHandle,
    WeakEntity, Window, div,
};
use i18n::t;
use music::GenreItem;
use state::{Home, Network, Playback, Sonora, is_played, is_suggested};
use ui::{ActiveTheme as _, Lazy, Popup, Scrollbar, Steady};

use self::quick::{QuickPicks, Tiling};
use self::showcase::Showcase;
use crate::shared::page::Page;
use crate::shared::part::Part;
use crate::shared::tracks::{PlaybackStatus, playback_status};
use crate::shared::trouble;

pub(crate) struct HomeView {
    home: Entity<Home>,
    playback: Entity<Playback>,
    playback_status: PlaybackStatus,
    width: Steady,
    quick_picks: Pager,
    picks: Option<Entity<Part<Self>>>,
    rails: Vec<Entity<Part<Self>>>,
    geometry: Option<(Pixels, Pixels, Pixels, bool)>,
    scrollbar: Entity<Scrollbar>,
    /// The submenu state of a track's context menu.
    menus: ItemMenu,
    context_menu: Option<(Item, Point<Pixels>)>,
}

#[derive(Default)]
struct Pager {
    columns: usize,
    page: usize,
}

impl Pager {
    fn fit(&mut self, columns: usize, pages: usize) -> usize {
        if self.columns != columns {
            self.columns = columns;
            self.page = 0;
        }
        self.page = self.page.min(pages.saturating_sub(1));
        self.page
    }
}

impl HomeView {
    pub(crate) fn new(
        home: Entity<Home>,
        playback: Entity<Playback>,
        cx: &mut Context<Self>,
    ) -> Self {
        let me = cx.entity_id();
        let playlist_scrollbar = cx.new(|_| Scrollbar::inset().watching(me));
        let menus = ItemMenu::new(playlist_scrollbar, cx);

        cx.observe(&home, |this, _, cx| {
            this.menus.reset(cx);
            this.context_menu = None;
            cx.notify();
        })
        .detach();
        let chrome = Chrome::entity(cx);
        cx.observe(&chrome, |_, _, cx| cx.notify()).detach();

        let library = Sonora::global(cx).library.clone();
        cx.observe(&library, |_, _, cx| cx.notify()).detach();

        let current_playback = playback_status(&playback, cx);
        cx.observe(&playback, |this, playback, cx| {
            if this.playback_status.changed(&playback, cx) {
                cx.notify();
            }
        })
        .detach();

        Self {
            home,
            playback,
            playback_status: current_playback,
            width: Steady::default(),
            quick_picks: Pager::default(),
            picks: None,
            rails: Vec::new(),
            geometry: None,
            scrollbar: cx.new(|_| Scrollbar::new(ScrollHandle::new()).watching(me)),
            menus,
            context_menu: None,
        }
    }

    /// Tells the feed whether this page is the one on screen, so it lands changes to what is
    /// drawn only while nobody is looking.
    pub(crate) fn set_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        self.home
            .update(cx, |home, cx| home.set_visible(visible, cx));
        if visible {
            cx.notify();
        }
    }

    /// Fetches the feed and the library it mixes from again.
    pub(crate) fn refresh(&mut self, cx: &mut Context<Self>) {
        self.home.update(cx, |home, cx| home.refresh(cx));
    }

    /// Whether Quick picks or the shelves are still on their way.
    pub(crate) fn is_loading(&self, cx: &App) -> bool {
        let home = self.home.read(cx);
        home.is_loading(cx) || home.is_feeding()
    }

    fn quick_picks(&mut self, width: Pixels, cx: &mut Context<Self>) -> AnyElement {
        let items = self.home.read(cx).quick_picks();
        let Tiling { columns, pages, .. } = Tiling::new(width, items.len());
        let page = self.quick_picks.fit(columns, pages);
        let opened = items.clone();
        let home = cx.entity().downgrade();

        QuickPicks::new(items, self.playback.clone(), width, page)
            .loading(self.home.read(cx).is_loading(cx))
            .on_previous(cx.listener(|this, _, _, cx| {
                this.quick_picks.page = this.quick_picks.page.saturating_sub(1);
                this.context_menu = None;
                cx.notify();
            }))
            .on_next(cx.listener(move |this, _, _, cx| {
                this.quick_picks.page = (this.quick_picks.page + 1).min(pages.saturating_sub(1));
                this.context_menu = None;
                cx.notify();
            }))
            .on_context_menu(move |place, event, _, cx| {
                open_item_menu(&home, &opened, place, event, cx);
            })
            .into_any_element()
    }

    fn showcase(&self, width: Pixels, cx: &Context<Self>) -> AnyElement {
        let home = self.home.read(cx);
        let items = showcase::varied(home.quick_picks(), home.recents());
        Showcase::new(items, self.playback.clone(), width)
            .loading(home.is_loading(cx))
            .into_any_element()
    }

    fn picks(&mut self, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let width = self.width.get();
        match Chrome::flush(cx) {
            true => self.showcase(width, cx),
            false => self.quick_picks(width, cx),
        }
    }

    fn parts(&mut self, rails: usize, cx: &mut Context<Self>) -> Entity<Part<Self>> {
        let page = cx.entity();
        self.rails.truncate(rails);
        for place in self.rails.len()..rails {
            let rail = move |home: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                let sections = home.home.read(cx).sections();
                rails::rail(place, sections, home.playback.clone(), home.width.get())
            };
            self.rails.push(cx.new(|cx| Part::new(&page, rail, cx)));
        }
        self.picks
            .get_or_insert_with(|| cx.new(|cx| Part::new(&page, Self::picks, cx)))
            .clone()
    }

    fn unsettle(&self, cx: &mut Context<Self>) {
        for part in self.rails.iter().chain(&self.picks) {
            part.update(cx, |part, _| part.unsettle());
        }
    }

    /// The page home shows in place of its shelves: the No connection state the moment the
    /// network is gone, since every row here comes from the provider, and the reason its feed
    /// failed otherwise. Asking for the feed again is the retry, and it starts the pauses
    /// between tries over.
    fn failure(&self, cx: &Context<Self>) -> Option<AnyElement> {
        if self.home.read(cx).is_local(cx) {
            return None;
        }
        let reason = match Network::lost(cx) {
            true => None,
            false => Some(self.home.read(cx).error()?.to_owned()),
        };
        let home = self.home.clone();

        Some(
            trouble::lost(
                "home-lost",
                t!("trouble-not-loaded"),
                reason.as_deref(),
                move |_, _, cx| {
                    home.update(cx, |home, cx| home.retry(cx));
                },
                cx,
            )
            .size_full()
            .into_any_element(),
        )
    }
}

impl Render for HomeView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let session = Sonora::global(cx).session.read(cx);
        if session.local_only() && session.local_paths().is_empty() && !session.scanning() {
            return div()
                .size_full()
                .child(crate::shared::local::unconfigured("home-local-folder", cx))
                .into_any_element();
        }
        if let Some(failure) = self.failure(cx) {
            return div()
                .id("home-failure")
                .role(Role::Alert)
                .size_full()
                .child(failure)
                .into_any_element();
        }

        let inset = cx.theme().metrics.inset;
        // The side padding sits on whole pixels, so Quick picks and the shelves under it are
        // laid out from one width and end on the same pixel at either side.
        let sides = Chrome::snapped_sides(inset, window, cx);
        let available =
            (Chrome::content(window, cx) - (sides.left + sides.right)).max(ui::MIN_CONTENT);
        self.width.follow(available);
        let context_menu = self.context_menu.clone().map(|(item, position)| {
            let menu = item.menu(&self.menus, self.playback.clone(), false, cx);
            Popup::new(position, menu).on_close(cx.listener(|this, _, _, cx| {
                this.context_menu = None;
                cx.notify();
            }))
        });

        let flush = Chrome::flush(cx);
        let width = self.width.get();
        let theme = cx.theme();
        let geometry = (width, theme.font_size, theme.radius, flush);
        if self.geometry.replace(geometry) != Some(geometry) {
            self.unsettle(cx);
        }
        let sections = self.home.read(cx).sections();
        let feeding = self.home.read(cx).is_feeding();
        let part = self.parts(sections.len(), cx);
        let picks = Lazy::new("home-quick-picks", move |_, cx| Part::scrolled(&part, cx))
            .revision(u64::from(flush));
        let mut shelves = match sections.is_empty() && feeding {
            true => rails::pending(width, window, cx),
            false => rails::rails(&self.rails, width, cx),
        };
        if flush {
            let home = self.home.read(cx);
            let items = showcase::varied(home.quick_picks(), home.recents());
            let from = showcase::posters(width).min(items.len());
            let leads = home.leads_played() && !shelves.is_empty();
            let recents = match leads {
                true => from,
                false => home.recents(),
            };
            let [recent, picks] = showcase::rails(&items, from, recents, &self.playback, width, cx);
            let ahead = sections
                .iter()
                .take_while(|section| is_played(section) || is_suggested(section))
                .count()
                .min(shelves.len());
            shelves.splice(ahead..ahead, picks);
            shelves.splice(0..0, recent);
        }

        Page::new("home-page", &self.scrollbar)
            .hold()
            .snapped()
            .side(inset)
            .py(inset)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_8()
                    .child(ui::held("home-quick-picks", picks))
                    .children(shelves),
            )
            .when_some(context_menu, |this, menu| this.child(menu))
            .into_any_element()
    }
}

fn open_item_menu(
    home: &WeakEntity<HomeView>,
    items: &Rc<Vec<GenreItem>>,
    place: usize,
    event: &MouseDownEvent,
    cx: &mut gpui::App,
) {
    let Some(item) = items.get(place).and_then(Item::of) else {
        return;
    };
    let Some(home) = home.upgrade() else {
        return;
    };
    home.update(cx, |this, cx| {
        this.menus.reset(cx);
        this.context_menu = Some((item, event.position));
        cx.notify();
    });
}
