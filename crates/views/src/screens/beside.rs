use std::collections::BTreeSet;

use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Entity, Pixels, Point, Render, ScrollHandle, SharedString,
    WeakEntity, Window, div,
};
use i18n::{FluentArgs, Value as _, t};
use music::{MediaKind, SideId, SideListing, Track};
use router::{Destination, SettingsPage, navigate};
use state::{AppSettings, Playback, SidePages, SidePlace, SideStop, SideTrouble, Sonora};
use ui::{
    ActiveTheme as _, Button, ColumnSpec, InlineLink, InlineLinks, Label, Listing as _,
    MIN_CONTENT, Pending, Popovers, Scrollbar, SortAxis, Steady, TableDelegate, TableEvent,
    TableState, Vacancy, runtime,
};

use crate::chrome::{Chrome, Searchable, Tool, Toolbar, Tooled, tools};
use crate::shared::beside::{ServiceMark, side_artist};
use crate::shared::blend::Joined;
use crate::shared::cards;
use crate::shared::format;
use crate::shared::hero::{HeroMetaStrip, HeroPlayButton, PageHero};
use crate::shared::page::Page;
use crate::shared::shelves::{CardRail, PagedHead};
use crate::shared::stage::{PinnedHero, Stage};
use crate::shared::tracks::{
    LIBRARY_COLUMNS, PlaybackStatus, TrackField, TrackSource, TrackTable as _, Tracks,
    album_columns, artist_columns, playback_status,
};
use crate::shared::trouble;
use crate::shared::unfold::unfold;

const LISTED: usize = 10;
const SPOTS: usize = 12;
const LANDING: u8 = 3;
const PINNED: [&str; 3] = ["cover", "title", "name"];

struct PageTracks(Entity<SidePages>);

impl Tracks for PageTracks {
    fn tracks<'a>(&self, cx: &'a App) -> Joined<'a, Track> {
        self.0.read(cx).tracks().into()
    }

    fn is_loading(&self, cx: &App) -> bool {
        self.0.read(cx).page().is_none()
    }

    fn pending(&self, cx: &App) -> Option<Pending> {
        let artist = self
            .0
            .read(cx)
            .place()
            .is_some_and(|place| place.kind == MediaKind::Artist);
        self.is_loading(cx).then_some(match artist {
            true => Pending::Rows(LISTED),
            false => Pending::Screen,
        })
    }
}

struct Spot {
    place: SidePlace,
    offset: Point<Pixels>,
    whole: bool,
}

pub(crate) struct BesideView {
    pages: Entity<SidePages>,
    playback: Entity<Playback>,
    playback_status: PlaybackStatus,
    settings: Entity<AppSettings>,
    shown: Option<SidePlace>,
    visits: usize,
    rows: usize,
    whole: bool,
    landing: Option<(Point<Pixels>, u8)>,
    spots: Vec<Spot>,
    width: Steady,
    scrollbar: Entity<Scrollbar>,
    table: Entity<TableState<TrackSource>>,
    toolbar: Entity<Toolbar>,
    hero: Entity<PinnedHero>,
    popovers: Popovers,
    me: WeakEntity<Self>,
}

fn credited(pages: &SidePages) -> Option<(BTreeSet<String>, bool)> {
    let page = pages.page()?;
    match pages.place()?.kind {
        MediaKind::Artist => Some((BTreeSet::from([page.name.to_lowercase()]), false)),
        MediaKind::Album => {
            let names = page.by.iter().map(|credit| credit.name.to_lowercase());
            Some((names.collect(), true))
        }
        MediaKind::Playlist | MediaKind::Track => None,
    }
}

fn columns(kind: MediaKind) -> (&'static str, &'static [ColumnSpec<TrackField>]) {
    match kind {
        MediaKind::Artist => ("artist", artist_columns(true)),
        MediaKind::Album => ("album", album_columns(true)),
        MediaKind::Playlist | MediaKind::Track => ("playlist", LIBRARY_COLUMNS),
    }
}

