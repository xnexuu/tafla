mod chart;

use std::sync::Arc;
use std::time::Duration;

use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Div, Entity, FontWeight, Pixels, Render, ScrollHandle, SharedString,
    Window, div, px, size,
};
use i18n::t;
use jiff::civil::Date;
use music::{Album, ReleaseDate, SavedArtist, Track};
use state::{Bar, Grain, Period, Playback, Report, Sonora, Statistics, Summary};
use ui::{
    ActiveTheme as _, Button, Card, Label, PinKind, Poster, Room, Scrollbar, Skeleton, Steady,
    TabBar, Text, Vacancy, tabular,
};

use self::chart::{Chart, Column};
use crate::chrome::{Chrome, softened};
use crate::shared::album_grid::CardGrid;
use crate::shared::cards;
use crate::shared::hero::release_date_label;
use crate::shared::page::Page;
use crate::shared::tracks::{PlaybackStatus, playback_status};

/// The page title's size as a share of the display size, and how tight its letters stand.
const TITLE: f32 = 1.33;
const TITLE_TIGHT: f32 = -0.035;
/// How tall the time listened and the poster beside it stand, and how wide that poster is.
const LEAD: Pixels = px(340.);
const POSTER: Pixels = px(300.);
/// The space between two tiles and the room inside one.
const GAP: Pixels = px(16.);
const PAD: Pixels = px(24.);
/// How round a tile is, the same as a poster.
const RADIUS: Pixels = px(36.);
/// The time listened as a share of the display size at most, how wide its letters run as a share
/// of their size, and how tight they stand.
const TOTAL: f32 = 1.9;
const TOTAL_RUN: f32 = 0.58;
const TOTAL_TIGHT: f32 = -0.03;
/// How tall the bars of the chart and of the hours of the day stand.
const CHART: Pixels = px(120.);
const HOURS: Pixels = px(40.);
/// How many hours lie between two named ones under the hours of the day.
const HOURS_STEP: usize = 6;
/// How many days lie between two named ones under a month.
const DAYS_STEP: i8 = 5;
/// The most months a chart names one by one. A longer one names its years.
const NAMED_MONTHS: usize = 12;
/// How wide the rank before a song is.
const RANK: Pixels = px(24.);
/// The fewest cards in a row for one row of them to be enough.
const FULL_ROW: usize = 4;

/// What the listener played most this week, month and year and ever: how long, when, and whom.
/// It reads only what this computer has kept.
pub(crate) struct StatisticsView {
    statistics: Entity<Statistics>,
    playback: Entity<Playback>,
    playback_status: PlaybackStatus,
    scrollbar: Entity<Scrollbar>,
    period: Period,
    width: Steady,
}

impl StatisticsView {
    pub(crate) fn new(
        statistics: Entity<Statistics>,
        playback: Entity<Playback>,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&statistics, |_, _, cx| cx.notify()).detach();
        let sonora = Sonora::global(cx);
        let (portraits, library) = (sonora.portraits.clone(), sonora.library.clone());
        cx.observe(&portraits, |_, _, cx| cx.notify()).detach();
        cx.observe(&library, |_, _, cx| cx.notify()).detach();
        let chrome = Chrome::entity(cx);
        cx.observe(&chrome, |_, _, cx| cx.notify()).detach();
        cx.observe(&playback, |this, playback, cx| {
            if this.playback_status.changed(&playback, cx) {
                cx.notify();
            }
        })
        .detach();
        let id = cx.entity_id();
        let playback_status = playback_status(&playback, cx);

