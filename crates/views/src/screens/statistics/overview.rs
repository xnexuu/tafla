use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Div, ElementId, FontWeight, Pixels, SharedString, Stateful,
    TextStyleRefinement, Window, div, px, svg,
};
use i18n::t;
use router::{Destination, navigate};
use state::{Grain, Report, Summary};
use ui::{
    ActiveTheme as _, BarChart, Button, ClippedText, Glowing as _, InlineLinks, LEADING, Label,
    PRESS_SCALE_CARD, Pressing as _, Room, Text, Vacancy, tabular, text_width,
};

use super::words::{change, dated_day, hour_span, listened_label, picked, share, spell};
use super::{GAP, LEAD, PAD, POSTER, RADIUS, StatisticsView};
use crate::chrome::softened;
use crate::shared::artist_links::ArtistLinks as _;

const TOTAL: f32 = 1.9;
const TOTAL_RUN: f32 = 0.58;
const TOTAL_TIGHT: f32 = -0.03;
const CHART: Pixels = px(120.);
const HOURS: Pixels = px(40.);
const CHANGE_LINES: f32 = 2.;
const CHANGE_SLACK: f32 = 1.05;
const FEWEST_DAYS: usize = 2;
const NAMED_NEWCOMERS: usize = 3;
const ARROW: Pixels = px(16.);