impl BesideView {
    pub(crate) fn new(
        pages: Entity<SidePages>,
        playback: Entity<Playback>,
        cx: &mut Context<Self>,
    ) -> Self {
        let settings = Sonora::global(cx).settings.clone();
        let id = cx.entity_id();
        let scrollbar = cx.new(|_| Scrollbar::new(ScrollHandle::new()).watching(id));
        let table = cx.new(|cx| {
            let menu_scrollbar = cx.new(|_| Scrollbar::inset().watching(id));
            let source = TrackSource::new(
                LIBRARY_COLUMNS,
                PageTracks(pages.clone()),
                playback.clone(),
                menu_scrollbar,
                cx,
            )
            .with_liked(Sonora::global(cx).library.clone())
            .crediting({
                let pages = pages.clone();
                move |cx| credited(pages.read(cx))
            })
            .table(cx.weak_entity());
            let delegate = TableDelegate::new(source, MIN_CONTENT, cx).with_column_menu(&PINNED);
            TableState::new(delegate, cx).follow(&scrollbar, cx)
        });

        cx.observe(&pages, |this, _, cx| this.follow(cx)).detach();
        let library = Sonora::global(cx).library.clone();
        cx.observe(&library, |this, _, cx| {
            this.table.update(cx, |table, cx| table.refresh(cx));
            cx.notify();
        })
        .detach();
        let chrome = Chrome::entity(cx);
        cx.observe(&chrome, |_, _, cx| cx.notify()).detach();
        let current_playback = playback_status(&playback, cx);
        cx.observe(&playback, |this, playback, cx| {
            if !this.playback_status.changed(&playback, cx) {
                return;
            }
            this.table.update(cx, |table, cx| table.refresh(cx));
            cx.notify();
        })
        .detach();
        cx.subscribe(&table, |this, _, event, cx| match event {
            TableEvent::DoubleClicked(display) => this.table.play(*display, cx),
            TableEvent::Activated(display) => this.table.play_or_toggle(*display, cx),
            TableEvent::Removed => {}
            _ => this.persist(cx),
        })
        .detach();

        let me = cx.entity();
        let toolbar = Toolbar::searchable(&me, cx);
        let hero = PinnedHero::new(&me, &table, cx);
        let mut view = Self {
            pages,
            playback,
            playback_status: current_playback,
            settings,
            shown: None,
            visits: 0,
            rows: 0,
            whole: false,
            landing: None,
            spots: Vec::new(),
            width: Steady::new(MIN_CONTENT),
            scrollbar,
            table,
            toolbar,
            hero,
            popovers: Popovers::default(),
            me: me.downgrade(),
        };
        view.follow(cx);
        view
    }

    fn persist(&self, cx: &mut Context<Self>) {
        let Some(place) = &self.shown else {
            return;
        };
        let (section, _) = columns(place.kind);
        let layout = self.table.layout(cx);
        self.settings
            .update(cx, |settings, cx| settings.set_table(section, layout, cx));
    }

    fn follow(&mut self, cx: &mut Context<Self>) {
        let pages = self.pages.read(cx);
        let (place, visits) = (pages.place().cloned(), pages.visits());
        let rows = pages.tracks().len();
        let moved = place.is_some() && visits != self.visits;
        if moved {
            self.remember(cx);
            self.shown = place;
            self.visits = visits;
            self.arrive(cx);
        }
        if moved || rows != self.rows {
            self.rows = rows;
            self.table.update(cx, |table, cx| table.rebuild(cx));
        }
        cx.notify();
    }

    fn land(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pages.read(cx).page().is_none() {
            return;
        }
        let Some((offset, frames)) = self.landing.take() else {
            return;
        };
        self.scrollbar.read(cx).scroll().set_offset(offset);
        if frames > 0 {
            self.landing = Some((offset, frames - 1));
            cx.on_next_frame(window, |_, _, cx| cx.notify());
        }
    }

    fn remember(&mut self, cx: &App) {
        let Some(place) = self.shown.take() else {
            return;
        };
        self.spots.retain(|spot| spot.place != place);
        self.spots.push(Spot {
            place,
            offset: self.scrollbar.read(cx).scroll().offset(),
            whole: self.whole,
        });
        let spare = self.spots.len().saturating_sub(SPOTS);
        self.spots.drain(..spare);
    }

