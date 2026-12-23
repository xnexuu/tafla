use std::time::{Duration, Instant};

use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{
    ClickEvent, Context, Div, Entity, FocusHandle, MouseButton, SharedString, Window, div,
    relative, svg, transparent_black,
};
use i18n::t;
use input::KNOB_CONTEXT;
use state::Effects;
use ui::{
    ActiveTheme as _, Button, Label, Scrubber, ScrubberState, SelectFirst, SelectLeft, SelectRight,
    Text,
};

use super::sliders::{TICK, doubled, tick};

const DETENT: f32 = 0.05;
const STEP: f32 = 0.1;
const RETURN: Duration = Duration::from_millis(200);
const TRACK: f32 = 2.;
const THUMB: f32 = 1.8;

pub(super) struct DjKnob {
    effects: Entity<Effects>,
    slider: ScrubberState,
    focus: FocusHandle,
    grabbed: bool,
    last: f32,
    returning: Option<(Instant, f32)>,
}

impl DjKnob {
    pub(super) fn new(effects: Entity<Effects>, cx: &mut Context<Self>) -> Self {
        cx.observe(&effects, |this, effects, cx| {
            let place = effects.read(cx).knob();
            if place == 0. && this.last != 0. && !this.grabbed && !cx.reduce_motion() {
                this.returning = Some((Instant::now(), this.last));
            }
            if place != 0. {
                this.returning = None;
            }
            this.last = place;
            cx.notify();
        })
        .detach();
        Self {
            effects,
            slider: ScrubberState::new("equalizer-knob-slider"),
            focus: cx.focus_handle(),
            grabbed: false,
            last: 0.,
            returning: None,
        }
    }

    fn moved(&mut self, fraction: f32, cx: &mut Context<Self>) {
        let place = placed(fraction);
        let grabbed = self.grabbed;
        self.effects.update(cx, |effects, cx| match grabbed {
            true => effects.turn_knob(place, cx),
            false => effects.park_knob(place, cx),
        });
    }

    fn step(&mut self, by: f32, cx: &mut Context<Self>) {
        self.effects.update(cx, |effects, cx| {
            let place = ((effects.knob() + by) / STEP).round() * STEP;
            effects.park_knob(place.clamp(-1., 1.), cx)
        });
    }

    fn centre(&mut self, cx: &mut Context<Self>) {
        self.effects
            .update(cx, |effects, cx| effects.centre_knob(cx));
    }

    fn let_go(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.grabbed) {
            self.effects
                .update(cx, |effects, cx| effects.let_go_of_knob(cx));
        }
    }

    fn shown(&mut self, window: &mut Window, cx: &mut Context<Self>) -> f32 {
        let Some((since, from)) = self.returning else {
            return self.effects.read(cx).knob();
        };
        let done = since.elapsed().as_secs_f32() / RETURN.as_secs_f32();
        if done >= 1. {
            self.returning = None;
            return 0.;
        }
        window.request_animation_frame();
        from * (1. - done * done * (3. - 2. * done))
    }

    fn end(&self, text: SharedString, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        div()
            .flex_none()
            .whitespace_nowrap()
            .text_size(theme.text(Text::Small))
            .text_color(theme.muted_foreground)
            .child(text)
    }
}

impl Render for DjKnob {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let place = self.shown(window, cx);
        let hold = self.effects.read(cx).holds_knob();
        let name = t!("equalizer-knob");
        let percent = t!("unit-percent", value = (place.abs() * 100.).round() as i64);
        let spoken: SharedString = match place {
            0. => t!("equalizer-knob-centre"),
            ..0. => format!("{}, {percent}", t!("equalizer-knob-muffled")).into(),
            _ => format!("{}, {percent}", t!("equalizer-knob-thin")).into(),
        };
        let ink = match place == 0. {
            true => theme.muted_foreground,
            false => theme.foreground,
        };
        let slider = div()
            .id("equalizer-knob")
            .role(Role::Group)
            .aria_label(name.clone())
            .key_context(KNOB_CONTEXT)
            .track_focus(&self.focus)
            .tab_index(0)
            .relative()
            .flex_1()
            .min_w_0()
            .rounded(theme.radius)
            .border_1()
            .border_color(transparent_black())
            .focus_visible(|style| style.border_color(theme.primary))
            .on_action(cx.listener(|this, _: &SelectLeft, _, cx| this.step(-STEP, cx)))
            .on_action(cx.listener(|this, _: &SelectRight, _, cx| this.step(STEP, cx)))
            .on_action(cx.listener(|this, _: &SelectFirst, _, cx| this.centre(cx)))
            .capture_any_mouse_down(cx.listener(|this, event: &gpui::MouseDownEvent, _, _| {
                this.grabbed |= event.button == MouseButton::Left;
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.let_go(cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.let_go(cx)),
            )
            .on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                if doubled(event) {
                    this.centre(cx);
                }
            }))
            .child(
                tick(cx)
                    .top_0()
                    .bottom_0()
                    .left(relative(0.5))
                    .ml(-TICK / 2.)
                    .w(TICK),
            )
            .child(
                Scrubber::new(&self.slider, fraction(place))
                    .name(name.clone())
                    .value(spoken)
                    .filled_from(0.5)
                    .thickness(TRACK)
                    .thumb_scale(THUMB)
                    .colors(theme.primary, theme.muted, theme.foreground)
                    .on_move(cx.listener(|this, fraction: &f32, _, cx| this.moved(*fraction, cx))),
            );
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        svg()
                            .path(icons::path("icons/funnel.svg"))
                            .size(theme.text(Text::Body))
                            .flex_none()
                            .text_color(ink),
                    )
                    .child(Label::new(name).flex_1().min_w_0().truncate())
                    .child(
                        Button::new("equalizer-knob-hold")
                            .outline()
                            .small()
                            .label(t!("equalizer-knob-hold"))
                            .tooltip("equalizer-knob-hold-detail")
                            .selected(hold)
                            .toggled(hold)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.effects
                                    .update(cx, |effects, cx| effects.hold_knob(!hold, cx))
                            })),
                    ),
            )
            .child(
                Label::new(t!("equalizer-knob-detail"))
                    .spoken("equalizer-knob-detail")
                    .text_size(theme.text(Text::Small))
                    .text_color(theme.muted_foreground),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(self.end(t!("equalizer-knob-muffled"), cx))
                    .child(slider)
                    .child(self.end(t!("equalizer-knob-thin"), cx)),
            )
    }
}

fn placed(fraction: f32) -> f32 {
    let place = fraction * 2. - 1.;
    let past = (place.abs() - DETENT).max(0.) / (1. - DETENT);
    match past > 0. {
        true => past.copysign(place),
        false => 0.,
    }
}

fn fraction(place: f32) -> f32 {
    let detent = DETENT * (place.abs() / DETENT).min(1.);
    let reach = detent + place.abs() * (1. - DETENT);
    (1. + reach.min(1.).copysign(place)) / 2.
}
