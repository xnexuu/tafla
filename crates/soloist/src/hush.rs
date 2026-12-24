use std::time::{Duration, Instant};

use music::Sound;

pub(crate) const SUSPICIOUS: Duration = Duration::from_secs(6);
pub(crate) const LAG: Duration = Duration::from_secs(3);
pub(crate) const SETTLED: Duration = Duration::from_millis(300);
pub(crate) const PROBE_LIMIT: Duration = Duration::from_millis(1_500);
pub(crate) const RESUME_LIMIT: Duration = Duration::from_secs(5);
pub(crate) const ASLEEP: Duration = Duration::from_secs(3);

const FRUITLESS: u8 = 2;

#[derive(Default)]
pub(crate) struct Hush {
    since: Option<Instant>,
    last: Option<Instant>,
    cleared: bool,
    fruitless: u8,
}

impl Hush {
    pub(crate) fn hear(&mut self, sound: Sound, now: Instant) {
        match sound {
            Sound::Heard => *self = Self::default(),
            Sound::Muted => self.rest(),
            Sound::Silent => {
                let gap = self
                    .last
                    .replace(now)
                    .is_some_and(|last| now.saturating_duration_since(last) > ASLEEP);
                if gap {
                    self.since = None;
                }
                self.since.get_or_insert(now);
            }
        }
    }

    pub(crate) fn rest(&mut self) {
        self.since = None;
        self.last = None;
    }

    pub(crate) fn restart(&mut self) {
        self.rest();
        self.cleared = false;
    }

    pub(crate) fn clear(&mut self) {
        self.rest();
        self.cleared = true;
        self.fruitless = self.fruitless.saturating_add(1);
    }

    pub(crate) fn suspicious(&self) -> Option<(Instant, Duration)> {
        if self.cleared || self.fruitless >= FRUITLESS {
            return None;
        }
        let since = self.since?;
        let lasted = self.last?.saturating_duration_since(since);
        (lasted >= SUSPICIOUS).then_some((since, lasted))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stage {
    Pausing,
    Reading,
    Resuming { late: bool, hold: bool },
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Probe {
    pub(crate) stage: Stage,
    pub(crate) clock: Duration,
    pub(crate) at: Instant,
    pub(crate) silence: Duration,
}

impl Probe {
    pub(crate) fn new(clock: Duration, silence: Duration, now: Instant) -> Self {
        Self {
            stage: Stage::Pausing,
            clock,
            at: now,
            silence,
        }
    }

    pub(crate) fn turn(&mut self, stage: Stage, now: Instant) {
        self.stage = stage;
        self.at = now;
    }

    pub(crate) fn since(&self, now: Instant) -> Duration {
        now.saturating_duration_since(self.at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BEAT: Duration = Duration::from_millis(250);

    fn listen(hush: &mut Hush, sound: Sound, now: &mut Instant, beats: u32) {
        for _ in 0..beats {
            *now += BEAT;
            hush.hear(sound, *now);
        }
    }

    #[test]
    fn only_a_long_unbroken_silence_is_suspicious() {
        let (mut hush, mut now) = (Hush::default(), Instant::now());
        listen(&mut hush, Sound::Silent, &mut now, 24);
        assert_eq!(hush.suspicious(), None);
        listen(&mut hush, Sound::Silent, &mut now, 1);
        assert_eq!(
            hush.suspicious().map(|(_, lasted)| lasted),
            Some(SUSPICIOUS)
        );
        for broken in [Sound::Heard, Sound::Muted] {
            listen(&mut hush, broken, &mut now, 1);
            listen(&mut hush, Sound::Silent, &mut now, 20);
            assert_eq!(hush.suspicious(), None, "{broken:?}");
        }
        now += Duration::from_secs(3600);
        listen(&mut hush, Sound::Silent, &mut now, 20);
        assert_eq!(hush.suspicious(), None, "the computer slept");
    }

    #[test]
    fn a_passage_is_questioned_once_and_a_deaf_ear_twice() {
        let (mut hush, mut now) = (Hush::default(), Instant::now());
        hush.clear();
        listen(&mut hush, Sound::Silent, &mut now, 400);
        assert_eq!(hush.suspicious(), None);
        hush.restart();
        listen(&mut hush, Sound::Silent, &mut now, 30);
        assert!(hush.suspicious().is_some());
        hush.clear();
        hush.restart();
        listen(&mut hush, Sound::Silent, &mut now, 400);
        assert_eq!(hush.suspicious(), None);
        listen(&mut hush, Sound::Heard, &mut now, 1);
        listen(&mut hush, Sound::Silent, &mut now, 30);
        assert!(hush.suspicious().is_some());
    }
}
