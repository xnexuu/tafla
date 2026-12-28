use std::collections::HashMap;
use std::panic::Location;
use std::task::Poll;

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
use gpui::Decorations;
use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{
    AlignItems, AnyElement, App, Bounds, Display, Element, ElementId, GlobalElementId,
    InspectorElementId, JustifyContent, LayoutId, SharedString, Style, Window, div, point, px,
    relative,
};
use gpui::{
    AnyView, Context, Div, Entity, EventEmitter, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, Rems, Render, Stateful,
};
use ui::TrafficLightControls;
use ui::WindowControls;
use ui::{
    ActiveTheme as _, Badge, Button, Glass as _, Kbd, Menu, MenuItem, Picker, Popovers, Popup,
    Room, SMALL_INSET, Slots, Spin, SubmenuState, Text, cover_image,
};

use crate::chrome::capsule::{self, Capsule};
use crate::chrome::downloads::DownloadsButton;
use crate::chrome::panels::{self, Look};
use crate::chrome::{Chrome, SidebarRight, jam};
use crate::screens::search::SearchView;
use crate::shared::cells;
use crate::shared::marks::ProviderMark;
use i18n::t;
use input::{OpenSearch, Refresh, ToggleSidebar};
use music::{Contributor, Identity};
use router::{Destination, LibraryTab, Navigation, Screen, SettingsPage, navigate, open_settings};
use state::{
    AppSettings, AppStyle, Item, Panels, ProviderInfo, Session, SessionState, Shelf, SideTab, Slot,
    Sonora, Source, Together, Variant,
};

const ACCOUNT: &str = "account";
const ACCOUNT_ICON: &str = "icons/circle-user-round.svg";
const ACCOUNT_GLYPH: Pixels = px(16.);
const PANE_BORDER: Pixels = px(1.);
const PORTRAIT_RING: Pixels = px(3.);
const SPOTIFY_ACCOUNT: &str = "https://www.spotify.com/account/overview/";
const SYSTEM_ZOOMS: bool = cfg!(target_os = "windows");
/// The rule between the current screen's controls and the account and sidebar segment.
const SEGMENT_RULE: Pixels = px(1.);
/// The room between the back, forward and refresh buttons.
const HISTORY_GAP: Rems = Rems(panels::TITLE_SPACING);
const SEARCH_SPAN: f32 = 9.5;
const QUICK_SEARCH: &str = "toggle-powerbar";
const SEARCH_INSET: f32 = 2.25;
/// The branch a debug build was compiled from, as `build.rs` found it, or `None` when it found none.
/// An empty `SONORA_BRANCH` set for the build reaches rustc as it is, so it counts as none.
///
/// Tafla shows the badge only when `TAFLA_BADGE` asks for it at build time.
const BRANCH: Option<&str> = match (option_env!("TAFLA_BADGE"), option_env!("SONORA_BRANCH")) {
    (Some(_), Some(branch)) if !branch.is_empty() => Some(branch),
    _ => None,
};

/// Tells whether the page a refresh reloaded is still waiting for its data.
pub(crate) type Busy = Box<dyn Fn(&App) -> bool>;

/// The height of AppKit's traffic-light buttons in screen points, which the interface scale does
/// not enlarge.
#[cfg(target_os = "macos")]
const TRAFFIC_LIGHTS_SIZE: f32 = 14.;
/// The extra room round corners leave before the traffic lights, since their wider curve
/// otherwise crowds the close button.
#[cfg(target_os = "macos")]
const TRAFFIC_LIGHTS_ROUND_PAD: f32 = 4.;
/// The bar's bottom border, which sits inside its height and so out of the centring.
#[cfg(target_os = "macos")]
const TITLE_BAR_BORDER: f32 = 1.;
/// Where hidden traffic lights go: past the window's left edge, where nothing draws or hits them.
#[cfg(target_os = "macos")]
const TRAFFIC_LIGHTS_HIDDEN: f32 = -200.;
/// The width of the three traffic lights and the gap the title bar leaves after them, in screen
/// points like their height.
#[cfg(target_os = "macos")]
const TRAFFIC_LIGHTS_SPAN: f32 = 65.;
#[cfg(target_os = "macos")]
const TRAFFIC_LIGHTS_FARTHEST: f32 = 20.;
const CONTROLS_DROP: Pixels = match cfg!(target_os = "windows") {
    true => Pixels::ZERO,
    false => capsule::TOP,
};

#[derive(Clone, PartialEq)]
pub(crate) struct TitleBarOptions {
    pub navigation: bool,
    pub sidebar_open: bool,
    pub sidebar_right: Option<bool>,
    pub border: bool,
    pub sheet: bool,
    pub content: Option<AnyView>,
    /// Lets the fullscreen ambient background show through behind the controls.
    pub transparent: bool,
    pub floating: bool,
}

impl TitleBarOptions {
    pub(crate) fn height(&self, window: &Window, cx: &App) -> Pixels {
        let height = match self.floating {
            true => capsule::reach(capsule::shelved(self.content.is_some(), cx), cx),
            false => cx.theme().metrics.title_bar,
        };
        ui::snapped(height, window)
    }
}

impl Default for TitleBarOptions {
    fn default() -> Self {
        Self {
            navigation: false,
            sidebar_open: false,
            sidebar_right: None,
            border: true,
            sheet: false,
            content: None,
            transparent: false,
            floating: false,
        }
    }
}

pub(crate) enum TitleBarEvent {
    ToggleSidebarRight,
    ToggleFriends,
}

pub(crate) struct TitleBar {
    navigation: Entity<Navigation>,
    settings: Entity<AppSettings>,
    search: Entity<SearchView>,
    options: TitleBarOptions,
    grabbed: bool,
    /// Set by a refresh and dropped once the page has its data or the user moves on, so the
    /// refresh button turns for exactly that long.
    busy: Option<Busy>,
    /// The refresh icon's turn, which springs back to rest once `busy` is gone.
    spin: Spin,
    /// The place of the refresh button, which grows and folds as pages that reload come and go.
    slots: Slots,
    downloads: Entity<DownloadsButton>,
    /// The account menu's group, so it closes when another of the bar's menus opens.
    popovers: Popovers,
    sources: Vec<Source>,
    /// The account menu's submenu for each provider with several accounts, by the provider's
    /// slug, kept between frames so an open one stays open.
    providers: HashMap<&'static str, SubmenuState>,
    /// Where a right click on the bar opened its menu.
    context_menu: Option<Point<Pixels>>,
    library: LibraryTab,
    signs: panels::Signs,
}

struct Controls {
    leading: Option<AnyElement>,
    trailing: Option<AnyElement>,
    inset: Option<Pixels>,
}

impl EventEmitter<TitleBarEvent> for TitleBar {}