impl StatisticsView {
    pub(super) fn total(
        &self,
        report: &Report,
        summary: &Summary,
        width: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = *cx.theme();
        let inner = width - PAD * 2.;
        let total = spell(summary.sum.listened);
        let letters = total.chars().count().max(1) as f32;
        let largest = theme.text(Text::Display) * TOTAL;
        let large = largest
            .min(inner / (letters * TOTAL_RUN))
            .max(theme.text(Text::Title));

        let day = summary.look.picked;
        let compared = change(summary);
        let line = theme.text(Text::Label) * LEADING;
        let lines = compared.clone().map_or(1., |text| {
            let run = sized(Text::Label, FontWeight::NORMAL, text, window, cx);
            (run / inner * CHANGE_SLACK).ceil().clamp(1., CHANGE_LINES)
        });
        let aside = match day {
            Some(_) => Some(share(summary)),
            None => compared,
        };
        let chip = day.map(|day| {
            chip(
                "statistics-picked",
                picked(day, summary.grain(), report.today),
                "statistics-back",
            )
            .on_click(cx.listener(|this, _, _, cx| this.pick(None, cx)))
        });

        let (name, slug) = match summary.grain() {
            Grain::Day => (t!("statistics-chart-days"), "days"),
            Grain::Month => (t!("statistics-chart-months"), "months"),
        };
        let bars = self
            .bars
            .as_ref()
            .map(|bars| bars.days.clone())
            .unwrap_or_default();
        let days: Vec<_> = summary.bars.iter().map(|bar| bar.from).collect();
        let chosen = day.and_then(|day| days.iter().position(|from| *from == day));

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
                        div()
                            .h(theme.metrics.control_small)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div().min_w_0().truncate().child(
                                    Label::new(listened_label(summary, report.today))
                                        .eyebrow()
                                        .spoken("statistics-listened"),
                                ),
                            )
                            .children(chip),
                    )
                    .child(
                        div().h(largest * LEADING).flex().items_center().child(
                            Label::new(total)
                                .spoken("statistics-total")
                                .text_size(large)
                                .line_height(large * LEADING)
                                .whitespace_nowrap()
                                .letter_spacing(TOTAL_TIGHT)
                                .font_weight(FontWeight::EXTRA_BOLD)
                                .font_features(tabular()),
                        ),
                    )
                    .child(div().min_h(line * lines).children(aside.map(|aside| {
                        Label::new(aside)
                            .spoken("statistics-change")
                            .text_size(theme.text(Text::Label))
                            .line_height(line)
                            .text_color(theme.muted_foreground)
                    }))),
            )
            .child(
                BarChart::new(
                    SharedString::from(format!("statistics-{slug}-{:?}", summary.look.period)),
                    name,
                    CHART,
                    bars,
                )
                .chosen(chosen)
                .on_pick(picking(cx, move |this, place, cx| {
                    this.pick(days.get(place).copied(), cx)
                })),
            )
    }

    pub(super) fn facts(
        &self,
        summary: &Summary,
        room: Room,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let plays = lever(
            "statistics-plays",
            figure(
                summary.sum.plays.to_string(),
                t!("statistics-plays", count = summary.sum.plays),
                cx,
            ),
            SharedString::from(format!(
                "{} {}",
                summary.sum.plays,
                t!("statistics-plays", count = summary.sum.plays)
            )),
            t!("statistics-open-history"),
            |_, _, cx| navigate(Destination::History, cx),
            window,
            cx,
        );
        let songs = lever(
            "statistics-songs",
            figure(
                summary.songs.to_string(),
                t!("statistics-songs", count = summary.songs),
                cx,
            ),
            SharedString::from(format!(
                "{} {}",
                summary.songs,
                t!("statistics-songs", count = summary.songs)
            )),
            t!("statistics-show-songs"),
            cx.listener(|this, _, window, cx| this.reveal_songs(window, cx)),
            window,
            cx,
        );
        let hours = self.clock(summary, window, cx);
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

    fn clock(&self, summary: &Summary, window: &mut Window, cx: &mut Context<Self>) -> Option<Div> {
        let peak = summary.peak()?;
        let hour = summary.look.hour;
        let caption = |hour: usize| t!("count-plays", count = summary.hours[hour].plays);
        let (value, label) = match hour {
            Some(hour) => (hour_span(hour), caption(hour)),
            None => (hour_span(peak), t!("statistics-peak")),
        };
        let slot = sized(Text::Display, FontWeight::BOLD, hour_span(22), window, cx).max(sized(
            Text::Label,
            FontWeight::NORMAL,
            t!("statistics-peak"),
            window,
            cx,
        ));
        let said = SharedString::from(format!("{value} {label}"));
        let bars = self
            .bars
            .as_ref()
            .map(|bars| bars.hours.clone())
            .unwrap_or_default();
        Some(
            tile(cx)
                .flex()
                .flex_wrap()
                .items_center()
                .gap_4()
                .child(
                    figure(value.to_string(), label, cx)
                        .id("statistics-peak")
                        .role(Role::Label)
                        .aria_value(said)
                        .flex_none()
                        .min_w(slot.ceil()),
                )
                .child(
                    div().flex_1().min_w(ui::MIN_CONTENT).child(
                        BarChart::new(
                            SharedString::from(format!(
                                "statistics-hours-{:?}",
                                summary.look.period
                            )),
                            t!("statistics-chart-hours"),
                            HOURS,
                            bars,
                        )
                        .chosen(hour)
                        .on_pick(picking(cx, |this, place, cx| {
                            this.pick_hour(Some(place), cx)
                        })),
                    ),
                ),
        )
    }

    pub(super) fn moments(
        &self,
        report: &Report,
        summary: &Summary,
        room: Room,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let mut tiles: Vec<AnyElement> = Vec::new();
        let running = summary.look.turned == 0 && summary.look.picked.is_none();
        let streak = report.streak;
        if running && streak.longest >= FEWEST_DAYS {
            let longest = t!("statistics-days", count = streak.longest);
            let (days, label) = match streak.current {
                current if current < FEWEST_DAYS => {
                    (streak.longest, t!("statistics-streak-longest"))
                }
                current if current == streak.longest => (current, t!("statistics-streak-record")),
                current => (current, t!("statistics-streak", longest = &longest)),
            };
            let value = t!("statistics-days", count = days);
            let said = SharedString::from(format!("{value}. {label}"));
            tiles.push(
                tile(cx)
                    .flex_1()
                    .min_w_0()
                    .child(
                        fact(value, label, cx)
                            .id("statistics-streak")
                            .role(Role::Label)
                            .aria_value(said),
                    )
                    .into_any_element(),
            );
        }
        if let Some((day, heard)) = summary.busiest {
            let value = dated_day(day, report.today);
            let time = spell(heard);
            let label = t!("statistics-busiest", time = &time);
            let said = SharedString::from(format!("{value}. {label}"));
            tiles.push(
                lever(
                    "statistics-busiest",
                    fact(value, label, cx),
                    said,
                    t!("statistics-open-day"),
                    cx.listener(move |this, _, _, cx| this.visit(day, cx)),
                    window,
                    cx,
                )
                .into_any_element(),
            );
        }
        if !summary.newcomers.is_empty() {
            let count = summary.newcomers.len();
            let label = t!("statistics-newcomers", count = count);
            let said = SharedString::from(format!("{count} {label}"));
            let named: Vec<_> = summary
                .newcomers
                .iter()
                .take(NAMED_NEWCOMERS)
                .map(|artist| (**artist).clone())
                .collect();
            let theme = *cx.theme();
            tiles.push(
                tile(cx)
                    .flex_1()
                    .min_w_0()
                    .child(
                        fact(SharedString::from(count.to_string()), label, cx)
                            .id("statistics-newcomers")
                            .role(Role::Label)
                            .aria_value(said),
                    )
                    .child(
                        InlineLinks::artists(
                            "statistics-newcomer",
                            &named,
                            SharedString::default(),
                            theme.foreground,
                        )
                        .text_size(theme.text(Text::Label))
                        .truncate(),
                    )
                    .into_any_element(),
            );
        }
        if tiles.is_empty() {
            return None;
        }
        Some(
            div()
                .flex()
                .gap(GAP)
                .when(!room.fits(Room::Roomy), |this| this.flex_col())
                .children(tiles)
                .into_any_element(),
        )
    }
}

