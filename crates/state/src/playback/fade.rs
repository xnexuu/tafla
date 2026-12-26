use std::time::{Duration, Instant};

use gpui::{App, Context, Task};
use music::Transition;

use super::{Playback, PlaybackState, gain};
use crate::{Outcome, Toasts};

pub(super) const SLEEP_FADE: Duration = Duration::from_secs(60);
pub(super) const TRACK_FADE: Duration = Duration::from_secs(8);
const STEP: Duration = Duration::from_millis(100);
const GLANCE: Duration = Duration::from_secs(1);
pub(super) const SETTLE: Duration = Duration::from_millis(1500);
const REPORT_REACH: Duration = Duration::from_secs(2);

pub(super) struct Fade {
    factor: f32,
    active: bool,
    settle: Option<Task<()>>,
    heard: Option<(Duration, Instant)>,
}

impl Default for Fade {
    fn default() -> Self {
        Self {
            factor: 1.,
            active: false,
            settle: None,
            heard: None,
        }
    }
}

impl Playback {
    pub fn sleep_fading(&self) -> bool {
        self.fade.active
    }

    pub(super) fn output_gain(&self) -> f32 {
        gain(self.level * self.fade.factor)
    }

    fn turn_to(&mut self, factor: f32) {
        let factor = factor.clamp(0., 1.);
        if self.fade.factor == factor {
            return;
        }
        self.fade.factor = factor;
        self.apply_gain();
    }

    pub(super) fn drop_fade(&mut self) {
        self.fade.active = false;
        self.fade.settle = None;
        self.turn_to(1.);
    }

    pub(super) fn drop_sleep_fade(&mut self) {
        if self.fade.active {
            self.sleep = None;
            self.sleep_task = None;
        }
        self.drop_fade();
    }

