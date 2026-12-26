use std::time::{Duration, Instant};

use music::TrackId;

pub(crate) const SETTLE: Duration = Duration::from_millis(350);
pub(crate) const SILENCE: Duration = Duration::from_secs(45);

const AGAIN_AFTER: Duration = Duration::from_secs(5);
const RESTART_AFTER: Duration = Duration::from_secs(30);
const NEXT_AFTER: Duration = Duration::from_secs(10);
const LATER_NEXT_AFTER: Duration = Duration::from_secs(30);
const SONGS: u8 = 3;
const OUTAGE: u8 = 2;
const PAUSES: [Duration; 6] = [
    Duration::from_secs(60),
    Duration::from_secs(120),
    Duration::from_secs(240),
    Duration::from_secs(480),
    Duration::from_secs(600),
    Duration::from_secs(600),
];
pub(crate) const PROVEN: Duration = Duration::from_secs(45);
const SPELL: Duration = Duration::from_secs(600);
pub(crate) const NETWORK_AGAIN: Duration = Duration::from_secs(60);
const NETWORK_PATIENCE: Duration = Duration::from_secs(30 * 60);
const NETWORK_MISSES: u8 = 3;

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
pub(crate) enum Verdict {
    Wait { first: bool },
    Pause,
    Blame,
}

#[derive(Default)]
pub(crate) struct NetworkWait {
    since: Option<Instant>,
    misses: u8,
}

impl NetworkWait {
    pub(crate) fn begun(now: Instant) -> Self {
        Self {
            since: Some(now),
            misses: 0,
        }
    }

    pub(crate) fn failed(&mut self, lost: bool, now: Instant) -> Verdict {
        if !lost {
            self.misses = self.misses.saturating_add(1);
        }
        if self.misses > NETWORK_MISSES {
            return Verdict::Blame;
        }
        let first = self.since.is_none();
        let since = *self.since.get_or_insert(now);
        match now.saturating_duration_since(since) < NETWORK_PATIENCE {
            true => Verdict::Wait { first },
            false => Verdict::Pause,
        }
    }

    pub(crate) fn lasted(&self, now: Instant) -> Duration {
        self.since
            .map_or(Duration::ZERO, |since| now.saturating_duration_since(since))
    }

    pub(crate) fn misses(&self) -> u8 {
        self.misses
    }

    pub(crate) fn waited(&self) -> bool {
        self.since.is_some()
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Notice {
    Song,
    Outage,
    Over,
}

impl Notice {
    pub(crate) fn toast(self) -> &'static str {
        match self {
            Self::Song => "toast-song-stuck",
            Self::Outage => "toast-songs-stuck",
            Self::Over => "toast-songs-still-stuck",
        }
    }
}

#[derive(Default)]
pub(crate) struct Recovery {
    tries: u8,
    songs: u8,
    pauses: usize,
    passed: Option<Instant>,
    restarted: Option<Instant>,
    told: Option<Instant>,
    warned: Option<Instant>,
    playing: Option<Instant>,
    stuck: Option<(TrackId, Instant)>,
    row: u8,
    unplugged: bool,
}

impl Recovery {
    pub(crate) fn stalled(&mut self, now: Instant, room: bool, online: bool) -> Plan {
        self.playing = None;
        self.unplugged = !online;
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

    pub(crate) fn plugged_in(&mut self) -> bool {
        std::mem::take(&mut self.unplugged)
    }

    pub(crate) fn passed_over(&mut self, now: Instant) {
        self.songs = self.songs.saturating_add(1);
        self.passed = Some(now);
        self.tries = 0;
    }

    pub(crate) fn tell(
        &mut self,
        song: Option<&TrackId>,
        step: Step,
        online: bool,
        now: Instant,
    ) -> Option<Notice> {
        if let Some(song) = song {
            let before = self
                .stuck
                .replace((song.clone(), now))
                .filter(|(_, at)| recent(at, now));
            self.row = match before {
                Some((before, _)) if before == *song => self.row.max(1),
                Some(_) => self.row.saturating_add(1),
                None => 1,
            };
        }
        if step == Step::GiveUp {
            return Some(Notice::Over);
        }
        if online && self.row >= OUTAGE {
            self.told.get_or_insert(now);
            let first = self.warned.is_none();
            self.warned.get_or_insert(now);
            return first.then_some(Notice::Outage);
        }
        let first = self.told.is_none();
        self.told.get_or_insert(now);
        first.then_some(Notice::Song)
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
                songs: match self.passed.is_some_and(|at| recent(&at, now)) {
                    true => self.songs,
                    false => 0,
                },
                passed: self.passed,
                ..self.remembered(now)
            };
        }
    }

    pub(crate) fn ended(&mut self) {
        if self.playing.is_some() {
            *self = Self::default();
        }
    }

    pub(crate) fn taken_over(&mut self, now: Instant) {
        *self = self.remembered(now);
    }

    fn remembered(&mut self, now: Instant) -> Self {
        let lately = |at: &Instant| recent(at, now);
        Self {
            restarted: self.restarted.filter(lately),
            told: self.told.filter(lately),
            warned: self.warned.filter(lately),
            playing: self.playing,
            stuck: self.stuck.take(),
            row: self.row,
            ..Self::default()
        }
    }
}

