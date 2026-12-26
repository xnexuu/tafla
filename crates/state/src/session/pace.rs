use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};

use music::Track;
use tokio::sync::Mutex;

use super::BACKOFF;
use crate::{Hit, SideTrouble};

const KEPT: usize = 16;
const APART: Duration = Duration::from_secs(1);

#[derive(Default)]
pub(crate) struct Paces {
    slots: HashMap<&'static str, Pace>,
    reigns: HashMap<&'static str, u64>,
    answers: Answers<Track>,
    rows: Answers<Hit>,
    #[cfg(test)]
    pub(crate) sends: Vec<(&'static str, Instant)>,
}

#[derive(Default)]
struct Pace {
    turn: Arc<Mutex<()>>,
    sent: Option<Instant>,
    strikes: usize,
    rest: Option<(SideTrouble, Instant)>,
}

struct Answer<T> {
    slot: &'static str,
    query: String,
    found: Arc<[T]>,
}

struct Answers<T>(VecDeque<Answer<T>>);

impl<T> Default for Answers<T> {
    fn default() -> Self {
        Self(VecDeque::new())
    }
}

impl<T> Answers<T> {
    fn keep(&mut self, slot: &'static str, query: String, found: Arc<[T]>) {
        self.0
            .retain(|kept| kept.slot != slot || kept.query != query);
        self.0.push_front(Answer { slot, query, found });
        self.0.truncate(KEPT);
    }

    fn known(&self, slot: &str, query: &str) -> Option<Arc<[T]>> {
        self.0
            .iter()
            .find(|kept| kept.slot == slot && kept.query == query)
            .map(|kept| kept.found.clone())
    }

    fn forget(&mut self, slot: &str) {
        self.0.retain(|kept| kept.slot != slot);
    }
}

impl Paces {
    pub fn turn(&mut self, slot: &'static str) -> Arc<Mutex<()>> {
        self.slots.entry(slot).or_default().turn.clone()
    }

    pub fn wait(&self, slot: &str, now: Instant) -> Duration {
        let sent = self.slots.get(slot).and_then(|pace| pace.sent);
        sent.map_or(Duration::ZERO, |sent| {
            (sent + APART).saturating_duration_since(now)
        })
    }

    pub fn send(&mut self, slot: &'static str, now: Instant) {
        #[cfg(test)]
        self.sends.push((slot, now));
        self.slots.entry(slot).or_default().sent = Some(now);
    }

    pub fn reign(&self, slot: &str) -> u64 {
        self.reigns.get(slot).copied().unwrap_or_default()
    }

    pub fn resting(&self, slot: &str, now: Instant) -> Option<SideTrouble> {
        let (trouble, until) = self.slots.get(slot)?.rest?;
        (now < until).then_some(trouble)
    }

    pub fn refused(&mut self, slot: &'static str, trouble: SideTrouble, now: Instant) {
        if !trouble.rests() {
            return;
        }
        let pace = self.slots.entry(slot).or_default();
        pace.strikes = (pace.strikes + 1).min(BACKOFF.len() - 1);
        pace.rest = Some((trouble, now + BACKOFF[pace.strikes]));
    }

    pub fn recovered(&mut self, slot: &'static str) {
        let pace = self.slots.entry(slot).or_default();
        pace.strikes = 0;
        pace.rest = None;
    }

    pub fn answered(&mut self, slot: &'static str, query: String, tracks: Arc<[Track]>) {
        self.recovered(slot);
        self.answers.keep(slot, query, tracks);
    }

    pub fn answered_all(&mut self, slot: &'static str, query: String, rows: Arc<[Hit]>) {
        self.recovered(slot);
        self.rows.keep(slot, query, rows);
    }

    pub fn known(&self, slot: &str, query: &str) -> Option<Arc<[Track]>> {
        self.answers.known(slot, query)
    }

    pub fn known_all(&self, slot: &str, query: &str) -> Option<Arc<[Hit]>> {
        self.rows.known(slot, query)
    }

    pub fn forget(&mut self, slot: &'static str) {
        *self.reigns.entry(slot).or_default() += 1;
        self.slots.remove(slot);
        self.answers.forget(slot);
        self.rows.forget(slot);
    }

    pub fn drop_answers(&mut self) {
        self.answers = Answers::default();
        self.rows = Answers::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SLOT: &str = "cloud";

    #[test]
    fn a_service_that_refuses_rests_longer_each_time_until_it_answers() {
        let start = Instant::now();
        let mut paces = Paces::default();
        paces.refused(SLOT, SideTrouble::Unreachable, start);
        assert_eq!(paces.resting(SLOT, start), None);

        for wait in [5, 15, 60, 300, 300] {
            paces.refused(SLOT, SideTrouble::Resting, start);
            let last = start + Duration::from_secs(wait - 1);
            assert_eq!(paces.resting(SLOT, last), Some(SideTrouble::Resting));
            let over = start + Duration::from_secs(wait);
            assert_eq!(paces.resting(SLOT, over), None);
        }
        assert_eq!(paces.resting("other", start), None);

        paces.answered(SLOT, "a".to_owned(), Arc::default());
        assert_eq!(paces.resting(SLOT, start), None);
        paces.refused(SLOT, SideTrouble::Checked, start);
        let later = start + Duration::from_secs(5);
        assert_eq!(paces.resting(SLOT, later), None);
    }

    #[test]
    fn two_sends_to_one_service_keep_a_second_apart() {
        let start = Instant::now();
        let mut paces = Paces::default();
        assert_eq!(paces.wait(SLOT, start), Duration::ZERO);
        paces.send(SLOT, start);
        assert_eq!(paces.wait(SLOT, start), APART);
        assert_eq!(paces.wait(SLOT, start + APART), Duration::ZERO);
        assert_eq!(paces.wait("other", start), Duration::ZERO);
    }

    #[test]
    fn the_last_answers_are_kept_for_the_account_they_came_from() {
        let mut paces = Paces::default();
        for at in 0..=KEPT {
            paces.answered(SLOT, at.to_string(), Arc::default());
        }
        assert!(paces.known(SLOT, "0").is_none());
        assert!(paces.known(SLOT, "1").is_some());
        assert!(paces.known("other", "1").is_none());
        paces.answered("other", "1".to_owned(), Arc::default());
        paces.forget(SLOT);
        assert!(paces.known(SLOT, "16").is_none());
        assert!(paces.known("other", "1").is_some());
        paces.drop_answers();
        assert!(paces.known("other", "1").is_none());
    }
}