    pub(super) fn settle_fade(&mut self, cx: &mut Context<Self>) {
        self.fade.active = false;
        self.fade.settle = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SETTLE).await;
            this.update(cx, |this, _| this.drop_fade()).ok();
        }));
    }

    pub(super) fn settling_fade(&self) -> bool {
        self.fade.settle.is_some()
    }

    pub(super) fn hear_position(&mut self, at: Duration, cx: &mut Context<Self>) {
        self.fade.heard = Some((at, cx.background_executor().now()));
    }

    pub(super) fn forget_position(&mut self) {
        self.fade.heard = None;
    }

    pub(super) fn sleep_after(&self, after: Duration, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            let lead = after.saturating_sub(SLEEP_FADE);
            cx.background_executor().timer(lead).await;
            let span = after - lead;
            let began = cx.background_executor().now();
            loop {
                let passed = cx
                    .background_executor()
                    .now()
                    .saturating_duration_since(began);
                if passed >= span {
                    break;
                }
                let left = 1. - passed.as_secs_f32() / span.as_secs_f32();
                if this
                    .update(cx, |this, cx| this.fade_sleep(left, cx))
                    .is_err()
                {
                    return;
                }
                cx.background_executor()
                    .timer(STEP.min(span - passed))
                    .await;
            }
            this.update(cx, |this, cx| this.end_sleep(cx)).ok();
        })
    }

    fn fade_sleep(&mut self, left: f32, cx: &mut Context<Self>) {
        if !self.settings.read(cx).sleep_fade() {
            if self.fade.active {
                self.drop_fade();
            }
            return;
        }
        let sounding = self
            .jamming(cx)
            .unwrap_or(self.state == PlaybackState::Playing);
        if !self.fade.active && !sounding {
            return;
        }
        self.fade.active = true;
        self.turn_to(left);
    }

    fn end_sleep(&mut self, cx: &mut Context<Self>) {
        let faded = self.fade.active;
        self.sleep = None;
        if self.wants_playing() {
            Toasts::show(Outcome::Info, "toast-sleep-ended", cx);
        }
        if faded {
            self.turn_to(0.);
        }
        self.halt(cx);
        if faded {
            self.settle_fade(cx);
        }
        cx.notify();
    }

    pub(super) fn sleep_at_track_end(&self, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            loop {
                let Ok(wait) = this.update(cx, |this, cx| this.fade_to_track_end(cx)) else {
                    return;
                };
                cx.background_executor().timer(wait).await;
            }
        })
    }

    fn fade_to_track_end(&mut self, cx: &mut Context<Self>) -> Duration {
        let total = self.track.as_ref().map(|track| track.duration);
        let playing = self.state == PlaybackState::Playing;
        let fades = self.settings.read(cx).sleep_fade() && self.listen_mode().holds_place();
        let (Some(total), Some((at, when)), true) = (total, self.fade.heard, fades) else {
            if self.fade.active {
                self.drop_fade();
            }
            return GLANCE;
        };
        let since = match playing {
            true => cx
                .background_executor()
                .now()
                .saturating_duration_since(when)
                .min(REPORT_REACH),
            false => Duration::ZERO,
        };
        let left = total.saturating_sub(self.blend_lead(cx) + at + since);
        if total.is_zero() || left > TRACK_FADE {
            if self.fade.active {
                self.drop_fade();
            }
            return match left > TRACK_FADE + GLANCE {
                true => GLANCE,
                false => STEP,
            };
        }
        if playing || self.fade.active {
            self.fade.active = true;
            self.turn_to(left.as_secs_f32() / TRACK_FADE.as_secs_f32());
        }
        STEP
    }

    fn blend_lead(&self, cx: &App) -> Duration {
        let started = self
            .active_engine()
            .and_then(|engine| engine.transition_at_start());
        match started {
            Some(Transition::Crossfade(fade)) if self.queue.read(cx).has_next() => fade,
            _ => Duration::ZERO,
        }
    }

    pub(super) fn doze_fade(&mut self, cx: &mut Context<Self>) {
        if self.fade.active {
            self.turn_to(0.);
            self.settle_fade(cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui::{AppContext as _, TestAppContext};
    use music::PlaybackEvent as BackendEvent;

    use super::*;
    use crate::TransitionKind;
    use crate::playback::Sleep;
    use crate::playback::tests::Deck;

    const SONGS: [&str; 3] = ["a", "b", "c"];

    fn playing(cx: &mut TestAppContext) -> (Deck<'_>, f32, f32) {
        let mut deck = Deck::new(true, &SONGS, cx);
        deck.plays(0);
        deck.act(|playback, cx| playback.set_volume(0.8, cx));
        deck.calls();
        let loud = deck.heard();
        (deck, loud, 0.8)
    }

    fn sleeps(deck: &mut Deck, after: u64) {
        deck.act(|playback, cx| {
            playback.set_sleep(Some(Sleep::After(Duration::from_secs(after))), cx)
        });
    }

    fn run(deck: &mut Deck, seconds: u64) {
        for _ in 0..seconds * 10 {
            deck.wait(STEP);
        }
    }

    fn kept(deck: &mut Deck) -> f32 {
        let (_, settings) = deck.owners();
        deck.cx
            .read_entity(&settings, |settings, _| settings.volume())
    }

    fn timer(deck: &mut Deck) -> Option<Sleep> {
        deck.cx
            .read_entity(&deck.playback, |playback, _| playback.sleep())
    }

    #[gpui::test]
    fn the_last_minute_fades_pauses_and_gives_the_volume_back(cx: &mut TestAppContext) {
        let (mut deck, loud, level) = playing(cx);
        sleeps(&mut deck, 300);
        run(&mut deck, 240);
        assert_eq!(deck.heard(), loud);
        let mut before = loud;
        for _ in 0..59 {
            run(&mut deck, 1);
            let now = deck.heard();
            assert!(now < before && before - now < loud * 0.06, "{before} {now}");
            assert_eq!(kept(&mut deck), level);
            before = now;
        }
        assert!(before < loud * 0.001);
        assert!(deck.calls().is_empty());
        run(&mut deck, 1);
        assert_eq!(deck.calls(), ["pause"]);
        assert_eq!(timer(&mut deck), None);
        assert_eq!(deck.heard(), 0., "nothing is heard while the pause lands");
        deck.wait(SETTLE);
        assert_eq!(deck.heard(), loud);
        assert_eq!(kept(&mut deck), level);
    }

    #[gpui::test]
    fn playing_on_in_the_last_minute_after_a_pause_keeps_the_timer(cx: &mut TestAppContext) {
        let (mut deck, loud, _) = playing(cx);
        let at = Duration::from_secs(100);
        sleeps(&mut deck, 300);
        run(&mut deck, 200);
        deck.act(|playback, cx| playback.pause(cx));
        deck.hear(|id| BackendEvent::Paused { id, at });
        run(&mut deck, 60);
        assert_eq!(deck.heard(), loud);
        deck.act(|playback, cx| playback.resume(cx));
        run(&mut deck, 1);
        deck.plays(100);
        assert!(timer(&mut deck).is_some());
        run(&mut deck, 10);
        assert!(deck.heard() < loud);
        deck.calls();
        run(&mut deck, 30);
        assert_eq!(deck.calls(), ["pause"]);
        assert_eq!(timer(&mut deck), None);
    }

    #[gpui::test]
    fn a_short_timer_fades_for_all_of_it(cx: &mut TestAppContext) {
        let (mut deck, loud, _) = playing(cx);
        sleeps(&mut deck, 30);
        run(&mut deck, 15);
        assert!((deck.heard() - loud / 8.).abs() < loud * 0.01);
        run(&mut deck, 16);
        assert_eq!(deck.calls(), ["pause"]);
    }

    #[gpui::test]
    fn touching_volume_or_play_during_the_fade_cancels_it(cx: &mut TestAppContext) {
        type Hand = fn(&mut Playback, &mut Context<Playback>);
        let hands: [(Hand, f32); 6] = [
            (|playback, cx| playback.set_volume(0.5, cx), 0.5),
            (|playback, cx| playback.nudge_volume(-1, cx), 0.75),
            (|playback, cx| playback.slide_volume(0.5, cx), 0.5),
            (|playback, cx| playback.resume(cx), 0.8),
            (|playback, cx| playback.next(cx), 0.8),
            (|playback, cx| playback.toggle_muted(cx), 0.),
        ];
        for (hand, level) in hands {
            let (mut deck, _, _) = playing(cx);
            sleeps(&mut deck, 120);
            run(&mut deck, 90);
            deck.act(hand);
            assert_eq!(timer(&mut deck), None);
            assert!((deck.heard() - gain(level)).abs() < 1e-3, "{level}");
            deck.calls();
            run(&mut deck, 60);
            assert!(!deck.calls().contains(&"pause".to_owned()));
        }
    }

    #[gpui::test]
    fn pausing_during_the_fade_cancels_it_without_a_loud_moment(cx: &mut TestAppContext) {
        let (mut deck, loud, _) = playing(cx);
        sleeps(&mut deck, 120);
        run(&mut deck, 90);
        let faded = deck.heard();
        deck.act(|playback, cx| playback.toggle_play(cx));
        assert_eq!(deck.calls(), ["pause"]);
        assert_eq!(timer(&mut deck), None);
        assert_eq!(deck.heard(), faded);
        deck.wait(SETTLE);
        assert_eq!(deck.heard(), loud);
    }

    #[gpui::test]
    fn play_right_after_the_timer_is_heard_at_once(cx: &mut TestAppContext) {
        let (mut deck, loud, _) = playing(cx);
        sleeps(&mut deck, 60);
        run(&mut deck, 60);
        deck.act(|playback, cx| playback.resume(cx));
        assert_eq!(deck.heard(), loud);
    }

    #[gpui::test]
    fn the_app_restarting_an_engine_keeps_the_fade(cx: &mut TestAppContext) {
        let (mut deck, loud, _) = playing(cx);
        sleeps(&mut deck, 120);
        run(&mut deck, 90);
        let faded = deck.heard();
        deck.act(|playback, cx| playback.restart_outputs(cx));
        assert!(timer(&mut deck).is_some());
        assert!(deck.heard() <= faded && faded < loud);
    }

    #[gpui::test]
    fn switched_off_the_timer_only_pauses(cx: &mut TestAppContext) {
        let (mut deck, loud, _) = playing(cx);
        let (_, settings) = deck.owners();
        deck.cx.update_entity(&settings, |settings, cx| {
            assert!(settings.sleep_fade());
            settings.set_sleep_fade(false, cx);
        });
        sleeps(&mut deck, 120);
        run(&mut deck, 119);
        assert_eq!(deck.heard(), loud);
        run(&mut deck, 2);
        assert_eq!(deck.calls(), ["pause"]);
        assert_eq!(deck.heard(), loud);
    }

    #[gpui::test]
    fn the_end_of_a_track_fades_only_its_last_seconds(cx: &mut TestAppContext) {
        let (mut deck, loud, level) = playing(cx);
        deck.act(|playback, cx| playback.set_sleep(Some(Sleep::EndOfTrack), cx));
        deck.calls();
        deck.reaches(100);
        run(&mut deck, 2);
        assert_eq!(deck.heard(), loud);
        deck.reaches(176);
        run(&mut deck, 1);
        assert!((deck.heard() - gain(level * 3. / 8.)).abs() < 0.01);
        deck.reaches(179);
        run(&mut deck, 1);
        assert_eq!(deck.heard(), 0.);
        deck.hear(|id| BackendEvent::Ended { id });
        assert_eq!(timer(&mut deck), None);
        assert_eq!(deck.heard(), 0.);
        deck.wait(SETTLE);
        assert_eq!(deck.heard(), loud);
        assert_eq!(kept(&mut deck), level);
    }

    #[gpui::test]
    fn the_end_of_a_track_is_silent_before_soloist_blends_into_the_next(cx: &mut TestAppContext) {
        let (mut deck, loud, level) = playing(cx);
        deck.act(|playback, cx| {
            playback.set_transition(TransitionKind::Crossfade, cx);
            playback.set_crossfade_seconds(10, cx);
            playback.apply_transition(cx);
        });
        deck.plays(0);
        deck.act(|playback, cx| playback.set_sleep(Some(Sleep::EndOfTrack), cx));
        deck.reaches(100);
        run(&mut deck, 2);
        assert_eq!(deck.heard(), loud);
        deck.reaches(166);
        run(&mut deck, 1);
        assert!((deck.heard() - gain(level * 3. / 8.)).abs() < 0.01);
        deck.reaches(170);
        run(&mut deck, 1);
        assert_eq!(deck.heard(), 0.);
    }

    #[gpui::test]
    fn seeking_back_out_of_the_last_seconds_brings_the_volume_back(cx: &mut TestAppContext) {
        let (mut deck, loud, _) = playing(cx);
        deck.act(|playback, cx| playback.set_sleep(Some(Sleep::EndOfTrack), cx));
        deck.reaches(176);
        run(&mut deck, 1);
        assert!(deck.heard() < loud);
        deck.hear(|id| BackendEvent::Seeked {
            id,
            at: Duration::from_secs(20),
        });
        run(&mut deck, 1);
        assert_eq!(deck.heard(), loud);
        assert_eq!(timer(&mut deck), Some(Sleep::EndOfTrack));
    }
}
