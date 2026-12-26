use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use gpui::{AnyWindowHandle, App, EntityId, Global, Task, Window, WindowId};

const FRAME: Duration = Duration::from_nanos(1_000_000_000 / 120);
const BEAT: Duration = Duration::from_nanos(1_000_000_000 / 60);
const EARLY: f32 = 0.97;
const LOOK: Duration = Duration::from_millis(250);
const PEEK: Duration = Duration::from_millis(100);
static EPOCH: OnceLock<Instant> = OnceLock::new();

type Step = Box<dyn FnOnce(&mut Window, &mut App)>;
type Covered = fn(&Window) -> bool;

/// Waits for a shared 120 Hz tick so slower animations can share its redraws.
/// `frames` must be positive and selects every nth tick.
pub fn next(frames: u32, cx: &App) -> Task<()> {
    let interval = FRAME * frames;
    let elapsed = EPOCH.get_or_init(Instant::now).elapsed().as_nanos();
    let remaining = interval.as_nanos() - elapsed % interval.as_nanos();
    cx.background_executor()
        .timer(Duration::from_nanos(remaining as u64))
}

#[derive(Default)]
struct Beat {
    waiting: Vec<Step>,
    armed: bool,
    unseen: bool,
    struck: Option<Instant>,
    refreshes: u32,
    looked: Option<Instant>,
}

#[derive(Default)]
struct Beats {
    windows: HashMap<WindowId, Rc<RefCell<Beat>>>,
    covered: Option<Covered>,
    #[cfg(test)]
    clock: Option<Instant>,
}

impl Global for Beats {}

pub fn install_covered_check(covered: Covered, cx: &mut App) {
    cx.default_global::<Beats>().covered = Some(covered);
}

pub fn on_beat(window: &Window, cx: &mut App, step: impl FnOnce(&mut Window, &mut App) + 'static) {
    let id = window.window_handle().window_id();
    let known = cx.default_global::<Beats>().windows.get(&id).cloned();
    let beat = known.unwrap_or_else(|| {
        let open: Vec<WindowId> = cx.windows().iter().map(|open| open.window_id()).collect();
        let beat = Rc::<RefCell<Beat>>::default();
        let windows = &mut cx.default_global::<Beats>().windows;
        windows.retain(|known, _| open.contains(known));
        windows.insert(id, beat.clone());
        beat
    });
    beat.borrow_mut().waiting.push(Box::new(step));
    if !std::mem::replace(&mut beat.borrow_mut().armed, true) {
        await_refresh(beat, window);
    }
}

pub fn unseen(window: &Window, cx: &App) -> bool {
    let id = window.window_handle().window_id();
    !window.is_visible()
        || cx
            .try_global::<Beats>()
            .and_then(|beats| beats.windows.get(&id))
            .is_some_and(|beat| beat.borrow().unseen)
}

fn await_refresh(beat: Rc<RefCell<Beat>>, window: &Window) {
    window.on_next_frame(move |window, cx| refreshed(beat, window, cx));
}

fn refreshed(beat: Rc<RefCell<Beat>>, window: &mut Window, cx: &mut App) {
    let now = now(cx);
    let due = {
        let mut beat = beat.borrow_mut();
        beat.refreshes += 1;
        beat.struck
            .is_none_or(|struck| due(now.duration_since(struck), beat.refreshes))
    };
    if !due || !window.is_visible() {
        await_refresh(beat, window);
        return;
    }
    let looks = beat
        .borrow()
        .looked
        .is_none_or(|looked| now.duration_since(looked) >= LOOK);
    if looks {
        beat.borrow_mut().looked = Some(now);
        if covered(window, cx) {
            rest(beat, window, cx);
            return;
        }
    }
    let steps = {
        let mut beat = beat.borrow_mut();
        beat.armed = false;
        beat.struck = Some(now);
        beat.refreshes = 0;
        std::mem::take(&mut beat.waiting)
    };
    for step in steps {
        step(window, cx);
    }
}

fn now(cx: &App) -> Instant {
    #[cfg(test)]
    if let Some(clock) = cx.try_global::<Beats>().and_then(|beats| beats.clock) {
        return clock;
    }
    #[cfg(not(test))]
    let _ = cx;
    Instant::now()
}

fn due(elapsed: Duration, refreshes: u32) -> bool {
    elapsed + elapsed / (refreshes.max(1) * 2) >= BEAT.mul_f32(EARLY)
}

fn covered(window: &Window, cx: &App) -> bool {
    cx.try_global::<Beats>()
        .and_then(|beats| beats.covered)
        .is_some_and(|covered| covered(window))
}

fn rest(beat: Rc<RefCell<Beat>>, window: &Window, cx: &mut App) {
    beat.borrow_mut().unseen = true;
    let handle = window.window_handle();
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(PEEK).await;
            let beat = beat.clone();
            let still = handle.update(cx, |_, window, cx| {
                let still = covered(window, cx);
                if !still {
                    beat.borrow_mut().unseen = false;
                    await_refresh(beat, window);
                }
                still
            });
            if !still.unwrap_or(false) {
                return;
            }
        }
    })
    .detach();
}

#[derive(Clone, Default)]
pub struct Follow(Rc<Cell<bool>>);

impl Follow {
    pub fn next(&self, view: EntityId, window: &Window, cx: &mut App) {
        if self.0.replace(true) {
            return;
        }
        let waiting = self.0.clone();
        on_beat(window, cx, move |_, cx| {
            waiting.set(false);
            cx.notify(view);
        });
    }

