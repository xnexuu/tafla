use std::time::Duration;

use gpui::{App, Context, Entity, Subscription, Task, WeakEntity};
use music::TrackId;
use music::connect::Snapshot;
use music::effects::{Dose, Doses, Effect, EffectsWriter, SILENT};
use music::speed::{FASTER, SLOWER, SpeedWriter, Tempo};

use crate::{AppSettings, Playback, PlaybackState, Reloaded};

const GLIDE_STORE: Duration = Duration::from_millis(300);
const LINGER: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TempoPick {
    Usual,
    Fast,
    Slowed,
}

pub struct Effects {
    settings: Entity<AppSettings>,
    writer: EffectsWriter,
    speed: SpeedWriter,
    playback: Option<WeakEntity<Playback>>,
    store: Option<Task<()>>,
    hold: bool,
    parked: bool,
    lent: Option<Dose>,
    leaving: Option<Task<()>>,
    record: Record,
    _reloaded: Subscription,
}

#[derive(Clone, Default, PartialEq)]
struct Record {
    track: Option<TrackId>,
    seeks: u64,
    turning: bool,
}

fn slowed_reverb() -> Dose {
    Dose::new(true, 0.45)
}

impl Record {
    fn of(playback: &Playback, cx: &App) -> Self {
        let seeks = playback.seeks();
        if let Some(jam) = playback.steered(cx).filter(|steered| steered.ours) {
            return Self::of_jam(&jam.state, seeks);
        }
        Self {
            track: playback.track().and_then(|track| track.id.clone()),
            seeks,
            turning: *playback.state() == PlaybackState::Playing,
        }
    }

    fn of_jam(jam: &Snapshot, seeks: u64) -> Self {
        Self {
            track: jam
                .track
                .as_ref()
                .map(|track| TrackId::Provider(track.id.clone())),
            seeks,
            turning: jam.playing,
        }
    }

    fn follow_on(&self, last: &Self, deck: &mut EffectsWriter) {
        if self.track != last.track || self.seeks != last.seeks {
            deck.renew_deck();
        } else if !self.turning {
            deck.drop_deck();
        }
    }
}

impl Effects {
    pub fn new(settings: Entity<AppSettings>, cx: &mut Context<Self>) -> Self {
        let reloaded = cx.subscribe(&settings, |this, settings, _: &Reloaded, cx| {
            this.store = None;
            this.writer.set_all(settings.read(cx).effects());
            this.writer.set_turn(settings.read(cx).circling_turn());
            this.lent = settings.read(cx).lent_reverb();
            this.retime(settings.read(cx).tempo(), cx);
            this.tell_pace(cx);
            cx.notify();
        });
        let mut writer = EffectsWriter::new(settings.read(cx).effects());
        writer.set_turn(settings.read(cx).circling_turn());
        let lent = settings.read(cx).lent_reverb();
        Self {
            writer,
            speed: SpeedWriter::new(settings.read(cx).tempo()),
            playback: None,
            settings,
            store: None,
            hold: false,
            parked: false,
            lent,
            leaving: None,
            record: Record::default(),
            _reloaded: reloaded,
        }
    }

    pub(crate) fn reader(&self) -> music::Effects {
        self.writer.reader()
    }

    pub(crate) fn speed_reader(&self) -> music::Speed {
        self.speed.reader()
    }

    pub fn dose(&self, effect: Effect) -> Dose {
        self.writer.dose(effect)
    }

    pub fn doses(&self) -> &Doses {
        self.writer.doses()
    }

    pub fn heard(&self) -> impl Iterator<Item = Effect> {
        Effect::ALL
            .into_iter()
            .filter(|effect| self.dose(*effect).heard())
    }

    pub fn on_count(&self) -> usize {
        self.doses().iter().filter(|dose| dose.on()).count()
    }

    pub fn tempo(&self) -> Tempo {
        self.speed.tempo()
    }

    pub fn untouched(&self) -> bool {
        self.idle() && !self.tempo().changes()
    }

    pub fn set_tempo(&mut self, tempo: Tempo, cx: &mut Context<Self>) {
        self.retime(tempo, cx);
        self.save(cx);
    }

