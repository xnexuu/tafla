use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;

use ui::{
    ActiveTheme as _, Button, Card, Deck, DraggedPin, Edge, Glass as _, Label, MenuItem, Panel,
    Picker, Pin, PinKind, Pinnable as _, Popup, SNUG, Scroller, Shield, Side, Spot, Text, Vacancy,
    drop_gap, drop_into, drop_marker,
};

use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Bounds, Context, Div, DragMoveEvent, Entity, FontWeight, Hsla, MouseButton,
    MouseDownEvent, Pixels, Point, Render, ScrollHandle, SharedString, svg,
};
use gpui::{Window, div, px};
use i18n::t;
use input::TogglePowerbar;
use music::{ItemId, Shape, Track};
use router::{Destination, LibraryTab, Navigation, NavigationEvent, navigate};
use state::{
    Addition, AppSettings, Item, Leaving, Library, Origin, Outcome, PinSort, Pins, Playback, Shelf,
    ShelfPick, SidePart, SideSeat, Slot, Sonora, Toasts, Variant,
};

use crate::chrome::panels;
use crate::shared::beside;
use crate::shared::cards::track_status;
use crate::shared::kept;
use crate::shared::marks::ProviderMark;
use crate::shared::menus::{ItemMenu, item_menu};
use crate::shared::pins::leaving;
use crate::shared::playlist_editor::{Edit, PlaylistEditor};
use crate::shared::station_menu::tune_all;

const PINS: &str = "sidebar-pins";

const MIN_WIDTH: Pixels = px(240.);
const MAX_WIDTH: Pixels = px(480.);
const HINT_HEIGHT: Pixels = px(42.);
const VACANCY_HEIGHT: Pixels = px(88.);
/// How far the pin mark on a library row falls back from the accent.
const PIN_MARK: f32 = 0.7;
const ROW_GAP: Pixels = px(2.);
const COVER_ROUND: f32 = 0.75;
const HEADING_TIGHT: f32 = -0.035;
const HEAD_INSET: f32 = 1.75;
/// The rail's side padding in rem.
const RAIL_INSET: f32 = 0.5;
const BORDER: Pixels = px(1.);
/// How far the scrollbar's thumb stands in from the sidebar's edge, which sets it about midway
/// between the rows and the sheet's edge.
const BAR_INSET: Pixels = px(2.);
/// The side padding of a navigation row, which the library heading lines up with. It matches
/// the regular `ui::Button`.
const ROW_INSET: Pixels = px(12.);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Narrow {
    Playlists,
    Albums,
    Artists,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Entry {
    Liked,
    Service(usize),
    Pinned(usize),
    Shelved(usize),
}

impl Narrow {
    const ALL: [Self; 3] = [Self::Playlists, Self::Albums, Self::Artists];

    fn key(self) -> &'static str {
        match self {
            Self::Playlists => "nav-playlists",
            Self::Albums => "nav-albums",
            Self::Artists => "nav-artists",
        }
    }

    fn keeps(self, kind: PinKind) -> bool {
        match self {
            Self::Playlists => {
                matches!(kind, PinKind::Playlist | PinKind::Folder | PinKind::Liked)
            }
            Self::Albums => kind == PinKind::Album,
            Self::Artists => kind == PinKind::Artist,
        }
    }
}

pub(crate) struct SidebarLeft {
    settings: Entity<AppSettings>,
    trail: Entity<Navigation>,
    width: Pixels,
    open: bool,
    /// Whether the listener folded the sidebar down to the rail.
    rail: bool,
    /// Whether the bars are being arranged, which opens the sidebar so items can go into it.
    arranging: bool,
    rail_width: Pixels,
    /// Whether the window leaves too little room for the full width, so only the rail fits.
    narrow: bool,
    cramped: bool,
    forced: Option<bool>,
    resize: super::SidebarResize,
    narrowed: Option<Narrow>,
    dropping: bool,
    drop_gap: Option<usize>,
    shelf_gap: Option<usize>,
    /// The playlist a dragged song is held over, which takes the song instead of a new pin.
    drop_into: Option<Pin>,
    playback: Entity<Playback>,
    pins: Entity<Pins>,
    library: Entity<Library>,
    track_menu: ItemMenu,
    context_menu: Option<(Pin, Point<Pixels>)>,
    scrollbar: Entity<ui::Scrollbar>,
    popovers: ui::Popovers,
    menu_bounds: Rc<Cell<Bounds<Pixels>>>,
}

impl SidebarLeft {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let settings = Sonora::global(cx).settings.clone();
        let playback = Sonora::global(cx).playback.clone();
        let pins = Sonora::global(cx).pins.clone();
        let library = Sonora::global(cx).library.clone();
        cx.observe(&Sonora::global(cx).phone.clone(), |_, _, cx| cx.notify())
            .detach();
        cx.observe(&library, |_, _, cx| cx.notify()).detach();
        cx.observe(&pins, |_, _, cx| cx.notify()).detach();
        let shelves = Sonora::global(cx).side_shelves.clone();
        cx.observe(&shelves, |_, _, cx| cx.notify()).detach();
        cx.observe(&playback, |_, _, cx| cx.notify()).detach();
        let stations = Sonora::global(cx).radio_stations.clone();
        cx.observe(&stations, |_, _, cx| cx.notify()).detach();
        let session = Sonora::global(cx).session.clone();
        cx.observe(&session, |_, _, cx| cx.notify()).detach();
        // a Comments item placed here shows while a song can carry them
        let comments = Sonora::global(cx).comments.clone();
        cx.observe(&comments, |_, _, cx| cx.notify()).detach();
        let chrome = super::Chrome::entity(cx);
        cx.observe(&chrome, |_, _, cx| cx.notify()).detach();
        let me = cx.entity_id();
        let playlist_scrollbar = cx.new(|_| ui::Scrollbar::inset().watching(me));
        let scrollbar = cx.new(|_| {
            ui::Scrollbar::new(ScrollHandle::new())
                .passive()
                .edge_inset(BAR_INSET)
                .watching(me)
        });
        let width = sidebar_width(settings.read(cx));
        let open = settings.read(cx).sidebar_open();
        let rail = settings.read(cx).sidebar_rail();
        let trail = router::trail(cx);