        Self {
            statistics,
            playback,
            playback_status,
            scrollbar: cx.new(|_| Scrollbar::new(ScrollHandle::new()).watching(id)),
            period: Period::Week,
            width: Steady::default(),
        }
    }

    /// Has the report made anew once it is out of date. The page asks as it draws, so nothing is
    /// added up while nobody looks.
    fn catch_up(&self, cx: &mut Context<Self>) {
        if !self.statistics.read(cx).due() {
            return;
        }
        let statistics = self.statistics.clone();
        cx.defer(move |cx| statistics.update(cx, |statistics, cx| statistics.load(cx)));
    }

    /// The page's title with the periods to choose from at its end, or under it.
    fn header(&self, width: Pixels, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let view = cx.entity().downgrade();
        let periods = Period::ALL.map(|period| (period, period_label(period)));

        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(GAP)
            .child(
                Label::new(t!("statistics-title"))
                    .title()
                    .heading("statistics-title", 1)
                    .text_size(theme.text(Text::Display) * TITLE)
                    .letter_spacing(TITLE_TIGHT)
                    .font_weight(FontWeight::EXTRA_BOLD),
            )
            .child(
                TabBar::segmented(
                    "statistics-periods",
                    periods,
                    self.period,
                    move |period, _, cx| {
                        let period = *period;
                        view.update(cx, |this, cx| {
                            this.period = period;
                            cx.notify();
                        })
                        .ok();
                    },
                )
                .name(t!("statistics-periods"))
                .max_w(width),
            )
    }

    /// Everything one period adds up to.
    fn body(
        &self,
        summary: &Summary,
        width: Pixels,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let room = Room::of(width);
        let beside = room.fits(Room::Wide);
        let lead = match beside {
            true => width - POSTER - GAP,
            false => width,
        };
        let top = div()
            .flex()
            .when(!beside, |this| this.flex_col())
            .gap(GAP)
            .child(total(summary, lead, cx).map(|this| match beside {
                true => this.flex_1().min_w_0().min_h(LEAD),
                false => this.w_full(),
            }))
            .children(self.favourite(
                summary,
                match beside {
                    true => POSTER,
                    false => width,
                },
                cx,
            ));

        let tiles = div()
            .flex()
            .flex_col()
            .gap(GAP)
            .child(top)
            .child(facts(summary, room, cx));

        [
            Some(tiles.into_any_element()),
            self.artists(summary, width, window, cx),
            self.songs(summary, room, cx),
            self.albums(summary, width, window, cx),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// The most played song as a poster `width` wide.
    fn favourite(&self, summary: &Summary, width: Pixels, cx: &App) -> Option<AnyElement> {
        let first = summary.top_songs.first()?;
        let track = &first.item;
        let caption = SharedString::from(format!(
            "{} · {}",
            t!("count-plays", count = first.plays),
            track.artists
        ));
        let poster = Poster {
            size: size(width, LEAD),
            headline: SharedString::from(track.name.clone()),
            caption: caption.clone(),
        };
        Some(
            self.song("statistics-favourite", summary, 0, cx)
                .aria_description(caption)
                .poster(poster)
                .into_any_element(),
        )
    }

    /// The card of the song at `place` in the ranking, which a press plays with the rest of the
    /// ranking after it, or pauses and resumes while it is the one playing.
    fn song(
        &self,
        id: impl Into<gpui::ElementId>,
        summary: &Summary,
        place: usize,
        cx: &App,
    ) -> Card {
        let track = &summary.top_songs[place].item;
        let (current, playing) = cards::track_status(track, &self.playback, cx);
        let songs: Arc<[Arc<Track>]> = summary
            .top_songs
            .iter()
            .map(|song| song.item.clone())
            .collect();
        let start = {
            let playback = self.playback.clone();
            move |cx: &mut App| {
                playback.update(cx, |playback, cx| match current {
                    true => playback.toggle_play(cx),
                    false => {
                        let queue = songs.iter().map(|song| (**song).clone()).collect();
                        playback.start(queue, place, None, cx);
                    }
                })
            }
        };
        let pressed = start.clone();
        cards::track_card(id, track, &self.playback, cx)
            .play(playing, move |_, _, cx| start(cx))
            .press(move |_, _, cx| pressed(cx))
    }

    fn artists(
        &self,
        summary: &Summary,
        width: Pixels,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let shown = shown(summary.top_artists.len(), width, window, cx);
        let pictures: Vec<Option<String>> = summary.top_artists[..shown]
            .iter()
            .map(|artist| picture(artist.item.id.as_ref()?, cx))
            .collect();
        let cards = summary.top_artists[..shown]
            .iter()
            .zip(pictures)
            .enumerate()
            .map(|(place, (artist, cover))| {
                let id = ("statistics-artist", place);
                let plays = t!("count-plays", count = artist.plays);
                match &artist.item.id {
                    Some(known) => {
                        let saved = SavedArtist {
                            id: known.clone(),
                            name: artist.item.name.clone(),
                            cover,
                            ..Default::default()
                        };
                        cards::artist_card(id, &saved, &self.playback, cx)
                    }
                    None => Card::new(id, SharedString::from(artist.item.name.clone()))
                        .fallback(PinKind::Artist.icon())
                        .circle()
                        .weight(FontWeight::SEMIBOLD),
                }
                .aria_description(plays.clone())
                .meta(plays)
            })
            .collect();
        grid(
            "artists",
            t!("statistics-top-artists"),
            cards,
            width,
            window,
            cx,
        )
    }

    fn albums(
        &self,
        summary: &Summary,
        width: Pixels,
        window: &Window,
        cx: &App,
    ) -> Option<AnyElement> {
        let shown = shown(summary.top_albums.len(), width, window, cx);
        let cards = summary.top_albums[..shown]
            .iter()
            .enumerate()
            .map(|(place, album)| {
                let id = ("statistics-album", place);
                let plays = t!("count-plays", count = album.plays);
                let album = &album.item;
                let cover = album.cover.as_deref().map(str::to_owned);
                let described = SharedString::from(format!("{} · {plays}", album.artists));
                match &album.id {
                    Some(known) => {
                        let saved = Album {
                            id: known.clone(),
                            name: album.name.to_string(),
                            artists: album.artists.to_string(),
                            artist_refs: album.artist_refs.to_vec(),
                            cover,
                            ..Default::default()
                        };
                        cards::album_card(id, &saved, &self.playback, cx)
                    }
                    None => Card::new(id, SharedString::from(album.name.clone()))
                        .cover(cover)
                        .fallback(PinKind::Album.icon())
                        .weight(FontWeight::SEMIBOLD),
                }
                .aria_description(described)
                .meta(plays)
            })
            .collect();
        grid(
            "albums",
            t!("statistics-top-albums"),
            cards,
            width,
            window,
            cx,
        )
    }

    /// The ranking of songs, in two columns where there is room for both.
    fn songs(&self, summary: &Summary, room: Room, cx: &App) -> Option<AnyElement> {
        let theme = *cx.theme();
        let count = summary.top_songs.len();
        if count == 0 {
            return None;
        }
        let columns = match room.fits(Room::Wide) {
            true => 2,
            false => 1,
        };
        let row = |place: usize| {
            let song = &summary.top_songs[place];
            let plays = t!("count-plays", count = song.plays);
            let described = SharedString::from(format!("{} · {plays}", song.item.artists));
            let small = |text: SharedString| {
                div()
                    .flex_none()
                    .text_size(theme.text(Text::Small))
                    .text_color(theme.muted_foreground)
                    .font_features(tabular())
                    .child(text)
            };
            div()
                .flex()
                .items_center()
                .child(
                    small(SharedString::from((place + 1).to_string()))
                        .w(RANK)
                        .text_right(),
                )
                .child(
                    div().flex_1().min_w_0().child(
                        self.song(("statistics-song", place), summary, place, cx)
                            .aria_description(described)
                            .aria_position_in_set(place + 1)
                            .aria_size_of_set(count)
                            .bare_meta(cards::track_artists(
                                SharedString::new_static("statistics-song-artist"),
                                &song.item,
                                &theme,
                            ))
                            .trailing(small(plays)),
                    ),
                )
        };
        let list = div()
            .id("statistics-songs-list")
            .role(Role::List)
            .aria_label(t!("statistics-top-songs"))
            .flex()
            .gap(GAP)
            .children((0..columns).map(|column| {
                let each = count.div_ceil(columns);
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .children((column * each..count.min((column + 1) * each)).map(row))
            }));
        Some(section("songs", t!("statistics-top-songs"), list).into_any_element())
    }

    /// What the page says in place of the numbers while it has too few of them, or could not
    /// read them.
    fn note(&self, cx: &App) -> AnyElement {
        if self.statistics.read(cx).failed() {
            let statistics = self.statistics.clone();
            return Vacancy::new(t!("statistics-not-loaded"))
                .spoken("statistics-not-loaded")
                .icon("icons/circle-alert.svg")
                .action(
                    Button::new("statistics-retry")
                        .label(t!("trouble-retry"))
                        .outline()
                        .on_click(move |_, _, cx| {
                            statistics.update(cx, |statistics, cx| statistics.load(cx))
                        }),
                )
                .into_any_element();
        }
        Vacancy::new(t!("statistics-empty"))
            .detail(t!("statistics-empty-detail"))
            .spoken("statistics-empty")
            .icon("icons/headphones.svg")
            .py_6()
            .into_any_element()
    }
}

impl Render for StatisticsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.catch_up(cx);
        let pad = cx.theme().metrics.inset;
        self.width.follow(Page::content_width(window, pad * 2., cx));
        let width = self.width.get();

        let report = self.statistics.read(cx).report().cloned();
        let failed = self.statistics.read(cx).failed();
        let summary = report.as_deref().map(|report| report.of(self.period));
        let body = match summary {
            Some(summary) if !summary.scant() => self.body(summary, width, window, cx),
            None if !failed => vec![
                Skeleton::new()
                    .w_full()
                    .h(LEAD)
                    .rounded(softened(RADIUS, cx))
                    .into_any_element(),
            ],
            _ => vec![self.note(cx)],
        };

        Page::new("statistics-page", &self.scrollbar).py(pad).child(
            div()
                .flex()
                .flex_col()
                .gap_8()
                .px(pad)
                .child(self.header(width, cx))
                .children(body)
                .child(footnote(report.as_deref(), cx)),
        )
    }
}

