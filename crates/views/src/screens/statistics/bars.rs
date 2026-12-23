use std::rc::Rc;
use std::sync::Arc;

use gpui::SharedString;
use i18n::{Language, t};
use jiff::civil::Date;
use state::{Bar, Grain, Period, Sum, Summary};
use ui::BarColumn;

use super::words::{dated_day, hour_span, month_label, month_year, spell, weekday_label};

const HOURS_STEP: usize = 6;
const DAYS_STEP: i8 = 5;
const NAMED_MONTHS: usize = 12;

pub(super) struct Bars {
    summary: Arc<Summary>,
    language: Language,
    pub(super) days: Rc<[BarColumn]>,
    pub(super) hours: Rc<[BarColumn]>,
}

impl Bars {
    pub(super) fn of(summary: &Arc<Summary>, today: Date) -> Self {
        let count = summary.bars.len();
        Self {
            summary: summary.clone(),
            language: i18n::language(),
            days: summary
                .bars
                .iter()
                .map(|bar| day(bar, summary.look.period, count, today))
                .collect(),
            hours: summary
                .hours
                .iter()
                .enumerate()
                .map(|(place, sum)| {
                    column(hour_span(place), sum).name(place.to_string(), place % HOURS_STEP == 0)
                })
                .collect(),
        }
    }

    pub(super) fn fits(&self, summary: &Arc<Summary>) -> bool {
        Arc::ptr_eq(&self.summary, summary) && self.language == i18n::language()
    }
}

fn day(bar: &Bar, period: Period, count: usize, today: Date) -> BarColumn {
    let from = bar.from;
    let (when, name, labelled) = match period {
        Period::Week => (dated_day(from, today), weekday_label(from), true),
        Period::Month => (
            dated_day(from, today),
            SharedString::from(from.day().to_string()),
            from.day() == 1 || from.day() % DAYS_STEP == 0,
        ),
        Period::Year | Period::All if count <= NAMED_MONTHS => {
            (month_year(from), month_label(from), true)
        }
        Period::Year | Period::All if from.month() == 1 => (
            month_year(from),
            SharedString::from(from.year().to_string()),
            true,
        ),
        Period::Year | Period::All => (month_year(from), month_label(from), false),
    };
    match bar.ahead {
        true => BarColumn::new(0., when, spell(bar.sum.listened))
            .note(match period.grain() {
                Grain::Day => t!("statistics-day-ahead"),
                Grain::Month => t!("statistics-month-ahead"),
            })
            .shut(true),
        false => column(when, &bar.sum),
    }
    .name(name, labelled)
}

fn column(when: SharedString, sum: &Sum) -> BarColumn {
    let time = spell(sum.listened);
    let plays = t!("count-plays", count = sum.plays);
    let said = t!("statistics-bar", when = &when, time = &time, plays = &plays);
    BarColumn::new(sum.listened.as_secs_f32(), when, time)
        .note(plays)
        .said(said)
}
