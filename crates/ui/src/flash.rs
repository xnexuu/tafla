use std::time::{Duration, Instant};

use gpui::{App, Hsla};

use crate::motion::{paced, smoothstep};
use crate::theme::ActiveTheme as _;

const SPAN: Duration = Duration::from_millis(1100);
const RISE: f32 = 0.18;
const TINT: f32 = 0.24;

#[derive(Default)]
pub struct Flash(Stage);

#[derive(Default)]
enum Stage {
    #[default]
    Off,
    Waiting,
    Lit(Instant),
}

impl Flash {
    pub fn call(&mut self) {
        self.0 = Stage::Waiting;
    }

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

pub fn flash_fill(level: f32, cx: &App) -> Hsla {
    cx.theme().primary.opacity(TINT * level.clamp(0., 1.))
}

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
            assert!(flash.level(true, cx).is_some());
        });
    }
}