    pub fn soon(&self, view: EntityId, shown_in: Option<AnyWindowHandle>, cx: &mut App) {
        let asked = shown_in.is_some_and(|shown_in| {
            shown_in
                .update(cx, |_, window, cx| self.next(view, window, cx))
                .is_ok()
        });
        if !asked {
            cx.notify(view);
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui::prelude::*;
    use gpui::{Context, Entity, TestAppContext, VisualTestContext, WindowVisibility, div};

    use super::*;

    thread_local! {
        static COVERED: Cell<bool> = const { Cell::new(false) };
    }

    struct Moving {
        following: Follow,
        renders: usize,
    }

    impl Render for Moving {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.renders += 1;
            self.following.next(cx.entity_id(), window, cx);
            self.following.next(cx.entity_id(), window, cx);
            div()
        }
    }

    fn moving(cx: &mut TestAppContext) -> (Entity<Moving>, &mut VisualTestContext) {
        COVERED.set(false);
        cx.update(|cx| install_covered_check(|_| COVERED.get(), cx));
        let (view, cx) = cx.add_window_view(|_, _| Moving {
            following: Follow::default(),
            renders: 0,
        });
        cx.run_until_parked();
        (view, cx)
    }

    fn pass(time: Duration, cx: &mut VisualTestContext) {
        cx.update(|_, cx| {
            let clock = &mut cx.default_global::<Beats>().clock;
            *clock.get_or_insert_with(Instant::now) += time;
        });
    }

    fn run(refresh: Duration, span: Duration, cx: &mut VisualTestContext) {
        let mut at = Duration::ZERO;
        while at < span {
            at += refresh;
            pass(refresh, cx);
            cx.update(|window, cx| window.simulate_next_frame(cx));
        }
    }

    fn strikes(rate: f64) -> f64 {
        let refresh = 1. / rate;
        let (mut struck, mut count) = (0u32, 0u32);
        for at in 1..=(rate * 10.) as u32 {
            let passed = at - struck;
            if due(Duration::from_secs_f64(refresh * f64::from(passed)), passed) {
                struck = at;
                count += 1;
            }
        }
        f64::from(count) / 10.
    }

    #[test]
    fn the_beat_stays_near_sixty_on_every_screen_and_lands_on_even_refreshes() {
        for (screen, wanted) in [
            (60., 60.),
            (75., 75.),
            (90., 90.),
            (120., 60.),
            (144., 72.),
            (165., 55.),
            (240., 60.),
            (299., 59.8),
            (360., 60.),
        ] {
            let struck = strikes(screen);
            assert!((struck - wanted).abs() < 0.5, "{struck} at {screen} Hz");
        }
    }

    #[gpui::test]
    fn a_fast_screen_draws_decoration_only_on_the_beat(cx: &mut TestAppContext) {
        let (view, cx) = moving(cx);
        let before = view.read_with(cx, |view, _| view.renders);
        run(
            Duration::from_secs_f64(1. / 299.),
            Duration::from_secs(1),
            cx,
        );
        let drawn = view.read_with(cx, |view, _| view.renders) - before;
        assert!((58..=61).contains(&drawn), "{drawn} frames in a second");
    }

    #[gpui::test]
    fn what_waits_for_the_beat_moves_in_one_frame(cx: &mut TestAppContext) {
        let (_, cx) = moving(cx);
        let struck = Rc::new(RefCell::new(Vec::new()));
        cx.update(|window, cx| {
            for step in 0..3 {
                let struck = struck.clone();
                on_beat(window, cx, move |_, _| struck.borrow_mut().push(step));
            }
        });
        for _ in 0..12 {
            pass(Duration::from_millis(4), cx);
            cx.update(|window, cx| window.simulate_next_frame(cx));
            let struck = struck.borrow().len();
            assert!(struck == 0 || struck == 3, "{struck} moved alone");
        }
        assert_eq!(*struck.borrow(), [0, 1, 2]);
    }

    #[gpui::test]
    fn an_unseen_window_draws_no_decoration_and_picks_it_up_again(cx: &mut TestAppContext) {
        let (view, cx) = moving(cx);
        let span = Duration::from_millis(400);
        let refresh = Duration::from_millis(5);
        let renders = |cx: &mut VisualTestContext| view.read_with(cx, |view, _| view.renders);

        COVERED.set(true);
        run(LOOK + refresh * 4, LOOK + refresh * 4, cx);
        run(refresh, span, cx);
        let resting = renders(cx);
        run(refresh, span, cx);
        assert_eq!(renders(cx), resting, "a covered window drew");
        assert!(cx.update(|window, cx| unseen(window, cx)));
        let asked = cx.update(|window, cx| window.simulate_next_frame(cx));
        assert_eq!(asked, 0, "a covered window asks for no frames");

        COVERED.set(false);
        cx.executor().advance_clock(PEEK);
        cx.run_until_parked();
        assert!(!cx.update(|window, cx| unseen(window, cx)));
        run(refresh, span, cx);
        assert!(renders(cx) > resting + 10);

        let window = cx.update(|window, _| window.window_handle());
        cx.simulate_window_visibility_change(window, WindowVisibility::Hidden);
        let hidden = renders(cx);
        run(refresh, span, cx);
        assert_eq!(renders(cx), hidden, "a hidden window drew");
        cx.simulate_window_visibility_change(window, WindowVisibility::Visible);
        run(refresh, span, cx);
        assert!(renders(cx) > hidden + 10);
    }
}
