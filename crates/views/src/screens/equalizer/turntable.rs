use std::sync::Arc;
use std::task::Poll;
use std::time::{Duration, Instant};

use gpui::accesskit::{Role, Toggled};
use gpui::prelude::*;
use gpui::{
    AnyElement, Bounds, Context, CursorStyle, DispatchPhase, EventEmitter, FocusHandle, Hitbox,
    HitboxBehavior, KeyUpEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    Point, RenderImage, SharedString, StyleRefinement, Window, canvas, div, px, relative,
    transparent_black,
};
use i18n::t;
use input::{HoldRecord, TURNTABLE_CONTEXT};
use ui::{ActiveTheme as _, SelectLeft, SelectRight, Spun, VINYL_WIDTH, Vinyl, cover_image};

use super::matching::Hearing;
use super::platter::{Platter, swept};
use super::toolbar::holds;
use crate::shared::animation::Follow;

const SIZE: Pixels = px(200.);
const LEAST: f32 = 0.18;
const COVER: f32 = 0.4;
const ARM: Duration = Duration::from_millis(350);
const TAP: Duration = Duration::from_millis(250);

pub(super) struct Turntable {
    focus: FocusHandle,
    platter: Platter,
    vinyl: Vinyl,
    grip: Option<Grip>,
    hearing: Hearing,
    cover: Option<SharedString>,
    art: Option<Art>,
    drawn: Option<Instant>,
    arm: f32,
    following: Follow,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Touch {
    Grabbed,
    Moved(f32),
    Released,
}

impl EventEmitter<Touch> for Turntable {}

struct Art {
    cover: SharedString,
    image: Option<Arc<RenderImage>>,
}

enum Grip {
    Mouse { at: (f32, f32), since: Instant },
    Keys,
    Tap(Instant),
}

impl Turntable {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        cx.on_blur(&focus, window, |this, _, cx| {
            this.let_go(cx);
        })
        .detach();
        cx.observe_window_activation(window, |this, window, cx| {
            if !window.is_window_active() {
                this.let_go(cx);
            }
        })
        .detach();
        cx.on_release(|this, cx| this.vinyl.release(cx)).detach();
        Self {
            focus,
            platter: Platter::default(),
            vinyl: Vinyl::default(),
            grip: None,
            hearing: Hearing::Nothing,
            cover: None,
            art: None,
            drawn: None,
            arm: 0.,
            following: Follow::default(),
        }
    }

    pub(super) fn placed() -> StyleRefinement {
        StyleRefinement::default().w(SIZE * VINYL_WIDTH).h(SIZE)
    }

    pub(super) fn follow(
        &mut self,
        hearing: Hearing,
        cover: Option<SharedString>,
        cx: &mut Context<Self>,
    ) {
        if hearing == self.hearing && cover == self.cover {
            return;
        }
        self.hearing = hearing;
        self.cover = cover;
        if !self.ready() {
            self.let_go(cx);
        }
        cx.notify();
    }

    pub(super) fn let_go(&mut self, cx: &mut Context<Self>) -> bool {
        let held = self.grip.is_some();
        if held {
            self.lift(cx);
            cx.emit(Touch::Released);
        }
        held
    }

    pub(super) fn held(&self) -> bool {
        self.grip.is_some()
    }

    pub(super) fn taken_off(&mut self, cx: &mut Context<Self>) {
        if self.grip.is_some() {
            self.lift(cx);
        }
    }

    fn lift(&mut self, cx: &mut Context<Self>) {
        let rested = match self.grip.take() {
            Some(Grip::Mouse { since, .. }) => since.elapsed().as_secs_f64(),
            _ => f64::INFINITY,
        };
        self.platter.let_go(rested);
        self.drawn = None;
        cx.notify();
    }

    fn ready(&self) -> bool {
        self.hearing == Hearing::Music
    }

    fn grab(&mut self, grip: Grip, cx: &mut Context<Self>) {
        if !self.ready() {
            return;
        }
        if !self.platter.held() {
            self.platter.grab();
            cx.emit(Touch::Grabbed);
        }
        self.grip = Some(grip);
        cx.notify();
    }

    fn drag(&mut self, to: (f32, f32), cx: &mut Context<Self>) {
        let Some(Grip::Mouse { at, since }) = &mut self.grip else {
            return;
        };
        let by = swept(*at, to, LEAST * (SIZE / px(1.)) / 2.);
        let spent = since.elapsed();
        *at = to;
        *since = Instant::now();
        self.platter.drag(by, spent.as_secs_f64());
        self.post(cx);
        cx.notify();
    }