impl TitleBar {
    pub fn new(search: Entity<SearchView>, cx: &mut Context<Self>) -> Self {
        let navigation = router::trail(cx);
        let settings = Sonora::global(cx).settings.clone();

        cx.observe(&navigation, |this, navigation, cx| {
            this.busy = None;
            if let Destination::Library(tab) = navigation.read(cx).page() {
                this.library = tab;
            }
            cx.notify();
        })
        .detach();
        let library = match navigation.read(cx).page() {
            Destination::Library(tab) => tab,
            _ => LibraryTab::Playlists,
        };
        cx.observe(&settings, |_, _, cx| cx.notify()).detach();
        cx.observe(&search, |_, _, cx| cx.notify()).detach();
        cx.observe(
            &Sonora::global(cx).session.clone(),
            |this, _, cx| match this.popovers.shows(ACCOUNT) {
                true => this.read_sources(cx),
                false => cx.notify(),
            },
        )
        .detach();
        // Radio placed in the bar shows once there is a station.
        cx.observe(&Sonora::global(cx).radio_stations.clone(), |_, _, cx| {
            cx.notify()
        })
        .detach();
        // and Comments while a song can carry them
        cx.observe(&Sonora::global(cx).comments.clone(), |_, _, cx| cx.notify())
            .detach();
        cx.observe(&Sonora::global(cx).phone.clone(), |_, _, cx| cx.notify())
            .detach();
        let (playback, songs) = {
            let sonora = Sonora::global(cx);
            (sonora.playback.clone(), sonora.library.clone())
        };
        cx.observe(&playback, |this, _, cx| this.follow_signs(cx))
            .detach();
        cx.observe(&songs, |this, _, cx| this.follow_signs(cx))
            .detach();
        cx.observe(&Sonora::global(cx).listening.clone(), |this, _, cx| {
            if this.options.floating {
                cx.notify();
            }
        })
        .detach();
        Self {
            navigation,
            settings,
            search,
            options: TitleBarOptions::default(),
            grabbed: false,
            busy: None,
            spin: Spin::default(),
            slots: Slots::new(HISTORY_GAP),
            downloads: cx.new(DownloadsButton::new),
            popovers: Popovers::default(),
            sources: Vec::new(),
            providers: HashMap::new(),
            context_menu: None,
            library,
            signs: panels::Signs::read(cx),
        }
    }

    fn follow_signs(&mut self, cx: &mut Context<Self>) {
        let signs = panels::Signs::read(cx);
        if self.signs != signs {
            self.signs = signs;
            cx.notify();
        }
    }

    /// Turns the refresh button until `busy` says the reloaded page has its data.
    pub fn refreshing(&mut self, busy: Busy, cx: &mut Context<Self>) {
        self.busy = Some(busy);
        cx.notify();
    }

    pub fn set_options(&mut self, options: TitleBarOptions, cx: &mut Context<Self>) {
        if self.options == options {
            return;
        }
        self.options = options;
        cx.notify();
    }

    /// Turns the refresh icon while a reloaded page waits for its data, and answers how far it
    /// is turned now.
    fn turn(&mut self, window: &Window, cx: &mut Context<Self>) -> f32 {
        if self.busy.as_ref().is_some_and(|busy| !busy(cx)) {
            self.busy = None;
        }
        match self.busy.is_some() {
            true => self.spin.start(),
            false => self.spin.stop(),
        }
        self.spin.turn(window, cx)
    }

    /// The refresh button, which grows into its place on a page that reloads and folds away on
    /// one that does not.
    fn refresh(
        &mut self,
        slot: Slot,
        turn: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let refreshes = self.navigation.read(cx).current().refreshes();
        let id = SharedString::from(format!("{}-refresh", slot.id()));
        let button = panels::face(Item::Refresh, slot, slot.variant(), id.clone(), cx)
            .turned(turn)
            .on_click(|_, window, cx| window.dispatch_action(Box::new(Refresh), cx));
        self.slots.slot(id, refreshes, button, window, cx)
    }

    /// The items of one of the bar's slots: working controls, or tiles while the bars are
    /// arranged.
    fn items(
        &mut self,
        slot: Slot,
        turn: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let base = div()
            .id(SharedString::from(format!("titlebar-{}", slot.id())))
            .flex()
            .when(slot == Slot::TitleCenter, |this| this.min_w_0())
            .when(slot != Slot::TitleCenter, |this| this.flex_none())
            .items_center()
            .gap(panels::spacing_in(slot, window))
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        if panels::tiled(cx) {
            let tiles = panels::tiles(slot, slot.variant(), window, cx);
            return panels::frame(slot, base, window, cx)
                .children(tiles)
                .into_any_element();
        }
        let floating = self.options.floating;
        let drawn = panels::items(slot, cx)
            .into_iter()
            .filter(|item| !(floating && matches!(item, Item::Home | Item::Search)))
            .map(|item| {
                let element = match item {
                    Item::Refresh => self.refresh(slot, turn, window, cx),
                    Item::Search if panels::look(item, slot) != Look::Button => {
                        let width = panels::field_width(cx);
                        let quick = quick_search_key(&self.settings, cx);
                        Some(self.search.update(cx, |search, cx| {
                            search.set_quick_key(quick, cx);
                            search.title_field(width, window, cx)
                        }))
                    }
                    item => panels::control(item, slot, slot.variant(), window, cx),
                };
                (item, element)
            })
            .collect();
        base.role(Role::Toolbar)
            .aria_label(i18n::lookup(slot.key(), None))
            .children(panels::lay_out(slot, drawn, cx))
            .into_any_element()
    }

    fn placed(item: Item, cx: &App) -> bool {
        stands(item, &Sonora::global(cx).settings.read(cx).panels())
    }

    pub(crate) fn keeps(item: Item, window: &Window, cx: &App) -> bool {
        let sonora = Sonora::global(cx);
        let wide = Chrome::window_room(window).fits(Room::Wide);
        let kept = match item {
            Item::Home => true,
            Item::Releases | Item::Friends => wide,
            Item::Phone => Self::phone_fits(window, cx),
            Item::Members => {
                let panelled = sonora.settings.read(cx).style() == AppStyle::Panels;
                wide && (panelled || sonora.listening.read(cx).room().is_some())
            }
            _ => false,
        };
        kept && panels::present(item, window, cx)
    }

    fn back(window: &Window, cx: &App) -> AnyElement {
        panels::control(Item::Back, Slot::TitleStart, Variant::Compact, window, cx)
            .map(Self::held)
            .unwrap_or_else(div)
            .into_any_element()
    }

    fn fixed(item: Item, slot: Slot, window: &Window, cx: &App) -> Option<AnyElement> {
        if Self::placed(item, cx) {
            return None;
        }
        let button = panels::control(item, slot, Variant::Compact, window, cx)?;
        Some(Self::held(button).into_any_element())
    }

    fn phone_fits(window: &Window, cx: &App) -> bool {
        let taken = cx.theme().metrics.title_control + window.rem_size() * panels::TITLE_SPACING;
        window.viewport_size().width >= Room::Wide.least() + taken
    }

    fn phone(window: &Window, cx: &App) -> Option<AnyElement> {
        Self::phone_fits(window, cx)
            .then(|| Self::fixed(Item::Phone, Slot::TitleEnd, window, cx))
            .flatten()
    }