        cx.observe(&settings, |_, _, cx| cx.notify()).detach();
        cx.observe(&trail, |this, _, cx| {
            this.arranging = panels::arranging(cx);
            cx.notify();
        })
        .detach();
        cx.subscribe(&trail, |this, _, _: &NavigationEvent, cx| {
            this.dismiss(cx);
            cx.notify();
        })
        .detach();

        Self {
            settings,
            trail,
            width,
            open,
            rail,
            arranging: panels::arranging(cx),
            rail_width: Pixels::ZERO,
            narrow: false,
            forced: None,
            cramped: false,
            resize: Default::default(),
            narrowed: None,
            dropping: false,
            drop_gap: None,
            shelf_gap: None,
            drop_into: None,
            playback,
            pins,
            library,
            track_menu: ItemMenu::new(playlist_scrollbar, cx),
            context_menu: None,
            scrollbar,
            popovers: ui::Popovers::default(),
            menu_bounds: Rc::default(),
        }
    }

    fn dismiss_menu(&mut self, cx: &mut Context<Self>) {
        self.track_menu.reset(cx);
        self.context_menu = None;
        cx.notify();
    }

    fn menu(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let (pin, position) = self.context_menu.clone()?;
        let menu = item_menu(&pin, &self.track_menu, self.playback.clone(), cx);

        Some(
            Popup::new(position, menu)
                .on_close(cx.listener(|this, _, _, cx| this.dismiss_menu(cx))),
        )
    }

    pub fn is_open(&self) -> bool {
        self.forced
            .unwrap_or((self.open || self.arranging) && !self.cramped)
    }

    pub fn overlays(&self) -> bool {
        self.cramped && (self.is_open() || self.resize.shown > Pixels::ZERO)
    }

    /// Whether the window has folded a full sidebar onto the rail by itself. An overlaid one
    /// floats over the content, so it keeps the listener's own width.
    fn squeezed(&self) -> bool {
        self.narrow && !self.cramped
    }

    /// Whether the sidebar is drawn as the rail, which it is whenever its current width is
    /// below halfway between the rail and the minimum, partway through a slide or drag too.
    fn folded(&self) -> bool {
        self.breadth() < (self.rail_width + MIN_WIDTH) / 2.
    }

    /// Takes the width the workspace shows this frame, so the sidebar keeps drawing until a
    /// slide or drag is over. Both widths count the gutter beside the panel.
    pub(crate) fn present(&mut self, shown: Pixels, target: Pixels, cx: &mut Context<Self>) {
        let gutter = cx.theme().metrics.gutter;
        if self.resize.present(shown, target, self.rail_width, gutter) {
            cx.notify();
        }
    }

    pub fn slides(&self) -> usize {
        self.resize.slides
    }

    /// How wide the sidebar is when it shows, whether or not it shows now.
    pub fn breadth(&self) -> Pixels {
        self.resize.panel.unwrap_or_else(|| self.rest_width())
    }

    /// The width the sidebar settles at once no drag or slide moves it.
    fn rest_width(&self) -> Pixels {
        match self.rail || self.squeezed() {
            true => self.rail_width,
            false => self.width,
        }
    }

    fn dismiss(&mut self, cx: &mut Context<Self>) {
        if !(self.cramped && self.is_open()) {
            return;
        }
        self.resize.slides += 1;
        self.forced = Some(false);
        cx.notify();
    }

    pub fn occupied_width(&self, cx: &App) -> Pixels {
        let width = match self.is_open() {
            true => self.resize.drag.unwrap_or_else(|| self.rest_width()),
            false => Pixels::ZERO,
        };
        super::sidebar_slot(width, cx.theme().metrics.gutter)
    }

    pub fn toggle(&mut self, cx: &mut Context<Self>) {
        // Arranging panels holds a full sidebar open, so a toggle there would only flip the saved
        // state and hide it once the user is done.
        if self.arranging && !self.cramped {
            return;
        }
        self.resize.slides += 1;
        match self.cramped {
            true => self.forced = Some(!self.is_open()),
            false => {
                self.open = !self.open;
                self.persist(cx);
            }
        }
        cx.notify();
    }

    fn ceiling(&self, window: &Window, cx: &Context<Self>) -> Pixels {
        let gutter = cx.theme().metrics.gutter;
        let reserved = match self.overlays() {
            true => gutter * 2.,
            // Held to the room that keeps it unfolded, so a drag never widens it onto the rail.
            // The page keeps a gutter on either side and the panel one beside the window's edge.
            false => SNUG + super::Chrome::reserved_right(cx) + gutter * 3.,
        };

        super::cap(MIN_WIDTH, MAX_WIDTH, reserved, window)
    }

    /// Steps the sidebar down as the window narrows, from the room left once `right` pixels
    /// are held back for the right sidebar: a full sidebar folds onto the rail once it would
    /// leave the content less than `SNUG`, and either one goes cramped when even the rail
    /// leaves less than that. This runs inside a render, where a notify schedules nothing,
    /// so a flip asks for a full window refresh too. That effect lands once the draw is over.
    pub fn adapt(&mut self, right: Pixels, window: &Window, cx: &mut Context<Self>) {
        self.width = ui::snapped(self.width, window);
        self.rail_width = rail_width(window, cx);

        let gutters = cx.theme().metrics.gutter * 3.;
        let room = window.viewport_size().width - right - gutters;
        let narrow = room - self.width < SNUG;
        let cramped = room - self.rail_width < SNUG;
        if narrow == self.narrow && cramped == self.cramped {
            return;
        }
        if cramped != self.cramped {
            self.forced = None;
        }
        self.narrow = narrow;
        self.cramped = cramped;
        cx.notify();
        cx.refresh_windows();
    }

    /// Ends an edge drag. One let go of at zero closes the sidebar and keeps the saved width and
    /// fold, so the toggle reopens it as it was. Runs inside a render, so it asks for a window
    /// refresh for the title bar's toggle to follow.
    pub(crate) fn settle(&mut self, cx: &mut Context<Self>) {
        let Some(width) = self.resize.drag.take() else {
            return;
        };
        if width == Pixels::ZERO {
            match self.cramped {
                true => self.forced = Some(false),
                false => self.open = false,
            }
        } else if !self.squeezed() {
            self.rail = width == self.rail_width;
            if !self.rail {
                self.width = width;
            }
        }
        self.persist(cx);
        cx.notify();
        cx.refresh_windows();
    }

    fn unfolded_menu(&self, cx: &App) -> bool {
        panels::tiled(cx) && !self.folded() && panels::panelled(cx)
    }

    fn dots_menu(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.theme();
        let shown = panels::revealed(cx).min(1.);
        let group = |slot: Slot, cx: &App| {
            let tiles = panels::tiles(slot, Variant::Full, window, cx);
            let base = div().id(SharedString::from(format!("sidebar-{}", slot.id())));
            panels::frame(slot, base, window, cx).children(tiles)
        };
        let caption = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(theme.metrics.pad)
            .h(theme.metrics.control_small)
            .px(theme.metrics.pad)
            .text_size(theme.text(Text::Small))
            .text_color(theme.muted_foreground)
            .child(
                svg()
                    .path(icons::path("icons/ellipsis.svg"))
                    .flex_none()
                    .size(theme.text(Text::Body))
                    .text_color(theme.muted_foreground),
            )
            .child(
                Label::new(panels::slot_name(Slot::Sidebar, cx))
                    .spoken("sidebar-dots-menu")
                    .min_w_0()
                    .truncate(),
            );
        let menu = div()
            .flex()
            .flex_none()
            .flex_col()
            .p_1()
            .popover_surface(cx)
            .rounded(theme.radius)
            .border_1()
            .border_color(theme.panel_edge())
            .child(caption)
            .child(group(Slot::Sidebar, cx))
            .child(self.divider(cx))
            .child(group(Slot::Library, cx));
        let whole = div()
            .relative()
            .flex()
            .flex_none()
            .flex_col()
            .pb(theme.metrics.pad)
            .child(menu)
            .child(panels::measure(self.menu_bounds.clone()));
        let height = self.menu_bounds.get().size.height;

        div()
            .flex()
            .flex_none()
            .flex_col()
            .mb(theme.metrics.pad - panels::spacing(window))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .flex_col()
                    .when(shown < 1., |this| {
                        this.h(height * shown).overflow_hidden().opacity(shown)
                    })
                    .child(whole),
            )
            .child(self.chips(cx))
            .into_any_element()
    }

    /// The sidebar's two slots of navigation items as a column of icons on the rail, with a rule
    /// between the slots. The full sidebar keeps them in the menu `pages` draws. While the bars are
    /// arranged both slots show as tiles, empty or not.
    fn navigation(&self, window: &Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let folded = self.folded();
        let variant = match folded {
            true => Variant::Compact,
            false => Variant::Full,
        };
        let mut rows = Vec::new();
        if self.unfolded_menu(cx) {
            rows.push(self.dots_menu(window, cx));
            return rows;
        }
        if panels::tiled(cx) {
            for slot in [Slot::Sidebar, Slot::Library] {
                if slot == Slot::Library {
                    rows.push(match folded {
                        true => self.divider(cx),
                        false => self.section("sidebar-library", cx),
                    });
                }
                let tiles = panels::tiles(slot, variant, window, cx);
                let base = div().id(SharedString::from(format!("sidebar-{}", slot.id())));
                rows.push(
                    panels::frame(slot, base, window, cx)
                        .children(tiles)
                        .into_any_element(),
                );
            }
            rows.push(self.gap(cx));
            return rows;
        }
        if !folded {
            return rows;
        }
        let draw = |wanted: Slot, cx: &App| -> Vec<AnyElement> {
            placed(window, cx)
                .filter(|(slot, _)| *slot == wanted)
                .filter_map(|(slot, item)| {
                    panels::control(item, slot, Variant::Compact, window, cx)
                })
                .collect()
        };
        let top = draw(Slot::Sidebar, cx);
        let library = draw(Slot::Library, cx);
        if top.is_empty() && library.is_empty() {
            return rows;
        }
        let ruled = !top.is_empty() && !library.is_empty();
        rows.extend(top);
        if ruled {
            rows.push(self.divider(cx));
        }
        rows.extend(library);
        rows.push(self.divider(cx));
        rows
    }

    /// A heading over a group of entries, set like a settings group's heading. It starts where
    /// the glyphs of the rows below it start.
    fn section(&self, key: &'static str, cx: &App) -> AnyElement {
        let theme = cx.theme();

        div()
            .flex()
            .flex_none()
            .items_center()
            .h(theme.metrics.control_small)
            .pl(ROW_INSET)
            .mt(theme.metrics.pad)
            .child(
                Label::new(i18n::lookup(key, None))
                    .eyebrow()
                    .font_weight(FontWeight::MEDIUM),
            )
            .into_any_element()
    }

    fn gap(&self, cx: &App) -> AnyElement {
        div().h(cx.theme().metrics.pad).into_any_element()
    }

    /// A rule between two groups on the rail, where there is no room for a heading.
    fn divider(&self, cx: &App) -> AnyElement {
        let theme = cx.theme();

        div()
            .h(BORDER)
            .mx_2()
            .my_1()
            .bg(theme.sidebar_border)
            .into_any_element()
    }

    fn head(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = *cx.theme();
        let round = |id: &'static str, icon: &'static str, tooltip: &'static str| {
            Button::new(id)
                .ghost()
                .icon(icon)
                .tooltip(tooltip)
                .size(theme.metrics.control)
                .px_0()
                .rounded_full()
        };

        div()
            .flex()
            .flex_none()
            .flex_col()
            .gap(theme.metrics.pad)
            .px_3()
            .pt(theme.metrics.pad * HEAD_INSET)
            .pb(theme.metrics.pad)
            .child(
                div()
                    .flex()
                    .items_center()
                    .pl(theme.metrics.pad)
                    .child(
                        Label::new(t!("sidebar-library"))
                            .heading("sidebar-library", 2)
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(theme.text(Text::Title))
                            .font_weight(FontWeight::BOLD)
                            .letter_spacing(HEADING_TIGHT)
                            .text_color(theme.foreground),
                    )
                    .child(
                        round("sidebar-search", "icons/search.svg", "powerbar-title").on_click(
                            |_, window, cx| window.dispatch_action(Box::new(TogglePowerbar), cx),
                        ),
                    )
                    .child(
                        round("sidebar-add", "icons/plus.svg", "menu-new-playlist").on_click(
                            cx.listener(|this, _, window, cx| {
                                let edit = Edit::Create {
                                    addition: Addition::Tracks(Vec::new()),
                                    shelf: this.lead(cx),
                                };
                                PlaylistEditor::open(edit, window, cx);
                            }),
                        ),
                    )
                    .child(self.sort_picker(cx))
                    .children(self.pages(window, cx)),
            )
            .when(!self.unfolded_menu(cx), |head| head.child(self.chips(cx)))
    }

    fn pages(&self, window: &Window, cx: &App) -> Option<AnyElement> {
        if self.unfolded_menu(cx) {
            let theme = *cx.theme();
            return Some(
                Button::new("sidebar-pages-open")
                    .ghost()
                    .icon("icons/ellipsis.svg")
                    .tooltip("common-more")
                    .size(theme.metrics.control)
                    .px_0()
                    .rounded_full()
                    .tint(theme.muted_foreground)
                    .selected(true)
                    .into_any_element(),
            );
        }
        if panels::tiled(cx) {
            return None;
        }
        let items: Vec<MenuItem> = placed(window, cx)
            .map(|(_, item)| panels::menu_item(item, cx))
            .collect();
        (!items.is_empty()).then(|| {
            Picker::icon("sidebar-pages", &self.popovers, "icons/ellipsis.svg")
                .tooltip("common-more")
                .width(Picker::NARROW)
                .tint(cx.theme().muted_foreground)
                .on_open(|_, _, cx| panels::close_submenus(cx))
                .items(items)
                .into_any_element()
        })
    }

    fn lead(&self, cx: &App) -> Shelf {
        match Sonora::global(cx).session.read(cx).authenticated()
            || self.library.read(cx).stocked(Shelf::Streaming)
        {
            true => Shelf::Streaming,
            false => Shelf::Local,
        }
    }

    fn chips(&self, cx: &mut Context<Self>) -> Div {
        let theme = *cx.theme();
        let ground = Hsla {
            a: 1.,
            ..theme.background
        };

        div()
            .flex()
            .flex_wrap()
            .gap_1()
            .children(Narrow::ALL.into_iter().map(|narrow| {
                let on = self.narrowed == Some(narrow);
                let (fill, hover, ink) = match on {
                    true => (theme.foreground, theme.foreground, ground),
                    false => (theme.secondary, theme.secondary_hover, theme.foreground),
                };
                Button::new(narrow.key())
                    .label(i18n::lookup(narrow.key(), None))
                    .fill(fill, hover)
                    .tint(ink)
                    .toggled(on)
                    .rounded_full()
                    .px_2()
                    .text_size(theme.text(Text::Label))
                    .font_weight(FontWeight::SEMIBOLD)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.narrowed = match this.narrowed == Some(narrow) {
                            true => None,
                            false => Some(narrow),
                        };
                        cx.notify();
                    }))
            }))
    }

    fn entries(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let pins = self.pins.read(cx);
        let pinned = pins.entries(cx);
        let rest = pins.library(cx);
        let liked = Pin::liked();
        let leads =
            pins.slug_of(&liked, cx).is_some() && !pinned.iter().any(|pin| pin.same(&liked));
        let kept = |pin: &Pin| {
            self.narrowed
                .is_none_or(|narrowed| narrowed.keeps(pin.kind))
        };
        let mut shown: Vec<Entry> = Vec::with_capacity(1 + pinned.len() + rest.len());
        shown.extend((leads && kept(&liked)).then_some(Entry::Liked));
        let services = match self.narrowed {
            None | Some(Narrow::Playlists) => self.services(cx),
            Some(Narrow::Albums | Narrow::Artists) => Vec::new(),
        };
        shown.extend((0..services.len()).map(Entry::Service));
        shown.extend(
            pinned
                .iter()
                .enumerate()
                .filter(|(_, pin)| kept(pin))
                .map(|(index, _)| Entry::Pinned(index)),
        );
        shown.extend(
            rest.iter()
                .enumerate()
                .filter(|(_, pin)| kept(pin))
                .map(|(index, _)| Entry::Shelved(index)),
        );
        if shown.is_empty() {
            return (!self.folded()).then(|| match self.dropping {
                true => hint(cx),
                false => vacancy(),
            });
        }

        let held = pinned.len();
        let count = shown.len();
        let row = match self.folded() {
            true => ui::Card::glance_size(window, cx),
            false => ui::snapped(cx.theme().metrics.library_row, window),
        };
        Some(
            Deck::new("sidebar-pins-deck")
                .rows((0..count).map(|_| row))
                .gap(ROW_GAP)
                .draw(cx.processor(move |this, index: usize, window, cx| {
                    let Some(entry) = shown.get(index).copied() else {
                        return div().into_any_element();
                    };
                    let pin = match entry {
                        Entry::Service(at) => {
                            return match services.get(at) {
                                Some(service) => {
                                    this.service_row(service, (index, count), window, cx)
                                }
                                None => div().into_any_element(),
                            };
                        }
                        Entry::Liked => Some(&liked),
                        Entry::Pinned(at) => pinned.get(at),
                        Entry::Shelved(at) => rest.get(at),
                    };
                    match pin {
                        Some(pin) => this.pin_row(
                            entry,
                            pin.clone(),
                            (held, rest.len()),
                            (index, count),
                            window,
                            cx,
                        ),
                        None => div().into_any_element(),
                    }
                }))
                .into_any_element(),
        )
    }

    fn services(&self, cx: &App) -> Vec<(SideSeat, Option<usize>)> {
        let shelves = Sonora::global(cx).side_shelves.read(cx).shelves().iter();
        shelves
            .map(|shelf| (shelf.seat, shelf.count()))
            .filter(|(_, count)| *count != Some(0))
            .collect()
    }

    fn service_row(
        &self,
        (seat, count): &(SideSeat, Option<usize>),
        place: (usize, usize),
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.theme();
        let folded = self.folded();
        let row = ui::snapped(theme.metrics.library_row, window);
        let radius = super::row_radius(cx);
        let pick = ShelfPick::Side(seat.slot);
        let page = Destination::Library(LibraryTab::Playlists);
        let shelves = Sonora::global(cx).side_shelves.clone();
        let active =
            self.trail.read(cx).current() == page && shelves.read(cx).pick(SidePart::Lists) == pick;
        let about = match count {
            Some(count) => t!("count-playlists", count = *count),
            None => t!("nav-playlists"),
        };
        let card = Card::new(
            SharedString::from(format!("sidebar-service-{}", seat.slot)),
            SharedString::from(seat.name),
        )
        .aria_description(about.clone())
        .fallback(ProviderMark::of(seat.slot).logo())
        .when(folded, Card::glance)
        .when(!folded, |card| {
            card.art(row - theme.metrics.pad * 2.)
                .art_radius(radius * COVER_ROUND)
                .size(Text::Heading)
                .weight(FontWeight::SEMIBOLD)
                .flex_none()
                .w_full()
                .min_w_0()
                .h(row)
                .rounded(radius)
        })
        .tint(theme.foreground)
        .meta(caption(about, false, cx))
        .lit(active, theme.sidebar_accent)
        .press(move |_, _, cx| {
            shelves.update(cx, |shelves, cx| shelves.choose(SidePart::Lists, pick, cx));
            navigate(page.clone(), cx);
        });

        div()
            .id(SharedString::from(format!("service-slot-{}", seat.slot)))
            .role(Role::ListItem)
            .aria_position_in_set(place.0 + 1)
            .aria_size_of_set(place.1)
            .relative()
            .flex_none()
            .w_full()
            .min_w_0()
            .child(card)
            .into_any_element()
    }

    fn sort_picker(&self, cx: &App) -> AnyElement {
        let chosen = self.pins.read(cx).sort(cx);
        let reversed = self.pins.read(cx).reversed(cx);
        let arrow = match reversed {
            true => "icons/chevron-down.svg",
            false => "icons/chevron-up.svg",
        };
        let pins = self.pins.clone();

        Picker::icon(
            "sidebar-pins-sort",
            &self.popovers,
            "icons/arrow-up-down.svg",
        )
        .tooltip("tool-sort")
        .sticky()
        .width(Picker::NARROW)
        .tint(match self.pins.read(cx).sorted(cx) {
            true => cx.theme().primary,
            false => cx.theme().muted_foreground,
        })
        .items(PinSort::ALL.into_iter().map(move |sort| {
            let pins = pins.clone();

            MenuItem::new(sort.id(), i18n::lookup(sort.key(), None))
                .selected(Some(sort) == chosen)
                .when(Some(sort) == chosen, |item| item.icon(arrow))
                .on_click(move |_, _, cx| {
                    pins.update(cx, |pins, cx| pins.choose(sort, cx));
                })
        }))
        .into_any_element()
    }

    fn pin_row(
        &self,
        entry: Entry,
        pin: Pin,
        (count, shelved): (usize, usize),
        place: (usize, usize),
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.theme();
        let accent = theme.sidebar_accent;
        let destination = Destination::from(&pin);
        // A station has no page of its own, so its row tunes in rather than opening one
        let station = (pin.kind == PinKind::Radio).then(|| Track {
            id: Some(state::pinned_track(&pin)),
            name: pin.title.clone(),
            cover: pin.cover.as_deref().map(Into::into),
            playable: true,
            ..Track::default()
        });
        // and a provider's station has none either, so its row plays it
        let starts = pin.kind == PinKind::Station;
        let active = station.is_none() && !starts && destination == self.trail.read(cx).current();
        let opened = pin.clone();
        let target = pin.clone();
        let aimed = self.drop_into.as_ref() == Some(&pin);
        let slot = match entry {
            Entry::Pinned(index) => Some(index),
            Entry::Liked | Entry::Service(_) | Entry::Shelved(_) => None,
        };
        let edge = match (self.drop_gap, slot) {
            (Some(gap), Some(index)) if gap == index => Some(Edge::Above),
            (Some(gap), Some(index)) if gap == count && index + 1 == count => Some(Edge::Below),
            _ => match (self.shelf_gap, entry) {
                (Some(gap), Entry::Shelved(index)) if gap == index => Some(Edge::Above),
                (Some(gap), Entry::Shelved(index)) if gap == index + 1 && gap == shelved => {
                    Some(Edge::Below)
                }
                _ => None,
            },
        };

        // a folder has no origin, so its row only opens
        let origin = Origin::of_pin(&pin);
        let (tuned, playing) = match (&station, &origin) {
            (Some(track), _) => track_status(track, &self.playback, cx),
            (None, Some(origin)) => (false, self.playback.read(cx).engaged(origin, cx)),
            (None, None) => (false, false),
        };
        let plays = station.is_some() || origin.is_some();
        let warmed = origin.clone();
        let live = station.is_some();
        let (started, pressed) = (station.clone(), station);
        let played = origin.clone().filter(|_| starts);

        let folded = self.folded();
        let about = self.about(&pin, cx);
        let row = ui::snapped(theme.metrics.library_row, window);
        let radius = super::row_radius(cx);
        let key = format!("{}-{}", pin.kind.key(), pin.id);
        let card = Card::new(SharedString::from(format!("pinned-{key}")), pin.label())
            .aria_description(i18n::lookup(pin.kind.key(), None))
            .cover(pin.cover.clone())
            .fallback(pin.kind.icon())
            .when(pin.kind.round(), Card::circle)
            .when(pin.kind == PinKind::Liked, Card::accent)
            .when(live, Card::stops)
            .when(folded, Card::glance)
            .when(pin.kind == PinKind::Folder && pin.cover.is_some(), |card| {
                card.glyph(pin.kind.icon())
            })
            .when(plays, |card| {
                card.play(
                    playing,
                    cx.listener(move |this, _, _, cx| match (&started, &origin) {
                        (Some(track), _) if !tuned => tune_all(track, cx),
                        (Some(_), _) => this
                            .playback
                            .update(cx, |playback, cx| playback.toggle_play(cx)),
                        (None, Some(origin)) => this
                            .playback
                            .update(cx, |playback, cx| playback.toggle_origin(origin, cx)),
                        (None, None) => {}
                    }),
                )
            })
            .when_some(warmed, |card, warmed| {
                let playback = self.playback.clone();
                card.warm(move |_, cx| {
                    playback.update(cx, |playback, cx| playback.warm_origin(&warmed, cx))
                })
            })
            .when(!folded, |card| {
                card.art(row - theme.metrics.pad * 2.)
                    .art_radius(radius * COVER_ROUND)
                    .size(Text::Heading)
                    .weight(FontWeight::SEMIBOLD)
                    .flex_none()
                    .w_full()
                    .min_w_0()
                    .h(row)
                    .rounded(radius)
            })
            .tint(theme.foreground)
            .meta(caption(about, slot.is_some(), cx))
            .lit(active && !aimed, accent)
            .chosen(aimed)
            // A folded row is only its cover, which opens the page, so a station there takes
            // over the play control the cover drops: a tuned one pauses or stops.
            .press(cx.listener(move |this, _, _, cx| {
                match &pressed {
                    Some(_) if folded && tuned => this
                        .playback
                        .update(cx, |playback, cx| playback.toggle_play(cx)),
                    Some(track) => tune_all(track, cx),
                    None => match &played {
                        Some(origin) => this
                            .playback
                            .update(cx, |playback, cx| playback.toggle_origin(origin, cx)),
                        None => navigate(destination.clone(), cx),
                    },
                }
            }))
            .menu(cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                this.track_menu.reset(cx);
                this.context_menu = Some((opened.clone(), event.position));
                cx.notify();
            }))
            .map(|card| match slot {
                Some(index) => card.pin_from(pin.clone(), Spot::new(PINS, index)),
                None => card.pin(pin.clone()),
            })
            .on_drag_move(
                cx.listener(move |this, event: &DragMoveEvent<DraggedPin>, _, cx| {
                    let at = match entry {
                        Entry::Pinned(index) | Entry::Shelved(index) => index,
                        Entry::Liked | Entry::Service(_) => 0,
                    };
                    let Some(gap) = drop_gap(event.bounds, event.event.position, at) else {
                        // A fast move can skip the edges, so the row lets go of its aim itself.
                        if this.drop_into.as_ref() == Some(&target) {
                            this.drop_into = None;
                            cx.notify();
                        }
                        return;
                    };
                    let dragged = event.drag(cx);
                    let into = (drop_into(event.bounds, event.event.position)
                        && this.accepts(dragged, &target, cx))
                    .then(|| target.clone());
                    let gapless = dragged.is_group() || beside::is_side_pin(&dragged.pin);
                    let (gap, shelf) = match (&into, gapless, entry) {
                        (Some(_), _, _) | (None, true, _) => (None, None),
                        (None, false, Entry::Pinned(_)) => (Some(gap), None),
                        (None, false, Entry::Liked | Entry::Service(_)) => (Some(0), None),
                        (None, false, Entry::Shelved(_)) => {
                            match this.pins.read(cx).shelves(&dragged.pin, cx) {
                                true => (None, Some(gap)),
                                false => (Some(count), None),
                            }
                        }
                    };
                    if this.drop_gap != gap || this.shelf_gap != shelf || this.drop_into != into {
                        this.drop_gap = gap;
                        this.shelf_gap = shelf;
                        this.drop_into = into;
                        cx.notify();
                    }
                }),
            );

        div()
            .id(SharedString::from(format!("pinned-slot-{key}")))
            .role(Role::ListItem)
            .aria_position_in_set(place.0 + 1)
            .aria_size_of_set(place.1)
            .relative()
            .flex_none()
            .w_full()
            .min_w_0()
            .child(card)
            .when_some(edge, |this, edge| this.child(drop_marker(edge, cx)))
            .into_any_element()
    }

    fn about(&self, pin: &Pin, cx: &App) -> SharedString {
        let library = self.library.read(cx);
        let said = match pin.kind {
            PinKind::Playlist if state::pinned_item(pin).is_local() && kept::mixing(cx) => {
                Some(t!("kind-tafla-playlist"))
            }
            PinKind::Playlist => library
                .playlist(&state::pinned_item(pin))
                .map(|playlist| SharedString::from(playlist.owner.clone())),
            PinKind::Album => library
                .album(&state::pinned_item(pin))
                .map(|album| SharedString::from(album.artists.clone())),
            PinKind::Liked => state::whole_liked(library, cx)
                .map(|tracks| t!("count-songs", count = tracks.len())),
            _ => None,
        };
        said.filter(|said| !said.is_empty())
            .unwrap_or_else(|| i18n::lookup(pin.kind.key(), None))
    }

    /// Whether `target` takes every dragged song: a playlist the listener may edit, on the same
    /// shelf as the songs, since a provider adds only its own tracks.
    fn accepts(&self, dragged: &DraggedPin, target: &Pin, cx: &App) -> bool {
        let playlist = state::pinned_item(target);
        let shelf = Shelf::of(&playlist);
        let taken = |pins: &[Pin]| match shelf.local() && kept::mixing(cx) {
            true => kept::takes_drop(pins, cx),
            false => beside::taken(pins, shelf).is_some(),
        };
        target.kind == PinKind::Playlist
            && self.library.read(cx).is_editable(&playlist)
            && taken(&dragged.pins())
    }

    fn keep_into(&self, target: &Pin, songs: &[Pin], cx: &mut Context<Self>) {
        let playlist = state::pinned_item(target);
        let library = self.library.read(cx);
        let mut seen = HashSet::new();
        let fresh: Vec<Pin> = songs
            .iter()
            .filter(|pin| {
                let track = state::pinned_track(pin);
                library.holds(&playlist, &track) != Some(true) && seen.insert(track)
            })
            .cloned()
            .collect();
        if fresh.is_empty() {
            return Toasts::about(Outcome::Info, "toast-track-held", target.title.clone(), cx);
        }
        self.library.update(cx, |library, cx| {
            library.add_tracks_to_playlist(playlist, kept::dropped(&fresh, cx), cx)
        });
    }

    fn moves(&self, target: &Pin, dragged: &DraggedPin, window: &Window, cx: &App) -> bool {
        let playlist = state::pinned_item(target);
        window.modifiers().shift
            && !dragged.is_group()
            && state::pinned_track(&dragged.pin).is_local()
            && self.leaves(&dragged.pin, &playlist, cx).is_some()
    }

    /// Adds a dropped selection of songs to a playlist in their order, leaving out the songs the
    /// playlist is known to hold and repeats within the selection.
    fn add_all_into(&self, target: &Pin, songs: &[Pin], cx: &mut Context<Self>) {
        let playlist = state::pinned_item(target);
        let library = self.library.read(cx);
        let mut seen = HashSet::new();
        let tracks = songs
            .iter()
            .map(state::pinned_track)
            .filter(|track| {
                library.holds(&playlist, track) != Some(true) && seen.insert(track.clone())
            })
            .collect();
        self.library.update(cx, |library, cx| {
            library.add_tracks_to_playlist(playlist, Addition::Tracks(tracks), cx)
        });
    }

    /// Adds a dropped song to a playlist, and asks first when the playlist holds the song already.
    /// Shift held on the drop moves the song instead.
    fn add_into(&self, target: &Pin, song: &Pin, window: &mut Window, cx: &mut Context<Self>) {
        let library = self.library.read(cx);
        let Some(playlist) = library.playlist(&state::pinned_item(target)).cloned() else {
            return;
        };
        let track = state::pinned_track(song);
        let leaving = window
            .modifiers()
            .shift
            .then(|| self.leaves(song, &playlist.id, cx))
            .flatten();
        match library.holds(&playlist.id, &track) == Some(true) {
            true => PlaylistEditor::open(
                Edit::Again {
                    playlist,
                    track,
                    leaving,
                },
                window,
                cx,
            ),
            false => self.library.update(cx, |library, cx| match leaving {
                Some(leaving) => library.move_to_playlist(playlist.id, track, leaving, cx),
                None => library.add_to_playlist(playlist.id, track, cx),
            }),
        }
    }

    /// What a moved song leaves. The favorites count only on a `Shape::Saved` shelf, since a
    /// catalog page lists every song.
    fn leaves(&self, song: &Pin, target: &ItemId, cx: &App) -> Option<Leaving> {
        let library = self.library.read(cx);
        match leaving(song.origin.as_ref()?)? {
            Leaving::Liked => {
                (library.shape(Shelf::Streaming) == Shape::Saved).then_some(Leaving::Liked)
            }
            Leaving::Playlist(id) => {
                (id != *target && library.is_editable(&id)).then_some(Leaving::Playlist(id))
            }
        }
    }

    fn persist(&self, cx: &mut Context<Self>) {
        let width = self.width / px(1.);
        let open = self.open;
        let rail = self.rail;
        self.settings.update(cx, |settings, cx| {
            settings.set_sidebar(width, open, rail, cx)
        });
    }
}

