//! The stretches of the calendar the statistics add up, in the listener's own time zone.

use std::ops::Range;

use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use jiff::{Span, Timestamp, ZonedDateTime};

/// The fewest months the chart of all time shows, so a young log is not one lone bar.
const LEAST_MONTHS: usize = 6;

/// How far back the statistics look.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Period {
    Week,
    Month,
    Year,
    /// Everything since the log began.
    All,
}

impl Period {
    pub const ALL: [Self; 4] = [Self::Week, Self::Month, Self::Year, Self::All];

    /// What one bar of the period's chart stands for.
    pub fn grain(self) -> Grain {
        match self {
            Self::Week | Self::Month => Grain::Day,
            Self::Year | Self::All => Grain::Month,
        }
    }
}

/// What one bar of a chart adds up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grain {
    Day,
    Month,
}

/// A period as of some moment: its bounds in milliseconds since the Unix epoch, those of the
/// same part of the period before it, and the days or months its chart shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Bounds {
    pub(super) current: Range<i64>,
    /// The period before, up to the point this one has reached, so a week half over is held
    /// against half a week. `None` for all time.
    pub(super) previous: Option<Range<i64>>,
    /// The first day of each bar of the chart.
    pub(super) bars: Vec<Date>,
    grain: Grain,
}

impl Bounds {
    /// The bounds of `period` around `now`, for a log that began at `since`.
    pub(super) fn of(period: Period, now: &ZonedDateTime, since: Date) -> Self {
        let zone = now.time_zone();
        let today = now.date();
        let first = match period {
            Period::Week => back(
                today,
                Span::new().days(i64::from(today.weekday().to_monday_zero_offset())),
            ),
            Period::Month => today.first_of_month(),
            Period::Year => today.first_of_year(),
            Period::All => since.min(today).first_of_month(),
        };
        let (length, before) = match period {
            Period::Week => (Span::new().days(7), Some(Span::new().days(7))),
            Period::Month => (Span::new().months(1), Some(Span::new().months(1))),
            Period::Year => (Span::new().years(1), Some(Span::new().years(1))),
            Period::All => (Span::new(), None),
        };
        let end = match period {
            Period::All => i64::MAX,
            _ => start_of(on(first, length), zone),
        };
        let previous = before
            .map(|span| start_of(back(first, span), zone)..reached(now.datetime(), span, zone));
        let count = match period {
            Period::Week => 7,
            Period::Month => usize::from(today.days_in_month().unsigned_abs()),
            Period::Year => 12,
            Period::All => (months(first, today) + 1).max(LEAST_MONTHS),
        };
        let bars: Vec<Date> = match (period, period.grain()) {
            (Period::All, _) => {
                let last = today.first_of_month();
                (0..count)
                    .rev()
                    .map(|place| back(last, Span::new().months(place as i64)))
                    .collect()
            }
            (_, Grain::Day) => (0..count)
                .map(|place| on(first, Span::new().days(place as i64)))
                .collect(),
            (_, Grain::Month) => (0..count)
                .map(|place| on(first, Span::new().months(place as i64)))
                .collect(),
        };
        let start = match period {
            Period::All => i64::MIN,
            _ => start_of(first, zone),
        };
        Self {
            current: start..end,
            previous,
            bars,
            grain: period.grain(),
        }
    }

    /// The bar that `day` belongs to.
    pub(super) fn bar(&self, day: Date) -> Option<usize> {
        let first = *self.bars.first()?;
        let place = match self.grain {
            Grain::Day => usize::try_from((day - first).get_days()).ok()?,
            Grain::Month => (day >= first).then(|| months(first, day))?,
        };
        (place < self.bars.len()).then_some(place)
    }
}

/// `at`, in milliseconds since the Unix epoch, on the clocks of `zone`.
pub(super) fn local(at: i64, zone: &TimeZone) -> DateTime {
    zone.to_datetime(Timestamp::from_millisecond(at).unwrap_or_default())
}

/// When `day` begins, which is not midnight where the clocks skip it.
fn start_of(day: Date, zone: &TimeZone) -> i64 {
    moment(day.to_datetime(jiff::civil::Time::midnight()), zone)
}

fn moment(at: DateTime, zone: &TimeZone) -> i64 {
    zone.to_timestamp(at)
        .map_or(i64::MAX, |at| at.as_millisecond())
}

/// The moment `span` before `now` by the calendar, or the end of that month when it has no such
/// day, so the 31st is held against the whole of a shorter month.
fn reached(now: DateTime, span: Span, zone: &TimeZone) -> i64 {
    let Ok(then) = now.checked_sub(span) else {
        return i64::MIN;
    };
    let clamped = span.get_days() == 0 && then.day() != now.day();
    match clamped {
        true => start_of(on(then.date().last_of_month(), Span::new().days(1)), zone),
        false => moment(then, zone),
    }
}

