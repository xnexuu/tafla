use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use tokio::sync::watch;

use super::answer::Told;

const MOST_TRIES: usize = 3;
const NEARLY: (usize, usize) = (4, 5);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::translation) struct Part {
    pub(in crate::translation) told: Option<Told>,
    pub(in crate::translation) left: usize,
    pub(in crate::translation) of: usize,
    pub(in crate::translation) stops: Option<bool>,
}

#[derive(Clone, Debug)]
pub(in crate::translation) struct Parts(watch::Sender<Part>);

#[derive(Clone, Debug, Default)]
pub(in crate::translation) struct Tries(Arc<AtomicUsize>);

impl Part {
    pub(in crate::translation) fn nearly_whole(&self) -> bool {
        let told = self.of.saturating_sub(self.left);
        self.told.is_some() && told * NEARLY.1 >= self.of * NEARLY.0
    }
}

impl Default for Parts {
    fn default() -> Self {
        Self(watch::Sender::new(Part::default()))
    }
}

impl Parts {
    pub(in crate::translation) fn listen(&self) -> watch::Receiver<Part> {
        self.0.subscribe()
    }

    pub(in crate::translation) fn tell(&self, change: impl FnOnce(&mut Part)) {
        self.0.send_modify(change);
    }
}

impl Tries {
    pub(in crate::translation) fn take(&self) -> bool {
        let more = |tries: usize| (tries < MOST_TRIES).then_some(tries + 1);
        self.0
            .try_update(Ordering::Relaxed, Ordering::Relaxed, more)
            .is_ok()
    }

    pub(in crate::translation) fn spent(&self) -> bool {
        self.0.load(Ordering::Relaxed) >= MOST_TRIES
    }
}
