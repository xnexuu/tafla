use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{ClickEvent, Context, Div, SharedString, div, relative, svg};
use i18n::t;
use music::speed::{PITCHES, SPEEDS, Tempo};
use state::{PaceBound, Sonora, TempoPick};
use ui::{ActiveTheme as _, Button, Label, Scrubber, ScrubberState, Switch, Text, tabular};

use super::sliders::{TICK, doubled, signed, tick};
use super::{EqualizerView, surface};

const NAME: f32 = 0.6;
const VALUE: f32 = 0.6;
const TRACK: f32 = 1.5;
const THUMB: f32 = 1.3;
const REST_INK: f32 = 0.5;
const SPEED_PULL: f32 = 0.015;
const PITCH_PULL: f32 = 0.15;

pub(super) struct TempoSliders {
    speed: ScrubberState,
    pitch: ScrubberState,
}

impl Default for TempoSliders {
    fn default() -> Self {
        Self {
            speed: ScrubberState::new("equalizer-tempo-speed"),
            pitch: ScrubberState::new("equalizer-tempo-pitch"),
        }
    }
}

#[derive(Clone, Copy)]
enum Axis {
    Speed,
    Pitch,
}

impl Axis {
    fn key(self) -> &'static str {
        match self {
            Self::Speed => "equalizer-tempo-speed",
            Self::Pitch => "equalizer-tempo-pitch",
        }
    }

    fn share(self, tempo: Tempo) -> f32 {
        let (value, range) = match self {
            Self::Speed => (tempo.speed(), SPEEDS),
            Self::Pitch => (tempo.pitch(), PITCHES),
        };
        ((value - range.start()) / (range.end() - range.start())).clamp(0., 1.)
    }

    fn moved(self, tempo: Tempo, share: f32) -> Tempo {
        let (range, usual, pull) = match self {
            Self::Speed => (SPEEDS, 1., SPEED_PULL),
            Self::Pitch => (PITCHES, 0., PITCH_PULL),
        };
        let value = range.start() + (range.end() - range.start()) * share.clamp(0., 1.);
        let value = match (value - usual).abs() < pull {
            true => usual,
            false => value,
        };
        self.at(tempo, value)
    }

    fn at(self, tempo: Tempo, value: f32) -> Tempo {
        match self {
            Self::Speed => tempo.at_speed(value),
            Self::Pitch => tempo.at_pitch(value),
        }
    }

    fn usual(self, tempo: Tempo) -> Tempo {
        match self {
            Self::Speed => tempo.at_speed(1.),
            Self::Pitch => tempo.at_pitch(0.),
        }
    }

    fn shown(self, tempo: Tempo) -> SharedString {
        match self {
            Self::Speed => t!(
                "unit-percent",
                value = (tempo.speed() * 100.).round() as i64
            ),
            Self::Pitch => t!(
                "equalizer-tempo-semitones",
                value = signed(f64::from(tempo.pitch()))
            ),
        }
    }
}

fn pick_key(pick: TempoPick) -> &'static str {
    match pick {
        TempoPick::Usual => "equalizer-tempo-usual",
        TempoPick::Fast => "equalizer-tempo-fast",
        TempoPick::Slowed => "equalizer-tempo-slowed",
    }
}

fn pickable(pick: TempoPick, picked: Option<TempoPick>, free: bool) -> bool {
    free || (pick == TempoPick::Usual && picked == Some(TempoPick::Slowed))
}

impl EqualizerView {
    pub(super) fn pace_bound(&self, cx: &gpui::App) -> Option<PaceBound> {
        Sonora::global(cx).playback.read(cx).pace_bound(cx)
    }