/// The ground every group of numbers stands on.
fn tile(cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .p(PAD)
        .rounded(softened(RADIUS, cx))
        .bg(theme.secondary)
}

/// The time listened over its chart, on a tile `width` wide.
fn total(summary: &Summary, width: Pixels, cx: &App) -> Div {
    let theme = *cx.theme();
    let total = spell(summary.listened);
    let letters = total.chars().count().max(1) as f32;
    // A long time on a narrow page takes smaller letters rather than a second line.
    let large = (theme.text(Text::Display) * TOTAL)
        .min((width - PAD * 2.) / (letters * TOTAL_RUN))
        .max(theme.text(Text::Title));
    let (name, slug) = match summary.grain() {
        Grain::Day => (t!("statistics-chart-days"), "days"),
        Grain::Month => (t!("statistics-chart-months"), "months"),
    };
    let columns = summary
        .bars
        .iter()
        .map(|bar| column(bar, summary.period, summary.bars.len()));

    tile(cx)
        .flex()
        .flex_col()
        .justify_between()
        .gap_4()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    Label::new(listened_label(summary.period))
                        .eyebrow()
                        .spoken("statistics-listened"),
                )
                .child(
                    Label::new(total)
                        .spoken("statistics-total")
                        .text_size(large)
                        .line_height(large * ui::LEADING)
                        .letter_spacing(TOTAL_TIGHT)
                        .font_weight(FontWeight::EXTRA_BOLD)
                        .font_features(tabular()),
                )
                .children(change(summary).map(|change| {
                    Label::new(change)
                        .spoken("statistics-change")
                        .text_size(theme.text(Text::Label))
                        .text_color(theme.muted_foreground)
                })),
        )
        .child(Chart::new(
            format!("statistics-{slug}-{:?}", summary.period),
            name,
            CHART,
            columns,
        ))
}