    fn friends(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let available = Sonora::global(cx).friends.read(cx).available(cx);
        if !available || !SidebarRight::available(window) || Self::placed(Item::Friends, cx) {
            return None;
        }
        let theme = *cx.theme();
        let settings = self.settings.read(cx);
        let on = settings.sidebar_right_open() && settings.sidebar_right_tab() == SideTab::Friends;
        let accent = theme.sidebar_accent;
        let button = Button::new("title-friends")
            .ghost()
            .icon("icons/user-round.svg")
            .size(theme.metrics.title_control)
            .px_0()
            .rounded(crate::chrome::softened(
                theme.metrics.title_control / 2.,
                cx,
            ))
            .field_surface(cx)
            .tooltip("friends-title")
            .tint(theme.foreground)
            .hover(move |style| style.bg(accent))
            .active(move |style| style.bg(accent))
            .selected(on)
            .when(on, |button| {
                button.bg(theme.secondary_active).aria_selected(true)
            })
            .on_click(cx.listener(|_, _, _, cx| cx.emit(TitleBarEvent::ToggleFriends)));
        Some(Self::held(button).into_any_element())
    }

    fn search_way(&self, window: &Window, cx: &App) -> Option<AnyElement> {
        if panels::items(Slot::TitleCenter, cx).contains(&Item::Search) {
            return None;
        }
        let theme = *cx.theme();
        let side = theme.metrics.title_control;
        let open = |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
            window.dispatch_action(Box::new(OpenSearch), cx)
        };
        if !Chrome::window_room(window).fits(Room::Roomy) {
            let button = Button::new("title-search")
                .ghost()
                .icon("icons/search.svg")
                .name(t!("nav-search"))
                .tooltip("nav-search")
                .tint(theme.muted_foreground)
                .size(side)
                .px_0()
                .rounded(crate::chrome::softened(side / 2., cx))
                .field_surface(cx)
                .on_click(open);
            return Some(Self::held(button).into_any_element());
        }
        let quick = quick_search_key(&self.settings, cx);
        let field = Button::new("title-search")
            .ghost()
            .icon("icons/search.svg")
            .label(t!("search-placeholder"))
            .name(t!("nav-search"))
            .tint(theme.muted_foreground)
            .justify_start()
            .gap(theme.metrics.pad * 1.5)
            .w_full()
            .h(side)
            .px(theme.metrics.pad * SEARCH_INSET)
            .rounded(crate::chrome::softened(side / 2., cx))
            .field_surface(cx)
            .when_some(quick, |field, key| {
                field.aside(Kbd::new(key).spoken("title-search-key"))
            })
            .on_click(open);
        Some(
            Self::held(field)
                .flex_initial()
                .w(side * SEARCH_SPAN)
                .min_w_0()
                .into_any_element(),
        )
    }

    fn held(control: impl IntoElement) -> Div {
        div()
            .flex()
            .flex_none()
            .items_center()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(control)
    }

    fn pane(control: impl IntoElement, cx: &App) -> Div {
        let side = cx.theme().metrics.title_control;
        Self::held(control)
            .size(side)
            .justify_center()
            .rounded(crate::chrome::softened(side / 2., cx))
            .field_surface(cx)
    }

    /// Opens the bar's menu at `position`. The bars have nothing to offer while they are being
    /// arranged.
    fn open_menu(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        if panels::tiled(cx) || !self.options.navigation {
            return;
        }
        self.context_menu = Some(position);
        cx.notify();
    }

    /// The menu a right click on the bar opened: the sidebars to show or hide, and the way to the
    /// customize page.
    fn menu(&self, window: &Window, cx: &mut Context<Self>) -> Option<Popup> {
        let position = self.context_menu?;
        let mut items = Vec::new();
        if !self.options.floating {
            items.push(
                MenuItem::new("toolbar-sidebar", t!("toolbar-sidebar"))
                    .checked(self.options.sidebar_open)
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleSidebar), cx)),
            );
        }
        if let Some(open) = self
            .options
            .sidebar_right
            .filter(|_| SidebarRight::available(window))
        {
            items.push(
                MenuItem::new("toolbar-sidebar-right", t!("toolbar-sidebar-right"))
                    .checked(open)
                    .on_click(
                        cx.listener(|_, _, _, cx| cx.emit(TitleBarEvent::ToggleSidebarRight)),
                    ),
            );
        }
        items.push(MenuItem::separator("toolbar-rule"));
        items.push(
            MenuItem::new("toolbar-customize", t!("panels-customize"))
                .icon("icons/pencil.svg")
                .on_click(|_, _, cx| navigate(Destination::Customize, cx)),
        );
        let menu = Menu::new("toolbar-menu")
            .name(t!("toolbar-menu"))
            .items(items);
        Some(
            Popup::new(position, menu).on_close(cx.listener(|this, _, _, cx| {
                this.context_menu = None;
                cx.notify();
            })),
        )
    }

    fn lyrics_toggle(&self, open: bool, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_none()
            .items_center()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                Button::new("sidebar-right-toggle")
                    .ghost()
                    .small()
                    .icon(match open {
                        true => "icons/panel-right-close.svg",
                        false => "icons/panel-right-open.svg",
                    })
                    .tooltip("nav-sidebar-right")
                    .aria_expanded(open)
                    .on_click(
                        cx.listener(|_, _, _, cx| cx.emit(TitleBarEvent::ToggleSidebarRight)),
                    ),
            )
    }

    /// Keeps one submenu state for every provider that keeps an account per server and has one,
    /// or whose sign-in reaches several accounts or channels, and drops the states of providers
    /// that no longer do.
    fn keep_provider_menus(&mut self) {
        let kinds: Vec<&'static str> = self
            .sources
            .iter()
            .filter_map(Source::account)
            .filter(|info| info.spare || info.several || info.identities.len() > 1)
            .map(|info| info.kind)
            .collect();
        self.providers.retain(|kind, _| kinds.contains(kind));
        for kind in kinds {
            self.providers.entry(kind).or_default();
        }
    }

    fn read_sources(&mut self, cx: &mut Context<Self>) {
        self.sources = Sonora::global(cx).session.read(cx).sources().collect();
        cx.notify();
    }

    fn account_trigger(&self, window: &mut Window, cx: &mut App) -> Picker {
        let metrics = cx.theme().metrics;
        let side = metrics.title_control - PANE_BORDER * 2.;
        let size = ui::snapped(side - PORTRAIT_RING * 2., window);
        let session = Sonora::global(cx).session.read(cx);
        let Some(mut person) = person(session.state(), !session.local_only() && !session.guest())
        else {
            return Picker::icon(ACCOUNT, &self.popovers, ACCOUNT_ICON);
        };
        person.avatar = person
            .avatar
            .filter(|url| matches!(cover_image(url, size, window, cx), Poll::Ready(Some(_))));
        let width = ACCOUNT_GLYPH + SMALL_INSET * 2.;
        let height = metrics.control_small;
        let button = Button::new(SharedString::from(format!("{ACCOUNT}-picker")))
            .absolute()
            .left((width - side) / 2.)
            .top((height - side) / 2.)
            .size(side)
            .px_0()
            .rounded(crate::chrome::softened(side / 2., cx))
            .leading(jam::adder_face(&person, size));
        Picker::face(ACCOUNT, &self.popovers, button)
            .w(width)
            .h(height)
    }

    fn account(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let session = Sonora::global(cx).session.clone();
        let mut infos: Vec<&ProviderInfo> = Vec::new();
        let mut offline = None;
        let sources: &[Source] = match self.popovers.shows(ACCOUNT) {
            true => &self.sources,
            false => &[],
        };
        for source in sources {
            match source {
                Source::Account(info) => infos.push(info),
                Source::Offline { active, .. } => offline = Some(*active),
            }
        }
        let seats: Vec<Seat> = infos.iter().map(|info| Seat::of(info)).collect();
        let on = self.settings.read(cx).all_services();
        let reach = session.read(cx).together();
        let own = session.read(cx).own_page().map(str::to_owned);
        let entries = entries(own.is_some(), &seats, offline, together_row(reach, on));

        let mut items: Vec<MenuItem> = Vec::new();
        for (place, entry) in entries.into_iter().enumerate() {
            let item = match entry {
                Entry::Rule => Some(MenuItem::separator(SharedString::from(format!(
                    "account-rule-{place}"
                )))),
                // the account's own page leads the menu, on a provider that keeps one
                Entry::View => own.as_ref().map(|id| {
                    let page = cells::account(id.clone(), Shelf::Streaming, cx);
                    MenuItem::new("account-view", t!("account-view"))
                        .icon("icons/user.svg")
                        .on_click(move |_, _, cx| navigate(page.clone(), cx))
                }),
                Entry::Statistics => Some(
                    MenuItem::new("account-statistics", t!("statistics-title"))
                        .icon("icons/chart-column.svg")
                        .on_click(|_, _, cx| navigate(Destination::Statistics, cx)),
                ),
                Entry::Service(kind) => {
                    items.extend(self.service_items(kind, &infos, &session));
                    None
                }
                Entry::Guest(slug) => infos.iter().find(|info| info.slug == slug).map(|info| {
                    let label = t!("account-guest", name = info.name);
                    switch_item(&session, slug, label, info.active)
                        .icon(ProviderMark::of(slug).logo())
                }),
                Entry::Offline => offline.map(|active| offline_item(&session, active)),
                Entry::Together { noted } => Some(self.together_item(reach, on, noted, cx)),
                Entry::Manage => Some(
                    MenuItem::new("account-manage", t!("account-manage"))
                        .icon("icons/user-round.svg")
                        .on_click(|_, _, cx| {
                            navigate(Destination::Settings(SettingsPage::Accounts), cx)
                        }),
                ),
                Entry::Spotify => Some(
                    MenuItem::new("account-spotify-web", t!("account-spotify-web"))
                        .icon("icons/external-link.svg")
                        .on_click(|_, _, cx| cx.open_url(SPOTIFY_ACCOUNT)),
                ),
                Entry::Settings => Some(
                    MenuItem::new("account-settings", t!("nav-settings"))
                        .icon("icons/settings.svg")
                        .on_click(|_, _, cx| open_settings(cx)),
                ),
            };
            items.extend(item);
        }

        Self::pane(
            self.account_trigger(window, cx)
                .on_open(cx.listener(|this, _: &(), _, cx| this.read_sources(cx)))
                .tooltip("tool-account")
                .name(t!("tool-account"))
                .fit()
                .items(items),
            cx,
        )
    }

    fn together_item(
        &self,
        reach: Together,
        on: bool,
        noted: bool,
        cx: &mut Context<Self>,
    ) -> MenuItem {
        let settings = self.settings.clone();
        let names = Sonora::global(cx).session.read(cx).side_services();
        let text = crate::shared::together::blocked(reach, on, &names)
            .unwrap_or_else(|| t!("account-all-services-note", names = names));
        let theme = cx.theme();
        let note = div()
            .text_color(theme.muted_foreground)
            .text_size(theme.text(Text::Small))
            .child(text.clone());
        let item = MenuItem::new("account-all-services", t!("account-all-services"))
            .description(text)
            .icon("icons/list-music.svg")
            .checked(on)
            .stays_open();
        let item = match noted {
            true => item.detail(note),
            false => item,
        };
        match reach.operable(on) {
            true => item.on_click(move |_, _, cx| {
                settings.update(cx, |settings, cx| settings.set_all_services(!on, cx));
            }),
            false => item.disabled(),
        }
    }

    fn service_items(
        &self,
        kind: &'static str,
        infos: &[&ProviderInfo],
        session: &Entity<Session>,
    ) -> Vec<MenuItem> {
        let group: Vec<&ProviderInfo> = infos
            .iter()
            .copied()
            .filter(|info| info.kind == kind && info.stored && !info.guest)
            .collect();
        let Some(name) = group.first().map(|info| info.name) else {
            return Vec::new();
        };
        let spare = infos
            .iter()
            .find(|info| info.spare && info.kind == kind)
            .map(|info| info.slug);
        // A provider with accounts on several servers opens a submenu of them, each under the
        // name that tells it apart, and a way to add another. A sign-in that reaches several
        // accounts or channels lists those. One with a single account switches at once, like
        // any other provider.
        let channels: Vec<MenuItem> = group
            .iter()
            .filter(|info| info.identities.len() > 1)
            .flat_map(|info| {
                info.identities
                    .iter()
                    .map(|identity| identity_item(session, info.slug, identity, info.active))
            })
            .collect();
        let Some(state) = self
            .providers
            .get(kind)
            .filter(|_| group.len() > 1 || !channels.is_empty())
            .cloned()
        else {
            return group
                .into_iter()
                .map(|info| {
                    switch_item(session, info.slug, info.name.into(), info.active)
                        .icon(ProviderMark::of(info.slug).logo())
                })
                .collect();
        };
        let active = group.iter().any(|info| info.active);
        let accounts = group.iter().filter(|_| group.len() > 1).map(|info| {
            let label =
                crate::shared::account_label(info).unwrap_or_else(|| SharedString::from(info.name));
            switch_item(session, info.slug, label, info.active)
        });
        let add = spare.map(|spare| {
            MenuItem::new(
                SharedString::from(format!("account-{kind}-add")),
                t!("settings-provider-add-server"),
            )
            .icon("icons/plus.svg")
            .on_click(move |_, _, cx| crate::screens::settings::add_server(spare, cx))
        });
        let rule = add
            .as_ref()
            .map(|_| MenuItem::separator(SharedString::from(format!("account-{kind}-rule"))));
        vec![
            MenuItem::new(SharedString::from(format!("account-{kind}-group")), name)
                .icon(ProviderMark::of(kind).logo())
                .selected(active)
                .submenu(
                    Menu::new(SharedString::from(format!("account-{kind}-menu")))
                        .w(Picker::REGULAR)
                        .name(name)
                        .items(accounts)
                        .items(channels)
                        .items(rule)
                        .items(add),
                    state,
                ),
        ]
    }

    /// The thin upright rule that sets the account and sidebar segment apart from the controls
    /// of the current screen.
    fn segment_rule(cx: &App) -> impl IntoElement {
        let theme = cx.theme();

        div()
            .flex_none()
            .w(SEGMENT_RULE)
            .h(theme.metrics.control_small / 2.)
            .mx_1()
            .bg(theme.border)
    }

    fn controls(&self, height: Pixels, window: &Window, cx: &App) -> Controls {
        let caption = cx.theme().metrics.control;
        let window_fullscreen = window.is_fullscreen();
        let settings = self.settings.read(cx);
        #[cfg(any(target_os = "linux", target_os = "freebsd"))]
        let controls =
            matches!(window.window_decorations(), Decorations::Client { .. }) && !window_fullscreen;
        #[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
        let controls = settings.window_controls() && !window_fullscreen;
        let inset =
            traffic_lights_inset(settings, height, window.zoom()).filter(|_| !window_fullscreen);
        let decorated = cfg!(not(target_os = "macos")) && controls;
        let leading = decorated && settings.controls_on_left();
        #[cfg(not(target_os = "macos"))]
        let traffic_light = settings
            .traffic_light_controls()
            .then(|| settings.traffic_light_reversed());
        #[cfg(target_os = "macos")]
        let traffic_light = None;
        Controls {
            leading: leading.then(|| window_controls(true, traffic_light, caption)),
            trailing: (decorated && !leading).then(|| {
                div()
                    .flex_none()
                    .when(
                        cfg!(target_os = "windows") && traffic_light.is_none(),
                        |this| this.h_full().self_stretch(),
                    )
                    .when(
                        !cfg!(target_os = "windows") || traffic_light.is_some(),
                        |this| this.pr_2(),
                    )
                    .child(window_controls(false, traffic_light, caption))
                    .into_any_element()
            }),
            inset,
        }
    }

    fn grip(bar: Stateful<Div>, cx: &Context<Self>) -> Stateful<Div> {
        bar.window_control_area(gpui::WindowControlArea::Drag)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(
                    |this, event: &MouseDownEvent, window, _| match event.click_count {
                        1 => this.grabbed = true,
                        2 if !SYSTEM_ZOOMS => titlebar_double_click(window),
                        _ => {}
                    },
                ),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, _| this.grabbed = false),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, event: &MouseDownEvent, _, cx| {
                    this.open_menu(event.position, cx);
                }),
            )
            .on_mouse_down_out(cx.listener(|this, _: &MouseDownEvent, _, _| this.grabbed = false))
            .on_mouse_move(cx.listener(|this, _: &MouseMoveEvent, window, _| {
                if this.grabbed {
                    this.grabbed = false;
                    window.start_window_move();
                }
            }))
    }

    fn floating(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let room = Chrome::window_room(window);
        let turn = self.turn(window, cx);
        let start = match room.fits(Room::Roomy) || panels::tiled(cx) {
            true => self.items(Slot::TitleStart, turn, window, cx),
            false => Self::back(window, cx),
        };
        let center = self.items(Slot::TitleCenter, turn, window, cx);
        let end = self.items(Slot::TitleEnd, turn, window, cx);
        self.slots.settle();
        let extra: Vec<AnyElement> = match room.fits(Room::Wide) {
            true => {
                let together = Sonora::global(cx).listening.read(cx).room().is_some();
                [
                    Self::fixed(Item::Releases, Slot::TitleEnd, window, cx),
                    self.friends(window, cx),
                    together
                        .then(|| Self::fixed(Item::Members, Slot::TitleEnd, window, cx))
                        .flatten(),
                    Self::phone(window, cx),
                ]
                .into_iter()
                .flatten()
                .collect()
            }
            false => Vec::new(),
        };
        let menu = self.menu(window, cx);
        let account = self.account(window, cx).into_any_element();
        let height = ui::snapped(capsule::band(cx), window);
        let Controls {
            leading,
            trailing,
            inset,
        } = self.controls(height, window, cx);
        let metrics = cx.theme().metrics;
        let between = window.pixel_snap(window.rem_size() * panels::TITLE_SPACING);
        let tabs = capsule::library_tabs(window, cx);
        let tools = self.options.content.clone();
        let sides = Chrome::sides(metrics.inset, window, cx);
        let row = || div().flex().items_center().gap(between).mt(capsule::TOP);

        let band = Self::grip(div().id("title-bar"), cx)
            .role(Role::Banner)
            .flex()
            .flex_none()
            .items_center()
            .w_full()
            .h(height)
            .children(
                leading.map(|controls| div().flex_none().pl_2().mt(CONTROLS_DROP).child(controls)),
            )
            .child(
                row()
                    .flex_none()
                    .pl(inset.unwrap_or(metrics.gutter))
                    .child(start)
                    .when(dev_badge_shown(), |this| this.child(dev_badge())),
            )
            .child(
                row().flex_1().min_w_0().child(Centred {
                    child: div()
                        .flex()
                        .items_center()
                        .gap(between)
                        .child(Capsule::new(self.library))
                        .child(center)
                        .into_any_element(),
                }),
            )
            .child(
                row()
                    .flex_none()
                    .pr(metrics.gutter)
                    .child(Self::held(self.downloads.clone()))
                    .child(end)
                    .children(extra)
                    .child(account),
            )
            .children(trailing.map(|controls| {
                match cfg!(target_os = "windows") {
                    true => controls,
                    false => div()
                        .flex_none()
                        .mt(CONTROLS_DROP)
                        .child(controls)
                        .into_any_element(),
                }
            }));

        div()
            .flex()
            .flex_col()
            .w_full()
            .child(band)
            .when(tabs.is_some() || tools.is_some(), |this| {
                this.child(
                    sides
                        .pad(div())
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .items_end()
                        .justify_between()
                        .gap(between)
                        .children(tabs.map(|tabs| div().min_w_0().occlude().child(tabs)))
                        .children(tools.map(|tools| {
                            div()
                                .flex()
                                .flex_none()
                                .ml_auto()
                                .child(capsule::tools(tools, cx))
                        })),
                )
            })
            .h(self.options.height(window, cx))
            .children(menu)
            .into_any_element()
    }

    fn toggle(&self) -> impl IntoElement {
        let icon = match self.options.sidebar_open {
            true => "icons/panel-left-close.svg",
            false => "icons/panel-left-open.svg",
        };

        div()
            .flex()
            .flex_none()
            .items_center()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                Button::new("sidebar-toggle")
                    .ghost()
                    .flex()
                    .small()
                    .icon(icon)
                    .tooltip("nav-sidebar")
                    .aria_expanded(self.options.sidebar_open)
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleSidebar), cx)),
            )
    }
}