    fn post(&self, cx: &mut Context<Self>) {
        cx.emit(Touch::Moved(self.platter.seconds()));
    }

    fn nudge(&mut self, steps: f64, cx: &mut Context<Self>) {
        let resting = Grip::Tap(Instant::now() + TAP);
        match self.grip {
            Some(Grip::Mouse { .. }) => return,
            Some(Grip::Keys) => {}
            Some(Grip::Tap(_)) | None => self.grab(resting, cx),
        }
        if self.grip.is_some() {
            self.platter.nudge(steps);
            cx.notify();
        }
    }

    fn advance(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = Instant::now();
        let seconds = self
            .drawn
            .map_or(0., |drawn| now.duration_since(drawn).as_secs_f64());
        let still = cx.reduce_motion();
        self.platter.drive(self.ready() && !still);
        if still {
            self.platter.rest();
        }
        let nudged = self.platter.nudging();
        self.platter.advance(seconds);
        if nudged {
            self.post(cx);
        }
        let goal = f32::from(u8::from(self.ready()));
        let step = seconds as f32 / ARM.as_secs_f32();
        self.arm = match still {
            true => goal,
            false => self.arm + (goal - self.arm).clamp(-step, step),
        };
        let tapping = match self.grip {
            Some(Grip::Tap(until)) => {
                if now >= until && !self.platter.nudging() {
                    self.let_go(cx);
                }
                true
            }
            _ => false,
        };
        let moving = tapping || self.platter.moving() || self.arm != goal;
        self.drawn = moving.then_some(now);
        match moving {
            true if self.grip.is_some() => window.request_animation_frame(),
            true => self.following.next(cx.entity_id(), window, cx),
            false => {}
        }
    }

