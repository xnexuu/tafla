use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, SharedString, Window, div, svg};
use i18n::t;
use music::effects::{COUNT, Effect, TURNS};
use ui::{ActiveTheme as _, Button, Label, Room, Scrubber, ScrubberState, Switch, Text, tabular};

use super::{EqualizerView, Reach, surface};
use crate::screens::settings;

const VALUE: f32 = 0.4;
const TRACK: f32 = 1.5;
const THUMB: f32 = 1.3;
const REST_INK: f32 = 0.5;

struct Face {
    icon: &'static str,
    name: &'static str,
    detail: &'static str,
}

fn face(effect: Effect) -> Face {
    let (icon, name, detail) = match effect {
        Effect::Circling => (
            "icons/headphones.svg",
            "equalizer-effect-circling",
            "equalizer-effect-circling-detail",
        ),
        Effect::Reverb => (
            "icons/audio-lines.svg",
            "equalizer-effect-reverb",
            "equalizer-effect-reverb-detail",
        ),
        Effect::NextDoor => (
            "icons/house.svg",
            "equalizer-effect-next-door",
            "equalizer-effect-next-door-detail",
        ),
        Effect::LoFi => (
            "icons/disc-3.svg",
            "equalizer-effect-lofi",
            "equalizer-effect-lofi-detail",
        ),
        Effect::Subwoofer => (
            "icons/volume-2.svg",
            "equalizer-effect-subwoofer",
            "equalizer-effect-subwoofer-detail",
        ),
        Effect::NightMode => (
            "icons/moon.svg",
            "equalizer-effect-night-mode",
            "equalizer-effect-night-mode-detail",
        ),
        Effect::Karaoke => (
            "icons/mic-vocal.svg",
            "equalizer-effect-karaoke",
            "equalizer-effect-karaoke-detail",
        ),
        Effect::Pump => (
            "icons/arrow-up-down.svg",
            "equalizer-effect-pump",
            "equalizer-effect-pump-detail",
        ),
    };
    Face { icon, name, detail }
}

pub(crate) fn effect_name(effect: Effect) -> SharedString {
    i18n::lookup(face(effect).name, None)
}

pub(crate) fn effects_text() -> SharedString {
    Effect::SHOWN
        .into_iter()
        .map(face)
        .flat_map(|face| [face.name, face.detail])
        .chain([
            "equalizer-tempo",
            "equalizer-tempo-detail",
            "equalizer-tempo-fast",
            "equalizer-tempo-slowed",
            "equalizer-deck",
            "equalizer-deck-detail",
            "equalizer-knob",
            "equalizer-knob-detail",
        ])
        .map(|key| i18n::lookup(key, None).to_string())
        .collect::<Vec<_>>()
        .join(" ")
        .into()
}

pub(super) struct Strengths {
    of: [ScrubberState; COUNT],
    turn: ScrubberState,
}

impl Default for Strengths {
    fn default() -> Self {
        Self {
            of: Effect::ALL.map(|effect| {
                ScrubberState::new(format!("equalizer-effect-{}-strength", effect.id()))
            }),
            turn: ScrubberState::new("equalizer-effect-circling-turn"),
        }
    }
}

impl EqualizerView {
    pub(super) fn effects(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.theme();
        let columns = match settings::Layout::of(window, cx).room().fits(Room::Roomy) {
            true => 2,
            false => 1,
        };
        let reaches = matches!(
            self.reach(cx),
            Some(Reach::EqualizerOff | Reach::Waiting | Reach::Active)
        );
        div()
            .id("equalizer-effects")
            .role(Role::Group)
            .aria_label(t!("equalizer-effects"))
            .flex()
            .flex_col()
            .gap_3()
            .child(self.tempo_card(cx))
            .child(
                div()
                    .grid()
                    .grid_cols(columns)
                    .gap_3()
                    .children(Effect::SHOWN.map(|effect| self.effect_card(effect, cx))),
            )
            .child(self.all_off(cx))
            .when(reaches, |this| {
                this.child(
                    Label::new(t!("equalizer-effects-spotify"))
                        .spoken("equalizer-effects-spotify")
                        .text_size(theme.text(Text::Small))
                        .text_color(theme.muted_foreground),
                )
            })
            .into_any_element()
    }

    fn all_off(&self, cx: &mut Context<Self>) -> Div {
        div().flex().justify_end().child(
            Button::new("equalizer-effects-off")
                .ghost()
                .small()
                .label(t!("equalizer-effects-off"))
                .disabled(self.effects.read(cx).untouched())
                .on_click(cx.listener(|this, _, _, cx| {
                    this.effects
                        .update(cx, |effects, cx| effects.turn_all_off(cx))
                })),
        )
    }

