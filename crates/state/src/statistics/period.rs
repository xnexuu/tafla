use std::ops::Range;

use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use jiff::{Span, Timestamp, ZonedDateTime};

const LEAST_MONTHS: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Period {
    Week,
    Month,
    Year,
    All,
}

impl Period {
    pub const ALL: [Self; 4] = [Self::Week, Self::Month, Self::Year, Self::All];

    pub fn grain(self) -> Grain {
        match self {
            Self::Week | Self::Month => Grain::Day,
            Self::Year | Self::All => Grain::Month,
        }
    }

    fn first(self, today: Date) -> Date {
        match self {
            Self::Week => back(
                today,
                Span::new().days(i64::from(today.weekday().to_monday_zero_offset())),
            ),
            Self::Month | Self::All => today.first_of_month(),
            Self::Year => today.first_of_year(),
        }
    }

    fn length(self, times: usize) -> Option<Span> {
        let times = i64::try_from(times).ok()?;
        match self {
            Self::Week => Span::new().try_days(times.checked_mul(7)?).ok(),
            Self::Month => Span::new().try_months(times).ok(),
            Self::Year => Span::new().try_years(times).ok(),
            Self::All => None,
        }
    }

    pub(super) fn back_to(self, day: Date, today: Date) -> usize {
        let (then, now) = (self.first(day), self.first(today));
        if then >= now {
            return 0;
        }
        match self {
            Self::Week => usize::try_from((now - then).get_days() / 7).unwrap_or_default(),
            Self::Month => months(then, now),
            Self::Year => usize::try_from(now.year() - then.year()).unwrap_or_default(),
            Self::All => 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grain {
    Day,
    Month,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Bounds {
    pub(super) current: Range<i64>,
    pub(super) previous: Option<Range<i64>>,
    pub(super) bars: Vec<Date>,
    grain: Grain,
}

impl Bounds {
    pub(super) fn of(period: Period, turned: usize, now: &ZonedDateTime, since: Date) -> Self {
        let zone = now.time_zone();
        let today = now.date();
        let grain = period.grain();
        let Some(length) = period.length(1) else {
            let last = today.first_of_month();
            let count = (months(since.min(today).first_of_month(), today) + 1).max(LEAST_MONTHS);
            return Self {
                current: i64::MIN..i64::MAX,
                previous: None,
                bars: (0..count)
                    .rev()
                    .map(|place| back(last, Span::new().months(place as i64)))
                    .collect(),
                grain,
            };
        };
        let first = match period.length(turned) {
            Some(distance) => back(period.first(today), distance),
            None => period.first(today),
        };
        let start = start_of(first, zone);
        let before = start_of(back(first, length), zone);
        let previous = match turned {
            0 => before..reached(now.datetime(), length, zone),
            _ => before..start,
        };
        let count = match period {
            Period::Week => 7,
            Period::Month => usize::from(first.days_in_month().unsigned_abs()),
            Period::Year | Period::All => 12,
        };
        let bars = (0..count as i64)
            .map(|place| match grain {
                Grain::Day => on(first, Span::new().days(place)),
                Grain::Month => on(first, Span::new().months(place)),
            })
            .collect();
        Self {
            current: start..start_of(on(first, length), zone),
            previous: Some(previous),
            bars,
            grain,
        }
    }

    pub(super) fn known_from(&self, picked: Option<Date>, zone: &TimeZone) -> Option<i64> {
        match (&self.previous, picked) {
            (Some(previous), _) => Some(previous.start),
            (None, Some(month)) => Some(start_of(back(month, Span::new().months(1)), zone)),
            (None, None) => None,
        }
    }

    pub(super) fn bar(&self, day: Date) -> Option<usize> {
        let first = *self.bars.first()?;
        let place = match self.grain {
            Grain::Day => usize::try_from((day - first).get_days()).ok()?,
            Grain::Month => (day >= first).then(|| months(first, day))?,
        };
        (place < self.bars.len()).then_some(place)
    }
}

pub(super) fn local(at: i64, zone: &TimeZone) -> DateTime {
    zone.to_datetime(Timestamp::from_millisecond(at).unwrap_or_default())
}

fn start_of(day: Date, zone: &TimeZone) -> i64 {
    moment(day.to_datetime(jiff::civil::Time::midnight()), zone)
}

fn moment(at: DateTime, zone: &TimeZone) -> i64 {
    zone.to_timestamp(at)
        .map_or(i64::MAX, |at| at.as_millisecond())
}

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
        Bounds::of(period, 0, now, date(2020, 1, 1))
    }

    #[test]
    fn a_week_starts_on_monday() {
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
        assert_eq!(
            bounds(Period::Month, &at(date(2026, 3, 31), 9)).previous,
            Some(ms(date(2026, 2, 1), 0)..ms(date(2026, 3, 1), 0))
        );
    }

    #[test]
    fn the_clocks_changing_moves_no_midnight() {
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

        let all = Bounds::of(Period::All, 0, &now, date(2025, 11, 30));
        assert_eq!(all.bars.first(), Some(&date(2025, 11, 1)));
        assert_eq!(all.bars.len(), 14);
        assert_eq!(all.bar(date(2026, 12, 1)), Some(13));

        let young = Bounds::of(Period::All, 0, &now, date(2026, 12, 20));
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

    #[test]
    fn an_earlier_period_is_whole_and_so_is_the_one_before_it() {
        let now = at(date(2026, 12, 23), 15);
        let earlier = |period, turned| Bounds::of(period, turned, &now, date(2020, 1, 1));

        let week = earlier(Period::Week, 1);
        assert_eq!(
            week.current,
            ms(date(2026, 12, 14), 0)..ms(date(2026, 12, 21), 0)
        );
        assert_eq!(
            week.previous,
            Some(ms(date(2026, 12, 7), 0)..ms(date(2026, 12, 14), 0))
        );
        assert_eq!(week.bars.first(), Some(&date(2026, 12, 14)));

        let february = earlier(Period::Month, 10);
        assert_eq!(february.bars.len(), 28);
        assert_eq!(
            february.previous,
            Some(ms(date(2026, 1, 1), 0)..ms(date(2026, 2, 1), 0))
        );

        let spring = earlier(Period::Week, 39);
        assert_eq!(spring.bars.first(), Some(&date(2026, 3, 23)));
        assert_eq!(
            spring.current.end - spring.current.start,
            (7 * 24 - 1) * HOUR
        );

        let year = earlier(Period::Year, 1);
        assert_eq!(year.bar(date(2025, 12, 31)), Some(11));
        assert_eq!(year.bar(date(2026, 1, 1)), None);
    }

    #[test]
    fn a_day_knows_how_many_periods_back_it_lies() {
        let today = date(2026, 12, 23);
        let back = |period: Period, day| period.back_to(day, today);
        assert_eq!(back(Period::Week, date(2026, 12, 21)), 0);
        assert_eq!(back(Period::Week, date(2026, 12, 20)), 1);
        assert_eq!(back(Period::Week, date(2025, 12, 28)), 52);
        assert_eq!(back(Period::Month, date(2025, 11, 30)), 13);
        assert_eq!(back(Period::Year, date(2024, 12, 31)), 2);
        assert_eq!(back(Period::All, date(2020, 1, 1)), 0);
        assert_eq!(back(Period::Week, date(2027, 1, 30)), 0);
    }
}
