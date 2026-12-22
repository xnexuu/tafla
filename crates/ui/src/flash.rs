use std::time::{Duration, Instant};

use gpui::{App, Hsla};

use crate::motion::{paced, smoothstep};
use crate::theme::ActiveTheme as _;

/// How long a flash lasts in all, before the listener's pace stretches it.
const SPAN: Duration = Duration::from_millis(1100);
/// The share of the flash it takes to come up. It fades out over the rest.
const RISE: f32 = 0.18;
/// How much of the accent colour lies over the row while the flash is at its strongest.
const TINT: f32 = 0.24;

/// The brief light over a row the listener was just taken to, so the eye finds it once the list
/// stands still. Keep one per list, [`call`](Self::call) it as the trip starts and read
/// [`level`](Self::level) on every frame.
#[derive(Default)]
pub struct Flash(Stage);

/// How far a flash has come.
#[derive(Default)]
enum Stage {
    #[default]
    Off,
    /// Asked for, and held back until the list has arrived.
    Waiting,
    Lit(Instant),
}

impl Flash {
    /// Asks for a flash, which starts once the list stops moving.
    pub fn call(&mut self) {
        self.0 = Stage::Waiting;
    }

    /// How lit the row is, from 0 to 1, or `None` while there is no flash. `moving` holds back
    /// one that has not started. The caller draws another frame for as long as this answers a
    /// level. Under reduced motion the light stands still and goes out at the end.
    pub fn level(&mut self, moving: bool, cx: &App) -> Option<f32> {
        let since = match self.0 {
            Stage::Off => return None,
            Stage::Waiting if moving => return None,
            Stage::Waiting => {
                let now = Instant::now();
                self.0 = Stage::Lit(now);
                now
            }
            Stage::Lit(since) => since,
        };
        let progress = since.elapsed().as_secs_f32() / paced(SPAN).as_secs_f32();
        if progress >= 1. {
            self.0 = Stage::Off;
            return None;
        }
        Some(match cx.reduce_motion() {
            true => 1.,
            false => swell(progress),
        })
    }
}

/// The colour laid over a row whose flash stands at `level`.
pub fn flash_fill(level: f32, cx: &App) -> Hsla {
    cx.theme().primary.opacity(TINT * level.clamp(0., 1.))
}

/// How strong the flash is `progress` of the way through: up quickly, then slowly out.
fn swell(progress: f32) -> f32 {
    match progress < RISE {
        true => smoothstep(progress / RISE),
        false => 1. - smoothstep((progress - RISE) / (1. - RISE)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;

    #[test]
    fn a_flash_starts_and_ends_dark() {
        assert_eq!(swell(0.), 0.);
        assert_eq!(swell(RISE), 1.);
        assert_eq!(swell(1.), 0.);
    }

    #[gpui::test]
    fn a_flash_waits_for_the_list_to_arrive(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let mut flash = Flash::default();
            assert_eq!(flash.level(false, cx), None);
            flash.call();
            assert_eq!(flash.level(true, cx), None);
            assert!(flash.level(false, cx).is_some());
            // once lit, a scroll that carries on does not put it out
            assert!(flash.level(true, cx).is_some());
        });
    }
}