    fn effect_card(&self, effect: Effect, cx: &mut Context<Self>) -> Div {
        let theme = *cx.theme();
        let dose = self.effects.read(cx).dose(effect);
        let Face { icon, name, detail } = face(effect);
        let name = i18n::lookup(name, None);
        let on = dose.on();
        let shown = t!(
            "unit-percent",
            value = (dose.strength() * 100.).round() as i64
        );
        let ink = match on {
            true => theme.foreground,
            false => theme.muted_foreground,
        };
        surface(cx)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        svg()
                            .path(icons::path(icon))
                            .size(theme.text(Text::Heading))
                            .flex_none()
                            .text_color(ink),
                    )
                    .child(Label::new(name.clone()).flex_1().min_w_0().truncate())
                    .child(
                        Switch::new(("equalizer-effect", effect as usize), on)
                            .name(name.clone())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.effects
                                    .update(cx, |effects, cx| effects.set_on(effect, !on, cx))
                            })),
                    ),
            )
            .child(
                Label::new(i18n::lookup(detail, None))
                    .spoken(detail)
                    .flex_1()
                    .text_size(theme.text(Text::Small))
                    .text_color(theme.muted_foreground),
            )
            .child(self.slider_row(
                &self.strengths.of[effect as usize],
                Slide {
                    label: (effect == Effect::Circling).then(|| t!("equalizer-effect-power")),
                    name: t!("equalizer-effect-strength", name = name.to_string()),
                    share: dose.strength(),
                    shown,
                    on,
                },
                move |this, share, cx| {
                    let strength = (share * 100.).round() / 100.;
                    this.effects.update(cx, |effects, cx| {
                        effects.glide_strength(effect, strength, cx)
                    });
                },
                cx,
            ))
            .when(effect == Effect::Circling, |card| {
                let turn = self.effects.read(cx).turn();
                card.child(self.slider_row(
                    &self.strengths.turn,
                    Slide {
                        label: Some(t!("equalizer-effect-pace")),
                        name: t!("equalizer-effect-pace-name"),
                        share: turn_share(turn),
                        shown: t!("equalizer-effect-pace-value", seconds = turn.round() as i64),
                        on,
                    },
                    |this, share, cx| {
                        this.effects
                            .update(cx, |effects, cx| effects.glide_turn(turn_at(share), cx));
                    },
                    cx,
                ))
            })
    }

    fn slider_row(
        &self,
        state: &ScrubberState,
        slide: Slide,
        moved: impl Fn(&mut Self, f32, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = *cx.theme();
        let Slide {
            label,
            name,
            share,
            shown,
            on,
        } = slide;
        let small = theme.text(Text::Small);
        div()
            .flex()
            .items_center()
            .gap_3()
            .when_some(label, |row, label| {
                row.child(
                    div()
                        .flex_none()
                        .w(theme.metrics.cover * VALUE)
                        .text_size(small)
                        .text_color(theme.muted_foreground)
                        .child(label),
                )
            })
            .child(
                div().flex_1().min_w_0().child(
                    Scrubber::new(state, share)
                        .name(name)
                        .value(shown.clone())
                        .enabled(on)
                        .thickness(TRACK)
                        .thumb_scale(THUMB)
                        .colors(
                            match on {
                                true => theme.primary,
                                false => theme.muted_foreground.opacity(REST_INK),
                            },
                            theme.muted,
                            theme.foreground,
                        )
                        .on_move(
                            cx.listener(move |this, share: &f32, _, cx| moved(this, *share, cx)),
                        ),
                ),
            )
            .child(
                div()
                    .flex_none()
                    .w(theme.metrics.cover * VALUE)
                    .text_right()
                    .whitespace_nowrap()
                    .font_features(tabular())
                    .text_size(small)
                    .text_color(theme.muted_foreground)
                    .child(shown),
            )
    }
}

struct Slide {
    label: Option<SharedString>,
    name: SharedString,
    share: f32,
    shown: SharedString,
    on: bool,
}

fn turn_at(share: f32) -> f32 {
    let (fast, slow) = (*TURNS.start(), *TURNS.end());
    slow * (fast / slow).powf(share.clamp(0., 1.))
}

fn turn_share(turn: f32) -> f32 {
    let (fast, slow) = (*TURNS.start(), *TURNS.end());
    (turn / slow).ln() / (fast / slow).ln()
}