/// How many plays, how many songs and at what hour, each on a tile of its own.
fn facts(summary: &Summary, room: Room, cx: &App) -> impl IntoElement {
    let counted = |id: &'static str, count: usize, label: SharedString| {
        tile(cx)
            .flex()
            .items_center()
            .flex_1()
            .min_w_0()
            .child(figure(id, count.to_string(), label, cx))
    };
    let plays = counted(
        "statistics-plays",
        summary.plays,
        t!("statistics-plays", count = summary.plays),
    );
    let songs = counted(
        "statistics-songs",
        summary.songs,
        t!("statistics-songs", count = summary.songs),
    );
    let hours = summary.peak().map(|peak| {
        let columns = summary
            .hours
            .iter()
            .enumerate()
            .map(|(hour, heard)| Column {
                value: *heard,
                label: (hour % HOURS_STEP == 0).then(|| SharedString::from(hour.to_string())),
                said: said(&hour_span(hour), *heard),
            });
        tile(cx)
            .flex()
            .flex_wrap()
            .items_center()
            .gap_4()
            .child(
                figure(
                    "statistics-peak",
                    hour_span(peak),
                    t!("statistics-peak"),
                    cx,
                )
                .flex_none(),
            )
            .child(div().flex_1().min_w(ui::MIN_CONTENT).child(Chart::new(
                format!("statistics-hours-{:?}", summary.period),
                t!("statistics-chart-hours"),
                HOURS,
                columns,
            )))
    });
    let row = || div().flex().gap(GAP);

    match room.fits(Room::Wide) {
        true => row()
            .child(plays)
            .child(songs)
            .children(hours.map(|hours| hours.flex_grow(2.).flex_basis(px(0.)).min_w_0())),
        false => row()
            .flex_col()
            .child(row().child(plays).child(songs))
            .children(hours),
    }
}