    fn art(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Arc<RenderImage>> {
        let Some(cover) = &self.cover else {
            self.art = None;
            return None;
        };
        if self.art.as_ref().is_none_or(|art| art.cover != *cover)
            && let Poll::Ready(image) = cover_image(cover, SIZE * COVER, window, cx)
        {
            self.art = Some(Art {
                cover: cover.clone(),
                image,
            });
        }
        self.art.as_ref()?.image.clone()
    }

    fn hand(&self, cx: &mut Context<Self>) -> AnyElement {
        let this = cx.entity();
        let ready = self.ready();
        let dragged = matches!(self.grip, Some(Grip::Mouse { .. }));
        canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |_, hitbox: Hitbox, window, _| {
                match (dragged, ready) {
                    (true, _) => window.set_window_cursor_style(CursorStyle::ClosedHand),
                    (false, true) => window.set_cursor_style(CursorStyle::OpenHand, &hitbox),
                    (false, false) => {}
                }
                let from_middle = {
                    let hitbox = hitbox.clone();
                    move |position: Point<Pixels>, window: &Window| {
                        let bounds: Bounds<Pixels> = window.hitbox_bounds(&hitbox);
                        let away = position - bounds.center();
                        (away.x / px(1.), away.y / px(1.))
                    }
                };
                window.on_mouse_event({
                    let (this, from_middle) = (this.clone(), from_middle.clone());
                    move |event: &MouseDownEvent, phase, window, cx| {
                        if phase != DispatchPhase::Bubble
                            || event.button != MouseButton::Left
                            || !hitbox.is_hovered(window)
                        {
                            return;
                        }
                        let at = from_middle(event.position, window);
                        if at.0.hypot(at.1) > SIZE / px(2.) {
                            return;
                        }
                        this.update(cx, |this, cx| {
                            window.focus(&this.focus, cx);
                            let since = Instant::now();
                            this.grab(Grip::Mouse { at, since }, cx);
                        });
                    }
                });
                window.on_mouse_event({
                    let this = this.clone();
                    move |event: &MouseMoveEvent, phase, window, cx| {
                        let held = matches!(this.read(cx).grip, Some(Grip::Mouse { .. }));
                        if phase != DispatchPhase::Capture || !held {
                            return;
                        }
                        let to = from_middle(event.position, window);
                        this.update(cx, |this, cx| match event.pressed_button {
                            Some(MouseButton::Left) => this.drag(to, cx),
                            _ => _ = this.let_go(cx),
                        });
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    let held = matches!(this.read(cx).grip, Some(Grip::Mouse { .. }));
                    if phase == DispatchPhase::Capture && held && event.button == MouseButton::Left
                    {
                        this.update(cx, |this, cx| this.let_go(cx));
                    }
                });
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size(SIZE)
        .into_any_element()
    }
}

impl Render for Turntable {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.advance(window, cx);
        let theme = *cx.theme();
        let cover = self.art(window, cx);
        let held = self.grip.is_some();
        let spun = Spun {
            size: SIZE,
            turns: self.platter.turns(),
            cover,
            arm: self.arm,
            lit: held,
        };
        let record = self.vinyl.show(spun, window, cx);
        div()
            .id("equalizer-turntable")
            .role(Role::Button)
            .aria_label(t!("equalizer-deck-record"))
            .aria_description(t!("equalizer-deck-keys"))
            .aria_toggled(Toggled::from(held))
            .key_context(TURNTABLE_CONTEXT)
            .track_focus(&self.focus)
            .tab_index(0)
            .relative()
            .w(relative(1.))
            .h(SIZE)
            .on_action(cx.listener(|this, _: &HoldRecord, _, cx| {
                if !matches!(this.grip, Some(Grip::Mouse { .. } | Grip::Keys)) {
                    this.grab(Grip::Keys, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &SelectLeft, _, cx| this.nudge(-1., cx)))
            .on_action(cx.listener(|this, _: &SelectRight, _, cx| this.nudge(1., cx)))
            .on_key_up(cx.listener(|this, event: &KeyUpEvent, _, cx| {
                if holds(&event.keystroke.key) && matches!(this.grip, Some(Grip::Keys)) {
                    this.let_go(cx);
                }
            }))
            .child(record)
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size(SIZE)
                    .rounded_full()
                    .border_2()
                    .border_color(transparent_black())
                    .when(self.focus.is_focused(window), |ring| {
                        ring.when(window.last_input_was_keyboard(), |ring| {
                            ring.border_color(theme.primary)
                        })
                    }),
            )
            .child(self.hand(cx))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::rc::Rc;

    use gpui::{Entity, Keystroke, Modifiers, TestAppContext, VisualTestContext, point};

    use super::*;

    type Heard = Rc<RefCell<Vec<Touch>>>;

    struct Page {
        turntable: Entity<Turntable>,
        other: FocusHandle,
        renders: usize,
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.renders += 1;
            div()
                .size_full()
                .key_context(input::WORKSPACE_CONTEXT)
                .child(div().h(px(10.)).track_focus(&self.other))
                .child(self.turntable.clone().cached(Turntable::placed()))
        }
    }

    fn page(cx: &mut TestAppContext) -> (Entity<Page>, Heard, &mut VisualTestContext) {
        cx.update(|cx| {
            cx.set_global(ui::Theme::dark());
            let bindings = input::bindings(&BTreeMap::new(), cx);
            cx.bind_keys(bindings);
        });
        let (page, cx) = cx.add_window_view(|window, cx| Page {
            turntable: cx.new(|cx| Turntable::new(window, cx)),
            other: cx.focus_handle(),
            renders: 0,
        });
        let heard = Heard::default();
        let turntable = page.read_with(cx, |page, _| page.turntable.clone());
        cx.update(|window, cx| {
            window.activate_window();
            let heard = heard.clone();
            cx.subscribe(&turntable, move |_, touch, _| {
                heard.borrow_mut().push(*touch);
            })
            .detach();
            turntable.update(cx, |turntable, cx| {
                turntable.follow(Hearing::Music, None, cx);
            });
        });
        cx.run_until_parked();
        (page, heard, cx)
    }

    fn spot(x: f32, y: f32) -> Point<Pixels> {
        point(px(100. + x), px(110. + y))
    }

    fn drag(cx: &mut VisualTestContext, x: f32, y: f32) {
        cx.simulate_mouse_move(spot(x, y), MouseButton::Left, Modifiers::default());
    }

    fn press(cx: &mut VisualTestContext, x: f32, y: f32) {
        cx.simulate_mouse_down(spot(x, y), MouseButton::Left, Modifiers::default());
    }

    fn last(heard: &Heard) -> Option<Touch> {
        heard.borrow().last().copied()
    }

    #[gpui::test]
    fn a_drag_round_the_record_moves_the_music_and_letting_go_anywhere_ends_it(
        cx: &mut TestAppContext,
    ) {
        let (_, heard, cx) = page(cx);
        press(cx, 95., 95.);
        assert!(heard.borrow().is_empty(), "the corner is not the record");
        press(cx, 60., 0.);
        assert_eq!(last(&heard), Some(Touch::Grabbed));
        drag(cx, 45., 45.);
        drag(cx, 0., 60.);
        let Some(Touch::Moved(seconds)) = last(&heard) else {
            panic!("the drag was not heard");
        };
        assert!((seconds - 0.27).abs() < 0.01, "{seconds}");
        drag(cx, 700., 0.);
        let Some(Touch::Moved(seconds)) = last(&heard) else {
            panic!("the drag ended at the edge");
        };
        assert!(seconds.abs() < 0.01, "{seconds}");
        cx.simulate_mouse_up(spot(700., 0.), MouseButton::Left, Modifiers::default());
        assert_eq!(last(&heard), Some(Touch::Released));
        let count = heard.borrow().len();
        drag(cx, 10., 40.);
        assert_eq!(heard.borrow().len(), count);
    }

    #[gpui::test]
    fn a_lost_button_a_lost_focus_and_silence_let_go(cx: &mut TestAppContext) {
        let (page, heard, cx) = page(cx);
        press(cx, 0., 60.);
        assert_eq!(last(&heard), Some(Touch::Grabbed));
        cx.simulate_mouse_move(spot(0., 50.), None, Modifiers::default());
        assert_eq!(last(&heard), Some(Touch::Released));

        press(cx, 0., 60.);
        assert_eq!(last(&heard), Some(Touch::Grabbed));
        cx.update(|window, cx| {
            let other = page.read(cx).other.clone();
            window.focus(&other, cx);
        });
        cx.run_until_parked();
        assert_eq!(last(&heard), Some(Touch::Released));

        press(cx, 0., 60.);
        let turntable = page.read_with(cx, |page, _| page.turntable.clone());
        turntable.update(cx, |turntable, cx| {
            turntable.follow(Hearing::Nothing, None, cx)
        });
        cx.run_until_parked();
        assert_eq!(last(&heard), Some(Touch::Released));
        let count = heard.borrow().len();
        press(cx, 0., 60.);
        assert_eq!(heard.borrow().len(), count, "nothing plays to be grabbed");
    }

    #[gpui::test]
    fn the_keyboard_holds_and_nudges_the_record(cx: &mut TestAppContext) {
        let (page, heard, cx) = page(cx);
        cx.update(|window, cx| {
            let focus = page.read(cx).turntable.read(cx).focus.clone();
            window.focus(&focus, cx);
        });
        cx.run_until_parked();
        cx.simulate_keystrokes("space space");
        assert_eq!(*heard.borrow(), [Touch::Grabbed]);
        cx.simulate_keystrokes("left");
        for _ in 0..6 {
            std::thread::sleep(Duration::from_millis(25));
            cx.update(|window, cx| window.simulate_next_frame(cx));
            cx.run_until_parked();
        }
        let Some(Touch::Moved(seconds)) = last(&heard) else {
            panic!("the arrow was not heard");
        };
        assert!((seconds + 0.0675).abs() < 1e-3, "{seconds}");
        cx.simulate_event(KeyUpEvent {
            keystroke: Keystroke::parse("space").unwrap(),
        });
        assert_eq!(last(&heard), Some(Touch::Released));

        heard.borrow_mut().clear();
        cx.simulate_keystrokes("right");
        assert_eq!(heard.borrow().first(), Some(&Touch::Grabbed));
        for _ in 0..16 {
            std::thread::sleep(Duration::from_millis(25));
            cx.update(|window, cx| window.simulate_next_frame(cx));
            cx.run_until_parked();
        }
        assert_eq!(last(&heard), Some(Touch::Released));
    }

    fn frames(page: &Entity<Page>, refreshes: usize, cx: &mut VisualTestContext) -> usize {
        let before = page.read_with(cx, |page, _| page.renders);
        for _ in 0..refreshes {
            std::thread::sleep(Duration::from_millis(3));
            cx.update(|window, cx| window.simulate_next_frame(cx));
        }
        page.read_with(cx, |page, _| page.renders) - before
    }

    #[gpui::test]
    fn a_turning_record_draws_on_the_beat_and_a_stopped_one_not_at_all(cx: &mut TestAppContext) {
        let (page, _, cx) = page(cx);
        let started = Instant::now();
        let turning = frames(&page, 150, cx);
        let most = started.elapsed().as_secs_f64() * 66.;
        assert!(turning > 10 && turning as f64 <= most, "{turning} frames");

        press(cx, 60., 0.);
        frames(&page, 20, cx);
        assert_eq!(
            frames(&page, 40, cx),
            0,
            "a held record moves with the hand"
        );
        cx.simulate_mouse_up(spot(60., 0.), MouseButton::Left, Modifiers::default());
        assert!(frames(&page, 60, cx) > 3);

        let turntable = page.read_with(cx, |page, _| page.turntable.clone());
        turntable.update(cx, |turntable, cx| {
            turntable.follow(Hearing::Nothing, None, cx)
        });
        std::thread::sleep(Duration::from_millis(50));
        frames(&page, 500, cx);
        assert_eq!(frames(&page, 60, cx), 0, "silence stops the record");
    }
}