    fn arrive(&mut self, cx: &mut Context<Self>) {
        let Some(place) = &self.shown else {
            return;
        };
        let returned = router::trail(cx).read(cx).returned();
        let mut spots = self.spots.iter().filter(|_| returned);
        let spot = spots.find(|spot| spot.place == *place);
        let (offset, whole) = spot.map_or_else(Default::default, |spot| (spot.offset, spot.whole));
        let (section, columns) = columns(place.kind);
        let layout = self.settings.read(cx).table(section);
        self.table.update(cx, |table, cx| {
            let delegate = table.delegate_mut();
            delegate.source_mut().set_columns(columns);
            delegate.set_layout(layout, cx);
            delegate.set_query("", cx);
            delegate.clear_selection();
            delegate.remeasure();
        });
        self.table.clone().set_sorting(None, cx);
        self.toolbar.update(cx, |toolbar, cx| toolbar.empty(cx));
        self.unfold(whole, cx);
        self.landing = (offset != Point::default()).then_some((offset, LANDING));
        self.scrollbar.update(cx, |bar, cx| {
            bar.set_max_offset(None, cx);
            bar.scroll().set_offset(offset);
        });
    }

    fn unfold(&mut self, whole: bool, cx: &mut Context<Self>) {
        self.whole = whole;
        let folds = self.is_artist() && !whole;
        self.table.update(cx, |table, cx| {
            let limit = folds.then_some(LISTED);
            table.delegate_mut().set_limit(limit, cx);
            cx.notify();
        });
        cx.notify();
    }

    fn is_artist(&self) -> bool {
        self.shown
            .as_ref()
            .is_some_and(|place| place.kind == MediaKind::Artist)
    }

    fn header(&self, cx: &App) -> PageHero {
        let pages = self.pages.read(cx);
        let page = pages.page();
        let title = page.map_or_else(SharedString::default, |page| page.name.clone().into());
        let cover = page.and_then(|page| page.cover.clone());
        let banner = page.is_some_and(|page| page.banner.is_some()) || cover.is_some();
        let kind = self.shown.as_ref().map(|place| place.kind);
        let eyebrow = match (kind, page.and_then(|page| page.release)) {
            (Some(MediaKind::Artist), _) => t!("artist-eyebrow"),
            (Some(MediaKind::Album), release) => {
                let release = release.unwrap_or(music::ReleaseType::Album);
                i18n::lookup(cards::release_key(release), None)
            }
            _ => t!("kind-playlist"),
        };
        let play = HeroPlayButton::listed("play-beside", &self.table, self.playback.clone());
        let shuffle =
            HeroPlayButton::shuffle_listed("shuffle-beside", &self.table, self.playback.clone());

        PageHero::new("beside-hero", title)
            .pending(page.is_none())
            .when(banner && Stage::shown(cx), PageHero::shadowed)
            .cover(cover)
            .eyebrow(eyebrow)
            .meta(self.facts(cx))
            .action(play)
            .action(shuffle)
            .when(self.is_artist(), PageHero::circle)
    }

    fn facts(&self, cx: &App) -> HeroMetaStrip {
        let pages = self.pages.read(cx);
        let slot = self.shown.as_ref().map(|place| &*place.at.slot);
        let mut strip = HeroMetaStrip::new();
        if let Some(slot) = slot {
            strip = strip.item(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(ServiceMark::slot(slot, cx))
                    .child(Label::new(pages.service(cx)).spoken("beside-service")),
            );
        }
        let Some(page) = pages.page() else {
            return strip;
        };
        if !page.by.is_empty() {
            let muted = cx.theme().muted_foreground;
            let credits = page.by.iter().map(|credit| {
                let link = credit.page.as_ref().map(|page| page.to_string().into());
                InlineLink::new(credit.name.clone(), link)
            });
            strip = strip.item(
                InlineLinks::new("beside-credits", credits, "", muted).on_click(|id, cx| {
                    if let Some(at) = SideId::read(&id) {
                        navigate(side_artist(&at), cx);
                    }
                }),
            );
        }
        if let Some(count) = page.listeners {
            let value = format::count(count);
            strip = strip.text(t!(
                "artist-monthly-listeners",
                count = count,
                value = &value
            ));
        }
        if let Some(count) = page.followers {
            let value = format::count(count);
            strip = strip.text(t!("artist-followers", count = count, value = &value));
        }
        if page.year > 0 {
            strip = strip.text(page.year.to_string());
        }
        if !self.is_artist() && page.count > 0 {
            strip = strip.text(t!("count-songs", count = page.count));
            let length: std::time::Duration = page.tracks.iter().map(|track| track.duration).sum();
            if !length.is_zero() && page.count == page.tracks.len() {
                strip = strip.text(runtime(length));
            }
        }
        strip
    }