    pub(super) fn tempo_card(&self, cx: &mut Context<Self>) -> Div {
        let theme = *cx.theme();
        let effects = self.effects.read(cx);
        let (tempo, picked) = (effects.tempo(), effects.picked_tempo());
        let bound = self.pace_bound(cx);
        let free = bound.is_none();
        let small = theme.text(Text::Small);
        let ink = match free && tempo.changes() {
            true => theme.foreground,
            false => theme.muted_foreground,
        };
        let said = bound.map_or("equalizer-tempo-detail", PaceBound::key);
        let picks = [TempoPick::Usual, TempoPick::Fast, TempoPick::Slowed].map(|pick| {
            Button::new(pick_key(pick))
                .small()
                .outline()
                .label(i18n::lookup(pick_key(pick), None))
                .selected(picked == Some(pick))
                .toggled(picked == Some(pick))
                .disabled(!pickable(pick, picked, free))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.effects
                        .update(cx, |effects, cx| effects.pick_tempo(pick, cx))
                }))
        });
        let tied = tempo.is_tied();
        surface(cx)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        svg()
                            .path(icons::path("icons/gauge.svg"))
                            .size(theme.text(Text::Heading))
                            .flex_none()
                            .text_color(ink),
                    )
                    .child(
                        Label::new(t!("equalizer-tempo"))
                            .flex_1()
                            .min_w_0()
                            .truncate(),
                    )
                    .child(
                        div()
                            .id("equalizer-tempo-picks")
                            .role(Role::Group)
                            .aria_label(t!("equalizer-tempo-picks"))
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .children(picks),
                    ),
            )
            .child(
                Label::new(i18n::lookup(said, None))
                    .status("equalizer-tempo-status")
                    .text_size(small)
                    .text_color(theme.muted_foreground),
            )
            .child(self.tempo_row(Axis::Speed, tempo, free, cx))
            .child(self.tempo_row(Axis::Pitch, tempo, free, cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(small)
                            .text_color(theme.muted_foreground)
                            .child(t!("equalizer-tempo-tied")),
                    )
                    .child(
                        Switch::new("equalizer-tempo-tied", tied)
                            .name(t!("equalizer-tempo-tied"))
                            .disabled(!free)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.effects.update(cx, |effects, cx| {
                                    effects.set_tempo(tempo.tie(!tied), cx)
                                })
                            })),
                    ),
            )
    }

    fn tempo_row(&self, axis: Axis, tempo: Tempo, free: bool, cx: &mut Context<Self>) -> Div {
        let theme = *cx.theme();
        let name = i18n::lookup(axis.key(), None);
        let shown = axis.shown(tempo);
        let state = match axis {
            Axis::Speed => &self.tempo.speed,
            Axis::Pitch => &self.tempo.pitch,
        };
        let filled = match free && tempo.changes() {
            true => theme.primary,
            false => theme.muted_foreground.opacity(REST_INK),
        };
        div()
            .flex()
            .items_center()
            .gap_3()
            .child(
                div()
                    .flex_none()
                    .w(theme.metrics.cover * NAME)
                    .text_size(theme.text(Text::Small))
                    .text_color(theme.muted_foreground)
                    .child(name.clone()),
            )
            .child(
                div()
                    .id(SharedString::from(format!("{}-slider", axis.key())))
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .child(
                        tick(cx)
                            .top_0()
                            .bottom_0()
                            .left(relative(0.5))
                            .ml(-TICK / 2.)
                            .w(TICK),
                    )
                    .child(
                        Scrubber::new(state, axis.share(tempo))
                            .filled_from(0.5)
                            .name(name)
                            .value(shown.clone())
                            .enabled(free)
                            .thickness(TRACK)
                            .thumb_scale(THUMB)
                            .colors(filled, theme.muted, theme.foreground)
                            .on_move(cx.listener(move |this, share: &f32, _, cx| {
                                this.effects.update(cx, |effects, cx| {
                                    let moved = axis.moved(effects.tempo(), *share);
                                    effects.glide_tempo(moved, cx)
                                })
                            })),
                    )
                    .when(free, |slider| {
                        slider.on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                            if doubled(event) {
                                this.rest_tempo(axis, cx);
                            }
                        }))
                    }),
            )
            .child(
                Button::new(SharedString::from(format!("{}-reset", axis.key())))
                    .small()
                    .flex_none()
                    .w(theme.metrics.cover * VALUE)
                    .font_features(tabular())
                    .label(shown)
                    .tooltip("equalizer-tempo-reset")
                    .disabled(!free || axis.usual(tempo) == tempo)
                    .on_click(cx.listener(move |this, _, _, cx| this.rest_tempo(axis, cx))),
            )
    }

    fn rest_tempo(&mut self, axis: Axis, cx: &mut Context<Self>) {
        self.effects.update(cx, |effects, cx| {
            effects.set_tempo(axis.usual(effects.tempo()), cx)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_middle_of_each_slider_is_the_song_itself() {
        for tempo in [Tempo::USUAL, Tempo::apart(1.3, 4.)] {
            for axis in [Axis::Speed, Axis::Pitch] {
                assert_eq!(axis.moved(tempo, 0.504), axis.usual(tempo));
                assert!((axis.share(axis.usual(tempo)) - 0.5).abs() < 1e-3);
                assert_ne!(axis.moved(tempo, 0.55), axis.usual(tempo));
            }
        }
    }

    #[test]
    fn the_reverb_of_a_slowed_song_can_be_taken_off_where_the_speed_is_bound() {
        let picks = [TempoPick::Usual, TempoPick::Fast, TempoPick::Slowed];
        let bound = |picked| picks.map(|pick| pickable(pick, picked, false));
        assert_eq!(bound(Some(TempoPick::Slowed)), [true, false, false]);
        assert_eq!(bound(Some(TempoPick::Fast)), [false; 3]);
        assert_eq!(bound(None), [false; 3]);
        assert_eq!(picks.map(|pick| pickable(pick, None, true)), [true; 3]);
    }

    #[test]
    fn a_tied_pitch_moves_the_speed_and_the_ends_hold() {
        let fast = Axis::Pitch.moved(Tempo::USUAL, 1.);
        assert_eq!(fast.speed(), 1.41);
        assert_eq!(Axis::Speed.moved(Tempo::USUAL, -3.).speed(), 0.5);
        assert_eq!(Axis::Pitch.share(Tempo::tied(0.5)), 0.);
        let apart = Axis::Pitch.moved(Tempo::apart(1.2, 0.), 0.);
        assert_eq!((apart.speed(), apart.pitch()), (1.2, -6.));
    }
}
