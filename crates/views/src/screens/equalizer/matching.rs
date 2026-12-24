use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Window, div};
use i18n::t;
use state::{PlaybackState, Side, Sonora, Taste};
use ui::{ActiveTheme as _, Button, Label, Modal, Text};

use super::{EqualizerView, Reach};
use crate::shared::equalizer::sketch;

const DIALOG: f32 = 3.4;
const CHOICE: f32 = 0.7;
const SKETCH: f32 = 0.6;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Hearing {
    Music,
    Nothing,
    Waiting,
    Elsewhere,
}

impl EqualizerView {
    pub(super) fn hearing(&self, cx: &App) -> Hearing {
        let playback = Sonora::global(cx).playback.read(cx);
        if playback.steered(cx).is_some() {
            return Hearing::Elsewhere;
        }
        if !matches!(
            playback.state(),
            PlaybackState::Playing | PlaybackState::Loading
        ) {
            return Hearing::Nothing;
        }
        let reach = self.reach(cx).filter(|_| !playback.local_active());
        match reach {
            Some(Reach::Active) => Hearing::Music,
            Some(Reach::EqualizerOff | Reach::Waiting) => Hearing::Waiting,
            Some(_) => Hearing::Elsewhere,
            None => {
                let direct = playback
                    .track_signal()
                    .flatten()
                    .is_some_and(|track| track.direct);
                match direct {
                    true => Hearing::Elsewhere,
                    false => Hearing::Music,
                }
            }
        }
    }

    pub(super) fn open_match(&mut self, cx: &mut Context<Self>) {
        self.compare(false, cx);
        self.matching = true;
        self.follow_match(cx);
        cx.notify();
    }

    pub(super) fn follow_match(&mut self, cx: &mut Context<Self>) {
        if !self.matching {
            return;
        }
        let correction = self.equalizer.read(cx).correction().cloned();
        self.audition
            .update(cx, |audition, _| audition.correct(correction.as_ref()));
        if self.audition.read(cx).trial().is_some() {
            return;
        }
        if matches!(self.hearing(cx), Hearing::Music | Hearing::Waiting) {
            self.audition
                .update(cx, |audition, cx| audition.start_trial(cx));
        }
    }

    pub(super) fn close_match(&mut self, cx: &mut Context<Self>) -> bool {
        let open = std::mem::take(&mut self.matching);
        if open {
            self.audition
                .update(cx, |audition, cx| audition.end_trial(cx));
            cx.notify();
        }
        open
    }

    fn leave_match(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.match_focus.release(window, cx);
        self.close_match(cx);
    }

    fn save_match(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let result = self.audition.read(cx).trial().map(Taste::result);
        if let Some(curve) = result {
            let name = t!("equalizer-match-name");
            self.equalizer.update(cx, |equalizer, cx| {
                equalizer.add_profile(&name, curve, cx);
                if !equalizer.enabled() {
                    equalizer.set_enabled(true, cx);
                }
            });
        }
        self.leave_match(window, cx);
    }

    fn answer(&mut self, chosen: Option<Side>, cx: &mut Context<Self>) {
        self.audition
            .update(cx, |audition, cx| audition.answer(chosen, cx));
    }

    pub(super) fn match_button(&self, cx: &mut Context<Self>) -> Button {
        Button::new("equalizer-match")
            .small()
            .outline()
            .icon("icons/sparkles.svg")
            .label(t!("equalizer-match"))
            .on_click(cx.listener(|this, _, _, cx| this.open_match(cx)))
    }