impl Render for TitleBar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.popovers.shows(ACCOUNT) {
            self.keep_provider_menus();
        }
        panels::animate(window, cx);
        if self.options.floating {
            return self.floating(window, cx);
        }
        let turn = self.turn(window, cx);
        let fold = Fold::of(
            Chrome::window_room(window),
            panels::tiled(cx),
            self.options.content.is_some(),
        );
        let start = match fold.back_only {
            true => Self::back(window, cx),
            false => self.items(Slot::TitleStart, turn, window, cx),
        };
        let center = self.items(Slot::TitleCenter, turn, window, cx);
        let end = self.items(Slot::TitleEnd, turn, window, cx);
        self.slots.settle();
        let home = fold
            .home
            .then(|| Self::fixed(Item::Home, Slot::TitleCenter, window, cx))
            .flatten();
        let search = self.search_way(window, cx);
        let extra: Vec<AnyElement> = match Chrome::window_room(window).fits(Room::Wide) {
            true => [
                Self::fixed(Item::Releases, Slot::TitleEnd, window, cx),
                self.friends(window, cx),
                Self::fixed(Item::Members, Slot::TitleEnd, window, cx),
                Self::phone(window, cx),
            ]
            .into_iter()
            .flatten()
            .collect(),
            false => Vec::new(),
        };
        let menu = self.menu(window, cx);
        let theme = cx.theme();
        let height = ui::snapped(theme.metrics.title_bar, window);
        let gutter = theme.metrics.gutter;
        let between = window.pixel_snap(window.rem_size() * panels::TITLE_SPACING);
        let navigation = self.options.navigation;
        let sidebar_right = self
            .options
            .sidebar_right
            .filter(|_| SidebarRight::available(window));
        let content = self.options.content.clone();
        let Controls {
            leading,
            trailing,
            inset,
        } = self.controls(height, window, cx);
        #[cfg(any(target_os = "linux", target_os = "freebsd"))]
        let radius = crate::chrome::window_radius(self.settings.read(cx), cx, window);
        #[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
        let radius: Option<Pixels> = None;

        Self::grip(div().id("title-bar"), cx)
            .role(Role::Banner)
            .flex()
            .items_center()
            .w_full()
            .h(height)
            .flex_none()
            .when_some(radius, |this, radius| this.rounded_t(radius))
            .when(
                !self.options.transparent && (self.options.sheet || !theme.transparent),
                |this| this.bg(theme.background),
            )
            // The height is a border box, so a bar that drops its border centres its controls
            // one pixel lower than one that keeps it. The edge is always an edge; only its
            // colour goes, and fullscreen's controls land where the workspace's do.
            .border_b_1()
            .border_color(match self.options.border {
                true => theme.title_bar_border,
                false => gpui::transparent_black(),
            })
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .map(|this| match (leading.is_some(), inset) {
                        (true, _) => this.pl_2(),
                        (false, Some(inset)) => this.pl(inset),
                        (false, None) => this.pl(gutter),
                    })
                    .when(!navigation, |this| this.pr_3())
                    .gap_1()
                    .children(leading),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .gap(between)
                    .items_center()
                    .when(navigation, |this| this.child(start).child(self.toggle()))
                    .when(dev_badge_shown(), |this| {
                        this.child(div().min_w_0().child(dev_badge()))
                    })
                    .when_else(
                        navigation,
                        |this| {
                            this.child(Centred {
                                child: div()
                                    .flex()
                                    .items_center()
                                    .min_w_0()
                                    .max_w_full()
                                    .gap(between)
                                    .children(home)
                                    .children(search)
                                    .child(center)
                                    .into_any_element(),
                            })
                        },
                        |this| this.child(div().flex_1()),
                    )
                    .when(navigation, |this| {
                        this.child(
                            div()
                                .flex_none()
                                .occlude()
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .child(self.downloads.clone()),
                        )
                    })
                    .map(|this| match (navigation, content) {
                        (true, Some(content)) => this.child(content).child(Self::segment_rule(cx)),
                        (_, content) => this.children(content),
                    })
                    .map(|this| match navigation || sidebar_right.is_some() {
                        true => this.pr_1(),
                        false => this.pr_3(),
                    }),
            )
            .when(navigation || sidebar_right.is_some(), |this| {
                this.child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(between)
                        .pr(gutter)
                        // The end slot stands right beside the account button, past the rule after
                        // the current screen's controls, so it stays put as they come and go.
                        .when(navigation, |this| {
                            this.child(end)
                                .children(extra)
                                .child(self.account(window, cx))
                        })
                        .when_some(sidebar_right, |this, open| {
                            this.child(self.lyrics_toggle(open, cx))
                        }),
                )
            })
            .children(trailing)
            .children(menu)
            .into_any_element()
    }
}

