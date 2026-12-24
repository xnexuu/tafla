use std::collections::VecDeque;
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(8);
const START_PATIENCE: Duration = Duration::from_secs(15);
const ASLEEP: Duration = Duration::from_secs(3);
const QUIET: Duration = Duration::from_secs(5);
const PROBE_GAP: Duration = Duration::from_secs(2);
const STEP: Duration = Duration::from_millis(250);
const MINUTE: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug)]
pub(crate) enum Word {
    Socket {
        position: Duration,
        stamp: Option<u64>,
    },
    Console(Duration),
}

#[derive(Clone, Copy)]
struct Seen {
    position: Duration,
    stamp: Option<u64>,
    since: Instant,
    last: Instant,
}

impl Seen {
    fn new(position: Duration, stamp: Option<u64>, now: Instant) -> Self {
        Self {
            position,
            stamp,
            since: now,
            last: now,
        }
    }

    fn held(&self) -> Duration {
        self.last.saturating_duration_since(self.since)
    }
}

pub(crate) struct Watch {
    epoch: u64,
    moved: bool,
    beat: Option<Instant>,
    news: Option<Instant>,
    probed: Option<Instant>,
    socket: Option<Seen>,
    console: Option<Seen>,
}

impl Watch {
    pub(crate) fn new() -> Self {
        Self {
            epoch: 0,
            moved: false,
            beat: None,
            news: None,
            probed: None,
            socket: None,
            console: None,
        }
    }

    pub(crate) fn epoch(&self) -> u64 {
        self.epoch
    }

    pub(crate) fn moved(&self) -> bool {
        self.moved
    }

    pub(crate) fn restart(&mut self) {
        self.rest();
        self.moved = false;
    }

    pub(crate) fn rest(&mut self) {
        self.epoch += 1;
        self.news = None;
        self.probed = None;
        self.socket = None;
        self.console = None;
    }

    pub(crate) fn beat(&mut self, now: Instant) {
        let slept = self
            .beat
            .replace(now)
            .is_some_and(|last| now.saturating_duration_since(last) > ASLEEP);
        if slept {
            self.rest();
        }
        self.news.get_or_insert(now);
    }

    pub(crate) fn hear(&mut self, word: Word, now: Instant) -> bool {
        self.beat(now);
        let (seen, position, stamp, step) = match word {
            Word::Socket { position, stamp } => (&mut self.socket, position, stamp, STEP),
            Word::Console(position) => {
                (&mut self.console, position, None, Duration::from_millis(1))
            }
        };
        let Some(held) = seen else {
            *seen = Some(Seen::new(position, stamp, now));
            return false;
        };
        if position.abs_diff(held.position) < step {
            let fresh = match word {
                Word::Socket { .. } => stamp
                    .zip(held.stamp)
                    .is_some_and(|(stamp, before)| stamp > before),
                Word::Console(_) => true,
            };
            if fresh {
                held.stamp = stamp;
                held.last = now;
            }
            return false;
        }
        *seen = Some(Seen::new(position, stamp, now));
        let other = match word {
            Word::Socket { .. } => &mut self.console,
            Word::Console(_) => &mut self.socket,
        };
        *other = None;
        self.epoch += 1;
        self.moved = true;
        self.news = Some(now);
        true
    }

    pub(crate) fn probe(&mut self, now: Instant, eager: bool) -> bool {
        let quiet = match eager {
            true => PROBE_GAP,
            false => QUIET,
        };
        let since = |at: Option<Instant>| at.map(|at| now.saturating_duration_since(at));
        let due = since(self.news).is_some_and(|since| since >= quiet)
            && since(self.probed).is_none_or(|since| since >= PROBE_GAP);
        if due {
            self.probed = Some(now);
        }
        due
    }

    pub(crate) fn stuck(&self) -> Option<Duration> {
        let patience = match self.moved {
            true => PATIENCE,
            false => START_PATIENCE,
        };
        [&self.socket, &self.console]
            .into_iter()
            .flatten()
            .find(|seen| seen.held() >= patience)
            .map(|seen| seen.position)
    }
}