    pub(super) fn match_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.matching {
            self.match_focus.leave(window, cx);
            return None;
        }
        self.match_focus.enter(window, cx);
        let theme = *cx.theme();
        let hearing = self.hearing(cx);
        let taste = self.audition.read(cx).trial().cloned();
        let modal = Modal::new("equalizer-match-dialog", t!("equalizer-match"))
            .w(theme.metrics.cover * DIALOG)
            .focus(self.match_focus.handle())
            .on_dismiss(cx.listener(|this, _, window, cx| this.leave_match(window, cx)));
        let cancel = Button::new("equalizer-match-cancel")
            .ghost()
            .label(t!("common-cancel"))
            .on_click(cx.listener(|this, _, window, cx| this.leave_match(window, cx)));
        let modal = match taste {
            Some(taste) if taste.finished() => self.match_result(modal, &taste, cx),
            Some(taste) => self.match_round(modal.action(cancel), &taste, hearing, cx),
            None => modal
                .detail(match hearing {
                    Hearing::Elsewhere => t!("equalizer-match-elsewhere"),
                    _ => t!("equalizer-match-silent"),
                })
                .action(cancel)
                .when_some(self.match_play(hearing, cx), Modal::action),
        };
        Some(modal.into_any_element())
    }

    fn match_play(&self, hearing: Hearing, cx: &App) -> Option<Button> {
        let playback = Sonora::global(cx).playback.clone();
        (hearing == Hearing::Nothing && playback.read(cx).track().is_some()).then(|| {
            Button::new("equalizer-match-play")
                .primary()
                .icon("icons/play.svg")
                .label(t!("common-play"))
                .on_click(move |_, _, cx| playback.update(cx, |playback, cx| playback.resume(cx)))
        })
    }

    fn match_round(
        &self,
        modal: Modal,
        taste: &Taste,
        hearing: Hearing,
        cx: &mut Context<Self>,
    ) -> Modal {
        let audition = self.audition.read(cx);
        let side = audition.side().unwrap_or(Side::A);
        let ready = hearing == Hearing::Music;
        let open = ready && audition.heard_both();
        let status = match hearing {
            Hearing::Music => match open {
                true => t!("equalizer-match-choose"),
                false => t!("equalizer-match-try-both"),
            },
            Hearing::Nothing => t!("equalizer-match-silent"),
            Hearing::Waiting => t!("equalizer-match-waiting"),
            Hearing::Elsewhere => t!("equalizer-match-elsewhere"),
        };
        let modal = modal
            .detail(t!("equalizer-match-detail"))
            .child(
                Label::new(t!(
                    "equalizer-match-round",
                    round = taste.round() + 1,
                    rounds = Taste::ROUNDS
                ))
                .status("equalizer-match-round"),
            )
            .child(self.match_choices(side, ready, ["A".into(), "B".into()], cx))
            .child(self.match_status(status, cx));
        if let Some(play) = self.match_play(hearing, cx) {
            return modal.action(play);
        }
        modal
            .action(
                Button::new("equalizer-match-same")
                    .ghost()
                    .label(t!("equalizer-match-same"))
                    .disabled(!open)
                    .on_click(cx.listener(|this, _, _, cx| this.answer(None, cx))),
            )
            .action(
                Button::new("equalizer-match-pick")
                    .primary()
                    .label(t!("equalizer-match-pick", side = letter(side)))
                    .disabled(!open)
                    .on_click(cx.listener(move |this, _, _, cx| this.answer(Some(side), cx))),
            )
    }

    fn match_result(&self, modal: Modal, taste: &Taste, cx: &mut Context<Self>) -> Modal {
        let theme = *cx.theme();
        let flat = taste.is_flat();
        let side = self.audition.read(cx).side().unwrap_or(Side::A);
        let ready = self.hearing(cx) == Hearing::Music;
        let discard = Button::new("equalizer-match-discard")
            .ghost()
            .label(match flat {
                true => t!("equalizer-match-close"),
                false => t!("equalizer-match-discard"),
            })
            .on_click(cx.listener(|this, _, window, cx| this.leave_match(window, cx)));
        if flat {
            return modal.detail(t!("equalizer-match-flat")).action(discard);
        }
        let names = [t!("equalizer-match-name"), t!("equalizer-match-original")];
        modal
            .detail(t!("equalizer-match-result"))
            .child(
                sketch(&taste.result())
                    .color(theme.primary)
                    .w_full()
                    .h(theme.metrics.cover * SKETCH),
            )
            .child(self.match_choices(side, ready, names, cx))
            .action(discard)
            .action(
                Button::new("equalizer-match-save")
                    .primary()
                    .label(t!("common-save"))
                    .on_click(cx.listener(|this, _, window, cx| this.save_match(window, cx))),
            )
    }

    fn match_choices(
        &self,
        playing: Side,
        ready: bool,
        names: [gpui::SharedString; 2],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.theme();
        let choices = [Side::A, Side::B].into_iter().zip(names);
        div()
            .id("equalizer-match-choices")
            .role(Role::Group)
            .aria_label(t!("equalizer-match-choices"))
            .flex()
            .gap_3()
            .children(choices.map(|(side, name)| {
                let on = ready && side == playing;
                Button::new(("equalizer-match-side", side as usize))
                    .outline()
                    .name(t!("equalizer-match-hear", side = name.to_string()))
                    .label(name)
                    .toggled(on)
                    .selected(on)
                    .disabled(!ready)
                    .flex_1()
                    .min_w_0()
                    .h(theme.metrics.cover * CHOICE)
                    .text_size(theme.text(Text::Title))
                    .when(on, |button| button.border_color(theme.primary))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.audition
                            .update(cx, |audition, cx| audition.hear(side, cx))
                    }))
            }))
            .into_any_element()
    }

    fn match_status(&self, status: gpui::SharedString, cx: &App) -> AnyElement {
        let theme = cx.theme();
        Label::new(status)
            .status("equalizer-match-status")
            .text_size(theme.text(Text::Small))
            .text_color(theme.muted_foreground)
            .into_any_element()
    }
}

fn letter(side: Side) -> &'static str {
    match side {
        Side::A => "A",
        Side::B => "B",
    }
}