fn stands(item: Item, panels: &Panels) -> bool {
    panels.find(item).is_some_and(|(slot, _)| !slot.stacks())
}

struct Fold {
    back_only: bool,
    home: bool,
}

impl Fold {
    fn of(room: Room, tiled: bool, tooled: bool) -> Self {
        let narrow = !room.fits(Room::Roomy) && !tiled;
        Self {
            back_only: narrow,
            home: !(narrow && tooled),
        }
    }
}

/// Where AppKit's traffic lights sit for the current settings and a title bar of `height`,
/// measured from the window's top-left corner. They are centred in the bar and kept as far from
/// the left edge as from the top, which centres them in the corner, with a little more room for
/// round corners. Hidden controls are moved off the window, since AppKit rebuilds them. `zoom`
/// is the window's interface scale, which grows the bar but not AppKit's buttons.
#[cfg(target_os = "macos")]
pub fn traffic_lights(settings: &AppSettings, height: Pixels, zoom: f32) -> gpui::Point<Pixels> {
    let left = match settings.window_controls() {
        true => traffic_lights_left(settings, height, zoom),
        false => gpui::px(TRAFFIC_LIGHTS_HIDDEN),
    };
    gpui::point(left, traffic_lights_offset(height, zoom))
}

#[cfg(target_os = "macos")]
pub fn traffic_lights_bar(floating: bool, cx: &App) -> Pixels {
    match floating {
        true => capsule::middle(cx) * 2. + px(TITLE_BAR_BORDER),
        false => cx.theme().metrics.title_bar,
    }
}