/// A number with what it counts under it, read as one line.
fn figure(id: &'static str, value: String, label: SharedString, cx: &App) -> gpui::Stateful<Div> {
    let theme = *cx.theme();
    div()
        .id(id)
        .role(Role::Label)
        .aria_value(SharedString::from(format!("{value} {label}")))
        .flex()
        .flex_col()
        .child(
            div()
                .text_size(theme.text(Text::Display))
                .font_weight(FontWeight::BOLD)
                .font_features(tabular())
                .child(value),
        )
        .child(
            div()
                .text_size(theme.text(Text::Label))
                .text_color(theme.muted_foreground)
                .child(label),
        )
}

/// A heading over what it names.
fn section(tag: &'static str, title: SharedString, content: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_4()
        .child(
            Label::new(title)
                .title()
                .heading(SharedString::from(format!("statistics-heading-{tag}")), 2),
        )
        .child(content)
}

/// How many of `count` cards a ranking shows on a page `width` wide: a row of them, or two rows
/// where only a few fit side by side.
fn shown(count: usize, width: Pixels, window: &Window, cx: &App) -> usize {
    let columns = CardGrid::layout(width, window, cx).columns.max(1);
    let rows = match columns < FULL_ROW {
        true => 2,
        false => 1,
    };
    count.min(columns * rows)
}

/// A ranking as rows of cards under its `title`, nothing when it ranks nothing.
fn grid(
    tag: &'static str,
    title: SharedString,
    cards: Vec<Card>,
    width: Pixels,
    window: &Window,
    cx: &App,
) -> Option<AnyElement> {
    let layout = CardGrid::layout(width, window, cx);
    let count = cards.len();
    if count == 0 {
        return None;
    }
    let mut rows: Vec<Vec<AnyElement>> = Vec::new();
    for (place, card) in cards.into_iter().enumerate() {
        if place % layout.columns.max(1) == 0 {
            rows.push(Vec::new());
        }
        let card = card
            .tile(layout.card)
            .flat()
            .aria_position_in_set(place + 1)
            .aria_size_of_set(count);
        if let Some(row) = rows.last_mut() {
            row.push(card.into_any_element());
        }
    }
    let list = div()
        .id(SharedString::from(format!("statistics-list-{tag}")))
        .role(Role::List)
        .aria_label(title.clone())
        .flex()
        .flex_col()
        .gap_6()
        .children(
            rows.into_iter()
                .map(|cards| CardGrid::new(layout).children(cards)),
        );
    Some(section(tag, title, list).into_any_element())
}

/// The picture of an artist: the one the library holds, or the one the provider names, which is
/// asked for once.
fn picture(id: &music::ItemId, cx: &mut Context<StatisticsView>) -> Option<String> {
    let sonora = Sonora::global(cx);
    let kept = sonora
        .library
        .read(cx)
        .artist(id)
        .and_then(|artist| artist.cover.clone());
    if kept.is_some() {
        return kept;
    }
    let portraits = sonora.portraits.clone();
    portraits.update(cx, |portraits, cx| {
        portraits.want(id, cx);
        portraits.get(id).flatten().map(str::to_owned)
    })
}

/// The quiet lines at the page's foot that say what is counted and since when.
fn footnote(report: Option<&Report>, cx: &App) -> impl IntoElement {
    let theme = *cx.theme();
    let since = report.and_then(|report| report.since);
    let counted = match since {
        Some(since) => t!("statistics-note-since", date = day_label(since).to_string()),
        None => t!("statistics-note"),
    };
    let estimated = report
        .and_then(|report| report.estimated)
        .map(|until| t!("statistics-estimated", date = day_label(until).to_string()));
    div()
        .flex()
        .flex_col()
        .gap_1()
        .text_size(theme.text(Text::Small))
        .text_color(theme.muted_foreground)
        .child(Label::new(counted).spoken("statistics-note"))
        .children(estimated.map(|text| Label::new(text).spoken("statistics-estimated")))
}