    fn stage(&self, cx: &App) -> Stage {
        let stage = Stage::backdrop(&self.scrollbar);
        let Some(page) = self.pages.read(cx).page() else {
            return stage.cover(None, None);
        };
        match (page.banner.clone(), &page.cover) {
            (Some((banner, shape)), _) => stage.picture(banner, shape),
            (None, None) if !self.is_artist() => stage,
            (None, cover) => stage.cover(cover.clone(), None),
        }
    }

    fn rail(
        &self,
        tag: &'static str,
        title: SharedString,
        count: usize,
        read: fn(&SidePages) -> &[SideListing],
        cx: &App,
    ) -> Option<AnyElement> {
        if count == 0 {
            return None;
        }
        let pages = self.pages.clone();
        let playback = self.playback.clone();
        let subject = self.shown.as_ref().map(|place| place.at.to_string());
        let rail = CardRail::new(tag, 0, title, self.width.get())
            .subject(subject)
            .cards(count, move |at, _, cx| {
                let listing = read(pages.read(cx)).get(at)?;
                let id = SharedString::from(format!("{tag}-{}", listing.at));
                Some(cards::listing_card(id, listing, &playback, cx))
            });
        let inset = cx.theme().metrics.inset;
        Some(div().pt_6().mx(-inset).child(rail).into_any_element())
    }

    fn rails(&self, cx: &App) -> Vec<AnyElement> {
        fn albums(pages: &SidePages) -> &[SideListing] {
            pages.page().map_or(&[], |page| &page.albums)
        }
        fn playlists(pages: &SidePages) -> &[SideListing] {
            pages.page().map_or(&[], |page| &page.playlists)
        }
        let pages = self.pages.read(cx);
        let counts = (albums(pages).len(), playlists(pages).len());
        let title = t!("artist-releases");
        let releases = self.rail("beside-albums", title, counts.0, albums, cx);
        let title = t!("artist-playlists");
        let lists = self.rail("beside-playlists", title, counts.1, playlists, cx);
        releases.into_iter().chain(lists).collect()
    }

    fn beneath(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let pages = self.pages.read(cx);
        pages.page()?;
        let inset = cx.theme().metrics.inset;
        let row = |child: AnyElement| Some(div().px(inset).pt_2().child(child).into_any_element());
        if self.rows == 0 && !pages.is_filling() && pages.trouble().is_none() {
            let empty = Vacancy::new(t!("side-page-empty")).spoken("beside-empty");
            return row(empty.into_any_element());
        }
        if self.is_artist() && self.rows > LISTED {
            let whole = self.whole;
            let toggle = unfold("beside-unfold", whole)
                .on_click(cx.listener(move |this, _, _, cx| this.unfold(!whole, cx)));
            return row(toggle.into_any_element());
        }
        if pages.has_more() {
            let more = Button::new("beside-more")
                .label(t!("side-page-more"))
                .trailing("icons/chevron-down.svg")
                .small()
                .ghost()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.pages.update(cx, |pages, cx| pages.more(cx));
                }));
            return row(more.into_any_element());
        }
        None
    }

    fn partly(&self, cx: &App) -> Option<AnyElement> {
        let pages = self.pages.read(cx);
        let trouble = pages.trouble().filter(|_| pages.page().is_some())?;
        let said = said(SideStop::Trouble(trouble).key(), pages.service(cx));
        let theme = cx.theme();
        Some(
            div()
                .px(theme.metrics.inset)
                .pt_4()
                .flex()
                .items_center()
                .gap(theme.metrics.pad)
                .text_color(theme.muted_foreground)
                .child(Label::new(said).spoken("beside-trouble").min_w_0())
                .child(self.retry("beside-partly-retry").small().flex_none())
                .into_any_element(),
        )
    }

    fn retry(&self, id: &'static str) -> Button {
        let pages = self.pages.clone();
        Button::new(id)
            .label(t!("trouble-retry"))
            .icon("icons/refresh-cw.svg")
            .outline()
            .on_click(move |_, _, cx| pages.update(cx, |pages, cx| pages.retry(cx)))
    }

    fn stopped(&self, cx: &App) -> Option<AnyElement> {
        let pages = self.pages.read(cx);
        let stop = pages.stop(cx)?;
        let place = pages.place()?.clone();
        if stop == SideStop::Offline {
            let pages = self.pages.clone();
            let lost = trouble::lost(
                "beside-lost",
                t!("trouble-not-loaded"),
                None,
                move |_, _, cx| pages.update(cx, |pages, cx| pages.retry(cx)),
                cx,
            );
            return Some(lost.size_full().into_any_element());
        }
        let settings = |id: &'static str, key: &'static str| {
            Button::new(id)
                .label(i18n::lookup(key, None))
                .outline()
                .on_click(|_, _, cx| navigate(Destination::Settings(SettingsPage::Accounts), cx))
        };
        let way = match stop {
            SideStop::SignedOut | SideStop::Trouble(SideTrouble::Lapsed) => {
                Some(settings("beside-sign-in", "toast-sign-in"))
            }
            SideStop::SwitchedOff => Some(settings("beside-settings", "keybind-open-settings")),
            SideStop::Leads => Some(
                Button::new("beside-leads")
                    .label(t!("side-page-leads-open"))
                    .outline()
                    .on_click(move |_, _, cx| router::replace(led(&place), cx)),
            ),
            SideStop::Offline | SideStop::Changed | SideStop::Trouble(_) => None,
        };
        let retry = stop.retries().then(|| self.retry("beside-retry"));
        let actions = div()
            .flex()
            .gap(cx.theme().metrics.pad)
            .children(way)
            .children(retry);
        let vacancy = Vacancy::new(said(stop.key(), pages.service(cx)))
            .spoken("beside-stopped")
            .icon("icons/circle-alert.svg")
            .action(actions);
        Some(vacancy.size_full().into_any_element())
    }
}

