use jiff::Span;
use jiff::civil::Date;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Streak {
    pub current: usize,
    pub longest: usize,
}

impl Streak {
    pub(super) fn of(days: impl Iterator<Item = Date>, today: Date) -> Self {
        let mut longest = 0;
        let mut run = 0;
        let mut last: Option<Date> = None;
        for day in days {
            if last.is_some_and(|last| day <= last) {
                continue;
            }
            run = match last.and_then(following) == Some(day) {
                true => run + 1,
                false => 1,
            };
            longest = longest.max(run);
            last = Some(day);
        }
        let going = last.is_some_and(|last| last >= today || following(last) == Some(today));
        Self {
            current: match going {
                true => run,
                false => 0,
            },
            longest,
        }
    }
}

fn following(day: Date) -> Option<Date> {
    day.checked_add(Span::new().days(1)).ok()
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    fn streak(days: &[i8]) -> Streak {
        let today = date(2026, 12, 23);
        Streak::of(days.iter().map(|&day| date(2026, 12, day)), today)
    }

    #[test]
    fn a_streak_waits_for_today_until_the_day_is_over() {
        let counted = |days| {
            let streak = streak(days);
            (streak.current, streak.longest)
        };
        assert_eq!(counted(&[]), (0, 0));
        assert_eq!(counted(&[21, 22, 22, 23]), (3, 3));
        assert_eq!(counted(&[21, 22]), (2, 2));
        assert_eq!(counted(&[20, 21]), (0, 2));
        assert_eq!(counted(&[1, 2, 3, 4, 4, 9, 23]), (1, 4));
    }

    #[test]
    fn a_streak_runs_over_a_change_of_month() {
        let days = [date(2026, 11, 29), date(2026, 11, 30), date(2026, 12, 1)];
        let streak = Streak::of(days.into_iter(), date(2026, 12, 1));
        assert_eq!(streak.current, 3);
    }
}
