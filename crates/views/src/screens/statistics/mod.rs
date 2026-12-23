mod bars;
mod overview;
mod rankings;
mod words;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Entity, FontWeight, Pixels, Render, ScrollHandle, SharedString, Window,
    div, px,
};
use i18n::t;
use jiff::civil::Date;
use state::{Look, Order, Period, Playback, Report, Sonora, Statistics, Summary};
use ui::{
    ActiveTheme as _, Button, Label, Room, Scrollbar, Skeleton, Steady, TabBar, Text, Vacancy,
    tabular,
};

use self::bars::Bars;
use self::rankings::Rankings;
use self::words::{day_label, period_label, range};
use crate::chrome::{Chrome, softened};
use crate::shared::page::Page;
use crate::shared::tracks::{PlaybackStatus, playback_status};

const TITLE: f32 = 1.33;
const TITLE_TIGHT: f32 = -0.035;
const LEAD: Pixels = px(340.);
const POSTER: Pixels = px(300.);
const GAP: Pixels = px(16.);
const PAD: Pixels = px(24.);
const RADIUS: Pixels = px(36.);
const RANGE_SLOT: f32 = 9.;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tops {
    Artists,
    Songs,
    Albums,
}

pub(crate) struct StatisticsView {
    statistics: Entity<Statistics>,
    playback: Entity<Playback>,
    playback_status: PlaybackStatus,
    scrollbar: Entity<Scrollbar>,
    look: Look,
    order: Order,
    open: Vec<Tops>,
    bars: Option<Bars>,
    songs_top: Rc<Cell<Option<Pixels>>>,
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
            look: Look::new(Period::Week),
            order: Order::Plays,
            open: Vec::new(),
            bars: None,
            songs_top: Rc::default(),
            width: Steady::default(),
        }
    }

    pub(crate) fn escape(&mut self, cx: &mut Context<Self>) -> bool {
        let look = match (self.look.hour, self.look.picked) {
            (Some(_), _) => Look {
                hour: None,
                ..self.look
            },
            (None, Some(_)) => Look {
                picked: None,
                ..self.look
            },
            (None, None) => return false,
        };
        self.show(look, cx);
        true
    }

    fn show(&mut self, look: Look, cx: &mut Context<Self>) {
        self.look = look;
        self.statistics
            .update(cx, |statistics, cx| statistics.show(look, cx));
        cx.notify();
    }

    fn pick(&mut self, day: Option<Date>, cx: &mut Context<Self>) {
        let picked = day.filter(|_| self.look.picked != day);
        let look = Look {
            picked,
            ..self.look
        };
        self.show(look, cx);
    }

    fn pick_hour(&mut self, hour: Option<usize>, cx: &mut Context<Self>) {
        let hour = hour.filter(|_| self.look.hour != hour);
        let look = Look { hour, ..self.look };
        self.show(look, cx);
    }

    fn turn(&mut self, turned: usize, cx: &mut Context<Self>) {
        let look = Look {
            turned,
            ..Look::new(self.look.period)
        };
        self.show(look, cx);
    }

    fn visit(&mut self, day: Date, cx: &mut Context<Self>) {
        let Some(report) = self.statistics.read(cx).report().cloned() else {
            return;
        };
        let period = match self.look.period {
            Period::Week => Period::Week,
            _ => Period::Month,
        };
        let look = Look {
            turned: report.back_to(period, day),
            picked: Some(day),
            ..Look::new(period)
        };
        self.show(look, cx);
    }

    fn toggle(&mut self, tops: Tops, cx: &mut Context<Self>) {
        match self.open.contains(&tops) {
            true => self.open.retain(|open| *open != tops),
            false => self.open.push(tops),
        }
        cx.notify();
    }

    fn reveal_songs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.open.contains(&Tops::Songs) {
            self.open.push(Tops::Songs);
        }
        cx.notify();
        cx.on_next_frame(window, |_, window, cx| {
            cx.on_next_frame(window, |this, window, cx| this.scroll_to_songs(window, cx));
            cx.notify();
        });
    }

    fn scroll_to_songs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(top) = self.songs_top.get() else {
            return;
        };
        let lead = Chrome::top(cx) + cx.theme().metrics.inset;
        self.scrollbar.update(cx, |bar, _| {
            let goal = bar.offset() + top - bar.scroll().bounds().top() - lead;
            bar.aim(
                -goal.clamp(Pixels::ZERO, bar.hidden().max(Pixels::ZERO)),
                window,
            );
        });
    }

    fn catch_up(&self, cx: &mut Context<Self>) {
        if !self.statistics.read(cx).due(cx) {
            return;
        }
        let statistics = self.statistics.clone();
        cx.defer(move |cx| statistics.update(cx, |statistics, cx| statistics.load(cx)));
    }

    fn header(
        &self,
        report: Option<&Report>,
        summary: Option<&Summary>,
        width: Pixels,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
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
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(GAP)
                    .max_w(width)
                    .children(self.turner(report, summary, cx))
                    .child(
                        TabBar::segmented(
                            "statistics-periods",
                            periods,
                            self.look.period,
                            move |period, _, cx| {
                                let period = *period;
                                view.update(cx, |this, cx| this.show(Look::new(period), cx))
                                    .ok();
                            },
                        )
                        .name(t!("statistics-periods"))
                        .max_w(width),
                    ),
            )
    }

    fn turner(
        &self,
        report: Option<&Report>,
        summary: Option<&Summary>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let theme = *cx.theme();
        let Look { period, turned, .. } = self.look;
        if period == Period::All {
            return None;
        }
        let reach = report.map_or(0, |report| report.reach(period));
        let shown = report
            .zip(summary)
            .map(|(report, summary)| range(summary, report.today))
            .unwrap_or_default();
        let step = |id: &'static str, icon: &'static str, tooltip: &'static str| {
            Button::new(id).ghost().small().icon(icon).tooltip(tooltip)
        };
        Some(
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(
                    div()
                        .min_w(theme.text(Text::Label) * RANGE_SLOT)
                        .pr_2()
                        .text_right()
                        .whitespace_nowrap()
                        .text_size(theme.text(Text::Label))
                        .text_color(theme.muted_foreground)
                        .font_features(tabular())
                        .child(Label::new(shown).status("statistics-range")),
                )
                .child(
                    step(
                        "statistics-earlier",
                        "icons/chevron-left.svg",
                        "statistics-earlier",
                    )
                    .disabled(turned >= reach)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.turn(turned.saturating_add(1).min(reach), cx)
                    })),
                )
                .child(
                    step(
                        "statistics-later",
                        "icons/chevron-right.svg",
                        "statistics-later",
                    )
                    .disabled(turned == 0)
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.turn(turned.saturating_sub(1), cx)),
                    ),
                )
                .into_any_element(),
        )
    }

    fn body(
        &mut self,
        report: &Report,
        summary: &Arc<Summary>,
        width: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if !self.bars.as_ref().is_some_and(|bars| bars.fits(summary)) {
            self.bars = Some(Bars::of(summary, report.today));
        }
        let room = Room::of(width);
        let beside = room.fits(Room::Wide);
        let lead = match beside {
            true => width - POSTER - GAP,
            false => width,
        };
        let rankings = Rankings::new(summary, self.order, &self.playback);
        let favourite = match summary.silent() {
            true => overview::quiet(summary, beside, cx),
            false => rankings.favourite(
                match beside {
                    true => POSTER,
                    false => width,
                },
                cx,
            ),
        };
        let top = div()
            .flex()
            .when(!beside, |this| this.flex_col())
            .gap(GAP)
            .child(
                self.total(report, summary, lead, window, cx)
                    .map(|this| match beside {
                        true => this.flex_1().min_w_0().min_h(LEAD),
                        false => this.w_full(),
                    }),
            )
            .children(favourite);
        let heard = !summary.sum.listened.is_zero();
        let tiles = div()
            .flex()
            .flex_col()
            .gap(GAP)
            .child(top)
            .when(heard, |this| {
                this.child(self.facts(summary, room, window, cx))
            })
            .children(self.moments(report, summary, room, window, cx));

        let mut body = vec![tiles.into_any_element()];
        if !summary.silent() {
            body.extend(self.tops(&rankings, report, width, window, cx));
        }
        body
    }

    fn note(&self, cx: &mut Context<Self>) -> AnyElement {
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

        let statistics = self.statistics.read(cx);
        let failed = statistics.failed();
        let report = statistics.report().cloned();
        let summary = statistics.summary().cloned();
        let body = match report.as_deref().zip(summary.as_ref()) {
            Some((report, summary)) if !report.scant() => {
                self.body(report, summary, width, window, cx)
            }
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
                .child(self.header(report.as_deref(), summary.as_deref(), width, cx))
                .children(body)
                .child(footnote(report.as_deref(), cx)),
        )
    }
}

fn footnote(report: Option<&Report>, cx: &Context<StatisticsView>) -> impl IntoElement {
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
        .children(
            estimated.map(|text: SharedString| Label::new(text).spoken("statistics-estimated")),
        )
}
