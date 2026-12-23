use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use music::TrackId;

const LEAST: Duration = Duration::from_secs(30);
const LAPSE: Duration = Duration::from_secs(5);
const HANDOVER: Duration = Duration::from_secs(30);
const WRAP: Duration = Duration::from_secs(10);

pub(super) fn counts(heard: Duration, length: Duration) -> bool {
    heard >= LEAST || (!length.is_zero() && heard * 2 >= length)
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Moment {
    pub(super) instant: Instant,
    pub(super) wall: i64,
}

impl Moment {
    pub(super) fn now() -> Self {
        let wall = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        Self {
            instant: Instant::now(),
            wall: i64::try_from(wall).unwrap_or(i64::MAX),
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct Sighting {
    pub(super) id: TrackId,
    pub(super) playing: bool,
    pub(super) away: Option<(Duration, Duration)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Heard {
    pub(super) id: TrackId,
    pub(super) started_at: i64,
    pub(super) ended_at: i64,
    pub(super) heard: Duration,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Turn {
    pub(super) finished: Option<Heard>,
    pub(super) began: bool,
}

#[derive(Debug, Default)]
pub(super) struct Meter {
    current: Option<Heard>,
    sounding: Option<Instant>,
    away: Option<Duration>,
    gone: Option<Instant>,
}

impl Meter {
    pub(super) fn current(&self) -> Option<&Heard> {
        self.current.as_ref()
    }

    pub(super) fn sounding(&self) -> bool {
        self.sounding.is_some()
    }

    pub(super) fn see(&mut self, seen: Option<&Sighting>, now: Moment) -> Turn {
        let mut turn = Turn::default();
        let ours = seen.filter(|seen| {
            self.current
                .as_ref()
                .is_some_and(|current| current.id == seen.id)
        });
        let gone = self
            .gone
            .is_some_and(|since| now.instant.saturating_duration_since(since) > HANDOVER);
        let over = match (ours, seen) {
            (Some(ours), _) => gone || self.wrapped(ours),
            (None, Some(other)) => gone || other.playing,
            (None, None) => gone,
        };
        if over {
            turn.finished = self.end(now);
        }
        self.accrue(now);
        let Some(seen) = seen.filter(|seen| ours.is_some() || seen.playing) else {
            self.sounding = None;
            self.gone = self.gone.or(Some(now.instant));
            return turn;
        };
        self.gone = None;
        self.sounding = seen.playing.then_some(now.instant);
        self.away = seen.away.map(|(position, _)| position);
        if seen.playing && self.current.is_none() {
            self.current = Some(Heard {
                id: seen.id.clone(),
                started_at: now.wall,
                ended_at: now.wall,
                heard: Duration::ZERO,
            });
            turn.began = true;
        }
        turn
    }

    pub(super) fn end(&mut self, now: Moment) -> Option<Heard> {
        self.accrue(now);
        self.sounding = None;
        self.away = None;
        self.gone = None;
        self.current.take()
    }

    fn accrue(&mut self, now: Moment) {
        let (Some(current), Some(since)) = (self.current.as_mut(), self.sounding) else {
            return;
        };
        current.heard += now.instant.saturating_duration_since(since).min(LAPSE);
        current.ended_at = now.wall.max(current.started_at);
    }

    fn wrapped(&self, seen: &Sighting) -> bool {
        let (Some(before), Some((position, length))) = (self.away, seen.away) else {
            return false;
        };
        length > WRAP * 2 && before + WRAP >= length && position <= WRAP
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LENGTH: Duration = Duration::from_secs(200);

    struct Room {
        meter: Meter,
        now: Moment,
        finished: Vec<(String, u64)>,
        began: usize,
    }

    impl Room {
        fn new() -> Self {
            Self {
                meter: Meter::default(),
                now: Moment {
                    instant: Instant::now(),
                    wall: 1_000_000,
                },
                finished: Vec::new(),
                began: 0,
            }
        }

        fn pass(&mut self, time: Duration) {
            self.now.instant += time;
            self.now.wall += time.as_millis() as i64;
        }

        fn see(&mut self, seen: Option<Sighting>) {
            let turn = self.meter.see(seen.as_ref(), self.now);
            self.began += usize::from(turn.began);
            self.close(turn.finished);
        }

        fn stop(&mut self) {
            let ended = self.meter.end(self.now);
            self.close(ended);
        }

        fn close(&mut self, finished: Option<Heard>) {
            self.finished
                .extend(finished.map(|done| (done.id.to_string(), done.heard.as_secs())));
        }

        fn play(&mut self, id: &str, seconds: u64, at: Option<u64>) {
            for half in 0..=seconds * 2 {
                let position = |at| Duration::from_secs(at) + Duration::from_millis(half * 500);
                self.see(Some(Sighting {
                    away: at.map(|at| (position(at), LENGTH)),
                    ..here(id, true)
                }));
                if half < seconds * 2 {
                    self.pass(Duration::from_millis(500));
                }
            }
        }

        fn heard(&self) -> u64 {
            self.meter.current().map_or(0, |now| now.heard.as_secs())
        }
    }

    fn here(id: &str, playing: bool) -> Sighting {
        Sighting {
            id: TrackId::Provider(id.to_owned()),
            playing,
            away: None,
        }
    }

    #[test]
    fn half_a_minute_or_half_the_song_counts() {
        let secs = Duration::from_secs;
        assert!(!counts(secs(29), secs(200)));
        assert!(counts(secs(30), secs(200)));
        assert!(counts(secs(10), secs(20)));
        assert!(!counts(secs(9), secs(20)));
        assert!(!counts(secs(29), Duration::ZERO));
        assert!(!counts(Duration::ZERO, Duration::ZERO));
    }

    #[test]
    fn a_pause_adds_nothing_and_stays_one_play() {
        let mut room = Room::new();
        room.play("a", 20, None);
        room.see(Some(here("a", false)));
        room.pass(Duration::from_secs(3600));
        room.see(Some(here("a", false)));
        room.play("a", 15, None);
        assert_eq!(room.heard(), 35);
        assert_eq!(room.began, 1);
    }

    #[test]
    fn a_seek_neither_adds_nor_takes() {
        let mut room = Room::new();
        room.play("a", 10, Some(0));
        room.play("a", 10, Some(150));
        room.play("a", 10, Some(60));
        assert_eq!(room.heard(), 30);
        assert_eq!(room.began, 1);
    }

    #[test]
    fn a_song_that_changes_device_is_one_play() {
        let mut room = Room::new();
        room.play("a", 40, Some(0));
        room.see(None);
        room.pass(Duration::from_secs(1));
        room.see(Some(here("b", false)));
        room.pass(Duration::from_secs(2));
        room.play("a", 50, None);
        room.stop();
        assert_eq!(room.finished, [("a".to_owned(), 90)]);
        assert_eq!(room.began, 1);
    }

    #[test]
    fn a_new_song_ends_the_one_before() {
        let mut room = Room::new();
        room.play("a", 12, None);
        room.play("b", 8, None);
        room.stop();
        assert_eq!(room.finished, [("a".to_owned(), 12), ("b".to_owned(), 8)]);
    }

    #[test]
    fn a_song_gone_from_the_player_is_over() {
        let mut room = Room::new();
        room.play("a", 12, None);
        room.see(None);
        assert_eq!(room.heard(), 12);
        room.pass(HANDOVER + Duration::from_secs(1));
        room.play("a", 8, None);
        assert_eq!(room.finished, [("a".to_owned(), 12)]);
        assert_eq!(room.heard(), 8);
        assert_eq!(room.began, 2);
    }

    #[test]
    fn a_song_repeated_elsewhere_is_played_again() {
        let mut room = Room::new();
        room.play("a", 200, Some(0));
        room.play("a", 40, Some(0));
        assert_eq!(room.finished, [("a".to_owned(), 200)]);
        assert_eq!(room.heard(), 40);
        assert_eq!(room.began, 2);
    }

    #[test]
    fn a_song_repeated_here_is_played_again() {
        let mut room = Room::new();
        room.play("a", 200, None);
        room.stop();
        room.play("a", 5, None);
        assert_eq!(room.finished, [("a".to_owned(), 200)]);
        assert_eq!(room.heard(), 5);
    }

    #[test]
    fn a_song_restored_paused_is_no_play() {
        let mut room = Room::new();
        room.see(Some(here("a", false)));
        room.pass(Duration::from_secs(60));
        room.see(Some(here("a", false)));
        assert_eq!(room.began, 0);
        assert!(room.meter.current().is_none());
    }

    #[test]
    fn sleep_is_not_listening() {
        let mut room = Room::new();
        room.play("a", 10, None);
        room.pass(Duration::from_secs(8 * 3600));
        room.play("a", 10, None);
        assert_eq!(room.heard(), 20 + LAPSE.as_secs());
    }
}
