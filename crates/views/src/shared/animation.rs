use std::cell::Cell;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use gpui::{App, EntityId, Task, Window};

const TIGHTEST: Duration = Duration::from_micros(5_500);
const FRAME: Duration = Duration::from_nanos(1_000_000_000 / 120);
static EPOCH: OnceLock<Instant> = OnceLock::new();

/// Waits for a shared 120 Hz tick so slower animations can share its redraws.
/// `frames` must be positive and selects every nth tick.
pub(crate) fn next(frames: u32, cx: &App) -> Task<()> {
    let interval = FRAME * frames;
    let elapsed = EPOCH.get_or_init(Instant::now).elapsed().as_nanos();
    let remaining = interval.as_nanos() - elapsed % interval.as_nanos();
    cx.background_executor()
        .timer(Duration::from_nanos(remaining as u64))
}

#[derive(Clone, Default)]
pub(crate) struct Follow(Rc<Cell<bool>>);

impl Follow {
    pub(crate) fn next(&self, view: EntityId, window: &Window) {
        if !self.0.replace(true) {
            self.clone().wait(view, Instant::now(), window);
        }
    }

    fn wait(self, view: EntityId, drawn: Instant, window: &Window) {
        window.on_next_frame(move |window, cx| match drawn.elapsed() >= TIGHTEST {
            true => {
                self.0.set(false);
                cx.notify(view);
            }
            false => self.wait(view, drawn, window),
        });
    }
}