fn back(day: Date, span: Span) -> Date {
    day.checked_sub(span).unwrap_or(Date::MIN)
}

fn on(day: Date, span: Span) -> Date {
    day.checked_add(span).unwrap_or(Date::MAX)
}

/// How many months after the month of `first` the month of `day` comes.
fn months(first: Date, day: Date) -> usize {
    let count = |day: Date| i32::from(day.year()) * 12 + i32::from(day.month());
    usize::try_from(count(day) - count(first)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    const HOUR: i64 = 3_600_000;

    fn warsaw() -> TimeZone {
        TimeZone::get("Europe/Warsaw").unwrap()
    }

    fn at(day: Date, hour: i8) -> ZonedDateTime {
        day.at(hour, 0, 0, 0).to_zoned_datetime(warsaw()).unwrap()
    }

    fn ms(day: Date, hour: i8) -> i64 {
        at(day, hour).timestamp().as_millisecond()
    }

    fn bounds(period: Period, now: &ZonedDateTime) -> Bounds {
        Bounds::of(period, now, date(2020, 1, 1))
    }

    #[test]
    fn a_week_starts_on_monday() {
        // the 27th of December 2026 is a Sunday
        for day in [date(2026, 12, 21), date(2026, 12, 23), date(2026, 12, 27)] {
            let week = bounds(Period::Week, &at(day, 12));
            assert_eq!(
                week.current,
                ms(date(2026, 12, 21), 0)..ms(date(2026, 12, 28), 0)
            );
            assert_eq!(week.bars.len(), 7);
            assert_eq!(week.bar(day), Some((day.day() - 21) as usize));
            assert_eq!(week.bar(date(2026, 12, 20)), None);
            assert_eq!(week.bar(date(2026, 12, 28)), None);
        }
    }

    #[test]
    fn the_period_before_goes_as_far_as_this_one() {
        let now = at(date(2026, 12, 23), 15);
        assert_eq!(
            bounds(Period::Week, &now).previous,
            Some(ms(date(2026, 12, 14), 0)..ms(date(2026, 12, 16), 15))
        );
        assert_eq!(
            bounds(Period::Month, &now).previous,
            Some(ms(date(2026, 11, 1), 0)..ms(date(2026, 11, 23), 15))
        );
        assert_eq!(
            bounds(Period::Year, &now).previous,
            Some(ms(date(2025, 1, 1), 0)..ms(date(2025, 12, 23), 15))
        );
        assert_eq!(bounds(Period::All, &now).previous, None);
        // February has no 31st, so the whole of it counts
        assert_eq!(
            bounds(Period::Month, &at(date(2026, 3, 31), 9)).previous,
            Some(ms(date(2026, 2, 1), 0)..ms(date(2026, 3, 1), 0))
        );
    }

    #[test]
    fn the_clocks_changing_moves_no_midnight() {
        // in Warsaw the 29th of March 2026 lasts 23 hours and the 25th of October 25
        let spring = bounds(Period::Week, &at(date(2026, 3, 29), 12)).current;
        assert_eq!(spring.end - spring.start, (7 * 24 - 1) * HOUR);
        let autumn = bounds(Period::Week, &at(date(2026, 10, 25), 12)).current;
        assert_eq!(autumn.end - autumn.start, (7 * 24 + 1) * HOUR);

        let zone = warsaw();
        let late = ms(date(2026, 10, 25), 23);
        assert_eq!(local(late, &zone).date(), date(2026, 10, 25));
        assert_eq!(local(late, &zone).hour(), 23);
        assert_eq!(local(late + HOUR, &zone).date(), date(2026, 10, 26));
    }

    #[test]
    fn years_and_all_time_go_by_month() {
        let now = at(date(2026, 12, 23), 15);
        let year = bounds(Period::Year, &now);
        assert_eq!(year.bars.len(), 12);
        assert_eq!(year.bar(date(2026, 3, 31)), Some(2));
        assert_eq!(year.bar(date(2025, 12, 31)), None);

        let all = Bounds::of(Period::All, &now, date(2025, 11, 30));
        assert_eq!(all.bars.first(), Some(&date(2025, 11, 1)));
        assert_eq!(all.bars.len(), 14);
        assert_eq!(all.bar(date(2026, 12, 1)), Some(13));

        let young = Bounds::of(Period::All, &now, date(2026, 12, 20));
        assert_eq!(young.bars.first(), Some(&date(2026, 7, 1)));
        assert_eq!(young.bar(date(2026, 12, 20)), Some(LEAST_MONTHS - 1));
    }

    #[test]
    fn a_month_has_a_bar_for_each_day() {
        assert_eq!(
            bounds(Period::Month, &at(date(2028, 2, 10), 1)).bars.len(),
            29
        );
        let month = bounds(Period::Month, &at(date(2026, 12, 23), 15));
        assert_eq!(month.bar(date(2026, 12, 31)), Some(30));
    }
}
