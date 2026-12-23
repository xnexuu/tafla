use std::time::Duration;

use gpui::SharedString;
use i18n::t;
use jiff::civil::Date;
use music::ReleaseDate;
use state::{Grain, Period, Summary};

use crate::shared::hero::release_date_label;

pub(super) fn period_label(period: Period) -> SharedString {
    match period {
        Period::Week => t!("statistics-period-week"),
        Period::Month => t!("statistics-period-month"),
        Period::Year => t!("statistics-period-year"),
        Period::All => t!("statistics-period-all"),
    }
}

pub(super) fn listened_label(summary: &Summary, today: Date) -> SharedString {
    if summary.look.picked.is_some() {
        return t!("statistics-listened");
    }
    if summary.look.turned > 0 {
        return t!(
            "statistics-listened-range",
            range = range(summary, today).to_string()
        );
    }
    match summary.look.period {
        Period::Week => t!("statistics-listened-week"),
        Period::Month => t!("statistics-listened-month"),
        Period::Year => t!("statistics-listened-year"),
        Period::All => t!("statistics-listened-all"),
    }
}

pub(super) fn change(summary: &Summary) -> Option<SharedString> {
    let period = tag(summary.look.period);
    let (now, before) = (summary.whole.listened, summary.before?);
    let time = spell(now.abs_diff(before));
    let same = minutes(now.abs_diff(before)) == 0;
    Some(match (summary.look.turned, now > before) {
        (0, _) if same => t!("statistics-same", period = period),
        (0, true) => t!("statistics-more", time = &time, period = period),
        (0, false) => t!("statistics-less", time = &time, period = period),
        _ if same => t!("statistics-same-before", period = period),
        (_, true) => t!("statistics-more-before", time = &time, period = period),
        (_, false) => t!("statistics-less-before", time = &time, period = period),
    })
}

pub(super) fn share(summary: &Summary) -> SharedString {
    let percent = percent(summary.sum.listened, summary.whole.listened);
    t!(
        "statistics-share",
        percent = percent,
        period = tag(summary.look.period)
    )
}

fn tag(period: Period) -> &'static str {
    match period {
        Period::Week => "week",
        Period::Month => "month",
        Period::Year => "year",
        Period::All => "all",
    }
}

fn percent(part: Duration, whole: Duration) -> String {
    if part.is_zero() || whole.is_zero() {
        return "0".to_owned();
    }
    match (part.as_secs_f64() / whole.as_secs_f64() * 100.).round() as u64 {
        0 => "<1".to_owned(),
        percent => percent.to_string(),
    }
}

pub(super) fn picked(day: Date, grain: Grain, today: Date) -> SharedString {
    match grain {
        Grain::Day => dated_day(day, today),
        Grain::Month => month_year(day),
    }
}

pub(super) fn dated_day(day: Date, today: Date) -> SharedString {
    let named = t!(
        "statistics-day",
        weekday = weekday_label(day).to_string(),
        month = month_label(day).to_string(),
        day = day.day().to_string()
    );
    match day.year() == today.year() {
        true => named,
        false => within_year(&named, day),
    }
}

pub(super) fn range(summary: &Summary, today: Date) -> SharedString {
    let (Some(first), Some(last)) = (summary.bars.first(), summary.bars.last()) else {
        return SharedString::default();
    };
    span(summary.look.period, first.from, last.from, today)
}

fn span(period: Period, first: Date, last: Date, today: Date) -> SharedString {
    let days = |first: Date, last: Date| {
        let (from, to) = (first.day().to_string(), last.day().to_string());
        let (month, other) = (month_label(first), month_label(last));
        match first.month() == last.month() {
            true => t!(
                "statistics-range-month",
                month = &month,
                from = from,
                to = to
            ),
            false => t!(
                "statistics-range-months",
                first = &month,
                from = from,
                last = &other,
                to = to
            ),
        }
    };
    match period {
        Period::Week if first.year() != last.year() => t!(
            "statistics-range-full",
            from = day_label(first).to_string(),
            to = day_label(last).to_string()
        ),
        Period::Week if first.year() != today.year() => within_year(&days(first, last), first),
        Period::Week => days(first, last),
        Period::Month => month_year(first),
        Period::Year => SharedString::from(first.year().to_string()),
        Period::All => t!("statistics-period-all"),
    }
}

fn within_year(named: &SharedString, day: Date) -> SharedString {
    t!(
        "statistics-with-year",
        when = named,
        year = day.year().to_string()
    )
}

pub(super) fn day_label(day: Date) -> SharedString {
    dated(ReleaseDate::from_parts(
        day.year().into(),
        day.month().into(),
        day.day().into(),
    ))
}

pub(super) fn month_year(day: Date) -> SharedString {
    dated(ReleaseDate::from_parts(
        day.year().into(),
        day.month().into(),
        0,
    ))
}

fn dated(date: Option<ReleaseDate>) -> SharedString {
    date.map(release_date_label).unwrap_or_default()
}

pub(super) fn weekday_label(day: Date) -> SharedString {
    t!("weekday-short", day = day.weekday().to_monday_one_offset())
}

pub(super) fn month_label(day: Date) -> SharedString {
    i18n::lookup(&format!("month-{}", day.month()), None)
}

pub(super) fn hour_span(hour: usize) -> SharedString {
    SharedString::from(format!("{hour}:00–{}:00", (hour + 1) % 24))
}

pub(super) fn spell(time: Duration) -> SharedString {
    let total = minutes(time);
    match total / 60 {
        0 => t!("statistics-minutes", minutes = total),
        hours => t!("statistics-hours", hours = hours, minutes = total % 60),
    }
}

fn minutes(time: Duration) -> u64 {
    (time.as_secs() + 30) / 60
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn a_time_rounds_to_the_nearest_minute() {
        assert_eq!(minutes(Duration::from_secs(29)), 0);
        assert_eq!(minutes(Duration::from_secs(30)), 1);
        assert_eq!(minutes(Duration::from_secs(2 * 3600 - 20)), 120);
    }

    #[test]
    fn the_last_hour_ends_at_midnight() {
        assert_eq!(hour_span(9), "9:00–10:00");
        assert_eq!(hour_span(23), "23:00–0:00");
    }

    #[test]
    fn a_share_that_is_there_never_reads_as_nothing() {
        let secs = Duration::from_secs;
        assert_eq!(percent(secs(0), secs(10)), "0");
        assert_eq!(percent(secs(1), secs(1_000)), "<1");
        assert_eq!(percent(secs(1), secs(3)), "33");
        assert_eq!(percent(secs(0), secs(0)), "0");
    }

    #[test]
    fn a_week_names_its_months_and_years_only_where_they_differ() {
        let today = date(2026, 12, 23);
        let week = |first: Date| {
            let last = first.checked_add(jiff::Span::new().days(6)).unwrap();
            span(Period::Week, first, last, today).to_string()
        };
        assert_eq!(week(date(2026, 12, 14)), "Dec 14–20");
        assert_eq!(week(date(2026, 11, 30)), "Nov 30 – Dec 6");
        assert_eq!(week(date(2025, 12, 1)), "Dec 1–7, 2025");
        assert_eq!(week(date(2025, 12, 29)), "Dec 29, 2025 – Jan 4, 2026");
        assert_eq!(
            span(Period::Month, date(2026, 11, 1), date(2026, 11, 30), today),
            "Nov 2026"
        );
        assert_eq!(
            span(Period::Year, date(2025, 1, 1), date(2025, 12, 1), today),
            "2025"
        );
    }
}
