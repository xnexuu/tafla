//! How long a song was really heard, worked out from what plays at each moment.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use music::TrackId;

/// How long a song has to be heard to count as played, unless half of it is less.
const LEAST: Duration = Duration::from_secs(30);
/// The most one sighting adds to the time heard. They come several times a second while music
/// plays, so a longer gap means the computer slept or the app stood still, not that it was heard.
const LAPSE: Duration = Duration::from_secs(5);
/// How long the player may hold another song that does not sound, or none at all, before the one
/// heard last is over. A song moved to another device leaves the player for a moment.
const HANDOVER: Duration = Duration::from_secs(30);
/// How close to its end a song on another device has to have been, and how close to its start it
/// has to be now, for it to have started over rather than been sought in.
const WRAP: Duration = Duration::from_secs(10);

/// Whether hearing `heard` of a song `length` long counts as playing it.
pub(super) fn counts(heard: Duration, length: Duration) -> bool {
    heard >= LEAST || (!length.is_zero() && heard * 2 >= length)
}

/// One moment, on the clock that never jumps and on the calendar's.
#[derive(Clone, Copy, Debug)]
pub(super) struct Moment {
    pub(super) instant: Instant,
    /// In milliseconds since the Unix epoch.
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

/// The song in the player at one moment, wherever it plays.
#[derive(Clone, Debug)]
pub(super) struct Sighting {
    pub(super) id: TrackId,
    /// Whether it sounds, rather than loads or stands paused.
    pub(super) playing: bool,
    /// Where another device is in the song and how long the song is. `None` for one playing here,
    /// whose engine says itself when it ends.
    pub(super) away: Option<(Duration, Duration)>,
}

/// One song heard from its start until something else took its place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Heard {
    pub(super) id: TrackId,
    pub(super) started_at: i64,
    /// When it was last heard.
    pub(super) ended_at: i64,
    pub(super) heard: Duration,
}

/// What a sighting changed.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Turn {
    /// The song that is over.
    pub(super) finished: Option<Heard>,
    /// Whether another one began.
    pub(super) began: bool,
}

/// Adds up the time songs sound. It follows one song at a time by its id and not by its device,
/// so a song that moves from the phone to this computer goes on as the same play, and two devices
/// never count at once.
#[derive(Debug, Default)]
pub(super) struct Meter {
    current: Option<Heard>,
    /// When the current song was last seen sounding, `None` while it does not.
    sounding: Option<Instant>,
    /// Where another device last was in the current song.
    away: Option<Duration>,
    /// When the current song left the player, while it is not known to be over.
    gone: Option<Instant>,
}

impl Meter {
    pub(super) fn current(&self) -> Option<&Heard> {
        self.current.as_ref()
    }

    pub(super) fn sounding(&self) -> bool {
        self.sounding.is_some()
    }

    /// Takes in what is in the player `now`. A song begins once it sounds, so one restored
    /// paused at launch is no play yet. It is over once another one sounds, or once the player
    /// has held something else for longer than a [`HANDOVER`] takes.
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

    /// Ends the current song, which played out or gave way to another.
    pub(super) fn end(&mut self, now: Moment) -> Option<Heard> {
        self.accrue(now);
        self.sounding = None;
        self.away = None;
        self.gone = None;
        self.current.take()
    }

    /// Adds the time since the last sighting, if the song sounded then.
    fn accrue(&mut self, now: Moment) {
        let (Some(current), Some(since)) = (self.current.as_mut(), self.sounding) else {
            return;
        };
        current.heard += now.instant.saturating_duration_since(since).min(LAPSE);
        current.ended_at = now.wall.max(current.started_at);
    }

    /// Whether another device plays the same song over from its start after playing it out, as
    /// it does while it repeats one song. No other sign of that reaches this app.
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

    /// A clock that only moves when told to, with a meter that hears about every step.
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

        /// Sounds `id` for `seconds`, seen twice a second, from `at` when it plays elsewhere.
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
        // forward past most of the song, then back again
        room.play("a", 10, Some(150));
        room.play("a", 10, Some(60));
        assert_eq!(room.heard(), 30);
        assert_eq!(room.began, 1);
    }

    #[test]
    fn a_song_that_changes_device_is_one_play() {
        let mut room = Room::new();
        room.play("a", 40, Some(0));
        // the phone lets go, and this app still shows what it had paused before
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