    pub fn glide_tempo(&mut self, tempo: Tempo, cx: &mut Context<Self>) {
        if tempo != self.tempo() {
            self.retime(tempo, cx);
            self.save_later(cx);
        }
    }

    pub fn pick_tempo(&mut self, pick: TempoPick, cx: &mut Context<Self>) {
        let reverb = self.dose(Effect::Reverb);
        let unnoted = self.picked_tempo() == Some(TempoPick::Slowed) && reverb == slowed_reverb();
        let lent = self
            .lent
            .or_else(|| unnoted.then(|| SILENT[Effect::Reverb as usize]));
        match (pick, lent) {
            (TempoPick::Slowed, _) => {
                self.lent = lent.filter(|_| reverb == slowed_reverb()).or(Some(reverb));
                self.writer.set(Effect::Reverb, slowed_reverb());
            }
            (_, Some(before)) => {
                self.lent = None;
                if reverb == slowed_reverb() {
                    self.writer.set(Effect::Reverb, before);
                }
            }
            (_, None) => {}
        }
        let tempo = match pick {
            TempoPick::Usual => self.tempo().plain(),
            TempoPick::Fast => Tempo::tied(FASTER),
            TempoPick::Slowed => Tempo::tied(SLOWER),
        };
        self.set_tempo(tempo, cx);
    }

    pub fn picked_tempo(&self) -> Option<TempoPick> {
        let tempo = self.tempo();
        match tempo.changes() {
            false => Some(TempoPick::Usual),
            true if tempo.is_tied() && tempo.speed() == FASTER => Some(TempoPick::Fast),
            true if tempo.is_tied()
                && tempo.speed() == SLOWER
                && self.dose(Effect::Reverb).heard() =>
            {
                Some(TempoPick::Slowed)
            }
            true => None,
        }
    }

    fn retime(&mut self, tempo: Tempo, cx: &mut Context<Self>) {
        self.speed.set(tempo);
        if let Some(playback) = self.playback.as_ref().and_then(WeakEntity::upgrade) {
            self.speed.hold(playback.read(cx).in_company());
            playback.update(cx, |playback, _| playback.keep_pace(tempo.speed()));
        }
    }

    fn tell_pace(&self, cx: &mut Context<Self>) {
        if let Some(playback) = self.playback.as_ref().and_then(WeakEntity::upgrade) {
            playback.update(cx, |playback, cx| playback.settle_pace(cx));
        }
    }

    pub fn engaged(&self) -> bool {
        self.writer.engaged()
    }

    pub fn idle(&self) -> bool {
        self.on_count() == 0 && !self.parked
    }

    pub fn turn_all_off(&mut self, cx: &mut Context<Self>) {
        let off = self.doses().map(|dose| Dose::new(false, dose.strength()));
        self.writer.set_all(off);
        self.lent = None;
        self.set_tempo(self.tempo().plain(), cx);
        self.centre_knob(cx);
        self.release_deck(cx);
    }

    pub(crate) fn follow(&mut self, playback: &Entity<Playback>, cx: &mut Context<Self>) {
        self.record = Record::of(playback.read(cx), cx);
        self.playback = Some(playback.downgrade());
        self.retime(self.tempo(), cx);
        cx.observe(playback, |this, playback, cx| {
            let together = playback.read(cx).in_company();
            if together != this.speed.held() {
                this.speed.hold(together);
                cx.notify();
            }
            let record = Record::of(playback.read(cx), cx);
            this.put_on(record, cx);
        })
        .detach();
    }

    fn put_on(&mut self, record: Record, cx: &mut Context<Self>) {
        let held = self.holds_deck();
        record.follow_on(&self.record, &mut self.writer);
        self.record = record;
        if held && !self.holds_deck() {
            cx.notify();
        }
    }

    pub fn holds_deck(&self) -> bool {
        self.writer.holds_deck()
    }

    pub fn grab_deck(&mut self, cx: &mut Context<Self>) {
        self.writer.grab_deck();
        cx.notify();
    }

    pub fn move_deck(&mut self, seconds: f32) {
        self.writer.move_deck(seconds);
    }

    pub fn release_deck(&mut self, cx: &mut Context<Self>) {
        if self.holds_deck() {
            self.writer.release_deck();
            cx.notify();
        }
    }

