use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Entity, Window, div, svg};
use i18n::t;
use music::takeover::{self, Standing};
use router::EqualizerPage;
use state::Sonora;
use ui::{ActiveTheme as _, Label, Room, Text};

use super::matching::Hearing;
use super::turntable::{Touch, Turntable};
use super::{EqualizerView, Reach, surface};
use crate::shared::part::Part;

impl EqualizerView {
    pub(super) fn scratching(&self) -> bool {
        self.watch.is_some() && self.page == EqualizerPage::Effects
    }

    pub(super) fn record_hearing(&self, cx: &App) -> Hearing {
        let hearing = self.hearing(cx);
        match (hearing, self.reach(cx)) {
            (Hearing::Waiting, Some(Reach::EqualizerOff)) => match takeover::standing() {
                Standing::Active => Hearing::Music,
                Standing::Failed => Hearing::Elsewhere,
                Standing::Idle => Hearing::Waiting,
            },
            _ => hearing,
        }
    }

    pub(super) fn touched(&self, touch: Touch, cx: &mut Context<Self>) {
        let held = self.turntable.read(cx).held();
        self.effects.update(cx, |effects, cx| match touch {
            Touch::Grabbed if !held => {}
            Touch::Grabbed => effects.grab_deck(cx),
            Touch::Moved(seconds) => effects.move_deck(seconds),
            Touch::Released => effects.release_deck(cx),
        });
    }

    pub(super) fn follow_record(&self, cx: &mut Context<Self>) {
        let hearing = match self.scratching() {
            true => self.record_hearing(cx),
            false => Hearing::Nothing,
        };
        let playback = Sonora::global(cx).playback.read(cx);
        let cover = match playback.jamming(cx) {
            Some(_) => playback.shown_track(cx).and_then(|track| track.cover),
            None => playback.track().and_then(|track| track.cover.clone()),
        }
        .map(Into::into);
        self.turntable
            .update(cx, |turntable, cx| turntable.follow(hearing, cover, cx));
    }

    pub(super) fn let_go_of_record(&self, cx: &mut Context<Self>) -> bool {
        self.turntable
            .update(cx, |turntable, cx| turntable.let_go(cx))
    }

    pub(super) fn console(
        &self,
        filter: &Entity<Part<Self>>,
        room: Room,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.theme();
        let beside = room.fits(Room::Roomy);
        let record = div()
            .flex_none()
            .child(self.turntable.clone().cached(Turntable::placed()));
        surface(cx)
            .id("equalizer-deck")
            .role(Role::Group)
            .aria_label(t!("equalizer-deck"))
            .mb_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        svg()
                            .path(icons::path("icons/disc-3.svg"))
                            .size(theme.text(Text::Heading))
                            .flex_none()
                            .text_color(theme.foreground),
                    )
                    .child(
                        Label::new(t!("equalizer-deck"))
                            .flex_1()
                            .min_w_0()
                            .truncate(),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap(theme.metrics.inset)
                    .map(|row| match beside {
                        true => row.items_center(),
                        false => row.flex_col(),
                    })
                    .child(match beside {
                        true => record,
                        false => record.flex().justify_center(),
                    })
                    .child(
                        div()
                            .min_w_0()
                            .when(beside, |side| side.flex_1())
                            .child(Part::shown(filter, cx)),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn filter(&mut self, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.theme();
        let said = match self.record_hearing(cx) {
            Hearing::Music => t!("equalizer-deck-detail"),
            Hearing::Nothing => t!("equalizer-deck-silent"),
            Hearing::Waiting => t!("equalizer-match-waiting"),
            Hearing::Elsewhere => t!("equalizer-deck-elsewhere"),
        };
        div()
            .flex()
            .flex_col()
            .gap(theme.metrics.inset)
            .child(
                Label::new(said)
                    .status("equalizer-deck-status")
                    .text_size(theme.text(Text::Small))
                    .text_color(theme.muted_foreground),
            )
            .child(self.knob.clone())
            .into_any_element()
    }
}