fn placed<'a>(window: &'a Window, cx: &'a App) -> impl Iterator<Item = (Slot, Item)> + 'a {
    [Slot::Sidebar, Slot::Library]
        .into_iter()
        .flat_map(|slot| {
            panels::items(slot, cx)
                .into_iter()
                .map(move |item| (slot, item))
        })
        .filter(|(slot, item)| !panels::elsewhere(*item, *slot, true))
        .filter(|(_, item)| panels::pressable(*item, window, cx))
}

impl Render for SidebarLeft {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let gutter = theme.metrics.gutter;
        let radius = super::panel_radius(cx);

        self.adapt(super::Chrome::reserved_right(cx), window, cx);

        if !cx.has_active_drag() {
            self.dropping = false;
            self.drop_gap = None;
            self.shelf_gap = None;
            self.drop_into = None;
        }

        panels::animate(window, cx);
        panels::note_rail(self.folded(), window, cx);
        let mut rows = self.navigation(window, cx);
        rows.extend(self.entries(window, cx));

        let overlaid = self.overlays();
        let rail = self.folded();
        let bottom = super::Chrome::sidebar_bottom(cx);
        let head = (!rail).then(|| self.head(window, cx));
        let perch = ui::return_top("sidebar-return-top", &self.scrollbar, cx);
        // Fade through the layout change using the spring's actual width, so reversing
        // the grip reverses the fade too.
        let fold = ((MIN_WIDTH - self.breadth()) / (MIN_WIDTH - self.rail_width)).clamp(0., 1.);
        let opacity = 0.25 + 0.75 * (1. - 2. * fold).abs();
        // The rail is too narrow to give the bar a strip of its own, so there it only marks
        // where the rows are while they scroll.
        self.scrollbar
            .update(cx, |scrollbar, cx| scrollbar.set_passive(rail, cx));
        // The edge drags past the rail to zero, so a drag can close the sidebar.
        let panel = Panel::new("sidebar-left", Side::Left, self.breadth())
            .limits(Pixels::ZERO, MAX_WIDTH)
            .reach(self.ceiling(window, cx))
            .grip_above(super::Chrome::bottom(cx))
            .clears_scrollbar(!rail)
            .on_resize(cx.listener(|this, width: &Pixels, _, cx| {
                let width = match this.squeezed() {
                    true => (*width).min(this.rail_width),
                    false => *width,
                };
                // Arranging the bars holds a full sidebar open, so a drag stops at the rail.
                let width = match this.arranging && !this.cramped {
                    true => width.max(this.rail_width),
                    false => width,
                };
                this.resize
                    .drag_to(width, this.rest_width(), this.rail_width, MIN_WIDTH);
                cx.notify();
            }))
            .on_drag_move(
                cx.listener(|this, event: &DragMoveEvent<DraggedPin>, _, cx| {
                    // The sidebar takes any pin, so a row dropped here stays where it came from.
                    event
                        .drag(cx)
                        .mark_taken(event.bounds.contains(&event.event.position));
                    if this.dropping || beside::is_side_pin(&event.drag(cx).pin) {
                        return;
                    }
                    this.dropping = true;
                    cx.notify();
                }),
            )
            .on_drop(cx.listener(|this, dragged: &DraggedPin, window, cx| {
                let gap = this.drop_gap.take();
                let shelf = this.shelf_gap.take();
                this.dropping = false;
                let into = this.drop_into.take();
                if let Some(playlist) = &into
                    && state::pinned_item(playlist).is_local()
                    && kept::mixing(cx)
                    && !this.moves(playlist, dragged, window, cx)
                {
                    this.keep_into(playlist, &dragged.pins(), cx);
                    cx.notify();
                    return;
                }
                match (into, dragged.is_group()) {
                    (Some(playlist), true) => {
                        let shelf = Shelf::of(&state::pinned_item(&playlist));
                        if let Some((songs, left_out)) = beside::taken(&dragged.pins(), shelf) {
                            this.add_all_into(&playlist, &songs, cx);
                            beside::tell_left_out(left_out, cx);
                        }
                    }
                    (Some(playlist), false) => this.add_into(&playlist, &dragged.pin, window, cx),
                    (None, true) => {}
                    (None, false) if beside::is_side_pin(&dragged.pin) => {
                        Toasts::show(Outcome::Info, "side-not-pinned", cx);
                    }
                    (None, false) => {
                        let pin = dragged.pin.clone().origin(None);
                        this.pins.update(cx, |pins, cx| match shelf {
                            Some(gap) => pins.shelve(pin, gap, cx),
                            None => pins.place(pin, gap, cx),
                        });
                    }
                }
                cx.notify();
            }))
            .when(
                !self.is_open() && self.resize.shown == Pixels::ZERO,
                |this| this.hidden(),
            )
            .rounded(radius)
            .map(|this| match overlaid {
                true => this
                    .popover_surface(cx)
                    .border_1()
                    .border_color(theme.panel_edge())
                    .occlude()
                    .absolute()
                    .left(self.resize.shown - self.breadth())
                    .top_0()
                    .bottom(gutter)
                    .h_auto(),
                false => this.field_surface(cx),
            })
            .children(head.map(|head| head.when(opacity < 1., |head| head.opacity(opacity))))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        Scroller::new("sidebar-left-rows", &self.scrollbar)
                            .bottom_inset(bottom)
                            .top_inset(match rail {
                                true => radius,
                                false => Pixels::ZERO,
                            })
                            .bar_bottom(radius)
                            .fade_scrolled(theme.metrics.inset)
                            .fade_remaining(match bottom > Pixels::ZERO {
                                true => Pixels::ZERO,
                                false => theme.metrics.inset,
                            })
                            .when(bottom > Pixels::ZERO, |this| {
                                this.fade_bottom(theme.metrics.inset)
                            })
                            .size_full()
                            .child(
                                div()
                                    .id("sidebar-navigation")
                                    .role(Role::Navigation)
                                    .flex()
                                    .flex_col()
                                    .gap(panels::spacing(window))
                                    .w_full()
                                    .when(rail, |column| column.pt(theme.metrics.pad * HEAD_INSET))
                                    .map(|column| match rail {
                                        true => column.px(window.rem_size() * RAIL_INSET
                                            + (self.breadth() - self.rail_width) / 2.),
                                        false => column.px_3(),
                                    })
                                    // Leave the last row somewhere to go, clear of the
                                    // button that floats over the bottom.
                                    .pb(ui::perch_room(cx))
                                    .when(opacity < 1., |column| column.opacity(opacity))
                                    .children(rows),
                            ),
                    )
                    .children(perch.map(|perch| super::Chrome::sidebar_perch(perch, cx))),
            )
            .children(self.menu(cx));

        match overlaid {
            false => panel.into_any_element(),
            true => div()
                .absolute()
                .inset_0()
                .child(
                    Shield::new("sidebar-shield")
                        .absolute()
                        .top_0()
                        .left_0()
                        .right_0()
                        .bottom_0()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _: &MouseDownEvent, _, cx| this.dismiss(cx)),
                        ),
                )
                .child(panel)
                .into_any_element(),
        }
    }
}