fn said(key: &'static str, service: String) -> SharedString {
    let mut args = FluentArgs::new();
    args.set("name", service.value());
    i18n::lookup(key, Some(&args))
}

fn led(place: &SidePlace) -> Destination {
    let id = SharedString::from(place.at.id.clone());
    if place.of_song.is_some() {
        return Destination::Song(id);
    }
    match place.kind {
        MediaKind::Artist => Destination::Artist(id),
        MediaKind::Album => Destination::Album(id),
        MediaKind::Playlist | MediaKind::Track => Destination::Playlist(id),
    }
}

impl Searchable for BesideView {
    fn search(&mut self, query: &str, cx: &mut Context<Self>) {
        self.table.update(cx, |table, cx| {
            table.delegate_mut().set_query(query, cx);
            table.refresh(cx);
        });
        cx.notify();
    }

    fn hint() -> SharedString {
        "list-search".into()
    }
}

impl BesideView {
    fn sorts(&self, cx: &App) -> Vec<SortAxis> {
        self.table.sortables(cx)
    }
}

impl Tooled for BesideView {
    fn toolbar(&self) -> Entity<Toolbar> {
        self.toolbar.clone()
    }

    fn tools(&self, cx: &App) -> Vec<Tool> {
        let sorted = self.me.clone();
        vec![tools::sorts(
            &self.popovers,
            self.sorts(cx),
            move |key, cx| {
                sorted
                    .update(cx, |view, cx| {
                        view.table.clone().cycle_sort(key, cx);
                        cx.notify();
                    })
                    .ok();
            },
            cx,
        )]
    }
}

impl Render for BesideView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(stopped) = self.stopped(cx) {
            return div()
                .id("beside-stop")
                .role(Role::Alert)
                .relative()
                .size_full()
                .child(stopped)
                .into_any_element();
        }
        self.land(window, cx);
        let inset = cx.theme().metrics.inset;
        let artist = self.is_artist();
        let width = match artist {
            true => Page::framed_width(window, cx),
            false => Page::table_width(window, cx) - Page::column(window, cx),
        };
        self.width.follow(width);
        let (stage, header) = (self.stage(cx), self.header(cx));
        let page = Page::new("beside-page", &self.scrollbar)
            .pt(inset)
            .pb(inset);
        let page = match artist {
            true => page
                .framed_table()
                .sticky_header(stage, header, &self.hero, window, cx)
                .child(
                    div().px(inset).child(
                        PagedHead::new("beside-popular", t!("artist-popular"))
                            .pb_3()
                            .into_any_element(),
                    ),
                ),
            false => page.hold().headed(stage, header, &self.hero, window, cx),
        };
        let page = page
            .table(&self.table)
            .children(self.beneath(cx))
            .children(self.partly(cx))
            .child(div().px(inset).children(self.rails(cx)));
        div().relative().size_full().child(page).into_any_element()
    }
}
