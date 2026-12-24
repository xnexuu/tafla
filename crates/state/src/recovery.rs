use std::time::{Duration, Instant};

pub(crate) const SETTLE: Duration = Duration::from_millis(350);
pub(crate) const SILENCE: Duration = Duration::from_secs(45);

const AGAIN_AFTER: Duration = Duration::from_secs(5);
const RESTART_AFTER: Duration = Duration::from_secs(30);
const NEXT_AFTER: Duration = Duration::from_secs(10);
const LATER_NEXT_AFTER: Duration = Duration::from_secs(30);
const SONGS: u8 = 3;
const PAUSES: [Duration; 6] = [
    Duration::from_secs(60),
    Duration::from_secs(120),
    Duration::from_secs(240),
    Duration::from_secs(480),
    Duration::from_secs(600),
    Duration::from_secs(600),
];
const PROVEN: Duration = Duration::from_secs(45);
const SPELL: Duration = Duration::from_secs(600);

#[derive(Default)]
pub(crate) struct Gather {
    last: Option<Instant>,
}

impl Gather {
    pub(crate) fn wait(&mut self, now: Instant) -> Duration {
        let quick = self
            .last
            .replace(now)
            .is_some_and(|last| now.saturating_duration_since(last) < SETTLE);
        match quick {
            true => SETTLE,
            false => Duration::ZERO,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Again,
    Restart,
    Next,
    GiveUp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Plan {
    pub(crate) step: Step,
    pub(crate) wait: Duration,
}

#[derive(Default)]
pub(crate) struct Recovery {
    tries: u8,
    songs: u8,
    pauses: usize,
    restarted: Option<Instant>,
    told: Option<Instant>,
    playing: Option<Instant>,
}

impl Recovery {
    pub(crate) fn stalled(&mut self, now: Instant, room: bool, online: bool) -> Plan {
        self.playing = None;
        let plan = |step, wait| Plan { step, wait };
        let first = self.songs == 0;
        let tried = self.tries;
        self.tries = self.tries.saturating_add(1);
        if online && self.pauses == 0 {
            match (first, tried) {
                (true, 0) => return plan(Step::Again, AGAIN_AFTER),
                (true, 1) if self.restarted.is_none() => {
                    self.restarted = Some(now);
                    return plan(Step::Restart, RESTART_AFTER);
                }
                (true, _) if room => return plan(Step::Next, NEXT_AFTER),
                (false, _) if room && self.songs + 1 < SONGS => {
                    return plan(Step::Next, LATER_NEXT_AFTER);
                }
                _ => {}
            }
        }
        match PAUSES.get(self.pauses) {
            Some(wait) => {
                self.pauses += 1;
                plan(Step::Again, *wait)
            }
            None => plan(Step::GiveUp, Duration::ZERO),
        }
    }

    pub(crate) fn passed_over(&mut self) {
        self.songs = self.songs.saturating_add(1);
        self.tries = 0;
    }

    pub(crate) fn tell(&mut self, now: Instant) -> bool {
        let first = self.told.is_none();
        self.told.get_or_insert(now);
        first
    }

    pub(crate) fn playing(&mut self, now: Instant) {
        self.playing.get_or_insert(now);
    }

    pub(crate) fn paused(&mut self) {
        self.playing = None;
    }

    pub(crate) fn moving(&mut self, now: Instant) {
        if self
            .playing
            .is_some_and(|since| now.saturating_duration_since(since) >= PROVEN)
        {
            *self = Self {
                playing: self.playing,
                ..Self::default()
            };
        }
    }

    pub(crate) fn ended(&mut self) {
        if self.playing.is_some() {
            *self = Self::default();
        }
    }

    pub(crate) fn taken_over(&mut self, now: Instant) {
        let recent = |at: &Instant| now.saturating_duration_since(*at) < SPELL;
        *self = Self {
            restarted: self.restarted.filter(recent),
            told: self.told.filter(recent),
            playing: self.playing,
            ..Self::default()
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps(recovery: &mut Recovery, now: &mut Instant, count: usize) -> Vec<(Step, u64)> {
        (0..count)
            .map(|_| {
                let plan = recovery.stalled(*now, true, true);
                *now += plan.wait + Duration::from_secs(10);
                if plan.step == Step::Next {
                    recovery.passed_over();
                }
                (plan.step, plan.wait.as_secs())
            })
            .collect()
    }

    #[test]
    fn a_stuck_song_is_asked_again_then_restarted_then_left() {
        let mut recovery = Recovery::default();
        let mut now = Instant::now();
        assert_eq!(
            steps(&mut recovery, &mut now, 12),
            [
                (Step::Again, 5),
                (Step::Restart, 30),
                (Step::Next, 10),
                (Step::Next, 30),
                (Step::Again, 60),
                (Step::Again, 120),
                (Step::Again, 240),
                (Step::Again, 480),
                (Step::Again, 600),
                (Step::Again, 600),
                (Step::GiveUp, 0),
                (Step::GiveUp, 0),
            ]
        );
    }

    #[test]
    fn the_first_seconds_of_a_song_are_no_success() {
        let mut recovery = Recovery::default();
        let mut now = Instant::now();
        let mut moves = 0;
        for _ in 0..10 {
            recovery.playing(now);
            now += Duration::from_secs(25);
            recovery.moving(now);
            moves += usize::from(steps(&mut recovery, &mut now, 1)[0].0 == Step::Next);
        }
        assert_eq!(moves, 2);
    }

    #[test]
    fn a_song_that_keeps_playing_resets_everything() {
        for ends in [false, true] {
            let mut recovery = Recovery::default();
            let mut now = Instant::now();
            assert!(recovery.tell(now));
            steps(&mut recovery, &mut now, 5);
            assert!(!recovery.tell(now));
            recovery.playing(now);
            match ends {
                true => recovery.ended(),
                false => {
                    now += PROVEN;
                    recovery.moving(now);
                }
            }
            assert!(recovery.tell(now));
            let plan = steps(&mut recovery, &mut now, 2);
            assert_eq!(plan, [(Step::Again, 5), (Step::Restart, 30)]);
        }
    }

    #[test]
    fn nothing_is_skipped_offline_or_with_nowhere_to_go() {
        for (room, online, skips) in [(true, false, false), (false, true, false)] {
            let mut recovery = Recovery::default();
            let now = Instant::now();
            let seen: Vec<_> = (0..6)
                .map(|_| recovery.stalled(now, room, online).step)
                .collect();
            assert_eq!(seen.contains(&Step::Next), skips);
            assert_eq!(seen.contains(&Step::Restart), online);
        }
    }

    #[test]
    fn a_choice_starts_over_but_does_not_restart_the_player_again_at_once() {
        let mut recovery = Recovery::default();
        let mut now = Instant::now();
        recovery.tell(now);
        steps(&mut recovery, &mut now, 2);
        recovery.taken_over(now);
        assert!(!recovery.tell(now));
        assert_eq!(
            steps(&mut recovery, &mut now, 2),
            [(Step::Again, 5), (Step::Next, 10)]
        );
        now += SPELL;
        recovery.taken_over(now);
        assert!(recovery.tell(now));
        assert_eq!(
            steps(&mut recovery, &mut now, 2),
            [(Step::Again, 5), (Step::Restart, 30)]
        );
    }

    #[test]
    fn only_actions_after_the_first_are_gathered() {
        let mut gather = Gather::default();
        let begun = Instant::now();
        let at = |ms| begun + Duration::from_millis(ms);
        assert_eq!(gather.wait(at(0)), Duration::ZERO);
        assert_eq!(gather.wait(at(200)), SETTLE);
        assert_eq!(gather.wait(at(500)), SETTLE);
        assert_eq!(gather.wait(at(900)), Duration::ZERO);
    }
}