fn picking(
    cx: &Context<StatisticsView>,
    pick: impl Fn(&mut StatisticsView, usize, &mut Context<StatisticsView>) + 'static,
) -> impl Fn(usize, &mut Window, &mut App) + 'static {
    let view = cx.entity().downgrade();
    move |place, _, cx| {
        view.update(cx, |this, cx| pick(this, place, cx)).ok();
    }
}

pub(super) fn chip(id: &'static str, label: SharedString, tooltip: &'static str) -> Button {
    Button::new(id)
        .secondary()
        .small()
        .label(label)
        .trailing("icons/x.svg")
        .name(i18n::lookup(tooltip, None))
        .tooltip_above(tooltip)
}

pub(super) fn quiet(summary: &Summary, beside: bool, cx: &App) -> Option<AnyElement> {
    let detail = match (summary.look.picked, summary.look.turned) {
        (Some(_), _) if summary.grain() == Grain::Day => t!("statistics-quiet-day"),
        (None, 0) => t!("statistics-quiet-yet"),
        _ => t!("statistics-quiet-then"),
    };
    Some(
        tile(cx)
            .flex()
            .items_center()
            .map(|this| match beside {
                true => this.flex_none().w(POSTER).min_h(LEAD),
                false => this.w_full(),
            })
            .child(
                Vacancy::new(t!("statistics-quiet"))
                    .detail(detail)
                    .spoken("statistics-quiet")
                    .icon("icons/headphones.svg"),
            )
            .into_any_element(),
    )
}

fn tile(cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .p(PAD)
        .rounded(softened(RADIUS, cx))
        .bg(theme.secondary)
}

fn lever(
    id: &'static str,
    content: Div,
    said: SharedString,
    does: SharedString,
    press: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let theme = *cx.theme();
    let key = ElementId::from(id);
    tile(cx)
        .id(key.clone())
        .role(Role::Button)
        .aria_label(said)
        .aria_description(does)
        .relative()
        .flex()
        .items_center()
        .gap_2()
        .flex_1()
        .min_w_0()
        .cursor_pointer()
        .child(content.flex_1().min_w_0())
        .child(
            svg()
                .path(icons::path("icons/chevron-right.svg"))
                .size(ARROW)
                .flex_none()
                .text_color(theme.muted_foreground),
        )
        .on_click(press)
        .glow(theme.secondary_hover, window, cx)
        .pressing(&key, PRESS_SCALE_CARD, window, cx)
}

fn figure(value: String, label: SharedString, cx: &App) -> Div {
    let theme = *cx.theme();
    div()
        .flex()
        .flex_col()
        .child(
            div()
                .whitespace_nowrap()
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

fn fact(value: SharedString, label: SharedString, cx: &App) -> Div {
    let theme = *cx.theme();
    div()
        .flex()
        .flex_col()
        .min_w_0()
        .child(
            div()
                .truncate()
                .text_size(theme.text(Text::Large))
                .font_weight(FontWeight::BOLD)
                .font_features(tabular())
                .child(ClippedText::new("value", value)),
        )
        .child(
            div()
                .text_size(theme.text(Text::Label))
                .text_color(theme.muted_foreground)
                .child(label),
        )
}

fn sized(
    size: Text,
    weight: FontWeight,
    text: SharedString,
    window: &mut Window,
    cx: &App,
) -> Pixels {
    let style = TextStyleRefinement {
        font_size: Some(cx.theme().text(size).into()),
        font_weight: Some(weight),
        ..Default::default()
    };
    window.with_text_style(Some(style), |window| text_width(text, window))
}
