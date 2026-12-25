use std::{
    sync::{
        OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

pub(crate) const GLYPH_BYTES: usize = 48 << 20;
pub(crate) const GLYPH_BYTES_MORE: usize = 16 << 20;
pub(crate) const RETIRED_FOR: Duration = Duration::from_secs(3);

static CROWDED: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();
static RENEWALS: AtomicU64 = AtomicU64::new(0);

pub fn on_crowded_glyphs(callback: impl Fn() + Send + Sync + 'static) {
    CROWDED.set(Box::new(callback)).ok();
}

pub fn renew_glyphs() {
    RENEWALS.fetch_add(1, Ordering::Release);
}

pub(crate) fn renewals() -> u64 {
    RENEWALS.load(Ordering::Acquire)
}

pub(crate) fn report_crowded() {
    if let Some(crowded) = CROWDED.get() {
        crowded();
    }
}

pub(crate) struct Glyphs {
    renewal: u64,
    limit: usize,
    asked: bool,
    retired: Option<Instant>,
}

impl Glyphs {
    pub(crate) fn new() -> Self {
        Self {
            renewal: renewals(),
            limit: GLYPH_BYTES,
            asked: false,
            retired: None,
        }
    }

    pub(crate) fn reset(&mut self) {
        *self = Self::new();
    }

    pub(crate) fn start_frame(&mut self, renewal: u64, now: Instant) -> bool {
        if self.renewal == renewal {
            return false;
        }
        self.renewal = renewal;
        if self.retired.is_some() {
            return false;
        }
        self.retired = Some(now);
        true
    }

    pub(crate) fn weigh(&mut self, bytes: usize) -> bool {
        let crowded = !self.asked && self.retired.is_none() && bytes > self.limit;
        self.asked |= crowded;
        crowded
    }

    pub(crate) fn settle(&mut self, now: Instant) -> bool {
        let settled = self
            .retired
            .take_if(|since| now.duration_since(*since) >= RETIRED_FOR)
            .is_some();
        self.asked &= !settled;
        settled
    }

    pub(crate) fn dropped_to(&mut self, bytes: usize) {
        self.limit = GLYPH_BYTES.max(bytes + GLYPH_BYTES_MORE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_is_asked_once_until_a_drop_and_then_for_more_than_it_left() {
        let mut glyphs = Glyphs::new();
        assert!(!glyphs.weigh(GLYPH_BYTES));
        assert!(glyphs.weigh(GLYPH_BYTES + 1));
        assert!(!glyphs.weigh(GLYPH_BYTES * 2));

        let start = Instant::now();
        assert!(!glyphs.start_frame(glyphs.renewal, start));
        assert!(glyphs.start_frame(glyphs.renewal + 1, start));
        assert!(!glyphs.settle(start + RETIRED_FOR / 2));
        assert!(!glyphs.weigh(GLYPH_BYTES * 2));
        assert!(glyphs.settle(start + RETIRED_FOR));
        assert!(!glyphs.settle(start + RETIRED_FOR * 2));

        glyphs.dropped_to(GLYPH_BYTES);
        assert!(!glyphs.weigh(GLYPH_BYTES + GLYPH_BYTES_MORE));
        assert!(glyphs.weigh(GLYPH_BYTES + GLYPH_BYTES_MORE + 1));
    }

    #[test]
    fn a_renewal_while_retired_glyphs_still_show_retires_no_others() {
        let mut glyphs = Glyphs::new();
        let start = Instant::now();
        let first = glyphs.renewal + 1;
        assert!(glyphs.start_frame(first, start));
        assert!(!glyphs.start_frame(first + 1, start + RETIRED_FOR / 2));
        assert!(glyphs.settle(start + RETIRED_FOR));
        assert!(!glyphs.start_frame(first + 1, start + RETIRED_FOR));
        assert!(glyphs.start_frame(first + 2, start + RETIRED_FOR));
    }
}