/// How wide the left sidebar stands from its saved width, which the settings rail matches.
pub(crate) fn sidebar_width(settings: &AppSettings) -> Pixels {
    px(settings.sidebar_width()).clamp(MIN_WIDTH, MAX_WIDTH)
}

fn rail_width(window: &Window, cx: &App) -> Pixels {
    let glance = ui::Card::glance_size(window, cx);
    ui::snapped(
        glance + window.rem_size() * (RAIL_INSET * 2.) + BORDER * 2.,
        window,
    )
}

fn caption(about: SharedString, marked: bool, cx: &App) -> impl IntoElement {
    let theme = *cx.theme();

    div()
        .flex()
        .items_center()
        .gap(theme.metrics.pad / 4.)
        .min_w_0()
        .when(marked, |row| {
            row.child(
                svg()
                    .path(icons::path("icons/pin.svg"))
                    .flex_none()
                    .size(theme.text(Text::Tiny))
                    .text_color(theme.primary.opacity(PIN_MARK)),
            )
        })
        .child(div().min_w_0().truncate().child(about))
}

fn hint(cx: &App) -> AnyElement {
    let theme = *cx.theme();

    div()
        .flex()
        .flex_none()
        .min_w_0()
        .items_center()
        .justify_center()
        // A narrow sidebar wraps the line, so the box grows rather than the text spilling out.
        .min_h(HINT_HEIGHT)
        .mx_2()
        .px_2()
        .py_1()
        .rounded(theme.radius)
        .border_1()
        .border_dashed()
        .border_color(theme.sidebar_border)
        .text_size(theme.text(Text::Small))
        .text_color(theme.muted_foreground)
        .text_center()
        .child(
            Label::new(i18n::lookup("nav-pin-hint", None))
                .spoken("sidebar-pin-hint")
                .min_w_0(),
        )
        .into_any_element()
}

fn vacancy() -> AnyElement {
    Vacancy::new(i18n::lookup("nav-nothing-pinned", None))
        .spoken("sidebar-nothing-pinned")
        .icon("icons/pin.svg")
        .compact()
        .flex_none()
        .h(VACANCY_HEIGHT)
        .px_2()
        .into_any_element()
}