    pub fn knob(&self) -> f32 {
        self.writer.knob()
    }

    pub fn holds_knob(&self) -> bool {
        self.hold
    }

    pub fn knob_parked(&self) -> bool {
        self.parked
    }

    pub fn turn_knob(&mut self, place: f32, cx: &mut Context<Self>) {
        if place != self.knob() {
            self.writer.turn_knob(place);
            cx.notify();
        }
    }

    pub fn park_knob(&mut self, place: f32, cx: &mut Context<Self>) {
        self.writer.turn_knob(place);
        self.parked = self.knob() != 0.;
        cx.notify();
    }

    pub fn let_go_of_knob(&mut self, cx: &mut Context<Self>) {
        match self.hold {
            true => self.park_knob(self.knob(), cx),
            false => self.centre_knob(cx),
        }
    }

    pub fn centre_knob(&mut self, cx: &mut Context<Self>) {
        if self.knob() != 0. || self.parked {
            self.parked = false;
            self.writer.return_knob();
            cx.notify();
        }
    }

    pub fn hold_knob(&mut self, hold: bool, cx: &mut Context<Self>) {
        self.hold = hold;
        cx.notify();
        if !hold {
            self.centre_knob(cx);
        }
    }

    pub fn stand_by(&mut self, on: bool, cx: &mut Context<Self>) {
        if on {
            self.leaving = None;
            if !self.writer.standing_by() {
                self.writer.stand_by(true);
                cx.notify();
            }
            return;
        }
        if !self.parked {
            self.centre_knob(cx);
        }
        self.release_deck(cx);
        if self.writer.standing_by() && self.leaving.is_none() {
            self.leaving = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(LINGER).await;
                this.update(cx, |this, cx| {
                    this.leaving = None;
                    this.writer.stand_by(false);
                    cx.notify();
                })
                .ok();
            }));
        }
    }

    fn keep_own(&mut self, effect: Effect) {
        if effect == Effect::Reverb {
            self.lent = None;
        }
    }

    pub fn set_on(&mut self, effect: Effect, on: bool, cx: &mut Context<Self>) {
        self.keep_own(effect);
        let strength = self.dose(effect).strength();
        self.writer.set(effect, Dose::new(on, strength));
        self.save(cx);
    }

    pub fn take(
        &mut self,
        carried: &[(Effect, f32)],
        turn: Option<f32>,
        tempo: Option<Tempo>,
        cx: &mut Context<Self>,
    ) {
        if carried.is_empty() && tempo.is_none() {
            return;
        }
        for &(effect, strength) in carried {
            self.keep_own(effect);
            self.writer.set(effect, Dose::new(true, strength));
        }
        if let Some(turn) = turn {
            self.writer.set_turn(turn);
        }
        if let Some(tempo) = tempo {
            self.retime(tempo, cx);
        }
        self.save(cx);
    }

    pub fn glide_strength(&mut self, effect: Effect, strength: f32, cx: &mut Context<Self>) {
        let dose = self.dose(effect);
        let glided = Dose::new(dose.on(), strength);
        if glided == dose {
            return;
        }
        self.keep_own(effect);
        self.writer.set(effect, glided);
        self.save_later(cx);
    }

    pub fn turn(&self) -> f32 {
        self.writer.turn()
    }

    pub fn glide_turn(&mut self, turn: f32, cx: &mut Context<Self>) {
        if turn == self.turn() {
            return;
        }
        self.writer.set_turn(turn);
        self.save_later(cx);
    }

    fn save_later(&mut self, cx: &mut Context<Self>) {
        self.store = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(GLIDE_STORE).await;
            this.update(cx, |this, cx| this.save(cx)).ok();
        }));
        cx.notify();
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        self.store = None;
        let (doses, turn, tempo) = (*self.writer.doses(), self.writer.turn(), self.tempo());
        let lent = self.lent;
        self.settings.update(cx, |settings, cx| {
            settings.set_effects(&doses, turn, tempo, lent, cx)
        });
        self.tell_pace(cx);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::playback::tests::Deck;
    use gpui::{AppContext as _, TestAppContext};
    use music::connect::QueuedTrack;

    #[gpui::test]
    fn the_reverb_of_a_slowed_song_goes_back_to_how_it_was(cx: &mut TestAppContext) {
        let root = tempfile::tempdir().unwrap();
        let settings = cx.new(|_| AppSettings::scratch(root.path()));
        let effects = cx.new(|cx| Effects::new(settings.clone(), cx));
        effects.update(cx, |effects, cx| {
            let before = effects.dose(Effect::Reverb);
            assert_eq!(effects.picked_tempo(), Some(TempoPick::Usual));
            effects.pick_tempo(TempoPick::Slowed, cx);
            effects.pick_tempo(TempoPick::Slowed, cx);
            assert_eq!(effects.picked_tempo(), Some(TempoPick::Slowed));
            assert!(effects.dose(Effect::Reverb).heard());
            assert_eq!(effects.tempo(), Tempo::tied(SLOWER));
            effects.pick_tempo(TempoPick::Fast, cx);
            assert_eq!(effects.picked_tempo(), Some(TempoPick::Fast));
            assert_eq!(effects.dose(Effect::Reverb), before);

            effects.pick_tempo(TempoPick::Slowed, cx);
            let own = Dose::new(true, 0.9);
            effects.glide_strength(Effect::Reverb, own.strength(), cx);
            effects.pick_tempo(TempoPick::Usual, cx);
            assert_eq!(effects.dose(Effect::Reverb), own);
            assert!(!effects.untouched());

            effects.pick_tempo(TempoPick::Slowed, cx);
            effects.turn_all_off(cx);
            assert!(effects.untouched());
        });
        let kept = cx.read_entity(&settings, |settings, _| settings.tempo());
        assert_eq!(kept, Tempo::USUAL);
    }

    #[gpui::test]
    fn a_restart_does_not_make_the_reverb_of_a_slowed_song_the_listeners_own(
        cx: &mut TestAppContext,
    ) {
        let root = tempfile::tempdir().unwrap();
        for before in [Dose::new(false, 0.2), Dose::new(true, 0.7)] {
            for left in [TempoPick::Usual, TempoPick::Fast] {
                for noted in [true, false] {
                    let settings = cx.new(|_| AppSettings::scratch(root.path()));
                    let first = cx.new(|cx| Effects::new(settings.clone(), cx));
                    first.update(cx, |effects, cx| {
                        effects.writer.set(Effect::Reverb, before);
                        effects.pick_tempo(TempoPick::Slowed, cx);
                        if !noted {
                            effects.lent = None;
                            effects.save(cx);
                        }
                    });
                    let restarted = cx.new(|cx| Effects::new(settings, cx));
                    restarted.update(cx, |effects, cx| {
                        assert_eq!(effects.picked_tempo(), Some(TempoPick::Slowed));
                        effects.pick_tempo(TempoPick::Slowed, cx);
                        effects.pick_tempo(left, cx);
                        let wanted = match noted {
                            true => before,
                            false => SILENT[Effect::Reverb as usize],
                        };
                        assert_eq!(effects.dose(Effect::Reverb), wanted);
                    });
                }
            }
        }
    }

    #[gpui::test]
    fn a_reverb_set_by_hand_outlives_what_a_slowed_song_remembered(cx: &mut TestAppContext) {
        type Set = fn(&mut Effects, &mut Context<Effects>);
        let sets: [Set; 3] = [
            |effects, cx| effects.glide_strength(Effect::Reverb, 0.7, cx),
            |effects, cx| {
                effects.set_on(Effect::Reverb, false, cx);
                effects.set_on(Effect::Reverb, true, cx);
            },
            |effects, cx| effects.take(&[(Effect::Reverb, 0.6)], None, None, cx),
        ];
        let root = tempfile::tempdir().unwrap();
        for set in sets {
            for slowed_again in [true, false] {
                let settings = cx.new(|_| AppSettings::scratch(root.path()));
                let first = cx.new(|cx| Effects::new(settings.clone(), cx));
                let own = first.update(cx, |effects, cx| {
                    effects.pick_tempo(TempoPick::Slowed, cx);
                    effects.set_tempo(Tempo::USUAL, cx);
                    set(effects, cx);
                    effects.save(cx);
                    effects.dose(Effect::Reverb)
                });
                assert!(own.on());
                let restarted = cx.new(|cx| Effects::new(settings, cx));
                restarted.update(cx, |effects, cx| {
                    if slowed_again {
                        effects.pick_tempo(TempoPick::Slowed, cx);
                    }
                    effects.pick_tempo(TempoPick::Usual, cx);
                    assert_eq!(effects.dose(Effect::Reverb), own);
                });
            }
        }
    }

    #[gpui::test]
    fn a_stale_note_gives_way_to_the_reverb_that_is_on(cx: &mut TestAppContext) {
        let root = tempfile::tempdir().unwrap();
        let settings = cx.new(|_| AppSettings::scratch(root.path()));
        let effects = cx.new(|cx| Effects::new(settings, cx));
        effects.update(cx, |effects, cx| {
            let own = Dose::new(true, 0.7);
            effects.lent = Some(Dose::new(false, 0.4));
            effects.writer.set(Effect::Reverb, own);
            effects.pick_tempo(TempoPick::Slowed, cx);
            effects.pick_tempo(TempoPick::Usual, cx);
            assert_eq!(effects.dose(Effect::Reverb), own);
        });
    }

    #[gpui::test]
    fn a_speed_set_among_others_waits_until_they_leave(cx: &mut TestAppContext) {
        let mut deck = Deck::new(false, &["one", "two"], cx);
        let (_, settings) = deck.owners();
        let playback = deck.playback.clone();
        let effects = deck.cx.new(|cx| Effects::new(settings, cx));
        let heard = |cx: &mut TestAppContext| {
            let pace = cx.read_entity(&playback, |playback, _| playback.pace());
            let sped = cx.read_entity(&effects, |effects, _| effects.speed_reader().engaged());
            (pace, sped)
        };
        let together = |on: bool, cx: &mut TestAppContext| {
            playback.update(cx, |playback, cx| playback.keep_together(on, cx));
            cx.run_until_parked();
        };
        effects.update(deck.cx, |effects, cx| effects.follow(&playback, cx));
        effects.update(deck.cx, |effects, cx| {
            effects.set_tempo(Tempo::tied(1.25), cx)
        });
        assert_eq!(heard(deck.cx), (1.25, true));
        together(true, deck.cx);
        assert_eq!(heard(deck.cx), (1., false));
        effects.update(deck.cx, |effects, cx| {
            effects.set_tempo(Tempo::tied(0.8), cx)
        });
        assert_eq!(heard(deck.cx), (1., false));
        together(false, deck.cx);
        assert_eq!(heard(deck.cx), (0.8, true));
    }

    #[test]
    fn a_jam_played_here_leaves_the_hand_on_the_record_until_it_pauses_or_moves_on() {
        let jam = |song: &str, playing| {
            let state = Snapshot {
                track: Some(QueuedTrack::new(song.to_owned(), false)),
                playing,
                ..Snapshot::default()
            };
            Record::of_jam(&state, 0)
        };
        let mut deck = EffectsWriter::new(SILENT);
        let mut held_after = |record: Record| {
            deck.grab_deck();
            record.follow_on(&jam("a", true), &mut deck);
            deck.holds_deck()
        };
        assert!(held_after(jam("a", true)));
        assert!(!held_after(jam("a", false)));
        assert!(!held_after(jam("b", true)));
    }

    #[test]
    fn a_pause_a_seek_and_another_song_take_the_hand_off_the_record() {
        let playing = Record {
            track: Some(TrackId::from("local:a")),
            seeks: 3,
            turning: true,
        };
        let mut deck = EffectsWriter::new(SILENT);
        let mut held_after = |record: &Record| {
            deck.grab_deck();
            record.follow_on(&playing, &mut deck);
            deck.holds_deck()
        };
        assert!(held_after(&playing));
        assert!(!held_after(&Record {
            turning: false,
            ..playing.clone()
        }));
        assert!(!held_after(&Record {
            seeks: 4,
            ..playing.clone()
        }));
        assert!(!held_after(&Record {
            track: Some(TrackId::from("local:b")),
            ..playing.clone()
        }));
    }
}