pub(crate) fn recent(at: &Instant, now: Instant) -> bool {
    now.saturating_duration_since(*at) < SPELL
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
                    recovery.passed_over(*now);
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

    fn told(recovery: &mut Recovery, song: &str, now: Instant) -> Option<Notice> {
        recovery.tell(Some(&TrackId::from(song)), Step::Again, true, now)
    }

    #[test]
    fn a_song_that_keeps_playing_starts_over_but_is_no_reason_to_restart_again() {
        let mut recovery = Recovery::default();
        let mut now = Instant::now();
        assert_eq!(told(&mut recovery, "a", now), Some(Notice::Song));
        steps(&mut recovery, &mut now, 2);
        recovery.playing(now);
        now += PROVEN;
        recovery.moving(now);
        assert_eq!(told(&mut recovery, "a", now), None);
        let plan = steps(&mut recovery, &mut now, 2);
        assert_eq!(plan, [(Step::Again, 5), (Step::Next, 10)]);
        recovery.playing(now);
        now += SPELL;
        recovery.moving(now);
        assert_eq!(told(&mut recovery, "a", now), Some(Notice::Song));
        let plan = steps(&mut recovery, &mut now, 2);
        assert_eq!(plan, [(Step::Again, 5), (Step::Restart, 30)]);
    }

    #[test]
    fn a_song_played_to_its_end_resets_everything() {
        let mut recovery = Recovery::default();
        let mut now = Instant::now();
        told(&mut recovery, "a", now);
        steps(&mut recovery, &mut now, 5);
        recovery.playing(now);
        recovery.ended();
        assert_eq!(told(&mut recovery, "b", now), Some(Notice::Song));
        let plan = steps(&mut recovery, &mut now, 2);
        assert_eq!(plan, [(Step::Again, 5), (Step::Restart, 30)]);
    }

    #[test]
    fn songs_that_each_stop_after_a_minute_do_not_run_through_the_queue() {
        let mut recovery = Recovery::default();
        let begun = Instant::now();
        let mut now = begun;
        let (mut starts, mut skips, mut restarts) = (0, 0, 0);
        while now < begun + Duration::from_secs(3_600) {
            recovery.playing(now);
            now += Duration::from_secs(60);
            recovery.moving(now);
            let plan = recovery.stalled(now, true, true);
            recovery.playing = None;
            now += plan.wait;
            starts += 1;
            match plan.step {
                Step::Next => {
                    skips += 1;
                    recovery.passed_over(now);
                }
                Step::Restart => restarts += 1,
                Step::Again | Step::GiveUp => {}
            }
        }
        assert!(starts <= 60, "{starts} starts");
        assert!(skips <= 12, "{skips} skips");
        assert!(restarts <= 6, "{restarts} restarts");
    }

    #[test]
    fn a_second_stuck_song_is_called_an_outage_once() {
        let mut recovery = Recovery::default();
        let now = Instant::now();
        assert_eq!(told(&mut recovery, "a", now), Some(Notice::Song));
        assert_eq!(told(&mut recovery, "a", now), None);
        recovery.taken_over(now);
        assert_eq!(told(&mut recovery, "b", now), Some(Notice::Outage));
        assert_eq!(told(&mut recovery, "c", now), None);
        assert_eq!(
            recovery.tell(None, Step::GiveUp, true, now),
            Some(Notice::Over)
        );
        let later = now + SPELL;
        recovery.taken_over(later);
        assert_eq!(told(&mut recovery, "d", later), Some(Notice::Song));
    }

    #[test]
    fn a_computer_without_a_network_blames_nobody() {
        let mut recovery = Recovery::default();
        let now = Instant::now();
        told(&mut recovery, "a", now);
        let song = TrackId::from("b");
        assert_eq!(recovery.tell(Some(&song), Step::Again, false, now), None);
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
    fn a_song_out_of_reach_is_blamed_only_once_the_network_is_there() {
        let mut wait = NetworkWait::default();
        let mut now = Instant::now();
        assert!(!wait.waited());
        assert_eq!(wait.failed(false, now), Verdict::Wait { first: true });
        for _ in 0..20 {
            now += NETWORK_AGAIN;
            assert_eq!(wait.failed(true, now), Verdict::Wait { first: false });
        }
        for _ in 0..2 {
            assert_eq!(wait.failed(false, now), Verdict::Wait { first: false });
        }
        assert_eq!(wait.failed(false, now), Verdict::Blame);
        assert_eq!(wait.failed(true, now), Verdict::Blame);
        assert!(wait.waited());
    }

    #[test]
    fn a_network_gone_for_half_an_hour_ends_the_wait() {
        let mut wait = NetworkWait::default();
        let now = Instant::now();
        assert_eq!(wait.failed(true, now), Verdict::Wait { first: true });
        let nearly = now + NETWORK_PATIENCE - Duration::from_secs(1);
        assert_eq!(wait.failed(true, nearly), Verdict::Wait { first: false });
        assert_eq!(wait.failed(true, now + NETWORK_PATIENCE), Verdict::Pause);
    }

    #[test]
    fn a_song_stuck_without_a_network_is_asked_for_once_when_it_is_back() {
        let mut recovery = Recovery::default();
        let now = Instant::now();
        recovery.stalled(now, true, false);
        assert!(recovery.plugged_in());
        assert!(!recovery.plugged_in());
        recovery.stalled(now, true, true);
        assert!(!recovery.plugged_in());
    }

    #[test]
    fn a_choice_starts_over_but_does_not_restart_the_player_again_at_once() {
        let mut recovery = Recovery::default();
        let mut now = Instant::now();
        told(&mut recovery, "a", now);
        steps(&mut recovery, &mut now, 2);
        recovery.taken_over(now);
        assert_eq!(told(&mut recovery, "a", now), None);
        assert_eq!(
            steps(&mut recovery, &mut now, 2),
            [(Step::Again, 5), (Step::Next, 10)]
        );
        now += SPELL;
        recovery.taken_over(now);
        assert_eq!(told(&mut recovery, "a", now), Some(Notice::Song));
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