fn period_label(period: Period) -> SharedString {
    match period {
        Period::Week => t!("statistics-period-week"),
        Period::Month => t!("statistics-period-month"),
        Period::Year => t!("statistics-period-year"),
        Period::All => t!("statistics-period-all"),
    }
}

fn listened_label(period: Period) -> SharedString {
    match period {
        Period::Week => t!("statistics-listened-week"),
        Period::Month => t!("statistics-listened-month"),
        Period::Year => t!("statistics-listened-year"),
        Period::All => t!("statistics-listened-all"),
    }
}

/// How this period compares with the same part of the one before, `None` without one to compare.
fn change(summary: &Summary) -> Option<SharedString> {
    let period = match summary.period {
        Period::Week => "week",
        Period::Month => "month",
        Period::Year => "year",
        Period::All => return None,
    };
    let (now, before) = (summary.listened, summary.before?);
    let time = spell(now.abs_diff(before));
    Some(match () {
        () if minutes(now.abs_diff(before)) == 0 => t!("statistics-same", period = period),
        () if now > before => t!("statistics-more", time = &time, period = period),
        () => t!("statistics-less", time = &time, period = period),
    })
}

/// A bar of the chart of `period`, one of `count`.
fn column(bar: &Bar, period: Period, count: usize) -> Column {
    let from = bar.from;
    let (label, when) = match period {
        Period::Week => {
            let weekday = weekday_label(from);
            let when = format!("{weekday}, {}", day_label(from));
            (Some(weekday), SharedString::from(when))
        }
        Period::Month => {
            let named = from.day() == 1 || from.day() % DAYS_STEP == 0;
            let label = named.then(|| SharedString::from(from.day().to_string()));
            let when = format!("{}, {}", weekday_label(from), day_label(from));
            (label, SharedString::from(when))
        }
        Period::Year | Period::All => {
            let label = match count <= NAMED_MONTHS {
                true => Some(month_label(from)),
                false => (from.month() == 1).then(|| SharedString::from(from.year().to_string())),
            };
            let when = dated(ReleaseDate::from_parts(
                from.year().into(),
                from.month().into(),
                0,
            ));
            (label, when)
        }
    };
    Column {
        value: bar.listened,
        label,
        said: said(&when, bar.listened),
    }
}

/// What a bar of the time `heard` in the day, month or hour `when` says.
fn said(when: &str, heard: Duration) -> SharedString {
    let time = spell(heard);
    t!("statistics-bar", when = when, time = &time)
}

fn day_label(day: Date) -> SharedString {
    dated(ReleaseDate::from_parts(
        day.year().into(),
        day.month().into(),
        day.day().into(),
    ))
}

fn dated(date: Option<ReleaseDate>) -> SharedString {
    date.map(release_date_label).unwrap_or_default()
}

fn weekday_label(day: Date) -> SharedString {
    t!("weekday-short", day = day.weekday().to_monday_one_offset())
}

fn month_label(day: Date) -> SharedString {
    i18n::lookup(&format!("month-{}", day.month()), None)
}

/// The hour that starts at `hour`, such as "21:00–22:00".
fn hour_span(hour: usize) -> String {
    format!("{hour}:00–{}:00", (hour + 1) % 24)
}

/// A time listened in hours and minutes, such as "12 h 34 min".
fn spell(time: Duration) -> SharedString {
    let total = minutes(time);
    match total / 60 {
        0 => t!("statistics-minutes", minutes = total),
        hours => t!("statistics-hours", hours = hours, minutes = total % 60),
    }
}

/// Whole minutes, the nearest.
fn minutes(time: Duration) -> u64 {
    (time.as_secs() + 30) / 60
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_rounds_to_the_nearest_minute() {
        assert_eq!(minutes(Duration::from_secs(29)), 0);
        assert_eq!(minutes(Duration::from_secs(30)), 1);
        // never "1 h 60 min"
        assert_eq!(minutes(Duration::from_secs(2 * 3600 - 20)), 120);
    }

    #[test]
    fn the_last_hour_ends_at_midnight() {
        assert_eq!(hour_span(9), "9:00–10:00");
        assert_eq!(hour_span(23), "23:00–0:00");
    }
}