#[derive(Default)]
pub(crate) struct Tally {
    starts: VecDeque<Instant>,
    seeks: VecDeque<Instant>,
}

impl Tally {
    pub(crate) fn start(&mut self, now: Instant) {
        note(&mut self.starts, now);
    }

    pub(crate) fn seek(&mut self, now: Instant) {
        note(&mut self.seeks, now);
    }

    pub(crate) fn starts(&self, now: Instant) -> usize {
        self.starts_within(MINUTE, now)
    }

    pub(crate) fn starts_within(&self, span: Duration, now: Instant) -> usize {
        recent(&self.starts, span, now)
    }

    pub(crate) fn seeks(&self, now: Instant) -> usize {
        recent(&self.seeks, MINUTE, now)
    }

    pub(crate) fn since_start(&self, now: Instant) -> Option<Duration> {
        since(&self.starts, now)
    }

    pub(crate) fn since_seek(&self, now: Instant) -> Option<Duration> {
        since(&self.seeks, now)
    }
}

fn note(times: &mut VecDeque<Instant>, now: Instant) {
    while times.len() > 1 && now.saturating_duration_since(times[0]) > MINUTE {
        times.pop_front();
    }
    times.push_back(now);
}

fn recent(times: &VecDeque<Instant>, span: Duration, now: Instant) -> usize {
    times
        .iter()
        .filter(|at| now.saturating_duration_since(**at) <= span)
        .count()
}

fn since(times: &VecDeque<Instant>, now: Instant) -> Option<Duration> {
    times.back().map(|at| now.saturating_duration_since(*at))
}

