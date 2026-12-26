use gpui::prelude::*;
use gpui::{AnyElement, App, Context, div};
use i18n::t;
use music::takeover::{self, Standing};
use music::{Quality, TrackId};
use state::Sonora;
use ui::{ActiveTheme as _, Button, Notice, Switch};

use super::links::INDENT;
use super::{EqualizerView, Reach};
use crate::screens::settings::Row;

impl EqualizerView {
    pub(super) fn reach(&self, cx: &App) -> Option<Reach> {
        let soloist = self.soloist.read(cx);
        if !soloist.plays(cx) {
            return None;
        }
        Some(match takeover::standing() {
            _ if !takeover::SUPPORTED => Reach::Unsupported,
            _ if !soloist.equalized(cx) => Reach::Off,
            _ if !self.comparable(cx) && self.audition.read(cx).trial().is_none() => {
                Reach::EqualizerOff
            }
            _ if self.outputs.read(cx).direct_chosen() => Reach::Direct,
            Standing::Idle => Reach::Waiting,
            Standing::Active => Reach::Active,
            Standing::Failed => Reach::Failed,
        })
    }

    pub(super) fn trouble(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let reach = self.reach(cx)?;
        let notice = match reach {
            Reach::Unsupported => Notice::new(
                t!("equalizer-soloist-title"),
                t!("equalizer-soloist-detail"),
            )
            .spoken("equalizer-soloist"),
            Reach::Failed => Notice::new(
                t!("equalizer-spotify-failed-title"),
                t!("equalizer-spotify-failed-detail"),
            )
            .spoken("equalizer-spotify-failed"),
            _ => return None,
        };
        Some(
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap_3()
                .child(notice.failed())
                .children(self.leave_button(reach, cx))
                .into_any_element(),
        )
    }

    pub(super) fn past_spotify(&self, cx: &App) -> bool {
        let playback = Sonora::global(cx).playback.read(cx);
        let elsewhere = playback.jamming(cx).is_none() && playback.steered(cx).is_some();
        let song = playback.track().and_then(|track| track.id.as_ref());
        past(self.reach(cx), song, elsewhere)
    }

    pub(super) fn past_notice(
        &self,
        title: &'static str,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.past_spotify(cx) {
            return None;
        }
        let notice = Notice::new(i18n::lookup(title, None), t!("equalizer-spotify-past"))
            .spoken("equalizer-spotify-past");
        Some(
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap_3()
                .child(notice.failed())
                .child(
                    Button::new("equalizer-spotify-turn-on")
                        .small()
                        .outline()
                        .label(t!("equalizer-spotify-turn-on"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.equalizer
                                .update(cx, |equalizer, cx| equalizer.set_spotify(true, cx))
                        })),
                )
                .into_any_element(),
        )
    }

    pub(super) fn spotify_row(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let reach = self
            .reach(cx)
            .filter(|reach| *reach != Reach::Unsupported)?;
        let on = reach != Reach::Off;
        let equalized = self.equalizer.read(cx).enabled();
        let status = match reach {
            Reach::Off => t!("equalizer-spotify-off"),
            Reach::EqualizerOff => t!("equalizer-spotify-equalizer-off"),
            Reach::Direct => t!("equalizer-spotify-direct"),
            Reach::Waiting => match equalized {
                true => t!("equalizer-spotify-waiting"),
                false => t!("equalizer-spotify-waiting-effects"),
            },
            Reach::Active => match equalized {
                true => t!("equalizer-spotify-active"),
                false => t!("equalizer-spotify-active-effects"),
            },
            Reach::Failed => t!("equalizer-spotify-failed-title"),
            Reach::Unsupported => return None,
        };
        let switch =
            Switch::new("equalizer-spotify", on).on_click(cx.listener(move |this, _, _, cx| {
                this.equalizer
                    .update(cx, |equalizer, cx| equalizer.set_spotify(!on, cx))
            }));
        let leave = match reach {
            Reach::Off | Reach::Direct => self.leave_button(reach, cx),
            _ => None,
        };
        Some(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .py_2()
                .child(
                    Row::switch(t!("equalizer-spotify"), switch)
                        .icon("icons/volume-2.svg")
                        .detail(t!("equalizer-spotify-note"))
                        .status(t!(
                            "equalizer-spotify-experimental",
                            status = status.to_string()
                        ))
                        .into_any_element(),
                )
                .children(leave.map(|leave| leave.self_start().ml(cx.theme().metrics.pad * INDENT)))
                .into_any_element(),
        )
    }

    fn leave_button(&self, reach: Reach, cx: &mut Context<Self>) -> Option<Button> {
        let unheard = matches!(
            reach,
            Reach::Unsupported | Reach::Off | Reach::Direct | Reach::Failed
        );
        (unheard && !soloist::wanted()).then(|| {
            Button::new("equalizer-soloist-switch")
                .small()
                .outline()
                .label(t!("equalizer-soloist-switch"))
                .on_click(cx.listener(|this, _, _, cx| this.leave_soloist(cx)))
        })
    }

    fn leave_soloist(&mut self, cx: &mut Context<Self>) {
        self.soloist
            .update(cx, |soloist, cx| soloist.set_used(false, cx));
        let playback = Sonora::global(cx).playback.clone();
        playback.update(cx, |playback, cx| playback.set_quality(Quality::High, cx));
    }
}

fn past(reach: Option<Reach>, song: Option<&TrackId>, elsewhere: bool) -> bool {
    reach == Some(Reach::Off) && !elsewhere && song.is_some_and(|song| !song.plays_locally())
}

#[cfg(test)]
mod tests {
    use music::TrackId;

    use super::{Reach, past};

    #[test]
    fn the_notice_shows_only_for_a_spotify_song_here_with_the_switch_off() {
        let song = TrackId::Provider("song".to_owned());
        let file = TrackId::Local("song.flac".into());
        let station = TrackId::Station("http://radio".to_owned());

        assert!(past(Some(Reach::Off), Some(&song), false));
        assert!(!past(Some(Reach::Off), Some(&song), true));
        for other in [Some(&file), Some(&station), None] {
            assert!(!past(Some(Reach::Off), other, false));
        }
        for reach in [Reach::EqualizerOff, Reach::Waiting, Reach::Active] {
            assert!(!past(Some(reach), Some(&song), false));
        }
        assert!(!past(None, Some(&song), false));
    }
}