#[cfg(target_os = "macos")]
fn traffic_lights_left(settings: &AppSettings, height: Pixels, zoom: f32) -> Pixels {
    let pad = match settings.window_rounding() {
        ui::Rounding::Round => gpui::px(TRAFFIC_LIGHTS_ROUND_PAD / zoom),
        _ => Pixels::ZERO,
    };
    traffic_lights_offset(height, zoom).min(gpui::px(TRAFFIC_LIGHTS_FARTHEST / zoom)) + pad
}

#[cfg(target_os = "macos")]
fn traffic_lights_offset(height: Pixels, zoom: f32) -> Pixels {
    let room = height - gpui::px(TITLE_BAR_BORDER + TRAFFIC_LIGHTS_SIZE / zoom);
    room / 2.
}

/// How far past the traffic lights the title bar's content starts while macOS shows them, or
/// `None` when it takes the same padding as the right edge.
fn traffic_lights_inset(settings: &AppSettings, height: Pixels, zoom: f32) -> Option<Pixels> {
    #[cfg(target_os = "macos")]
    if settings.window_controls() {
        let span = gpui::px(TRAFFIC_LIGHTS_SPAN / zoom);
        return Some(traffic_lights_left(settings, height, zoom) + span);
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (settings, height, zoom);
    None
}

fn person(state: &SessionState, known: bool) -> Option<Contributor> {
    let SessionState::SignedIn(profile) = state else {
        return None;
    };
    known.then(|| Contributor {
        id: profile.id.clone(),
        name: profile.display_name.clone(),
        avatar: profile.avatar.clone().filter(|url| !url.is_empty()),
    })
}

/// Whether the title bar shows the dev badge. A debug build shows it unless `SONORA_DEV_BADGE=0`
/// hides it, for screenshots that should look like a release.
fn dev_badge_shown() -> bool {
    static SHOWN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    cfg!(debug_assertions)
        && *SHOWN.get_or_init(|| std::env::var("SONORA_DEV_BADGE").as_deref() != Ok("0"))
}

/// The tag a debug build carries in its title bar, so it is never mistaken for a release. It names
/// the branch the build came from, or says "dev" when the build saw no branch. A long branch is cut
/// off at the badge's edge, which gives way before the bar's other controls do.
fn dev_badge() -> impl IntoElement {
    let (label, text) = match BRANCH {
        Some(branch) => (
            t!("app-dev-build-branch", branch = branch),
            SharedString::new_static(branch),
        ),
        None => (t!("app-dev-build"), t!("app-dev-badge")),
    };
    div()
        .id("dev-badge")
        .role(Role::Label)
        .aria_value(label)
        .min_w_0()
        .ml_1()
        .child(Badge::text(text).justify_start().overflow_hidden())
}

/// Opens the screen chosen as the startup page in Settings, where a newly switched provider lands.
fn open_startup(cx: &mut App) {
    navigate(startup_page(cx), cx);
}

pub(crate) fn startup_page(cx: &App) -> Destination {
    Screen::from_id(Sonora::global(cx).settings.read(cx).startup())
        .unwrap_or(Screen::Home)
        .destination()
}

/// The window controls Sonora draws. `traffic_light` holds whether the dots are reversed when
/// they are drawn as traffic lights, and is `None` for the plain controls. On Windows the plain ones
/// hang from the window's top edge, `caption` tall, rather than filling a bar this tall.
fn window_controls(leading: bool, traffic_light: Option<bool>, caption: Pixels) -> AnyElement {
    match traffic_light {
        Some(reversed) => TrafficLightControls::new(leading)
            .reversed(reversed)
            .into_any_element(),
        None => WindowControls::new(leading)
            .when(cfg!(target_os = "windows"), |controls| {
                controls.h(caption).self_start()
            })
            .into_any_element(),
    }
}

/// Runs the title bar's double-click action. macOS performs the action set in System Settings;
/// the window zooms everywhere else, since there is no such preference.
fn titlebar_double_click(window: &Window) {
    #[cfg(target_os = "macos")]
    window.titlebar_double_click();
    #[cfg(not(target_os = "macos"))]
    window.zoom_window();
}

fn quick_search_key(settings: &Entity<AppSettings>, cx: &App) -> Option<SharedString> {
    input::shown(QUICK_SEARCH, settings.read(cx).keybinds()).map(SharedString::from)
}

/// The account menu row that switches to the account `slug`, and opens the start screen once the
/// switch takes.
fn switch_item(
    session: &Entity<Session>,
    slug: &'static str,
    label: SharedString,
    active: bool,
) -> MenuItem {
    let session = session.clone();
    MenuItem::new(SharedString::from(format!("account-{slug}")), label)
        .selected(active)
        .on_click(move |_, _, cx| {
            let before = session.read(cx).provider_slug();
            session.update(cx, |session, cx| session.switch(slug, cx));
            if session.read(cx).provider_slug() != before {
                open_startup(cx);
            }
        })
}

/// The account menu row that makes the sign-in of `slug` act as `identity`, one of its accounts
/// or channels, and opens the start screen once that changes who is listening. It is ticked
/// only while `slug` is the account in use.
fn identity_item(
    session: &Entity<Session>,
    slug: &'static str,
    identity: &Identity,
    in_use: bool,
) -> MenuItem {
    let session = session.clone();
    let id = identity.account.id.clone();
    let switches = !identity.active;
    MenuItem::new(
        SharedString::from(format!("account-{slug}-{id}")),
        identity.account.name.clone(),
    )
    .selected(in_use && identity.active)
    .on_click(move |_, _, cx| {
        let before = session.read(cx).provider_slug();
        let switched = session.update(cx, |session, cx| session.switch_identity(slug, &id, cx));
        match switched {
            Ok(()) if switches || session.read(cx).provider_slug() != before => open_startup(cx),
            Ok(()) => {}
            Err(error) => log::warn!("account: cannot switch the {slug} account: {error:#}"),
        }
    })
}

/// The account menu's offline entry. Picking it with no music folder chosen asks for one first.
fn offline_item(session: &Entity<Session>, active: bool) -> MenuItem {
    let session = session.clone();
    MenuItem::new("account-offline", t!("login-offline-title"))
        .icon(crate::shared::blend::LOCAL_MARK)
        .selected(active)
        .on_click(move |_, _, cx| {
            if session.read(cx).local_only() {
                return;
            }
            match session.read(cx).local_paths().is_empty() {
                true => crate::shared::local::choose_offline_folder(open_startup, cx),
                false => {
                    session.update(cx, |session, cx| session.use_local(cx));
                    open_startup(cx);
                }
            }
        })
}

#[derive(Clone, Copy)]
struct Seat {
    kind: &'static str,
    slug: &'static str,
    stored: bool,
    guest: bool,
    active: bool,
}

impl Seat {
    fn of(info: &ProviderInfo) -> Self {
        Self {
            kind: info.kind,
            slug: info.slug,
            stored: info.stored,
            guest: info.guest,
            active: info.active,
        }
    }

    fn account(&self) -> bool {
        self.stored && !self.guest
    }
}

#[derive(Debug, PartialEq)]
enum Entry {
    View,
    Statistics,
    Service(&'static str),
    Guest(&'static str),
    Offline,
    Together { noted: bool },
    Manage,
    Spotify,
    Settings,
    Rule,
}

fn together_row(reach: Together, on: bool) -> Option<bool> {
    reach
        .in_menu(on)
        .then(|| crate::shared::together::blocked(reach, on, "").is_some())
}

fn entries(
    view: bool,
    seats: &[Seat],
    offline: Option<bool>,
    together: Option<bool>,
) -> Vec<Entry> {
    let pages = view
        .then_some(Entry::View)
        .into_iter()
        .chain([Entry::Statistics])
        .collect();
    let mut services = Vec::new();
    for seat in seats.iter().filter(|seat| seat.account()) {
        let service = Entry::Service(seat.kind);
        if !services.contains(&service) {
            services.push(service);
        }
    }
    let stored = !services.is_empty();
    services.extend(
        seats
            .iter()
            .find(|seat| seat.guest)
            .map(|seat| Entry::Guest(seat.slug)),
    );
    services.extend(
        offline
            .filter(|&active| active || !stored)
            .map(|_| Entry::Offline),
    );
    let together = together
        .map(|noted| Entry::Together { noted })
        .into_iter()
        .collect();
    let spotify = seats
        .iter()
        .any(|seat| seat.active && seat.account() && seat.kind == "spotify");
    let account = [Entry::Manage]
        .into_iter()
        .chain(spotify.then_some(Entry::Spotify))
        .chain([Entry::Settings])
        .collect();

    let mut rows = Vec::new();
    for group in [pages, services, together, account] {
        let group: Vec<Entry> = group;
        if group.is_empty() {
            continue;
        }
        if !rows.is_empty() {
            rows.push(Entry::Rule);
        }
        rows.extend(group);
    }
    rows
}

/// The title bar's center slot. It fills the room between the side controls and draws its items
/// at the middle of the window, or as near to it as that room allows. The shift is taken from the
/// frame's own layout, so the items never lag a frame behind when the side controls change.
/// It also tells the bars that room, which a field drawn there while they are arranged keeps to.
/// While the bars are arranged it keeps room on either side for the ring the slot draws around a
/// field.
struct Centred {
    child: AnyElement,
}

impl Element for Centred {
    type RequestLayoutState = LayoutId;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let child = self.child.request_layout(window, cx);
        let mut style = Style {
            display: Display::Flex,
            flex_grow: 1.,
            flex_shrink: 1.,
            flex_basis: relative(0.).into(),
            align_items: Some(AlignItems::Center),
            justify_content: Some(JustifyContent::Center),
            ..Style::default()
        };
        style.min_size.width = px(0.).into();
        (window.request_layout(style, [child], cx), child)
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        child: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) {
        panels::centre_room(bounds.size.width, window, cx);
        let laid = window.layout_bounds(*child);
        let inset = panels::centre_inset(window, cx);
        let middle = window.pixel_snap((window.viewport_size().width - laid.size.width) / 2.);
        let first = bounds.left() + inset;
        let last = (bounds.right() - laid.size.width - inset).max(first);
        let shift = window.pixel_snap(middle.clamp(first, last)) - laid.left();
        window.with_element_offset(point(shift, Pixels::ZERO), |window| {
            self.child.prepaint(window, cx)
        });
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _child: &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use music::UserProfile;

    use super::*;

    #[test]
    fn the_account_button_shows_the_active_account_and_nobody_else() {
        let signed_in = |avatar: Option<&str>| {
            SessionState::SignedIn(UserProfile {
                display_name: "xNexuu".to_owned(),
                avatar: avatar.map(str::to_owned),
                ..UserProfile::default()
            })
        };
        let avatar = |state: &SessionState| person(state, true).unwrap().avatar;

        assert_eq!(avatar(&signed_in(Some("first"))).as_deref(), Some("first"));
        assert_eq!(
            avatar(&signed_in(Some("second"))).as_deref(),
            Some("second")
        );
        assert_eq!(avatar(&signed_in(Some(""))), None);
        let plain = person(&signed_in(None), true).unwrap();
        assert_eq!((plain.name.as_str(), plain.avatar), ("xNexuu", None));
        assert!(person(&signed_in(Some("guest")), false).is_none());
        assert!(person(&SessionState::Restoring, true).is_none());
        assert!(person(&SessionState::SignedOut, true).is_none());
    }

    fn seat(slug: &'static str, active: bool) -> Seat {
        Seat {
            kind: slug,
            slug,
            stored: true,
            guest: false,
            active,
        }
    }

    fn guest(slug: &'static str) -> Seat {
        Seat {
            guest: true,
            ..seat(slug, false)
        }
    }

    fn empty(slug: &'static str) -> Seat {
        Seat {
            stored: false,
            ..seat(slug, false)
        }
    }

    #[test]
    fn the_account_menu_lists_its_rows_in_groups() {
        use Entry::*;

        let spotify = [seat("spotify", true), seat("soundcloud", false)];
        assert_eq!(
            entries(true, &spotify, Some(false), Some(false)),
            [
                View,
                Statistics,
                Rule,
                Service("spotify"),
                Service("soundcloud"),
                Rule,
                Together { noted: false },
                Rule,
                Manage,
                Spotify,
                Settings,
            ]
        );

        let soundcloud = [seat("spotify", false), seat("soundcloud", true)];
        assert_eq!(
            entries(true, &soundcloud, Some(false), Some(true)),
            [
                View,
                Statistics,
                Rule,
                Service("spotify"),
                Service("soundcloud"),
                Rule,
                Together { noted: true },
                Rule,
                Manage,
                Settings,
            ]
        );

        let beside = [seat("spotify", true), guest("youtube")];
        assert_eq!(
            entries(false, &beside, Some(false), None),
            [
                Statistics,
                Rule,
                Service("spotify"),
                Guest("youtube"),
                Rule,
                Manage,
                Spotify,
                Settings,
            ]
        );
    }

    #[test]
    fn offline_is_in_the_account_menu_only_while_in_use_or_alone() {
        use Entry::*;

        let kept = [seat("spotify", false), seat("soundcloud", false)];
        assert_eq!(
            entries(false, &kept, Some(true), None),
            [
                Statistics,
                Rule,
                Service("spotify"),
                Service("soundcloud"),
                Offline,
                Rule,
                Manage,
                Settings,
            ]
        );
        assert_eq!(
            entries(false, &[empty("spotify")], Some(false), None),
            [Statistics, Rule, Offline, Rule, Manage, Settings]
        );
        assert_eq!(
            entries(false, &[], None, None),
            [Statistics, Rule, Manage, Settings]
        );
    }

    #[test]
    fn the_all_services_row_has_a_note_only_while_something_is_missing() {
        assert_eq!(together_row(Together::Ready, false), Some(false));
        assert_eq!(together_row(Together::Ready, true), Some(false));
        assert_eq!(together_row(Together::SwitchFirst, false), Some(true));
        assert_eq!(together_row(Together::SignIn, true), Some(true));
        assert_eq!(together_row(Together::Alone, true), Some(true));
        assert_eq!(together_row(Together::SignIn, false), None);
        assert_eq!(together_row(Together::Alone, false), None);
    }

    #[test]
    fn a_button_moved_to_the_player_bar_leaves_the_title_bar() {
        let mut panels = Panels::default();
        assert!(!stands(Item::Home, &panels), "a sidebar row is no button");
        assert!(!stands(Item::Phone, &panels));
        for slot in [Slot::TitleEnd, Slot::Player, Slot::PlayerEnd] {
            assert!(panels.place(Item::Phone, None, slot, 0));
            assert!(stands(Item::Phone, &panels), "{slot:?}");
        }
        assert!(panels.place(Item::Phone, None, Slot::Sidebar, 0));
        assert!(!stands(Item::Phone, &panels));
    }

    #[test]
    fn a_narrow_bar_folds_to_make_room() {
        let fold = |room, tiled, tooled| {
            let fold = Fold::of(room, tiled, tooled);
            (fold.back_only, fold.home)
        };

        assert_eq!(fold(Room::Roomy, false, true), (false, true));
        assert_eq!(fold(Room::Snug, true, true), (false, true));
        assert_eq!(fold(Room::Snug, false, false), (true, true));
        assert_eq!(fold(Room::Snug, false, true), (true, false));
    }
}