pub(crate) fn console(line: &str) -> Option<(&str, Duration)> {
    let (_, said) = line.split_once("playing spotify:track:")?;
    let id = &said[..said.find(|c: char| !c.is_ascii_alphanumeric())?];
    let (_, clock) = said.rsplit_once('[')?;
    let (at, _) = clock.split_once(" / ")?;
    let mut seconds = 0u64;
    for part in at.split(':') {
        seconds = seconds
            .checked_mul(60)?
            .checked_add(part.trim().parse().ok()?)?;
    }
    Some((id, Duration::from_secs(seconds)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TICK: Duration = Duration::from_millis(500);

    fn socket(secs: u64, stamp: u64) -> Word {
        Word::Socket {
            position: Duration::from_secs(secs),
            stamp: Some(stamp),
        }
    }

    fn run(watch: &mut Watch, now: &mut Instant, length: Duration) {
        let until = *now + length;
        while *now < until {
            *now += TICK;
            watch.beat(*now);
        }
    }

    fn moving() -> (Watch, Instant) {
        let mut watch = Watch::new();
        let mut now = Instant::now();
        watch.restart();
        watch.hear(Word::Console(Duration::ZERO), now);
        run(&mut watch, &mut now, Duration::from_secs(10));
        assert!(watch.hear(Word::Console(Duration::from_secs(10)), now));
        (watch, now)
    }

    #[test]
    fn the_console_repeating_one_place_is_a_stuck_song() {
        let (mut watch, mut now) = moving();
        run(&mut watch, &mut now, Duration::from_secs(10));
        assert_eq!(watch.stuck(), None, "silence alone proves nothing");
        assert!(!watch.hear(Word::Console(Duration::from_secs(10)), now));
        assert_eq!(watch.stuck(), Some(Duration::from_secs(10)));
    }

    #[test]
    fn answers_with_fresh_times_find_it_sooner() {
        let (mut watch, mut now) = moving();
        for turn in 0..5 {
            run(&mut watch, &mut now, PROBE_GAP);
            watch.hear(socket(10, 1_000 + turn), now);
            assert_eq!(watch.stuck().is_some(), turn == 4, "answer {turn}");
        }
    }

    #[test]
    fn an_old_report_repeated_is_no_proof() {
        let (mut watch, mut now) = moving();
        for _ in 0..20 {
            run(&mut watch, &mut now, PROBE_GAP);
            watch.hear(socket(10, 1_000), now);
        }
        assert_eq!(watch.stuck(), None);
        for _ in 0..20 {
            run(&mut watch, &mut now, PROBE_GAP);
            watch.hear(
                Word::Socket {
                    position: Duration::from_secs(10),
                    stamp: None,
                },
                now,
            );
        }
        assert_eq!(watch.stuck(), None);
    }

    #[test]
    fn one_source_that_moves_overrules_the_other() {
        let (mut watch, mut now) = moving();
        for turn in 0..10 {
            run(&mut watch, &mut now, Duration::from_secs(5));
            watch.hear(socket(10, turn), now);
            run(&mut watch, &mut now, Duration::from_secs(2));
            watch.hear(Word::Console(Duration::from_secs(17 + 7 * turn)), now);
            assert_eq!(watch.stuck(), None, "turn {turn}");
        }
    }

    #[test]
    fn a_slow_start_gets_more_time() {
        let mut watch = Watch::new();
        let mut now = Instant::now();
        watch.restart();
        watch.hear(socket(0, 1), now);
        run(&mut watch, &mut now, Duration::from_secs(14));
        watch.hear(socket(0, 2), now);
        assert_eq!(watch.stuck(), None);
        run(&mut watch, &mut now, Duration::from_secs(1));
        watch.hear(socket(0, 3), now);
        assert_eq!(watch.stuck(), Some(Duration::ZERO));
    }

    #[test]
    fn sleep_and_wake_start_the_watch_over() {
        let (mut watch, mut now) = moving();
        now += Duration::from_secs(8 * 3600);
        watch.hear(Word::Console(Duration::from_secs(10)), now);
        assert_eq!(watch.stuck(), None);
        run(&mut watch, &mut now, Duration::from_secs(5));
        watch.hear(Word::Console(Duration::from_secs(15)), now);
        assert_eq!(watch.stuck(), None);
    }

    #[test]
    fn the_player_is_asked_only_when_nothing_was_heard_for_a_while() {
        let (mut watch, mut now) = moving();
        run(&mut watch, &mut now, Duration::from_secs(4));
        assert!(!watch.probe(now, false));
        run(&mut watch, &mut now, Duration::from_secs(1));
        assert!(watch.probe(now, false));
        assert!(!watch.probe(now, false));
        run(&mut watch, &mut now, PROBE_GAP);
        assert!(watch.probe(now, false));
    }

    #[test]
    fn console_lines_are_read_by_their_shape() {
        let read = |line| console(line).map(|(id, at)| (id, at.as_secs()));
        assert_eq!(
            read("playing spotify:track:4uLU6hMCjMI75M1A2tKUQC [0:23 / 2:58]"),
            Some(("4uLU6hMCjMI75M1A2tKUQC", 23))
        );
        assert_eq!(
            read("12:00:01 info playing spotify:track:abc Title [mix] [1:02:03 / 1:30:00]"),
            Some(("abc", 3_723))
        );
        assert_eq!(read("paused spotify:track:abc [0:09 / 2:58]"), None);
        assert_eq!(read("playing spotify:episode:abc [0:09 / 2:58]"), None);
    }

    #[test]
    fn starts_and_seeks_are_counted_for_a_minute() {
        let mut tally = Tally::default();
        let begun = Instant::now();
        for second in [0, 30, 50] {
            tally.start(begun + Duration::from_secs(second));
        }
        let now = begun + Duration::from_secs(80);
        assert_eq!(tally.starts(now), 2);
        assert_eq!(tally.since_start(now), Some(Duration::from_secs(30)));
        assert_eq!(tally.seeks(now), 0);
        assert_eq!(tally.since_seek(now), None);
    }
}
