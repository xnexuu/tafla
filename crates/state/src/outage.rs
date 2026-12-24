use std::time::{Duration, Instant};

use music::TrackId;

use crate::recovery::{PROVEN, recent};

const LASTS: Duration = Duration::from_secs(15 * 60);
const ROW: u8 = 3;
const FIRST_SECONDS: Duration = Duration::from_secs(10);
const SHORT: Duration = Duration::from_secs(30);

#[derive(Default)]
pub(crate) struct Outage {
    stuck: Option<(TrackId, Instant)>,
    failed: Option<TrackId>,
    row: u8,
    raised: bool,
    last: Option<Instant>,
    playing: Option<Instant>,
}

impl Outage {
    pub(crate) fn stuck(&mut self, song: &TrackId, called: bool, now: Instant) {
        self.note(now);
        let another = self
            .stuck
            .replace((song.clone(), now))
            .is_some_and(|(before, at)| before != *song && recent(&at, now));
        self.raised |= called || another;
    }

    pub(crate) fn failed(&mut self, song: &TrackId, now: Instant) {
        self.note(now);
        if self.failed.as_ref() != Some(song) {
            self.failed = Some(song.clone());
            self.row = self.row.saturating_add(1);
        }
        self.raised |= self.row >= ROW;
    }

    pub(crate) fn ended(&mut self, song: &TrackId, at: Duration, length: Duration, now: Instant) {
        self.playing = None;
        if at < FIRST_SECONDS && length >= SHORT {
            self.failed(song, now);
        } else if !length.is_zero() && at + FIRST_SECONDS >= length {
            self.stuck = None;
            self.failed = None;
            self.row = 0;
        }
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

    pub(crate) fn reported(&self, now: Instant) -> bool {
        self.raised && !self.over(now)
    }

    fn over(&self, now: Instant) -> bool {
        self.last
            .is_some_and(|last| now.saturating_duration_since(last) >= LASTS)
    }

    fn note(&mut self, now: Instant) {
        if self.over(now) {
            *self = Self {
                playing: self.playing,
                ..Self::default()
            };
        }
        self.last = Some(now);
        self.playing = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONG: Duration = Duration::from_secs(180);

    fn song(id: &str) -> TrackId {
        TrackId::from(id)
    }

    fn seconds(count: u64) -> Duration {
        Duration::from_secs(count)
    }

    #[test]
    fn three_songs_in_a_row_that_fail_are_reported() {
        let mut outage = Outage::default();
        let now = Instant::now();
        outage.failed(&song("a"), now);
        outage.failed(&song("a"), now);
        outage.failed(&song("b"), now);
        assert!(!outage.reported(now));
        outage.ended(&song("c"), seconds(3), LONG, now);
        assert!(outage.reported(now));
    }

    #[test]
    fn short_songs_and_songs_left_after_a_while_are_no_failures() {
        let mut outage = Outage::default();
        let now = Instant::now();
        for id in ["a", "b", "c", "d"] {
            outage.ended(&song(id), seconds(2), seconds(20), now);
            outage.ended(&song(id), seconds(2), Duration::ZERO, now);
            outage.ended(&song(id), seconds(60), LONG, now);
        }
        assert!(!outage.reported(now));
    }

    #[test]
    fn a_song_heard_to_its_end_breaks_the_row() {
        let mut outage = Outage::default();
        let now = Instant::now();
        outage.failed(&song("a"), now);
        outage.failed(&song("b"), now);
        outage.ended(&song("c"), seconds(178), LONG, now);
        outage.failed(&song("d"), now);
        assert!(!outage.reported(now));
    }

    #[test]
    fn a_proper_song_of_45_seconds_ends_the_report() {
        let mut outage = Outage::default();
        let mut now = Instant::now();
        outage.stuck(&song("a"), true, now);
        outage.playing(now);
        now += PROVEN - seconds(1);
        outage.moving(now);
        assert!(outage.reported(now));
        outage.paused();
        outage.playing(now);
        now += PROVEN - seconds(1);
        outage.moving(now);
        assert!(outage.reported(now));
        now += seconds(1);
        outage.moving(now);
        assert!(!outage.reported(now));
        outage.stuck(&song("b"), false, now);
        assert!(!outage.reported(now));
    }

    #[test]
    fn the_report_ends_15_minutes_after_the_last_failure() {
        let mut outage = Outage::default();
        let mut now = Instant::now();
        outage.stuck(&song("a"), false, now);
        outage.stuck(&song("b"), false, now);
        now += LASTS - seconds(1);
        assert!(outage.reported(now));
        outage.stuck(&song("b"), false, now);
        now += LASTS - seconds(1);
        assert!(outage.reported(now));
        now += seconds(1);
        assert!(!outage.reported(now));
        outage.failed(&song("c"), now);
        assert!(!outage.reported(now));
    }
}
