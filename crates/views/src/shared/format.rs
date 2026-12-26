use gpui::SharedString;
use i18n::t;

use crate::shared::hero::release_date_label;

const DAY: i64 = 24 * 60 * 60;

/// A day spelled out the way release dates are, from a Unix time. No time gives no text.
pub(crate) fn stamp(seconds: Option<i64>) -> SharedString {
    seconds
        .and_then(|seconds| day_of(seconds, jiff::tz::TimeZone::system()))
        .and_then(release_day)
        .map(release_date_label)
        .unwrap_or_default()
}

/// How long ago a Unix time was, in minutes up to an hour, then by day and clock time.
pub(crate) fn relative_stamp(seconds: Option<i64>) -> SharedString {
    let Some(stamp) = seconds.and_then(|seconds| jiff::Timestamp::new(seconds, 0).ok()) else {
        return SharedString::default();
    };
    let zone = jiff::tz::TimeZone::system();
    let now = jiff::Timestamp::now();
    let played = stamp.to_zoned_datetime(zone.clone());
    let today = now.to_zoned_datetime(zone).date();
    let minutes = (now.as_second() - stamp.as_second()) / 60;
    let time = played.strftime("%H:%M").to_string();

    match (minutes, played.date()) {
        (..=0, _) => t!("date-just-now"),
        (1, _) => t!("date-minute-ago"),
        (..=59, _) => t!("date-minutes-ago", count = minutes),
        (_, day) if day == today => t!("date-today", time = &time),
        (_, day) if today.yesterday().is_ok_and(|past| past == day) => {
            t!("date-yesterday", time = &time)
        }
        _ => {
            let date = release_day(played.date()).map_or_else(
                || played.strftime("%Y-%m-%d").to_string().into(),
                release_date_label,
            );
            t!("date-time", date = &date, time = &time)
        }
    }
}

/// A fraction as a whole percentage, in the words of the active language.
pub(crate) fn percent(fraction: f32) -> SharedString {
    t!("unit-percent", value = (fraction * 100.).round() as i64)
}

/// A count with its thousands grouped by the locale's separator.
pub(crate) fn count(value: u64) -> SharedString {
    let group = t!("number-group");
    let digits = value.to_string();
    let first = match digits.len() % 3 {
        0 => 3,
        remainder => remainder,
    };
    let mut grouped = digits[..first].to_owned();
    for chunk in digits.as_bytes()[first..].chunks(3) {
        grouped.push_str(&group);
        grouped.push_str(std::str::from_utf8(chunk).unwrap_or_default());
    }
    SharedString::from(grouped)
}

fn day_of(seconds: i64, zone: jiff::tz::TimeZone) -> Option<jiff::civil::Date> {
    let zone = match seconds % DAY {
        0 => jiff::tz::TimeZone::UTC,
        _ => zone,
    };
    let stamp = jiff::Timestamp::new(seconds, 0).ok()?;
    Some(stamp.to_zoned_datetime(zone).date())
}

/// A calendar day as the release date it spells.
fn release_day(date: jiff::civil::Date) -> Option<music::ReleaseDate> {
    music::ReleaseDate::from_parts(date.year().into(), date.month().into(), date.day().into())
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;
    use jiff::tz::{TimeZone, offset};

    use super::{DAY, count, day_of};

    #[test]
    fn a_moment_names_the_local_day_and_a_bare_date_its_own() {
        let midnight = 20_454 * DAY;
        let day = |seconds, hours| day_of(seconds, TimeZone::fixed(offset(hours))).unwrap();
        assert_eq!(day(midnight - 45 * 60, 1), date(2026, 1, 1));
        assert_eq!(day(midnight + 45 * 60, -5), date(2025, 12, 31));
        assert_eq!(day(midnight, -5), date(2026, 1, 1));
        assert_eq!(day(midnight, 1), date(2026, 1, 1));
    }

    #[test]
    fn groups_count() {
        assert_eq!(count(999), "999");
        assert_eq!(count(1_234), "1,234");
        assert_eq!(count(12_345_678), "12,345,678");
    }
}
