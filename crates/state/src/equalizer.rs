//! The equalizer the app plays through: the curve every engine reads, the profiles the settings
//! store it in, undo and redo, the sound each device rule asks for, and the clip warning the
//! output meter raises against it.

use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{App, Context, Entity, Subscription, Task};
use music::Meter;
use music::equalizer::{
    Correction, Curve, Edit, EqualizerWriter, PREAMP_RANGE, Preamp, Preset, Tone, apo,
};
use music::output::OutputId;
use music::takeover;

use crate::overload::{OutputLevel, Overload};
use crate::{AppSettings, Outcome, Outputs, Playback, Reloaded, Toast, Toasts};

mod dice;
mod headphones;
mod steps;

use dice::Dice;
use headphones::Headset;
pub use headphones::{Fetch, Worn};
use steps::History;
pub(crate) use steps::Place;

/// How long after the last glided edit the curve is stored, so a drag or a run of wheel steps
/// reaches the settings once, when it pauses.
const GLIDE_STORE: Duration = Duration::from_millis(300);
/// How many equalizer edits can be undone.
const UNDO_STEPS: usize = 50;

/// The equalizer as it plays. Created once in `Sonora`, it hands every engine the same reader
/// and meter, so a change reaches the output without a restart. It follows the output the sound
/// plays on and plays the sound that output's device rule names.
pub struct Equalizer {
    settings: Entity<AppSettings>,
    writer: EqualizerWriter,
    /// Shared with every engine like the equalizer's reader, and read only while watched.
    meter: Meter,
    overload: Overload,
    /// The output's level as the meter last read it, notified on its own.
    output_level: Entity<OutputLevel>,
    /// Stores a glided curve in the settings once the edits pause.
    glide_store: Option<Task<()>>,
    /// Stores a glided tone in the settings once the edits pause.
    tone_store: Option<Task<()>>,
    history: History,
    picks: u64,
    dice: Dice,
    /// The id of the output played on as `Outputs` last settled it, so a rule added for it can
    /// play at once and the same output again is not a move.
    output: Option<OutputId>,
    headset: Headset,
    /// The volume as playback last had it, so a change to it takes the clip warning down.
    volume: f32,
    _subscriptions: Vec<Subscription>,
}

/// A sound a device rule plays: a built-in preset, loaded into the unnamed profile the way
/// picking it does, or a stored profile by its name. The unnamed profile is never one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sound {
    Preset(Preset),
    Profile(String),
}

/// Which output a device rule is for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RuleDevice {
    /// One output, by the key `Outputs::binding_key` gives it. Its name is only shown.
    Output(OutputId),
    /// Every output no other rule names.
    Other,
}

/// The sound to play once the sound moves to a device. A device has one rule at most.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceRule {
    pub device: RuleDevice,
    pub sound: Sound,
}

impl RuleDevice {
    /// The output's key, or `None` for every other output. Two rules are for the same device
    /// when their keys are equal, whatever names they were seen with.
    pub fn id(&self) -> Option<&str> {
        match self {
            Self::Output(output) => Some(&output.id),
            Self::Other => None,
        }
    }
}

impl Equalizer {
    /// Plays what the settings hold. It follows no output until `follow` is called, since
    /// `Outputs` is built after the playback that reads this equalizer.
    pub fn new(settings: Entity<AppSettings>, cx: &mut Context<Self>) -> Self {
        let reloaded = cx.subscribe(&settings, |this, _, _: &Reloaded, cx| {
            // The file's curve and tone win over glides that were still to be stored.
            this.glide_store = None;
            this.tone_store = None;
            this.picks += 1;
            this.follow_settings(cx)
        });
        let mut writer = EqualizerWriter::new(
            settings.read(cx).equalizer(),
            settings.read(cx).equalizer_limiter(),
            settings.read(cx).equalizer_curve(),
        );
        writer.set_tone(settings.read(cx).equalizer_tone(), Edit::Replace);
        takeover::allow(settings.read(cx).equalizer_spotify());
        Self {
            settings,
            writer,
            meter: Meter::default(),
            overload: Overload::default(),
            output_level: cx.new(|_| OutputLevel::default()),
            glide_store: None,
            tone_store: None,
            history: History::default(),
            picks: 0,
            dice: Dice::new(),
            output: None,
            headset: Headset::default(),
            volume: 0.,
            _subscriptions: vec![reloaded],
        }
    }

    /// Starts following the output `outputs` plays on, and the volume of `playback`, which
    /// takes the clip warning down when it changes.
    pub(crate) fn follow(
        &mut self,
        playback: &Entity<Playback>,
        outputs: &Entity<Outputs>,
        cx: &mut Context<Self>,
    ) {
        self.volume = playback.read(cx).volume();
        self._subscriptions
            .push(cx.observe(playback, |this, playback, cx| {
                let volume = playback.read(cx).volume();
                if volume != this.volume {
                    this.volume = volume;
                    this.overload.settle(Instant::now());
                }
            }));
        self._subscriptions
            .push(cx.observe(outputs, |this, outputs, cx| {
                if let Some(output) = outputs.read(cx).binding_key() {
                    this.follow_output(output, cx);
                }
            }));
    }

    /// The reader every engine plays the curve through.
    pub(crate) fn reader(&self) -> music::Equalizer {
        self.writer.reader()
    }

    /// The meter every engine's output reports its loudest sample to.
    pub(crate) fn meter(&self) -> Meter {
        self.meter.clone()
    }

    pub fn enabled(&self) -> bool {
        self.writer.enabled()
    }

    /// The playing sound's own curve, the one profiles store and the filter list edits.
    pub fn curve(&self) -> &Curve {
        self.writer.curve()
    }

    /// The bass and treble laid over every sound.
    pub fn tone(&self) -> Tone {
        self.writer.tone()
    }

    pub fn shaped(&self) -> &Curve {
        self.writer.shaped()
    }

    pub fn correction(&self) -> Option<&Correction> {
        self.writer.correction()
    }

    /// The curve heard: the sound's own with the tone's shelves after it, and the preamp that
    /// makes room for both.
    pub fn played(&self) -> &Curve {
        self.writer.played()
    }

    /// Puts `tone` in place and stores it, the engines cross-fading to it. It turns the equalizer
    /// on like picking a sound does, since a tone is only heard through it.
    pub fn set_tone(&mut self, tone: Tone, cx: &mut Context<Self>) {
        self.tone_store = None;
        self.writer.set_tone(tone, Edit::Replace);
        self.toned(cx);
        self.store_tone(cx);
    }

    /// Puts `tone` in place the way a slider drag does: the engines glide to it, and the settings
    /// store it once the edits pause.
    pub fn glide_tone(&mut self, tone: Tone, cx: &mut Context<Self>) {
        if tone == self.writer.tone() {
            return;
        }
        self.writer.set_tone(tone, Edit::Glide);
        self.toned(cx);
        self.tone_store = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(GLIDE_STORE).await;
            this.update(cx, |this, cx| {
                this.tone_store = None;
                this.store_tone(cx);
            })
            .ok();
        }));
    }

    /// Turns the equalizer on or off. The engines pick the change up on their next frame and
    /// fade to it, so no restart and no click.
    pub fn set_enabled(&mut self, on: bool, cx: &mut Context<Self>) {
        self.writer.set_enabled(on);
        self.overload.settle(Instant::now());
        self.settings
            .update(cx, |settings, cx| settings.set_equalizer(on, cx));
        cx.notify();
    }

    /// Whether the output is limited under full scale while the equalizer is on.
    pub fn limiter(&self) -> bool {
        self.writer.limiter()
    }

    /// Turns the limiter on or off. The engines crossfade to it on their next frame.
    pub fn set_limiter(&mut self, on: bool, cx: &mut Context<Self>) {
        self.writer.set_limiter(on);
        self.overload.settle(Instant::now());
        self.settings
            .update(cx, |settings, cx| settings.set_equalizer_limiter(on, cx));
        cx.notify();
    }

    pub fn set_spotify(&mut self, on: bool, cx: &mut Context<Self>) {
        takeover::allow(on);
        self.settings
            .update(cx, |settings, cx| settings.set_equalizer_spotify(on, cx));
        cx.notify();
    }

    /// Puts a whole curve in place of the playing profile's, the way a preset pick or a typed
    /// value does: the engines cross-fade to it.
    pub fn set_curve(&mut self, curve: Curve, cx: &mut Context<Self>) {
        if curve == *self.writer.curve() {
            return;
        }
        self.store_glided(cx);
        self.history.record(self.step(cx));
        self.replace_curve(curve, cx);
    }

    /// How many times another sound was put in place, as opposed to the playing one edited.
    pub fn picks(&self) -> u64 {
        self.picks
    }

    /// Puts `curve` in place of the playing sound's as one undo step. A saved sound keeps its
    /// own curve, and `curve` plays as the unsaved one.
    pub fn rework(&mut self, curve: Curve, cx: &mut Context<Self>) {
        self.store_glided(cx);
        if !matches!(self.settings.read(cx).equalizer_place(), Place::Named(_)) {
            self.set_curve(curve, cx);
            return;
        }
        self.history.record(self.step(cx));
        let name = i18n::lookup("settings-equalizer-custom", None);
        let replaced = self.settings.update(cx, |settings, cx| {
            settings.play_equalizer_unsaved(&name, &curve, cx)
        });
        self.hear(curve, cx);
        if replaced {
            self.offer_undo("equalizer-unsaved-replaced", cx);
        }
    }

    /// Whether there is an edit to undo, and whether there is an undo to redo.
    pub fn history(&self) -> (bool, bool) {
        self.history.open()
    }

    /// Puts a curve in place that moves one filter a little from the playing one, the way a
    /// drag does: the engines glide it there. The settings store it once the edits pause.
    pub fn glide_curve(&mut self, curve: Curve, cx: &mut Context<Self>) {
        if curve == *self.writer.curve() {
            return;
        }
        // A glide waiting to be stored belongs to the gesture that started it.
        if self.glide_store.is_none() {
            self.history.record(self.step(cx));
        }
        self.writer.set_curve(curve, Edit::Glide);
        self.overload.settle(Instant::now());
        self.glide_store = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(GLIDE_STORE).await;
            this.update(cx, |this, cx| this.store_glided(cx)).ok();
        }));
        cx.notify();
    }

    /// The preamp the curve heard resolves to, in decibels, with room for the tone's boost.
    pub fn preamp_db(&self) -> f64 {
        self.writer.preamp_db()
    }

    pub fn own_preamp_db(&self) -> f64 {
        self.writer.own_preamp_db()
    }

    /// How many decibels over full scale the clip warning says the output went, to a tenth,
    /// while something watches. It changes at most about once a second, and the equalizer
    /// notifies only when it does.
    pub fn overload(&self) -> Option<f64> {
        self.overload.db()
    }

    /// The preamp "Lower preamp" would set, or `None` without an overload or when the preamp
    /// is as low as it goes.
    pub fn lowered_preamp(&self) -> Option<f64> {
        self.overload.lowered(self.writer.preamp_db())
    }

    /// The output's recent level. It notifies on its own about ten times a second while the
    /// meter is watched, so a level meter observes it rather than the equalizer.
    pub fn output_level(&self) -> Entity<OutputLevel> {
        self.output_level.clone()
    }

    /// Starts the level meter and the clip warning afresh, from no overload, for a screen that
    /// starts watching. `Signal::watch` then reads the meter on its own tick.
    pub(crate) fn reset_meter(&mut self, cx: &mut Context<Self>) {
        self.overload = Overload::default();
        self.meter.take();
        self.output_level.update(cx, |level, cx| level.reset(cx));
        cx.notify();
    }

    /// Reads the meter once, the loudest sample since the read before, feeding the level meter
    /// and the clip warning. It notifies only when the warning changed.
    pub(crate) fn read_meter(&mut self, cx: &mut Context<Self>) {
        let (peak, now) = (self.meter.take(), Instant::now());
        self.output_level
            .update(cx, |level, cx| level.observe(peak, now, cx));
        if self.overload.observe(peak, now) {
            cx.notify();
        }
    }

    /// Lowers the preamp by the overload and a margin, made manual, so what overloaded fits. The
    /// sound stores its own preamp, which the tone lowers further, so the stored one keeps the
    /// difference between the two.
    pub fn lower_preamp(&mut self, cx: &mut Context<Self>) {
        let Some(preamp) = self.lowered_preamp() else {
            return;
        };
        let own = self.writer.own_preamp_db() - self.writer.preamp_db();
        let preamp = (preamp + own).clamp(*PREAMP_RANGE.start(), *PREAMP_RANGE.end());
        let filters = self.writer.curve().filters().to_vec();
        if let Ok(curve) = Curve::new(Preamp::Manual(preamp), filters) {
            self.set_curve(curve, cx);
        }
    }

    /// Adds `rule` in place of the one its device had. When it is the rule the output played on
    /// now goes by, its sound plays at once.
    pub fn set_rule(&mut self, rule: DeviceRule, cx: &mut Context<Self>) {
        let device = rule.device.clone();
        self.settings
            .update(cx, |settings, cx| settings.set_equalizer_rule(rule, cx));
        let governs = self.output.as_ref().is_some_and(|output| {
            self.settings
                .read(cx)
                .equalizer_rule_for_output(&output.id)
                .is_some_and(|rule| rule.device.id() == device.id())
        });
        if governs {
            self.play_output_sound(cx);
        }
    }

    /// Removes the rule for `device`. What plays stays.
    pub fn remove_rule(&mut self, device: &RuleDevice, cx: &mut Context<Self>) {
        self.settings.update(cx, |settings, cx| {
            settings.remove_equalizer_rule(device, cx)
        });
    }

    /// Plays `sound` and turns the equalizer on, the way picking it does. A profile that is no
    /// longer stored plays nothing.
    pub fn play_sound(&mut self, sound: &Sound, cx: &mut Context<Self>) {
        if self.load_sound(sound, cx) && !self.enabled() {
            self.set_enabled(true, cx);
        }
    }

    /// Plays profile `index`, cross-fading to its curve.
    pub fn select_profile(&mut self, index: usize, cx: &mut Context<Self>) {
        self.store_glided(cx);
        if self.settings.read(cx).equalizer_profile() == index {
            return;
        }
        self.history.record(self.step(cx));
        self.picks += 1;
        self.settings.update(cx, |settings, cx| {
            settings.select_equalizer_profile(index, cx)
        });
        self.follow_settings(cx);
    }

    /// Plays profile `index` and turns the equalizer on, the way picking a sound does.
    pub fn play_profile(&mut self, index: usize, cx: &mut Context<Self>) {
        self.select_profile(index, cx);
        if !self.enabled() {
            self.set_enabled(true, cx);
        }
    }

    /// Plays `preset` in the profile with no name, switching to it first when another plays, and
    /// turns the equalizer on. A named profile is never overwritten.
    pub fn play_preset(&mut self, preset: Preset, cx: &mut Context<Self>) {
        self.load_preset(preset, cx);
        if !self.enabled() {
            self.set_enabled(true, cx);
        }
    }

    /// Puts `preset` in the profile with no name and plays that profile, leaving the equalizer on
    /// or off.
    fn load_preset(&mut self, preset: Preset, cx: &mut Context<Self>) {
        let curve = preset.curve();
        self.store_glided(cx);
        let place = self.settings.read(cx).equalizer_place();
        if place == Place::BuiltIn && curve == *self.writer.curve() {
            return;
        }
        self.history.record(self.step(cx));
        self.picks += 1;
        self.keep_edited(cx);
        self.settings.update(cx, |settings, cx| {
            settings.play_equalizer_scratch(&curve, false, cx)
        });
        self.follow_settings(cx);
    }

    /// Switches to `sound` and leaves the equalizer on or off. A stored profile that plays
    /// already keeps its undo history. Returns false when `sound` names no stored profile.
    fn load_sound(&mut self, sound: &Sound, cx: &mut Context<Self>) -> bool {
        match sound {
            Sound::Preset(preset) => self.load_preset(*preset, cx),
            Sound::Profile(name) => {
                let settings = self.settings.read(cx);
                let Some(index) = settings.equalizer_profile_named(name) else {
                    return false;
                };
                if index != settings.equalizer_profile() {
                    self.select_profile(index, cx);
                }
            }
        }
        true
    }

    /// Adds a profile named after `name` holding `curve` and plays it. `AppSettings` makes the
    /// name unique.
    pub fn add_profile(&mut self, name: &str, curve: Curve, cx: &mut Context<Self>) {
        self.store_glided(cx);
        self.history.record(self.step(cx));
        self.picks += 1;
        self.settings.update(cx, |settings, cx| {
            settings.add_equalizer_profile(name, &curve, cx)
        });
        self.follow_settings(cx);
    }

    pub fn add_received(&mut self, name: &str, curve: Curve, cx: &mut Context<Self>) -> bool {
        let (curve, turned_down) = curve.tamed(self.limiter());
        self.add_profile(name, curve, cx);
        turned_down
    }

    pub fn rename_profile(
        &mut self,
        index: usize,
        from: &str,
        name: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        self.store_glided(cx);
        let done = self.settings.update(cx, |settings, cx| {
            settings.rename_equalizer_profile(index, from, name, cx)
        });
        let to = self
            .settings
            .read(cx)
            .equalizer_profiles()
            .nth(index)
            .map(str::to_owned);
        if let Some(to) = to.filter(|_| done && !from.is_empty()) {
            self.history.rename(from, &to);
        }
        cx.notify();
        done
    }

    /// Saves the playing curve as a new profile named after `name` and plays it. When the curve
    /// was in the profile with no name, that profile goes back to flat. `AppSettings` makes the
    /// name unique.
    pub fn save_as(&mut self, name: &str, cx: &mut Context<Self>) {
        self.store_glided(cx);
        let settings = self.settings.read(cx);
        if settings.equalizer_place() == Place::Unsaved {
            let index = settings.equalizer_profile();
            let from = settings.equalizer_profile_name().to_owned();
            self.rename_profile(index, &from, name, cx);
            return;
        }
        let curve = self.writer.curve().clone();
        self.settings.update(cx, |settings, cx| {
            if settings.equalizer_scratch() == Some(settings.equalizer_profile()) {
                settings.set_equalizer_curve(&Preset::Flat.curve(), cx);
            }
            settings.add_equalizer_profile(name, &curve, cx);
        });
        self.follow_settings(cx);
    }

    /// Removes profile `index` while it is still the one named `name`, unless it is the only
    /// one, and the rules that play it. When it was playing, the sound the output's rule names
    /// plays, else the profile `AppSettings` picks.
    pub fn remove_profile(&mut self, index: usize, name: &str, cx: &mut Context<Self>) {
        self.store_glided(cx);
        let settings = self.settings.read(cx);
        let playing = settings.equalizer_profile() == index;
        let unsaved = settings.equalizer_unsaved() == Some(index);
        let count = settings.equalizer_profiles().count();
        let before = self.step(cx);
        if playing {
            self.picks += 1;
        }
        self.settings.update(cx, |settings, cx| {
            settings.remove_equalizer_profile(index, name, cx)
        });
        if self.settings.read(cx).equalizer_profiles().count() < count {
            match unsaved {
                true => {
                    self.history.record(before);
                    self.offer_undo("equalizer-unsaved-removed", cx);
                }
                false => self.history.forget(name),
            }
        }
        self.follow_settings(cx);
        if let Some(sound) = self.output_sound(cx).filter(|_| playing) {
            self.load_sound(&sound, cx);
        }
    }

    /// Reads an Equalizer APO or AutoEQ text into a new profile named after `name` and plays
    /// it. Returns the lines it left out and whether it was turned down for being far too loud,
    /// or why nothing was imported.
    pub fn import(
        &mut self,
        name: &str,
        text: &str,
        cx: &mut Context<Self>,
    ) -> Result<(Vec<apo::Skipped>, bool), apo::Refused> {
        let parsed = apo::parse(text)?;
        let turned_down = self.add_received(name, parsed.curve, cx);
        Ok((parsed.skipped, turned_down))
    }

    /// The playing curve as an Equalizer APO text.
    pub fn export(&self) -> String {
        apo::export(self.writer.curve())
    }

    /// Follows a tone that was just put in place: the clip warning starts afresh, and the
    /// equalizer turns on when it was off.
    fn toned(&mut self, cx: &mut Context<Self>) {
        self.overload.settle(Instant::now());
        match self.enabled() {
            true => cx.notify(),
            false => self.set_enabled(true, cx),
        }
    }

    fn store_tone(&mut self, cx: &mut Context<Self>) {
        let tone = self.writer.tone();
        self.settings
            .update(cx, |settings, cx| settings.set_equalizer_tone(tone, cx));
    }

    fn replace_curve(&mut self, curve: Curve, cx: &mut Context<Self>) {
        self.writer.set_curve(curve, Edit::Replace);
        self.overload.settle(Instant::now());
        self.save_curve(cx);
    }

    /// Stores a glided curve that waits for the edits to pause now, so a profile change that
    /// follows keeps it in the profile it was made in.
    fn store_glided(&mut self, cx: &mut Context<Self>) {
        if self.glide_store.take().is_some() {
            self.save_curve(cx);
        }
    }

    /// Takes in output `id` as the one played on, and plays the sound its rule names when it is
    /// another output than the last one.
    fn follow_output(&mut self, output: OutputId, cx: &mut Context<Self>) {
        let same = self
            .output
            .as_ref()
            .is_some_and(|last| last.id == output.id);
        self.output = Some(output);
        if same {
            return;
        }
        self.fit(cx);
        self.play_output_sound(cx);
        cx.notify();
    }

    /// The sound the output played on asks for: its own rule's, else the one for any other
    /// device.
    fn output_sound(&self, cx: &App) -> Option<Sound> {
        let output = self.output.as_ref()?;
        let rule = self
            .settings
            .read(cx)
            .equalizer_rule_for_output(&output.id)?;
        Some(rule.sound.clone())
    }

    /// Plays the sound the output played on asks for and turns the equalizer on. Nothing changes
    /// when no rule applies.
    fn play_output_sound(&mut self, cx: &mut Context<Self>) {
        let Some(sound) = self.output_sound(cx) else {
            return;
        };
        log::info!("equalizer: playing {sound:?}, the sound for the output played on");
        self.play_sound(&sound, cx);
    }

    /// Plays what the settings say, the equalizer on or off and the selected profile's curve,
    /// as one replace, so the sound, the picker and the screen agree after a profile change. A
    /// tone still waiting to be stored is newer than the settings' and stays.
    fn follow_settings(&mut self, cx: &mut Context<Self>) {
        let settings = self.settings.read(cx);
        let (on, curve) = (settings.equalizer(), settings.equalizer_curve());
        self.writer.set_limiter(settings.equalizer_limiter());
        takeover::allow(settings.equalizer_spotify());
        if self.tone_store.is_none() {
            self.writer
                .set_tone(settings.equalizer_tone(), Edit::Replace);
        }
        self.fit(cx);
        self.overload.settle(Instant::now());
        // Whichever change is heard goes last, so only one replace reaches the ear.
        match on {
            true => {
                self.writer.set_curve(curve, Edit::Replace);
                self.writer.set_enabled(true);
            }
            false => {
                self.writer.set_enabled(false);
                self.writer.set_curve(curve, Edit::Replace);
            }
        }
        cx.notify();
    }

    fn save_curve(&mut self, cx: &mut Context<Self>) {
        self.glide_store = None;
        let curve = self.writer.curve().clone();
        self.settings
            .update(cx, |settings, cx| settings.set_equalizer_curve(&curve, cx));
        let settings = self.settings.read(cx);
        if settings.equalizer_scratch() == Some(settings.equalizer_profile()) {
            self.keep_edited(cx);
        }
        cx.notify();
    }

    fn keep_edited(&mut self, cx: &mut Context<Self>) {
        let name = i18n::lookup("settings-equalizer-custom", None);
        let replaced = self.settings.update(cx, |settings, cx| {
            settings.keep_equalizer_scratch(&name, cx)
        });
        if replaced {
            self.offer_undo("equalizer-unsaved-replaced", cx);
        }
    }

    fn offer_undo(&self, key: &'static str, cx: &mut Context<Self>) {
        let Some(step) = self.history.latest() else {
            return;
        };
        let equalizer = cx.weak_entity();
        let toast = Toast::new(Outcome::Info, key).undo(move |cx| {
            equalizer
                .update(cx, |equalizer, cx| equalizer.undo_back_to(step, cx))
                .ok();
        });
        Toasts::post(toast, cx);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::Path;

    use gpui::TestAppContext;
    use music::equalizer::{Filter, Kind, Width};

    use super::*;
    use crate::SoundView::{self, Advanced, Bands, Simple};

    const ORDERS: [[SoundView; 3]; 6] = [
        [Simple, Bands, Advanced],
        [Simple, Advanced, Bands],
        [Bands, Simple, Advanced],
        [Bands, Advanced, Simple],
        [Advanced, Simple, Bands],
        [Advanced, Bands, Simple],
    ];

    fn stored(root: &Path) -> BTreeMap<String, String> {
        std::fs::read_dir(root.join("equalizer"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .map(|path| {
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                (name, std::fs::read_to_string(path).unwrap())
            })
            .collect()
    }

    fn worn(output: &OutputId, gain: f64) -> Worn {
        let filter = Filter::new(Kind::Peak, 100., gain, Width::Q(1.), true).unwrap();
        Worn {
            output: output.clone(),
            model: "Arctis".to_owned(),
            source: String::new(),
            on: true,
            correction: Correction::new(vec![filter]).unwrap(),
        }
    }

    #[gpui::test]
    fn no_order_of_views_changes_a_sound_or_its_preamp(cx: &mut TestAppContext) {
        let root = tempfile::tempdir().unwrap();
        let settings = cx.new(|_| AppSettings::scratch(root.path()));
        let equalizer = cx.new(|cx| Equalizer::new(settings.clone(), cx));
        let banded = Curve::bands(&[8.5, 7.5, 6.5, 2.5, 1.]).filters().to_vec();
        let shelf = Filter::new(Kind::LowShelf, 90., 9., Width::Q(0.7), true).unwrap();
        let dip = Filter::new(Kind::Peak, 420., -3., Width::Octaves(1.2), false).unwrap();
        let sounds = [
            ("By hand", Preamp::Manual(2.2), banded.clone()),
            ("Automatic", Preamp::Auto, banded),
            ("Filters", Preamp::Manual(-3.4), vec![shelf, dip]),
            ("Filters, automatic", Preamp::Auto, vec![shelf, dip]),
        ];
        let settle = |cx: &mut TestAppContext| {
            cx.executor().advance_clock(Duration::from_secs(5));
            cx.run_until_parked();
        };

        for (name, preamp, filters) in sounds {
            let curve = Curve::new(preamp, filters).unwrap();
            equalizer.update(cx, |equalizer, cx| {
                equalizer.add_profile(name, curve.clone(), cx)
            });
            settle(cx);
            let files = stored(root.path());
            assert!(files.contains_key(&format!("{name}.json")), "{files:?}");

            for limiter in [false, true] {
                equalizer.update(cx, |equalizer, cx| equalizer.set_limiter(limiter, cx));
                let (heard, history) = equalizer.read_with(cx, |this, _| {
                    ((this.preamp_db(), this.own_preamp_db()), this.history())
                });
                for view in ORDERS.into_iter().flatten() {
                    settings.update(cx, |settings, cx| settings.set_equalizer_view(view, cx));
                    settle(cx);

                    settings.read_with(cx, |settings, _| {
                        assert_eq!(settings.equalizer_view(), Some(view));
                        assert_eq!(settings.equalizer_profile_name(), name);
                        assert_eq!(settings.equalizer_curve(), curve);
                    });
                    equalizer.read_with(cx, |this, _| {
                        assert_eq!(this.curve(), &curve);
                        assert_eq!((this.preamp_db(), this.own_preamp_db()), heard);
                        assert_eq!(this.history(), history);
                    });
                    assert_eq!(stored(root.path()), files, "{name} in {view:?}");
                }
            }
        }
    }

    struct Desk {
        root: tempfile::TempDir,
        settings: Entity<AppSettings>,
        equalizer: Entity<Equalizer>,
    }

    impl Desk {
        fn new(cx: &mut TestAppContext) -> Self {
            Self::at(tempfile::tempdir().unwrap(), cx)
        }

        fn at(root: tempfile::TempDir, cx: &mut TestAppContext) -> Self {
            i18n::set(i18n::resolve("en-US"));
            let settings = cx.new(|_| AppSettings::scratch(root.path()));
            let equalizer = cx.new(|cx| Equalizer::new(settings.clone(), cx));
            Self {
                root,
                settings,
                equalizer,
            }
        }

        fn restarted(self, cx: &mut TestAppContext) -> Self {
            self.settle(cx);
            Self::at(self.root, cx)
        }

        fn settle(&self, cx: &mut TestAppContext) {
            cx.executor().advance_clock(Duration::from_secs(5));
            cx.run_until_parked();
        }

        fn run(
            &self,
            cx: &mut TestAppContext,
            change: impl FnOnce(&mut Equalizer, &mut Context<Equalizer>),
        ) {
            self.equalizer.update(cx, change);
            self.settle(cx);
        }

        fn place(&self, cx: &mut TestAppContext) -> Place {
            self.settings
                .read_with(cx, |settings, _| settings.equalizer_place())
        }

        fn unsaved(&self, cx: &mut TestAppContext) -> Option<Curve> {
            self.settings.read_with(cx, |settings, _| {
                settings.equalizer_profile_curve(settings.equalizer_unsaved()?)
            })
        }

        fn heard(&self, cx: &mut TestAppContext) -> Curve {
            let (heard, stored) = self.equalizer.read_with(cx, |this, cx| {
                (
                    this.curve().clone(),
                    this.settings.read(cx).equalizer_curve(),
                )
            });
            assert_eq!(heard, stored);
            heard
        }

        fn names(&self, cx: &mut TestAppContext) -> Vec<String> {
            self.settings.read_with(cx, |settings, _| {
                settings
                    .equalizer_profiles()
                    .filter(|name| !name.is_empty())
                    .map(str::to_owned)
                    .collect()
            })
        }
    }

    fn undo_toast(cx: &mut TestAppContext) -> Option<crate::ToastAction> {
        cx.update(|cx| {
            let toasts = Toasts::entity(cx);
            let toast = toasts.read(cx).shown().last().cloned()?;
            assert_eq!(toast.key, "equalizer-unsaved-replaced");
            toast.action
        })
    }

    #[gpui::test]
    fn replacing_an_unsaved_sound_says_so_and_can_be_undone(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        let [first, second, third] = [5., 7., 8.].map(|gain| Curve::bands(&[gain, 3.]));

        desk.run(cx, |this, cx| this.play_preset(Preset::Rock, cx));
        desk.run(cx, |this, cx| this.set_curve(first.clone(), cx));
        assert_eq!(desk.place(cx), Place::Unsaved);
        desk.run(cx, |this, cx| this.play_preset(Preset::Jazz, cx));
        assert_eq!(desk.place(cx), Place::BuiltIn);
        assert_eq!(desk.unsaved(cx), Some(first.clone()));
        assert!(undo_toast(cx).is_none());

        desk.equalizer.update(cx, |this, cx| {
            this.glide_curve(second.clone(), cx);
        });
        cx.executor().advance_clock(GLIDE_STORE * 2);
        cx.run_until_parked();
        assert_eq!(desk.unsaved(cx), Some(second.clone()));
        let undo = undo_toast(cx).unwrap();
        desk.run(cx, |this, cx| this.set_curve(third.clone(), cx));
        assert_eq!(desk.names(cx), ["Custom"]);
        desk.run(cx, |this, cx| {
            this.add_profile("Mine", first.clone(), cx);
            this.play_preset(Preset::Pop, cx);
        });

        cx.update(|cx| undo.run(cx));
        assert_eq!(desk.place(cx), Place::BuiltIn);
        assert_eq!(desk.heard(cx), Preset::Jazz.curve());
        assert_eq!(desk.unsaved(cx), Some(first.clone()));
        cx.update(|cx| undo.run(cx));
        assert_eq!(desk.unsaved(cx), Some(first.clone()));

        desk.run(cx, |this, cx| this.redo(cx));
        assert_eq!(desk.unsaved(cx), Some(second));
        desk.run(cx, |this, cx| this.redo(cx));
        assert_eq!(desk.heard(cx), third);
        desk.run(cx, |this, cx| (0..4).for_each(|_| this.undo(cx)));
        assert_eq!(desk.heard(cx), Preset::Rock.curve());
        assert_eq!(desk.unsaved(cx), None);
        assert_eq!(desk.names(cx), ["Mine"]);
    }

    #[gpui::test]
    fn no_other_way_to_play_a_sound_touches_the_unsaved_one(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        let edited = Curve::bands(&[5., 3.]);
        let own = Curve::bands(&[2.]);
        desk.run(cx, |this, cx| this.add_profile("Mine", own.clone(), cx));
        desk.run(cx, |this, cx| this.play_preset(Preset::Rock, cx));
        desk.run(cx, |this, cx| this.set_curve(edited.clone(), cx));

        let output = |id: &str| OutputId {
            id: id.to_owned(),
            name: id.to_owned(),
        };
        let rule = |id: &str, sound| DeviceRule {
            device: RuleDevice::Output(output(id)),
            sound,
        };
        desk.run(cx, |this, cx| {
            this.set_rule(rule("a", Sound::Profile("Mine".to_owned())), cx);
            this.set_rule(rule("b", Sound::Preset(Preset::Jazz)), cx);
        });
        desk.run(cx, |this, cx| this.follow_output(output("a"), cx));
        assert_eq!(desk.place(cx), Place::Named("Mine".to_owned()));
        assert_eq!(desk.unsaved(cx), Some(edited.clone()));
        desk.run(cx, |this, cx| this.follow_output(output("b"), cx));
        assert_eq!(desk.heard(cx), Preset::Jazz.curve());
        desk.run(cx, |this, cx| this.roll(cx));
        assert_eq!(desk.place(cx), Place::Dice);
        desk.run(cx, |this, cx| this.add_profile("Pasted", own.clone(), cx));
        assert_eq!(desk.unsaved(cx), Some(edited.clone()));

        desk.run(cx, |this, cx| {
            this.play_sound(&Sound::Profile("Mine".to_owned()), cx)
        });
        desk.run(cx, |this, cx| this.set_curve(Curve::bands(&[3.]), cx));
        assert_eq!(desk.place(cx), Place::Named("Mine".to_owned()));
        assert_eq!(desk.unsaved(cx), Some(edited));
        assert_eq!(desk.names(cx).len(), 3);
        assert!(undo_toast(cx).is_none());
    }

    #[gpui::test]
    fn a_deafening_sound_from_someone_else_is_stored_turned_down(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        let mild = Curve::bands(&[3., 2.]);
        desk.run(cx, |this, cx| {
            let imported = this.import("Mild", &apo::export(&mild), cx);
            assert_eq!(imported, Ok((Vec::new(), false)));
        });
        assert_eq!(desk.heard(cx).filters(), mild.filters());

        let loud = Curve::bands(&[24.; 10]);
        desk.run(cx, |this, cx| {
            this.set_limiter(true, cx);
            assert!(this.add_received("Loud", loud.clone(), cx));
            assert!(this.preamp_db() < -20.);
        });
        assert_eq!(desk.heard(cx).filters(), loud.filters());
        assert_eq!(desk.names(cx), ["Mild", "Loud"]);
    }

    #[gpui::test]
    fn an_unsaved_sound_survives_a_restart_until_it_is_saved(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        let edited = Curve::bands(&[5., 3.]);
        desk.run(cx, |this, cx| this.set_curve(edited.clone(), cx));

        let desk = desk.restarted(cx);
        assert_eq!(desk.place(cx), Place::Unsaved);
        assert_eq!(desk.heard(cx), edited);
        desk.run(cx, |this, cx| this.save_as("Custom", cx));
        assert_eq!(desk.place(cx), Place::Named("Custom".to_owned()));

        let desk = desk.restarted(cx);
        assert_eq!(desk.unsaved(cx), None);
        assert_eq!(desk.heard(cx), edited);
        desk.run(cx, |this, cx| this.play_preset(Preset::Rock, cx));
        desk.run(cx, |this, cx| this.set_curve(Curve::bands(&[7.]), cx));
        assert_eq!(desk.names(cx), ["Custom", "Custom 2"]);
        assert!(undo_toast(cx).is_none());

        let index = desk
            .settings
            .read_with(cx, |settings, _| settings.equalizer_unsaved())
            .unwrap();
        desk.run(cx, |this, cx| this.remove_profile(index, "Custom 2", cx));
        assert_eq!(desk.names(cx), ["Custom"]);
        desk.run(cx, |this, cx| this.undo(cx));
        assert_eq!(desk.place(cx), Place::Unsaved);
        assert_eq!(desk.heard(cx), Curve::bands(&[7.]));
    }

    #[gpui::test]
    fn undo_follows_a_renamed_sound_and_skips_a_deleted_one(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        let [one, two] = [1., 2.].map(|gain| Curve::bands(&[gain]));
        desk.run(cx, |this, cx| this.add_profile("Old", one.clone(), cx));
        desk.run(cx, |this, cx| this.set_curve(two.clone(), cx));
        let index = desk
            .settings
            .read_with(cx, |settings, _| settings.equalizer_profile());
        desk.run(cx, |this, cx| {
            assert!(this.rename_profile(index, "Old", "New", cx));
            this.undo(cx);
        });
        assert_eq!(desk.place(cx), Place::Named("New".to_owned()));
        assert_eq!(desk.heard(cx), one);

        desk.run(cx, |this, cx| this.play_preset(Preset::Rock, cx));
        desk.run(cx, |this, cx| this.remove_profile(index, "New", cx));
        desk.run(cx, |this, cx| this.undo(cx));
        assert!(desk.names(cx).is_empty());
        assert_eq!(desk.place(cx), Place::BuiltIn);
        assert_eq!(desk.unsaved(cx), None);
    }

    #[gpui::test]
    fn reworking_a_saved_sound_leaves_it_and_is_one_step_back(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        let own = Curve::new(
            Preamp::Auto,
            vec![Filter::new(Kind::LowShelf, 90., 6., Width::Q(0.7), true).unwrap()],
        )
        .unwrap();
        desk.run(cx, |this, cx| this.add_profile("Mine", own.clone(), cx));

        for reworked in [Curve::bands(&[5., 3.]), Preset::Flat.curve()] {
            desk.run(cx, |this, cx| this.rework(reworked.clone(), cx));
            assert_eq!(desk.place(cx), Place::Unsaved);
            assert_eq!(desk.heard(cx), reworked);

            desk.run(cx, |this, cx| this.undo(cx));
            assert_eq!(desk.place(cx), Place::Named("Mine".to_owned()));
            assert_eq!(desk.heard(cx), own);
            assert_eq!(desk.unsaved(cx), None);
            assert_eq!(desk.names(cx), ["Mine"]);
        }

        desk.run(cx, |this, cx| this.set_curve(Curve::bands(&[2.]), cx));
        desk.run(cx, |this, cx| this.set_curve(own.clone(), cx));
        desk.run(cx, |this, cx| this.play_preset(Preset::Rock, cx));
        desk.run(cx, |this, cx| this.set_curve(own.clone(), cx));
        desk.run(cx, |this, cx| this.rework(Curve::bands(&[4.]), cx));
        assert_eq!(desk.place(cx), Place::Unsaved);
        desk.run(cx, |this, cx| this.undo(cx));
        assert_eq!(desk.heard(cx), own);
        assert_eq!(desk.unsaved(cx), Some(own));
    }

    #[gpui::test]
    fn only_another_sound_counts_as_a_pick(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        let picks = |cx: &mut TestAppContext| desk.equalizer.read_with(cx, |this, _| this.picks());
        let counted = |cx: &mut TestAppContext,
                       change: fn(&mut Equalizer, &mut Context<Equalizer>)| {
            let before = picks(cx);
            desk.run(cx, change);
            picks(cx) != before
        };

        assert!(counted(cx, |this, cx| this.play_preset(Preset::Rock, cx)));
        assert!(!counted(cx, |this, cx| this.set_curve(Curve::bands(&[1.]), cx)));
        assert!(!counted(cx, |this, cx| this.set_curve(Curve::bands(&[2.]), cx)));
        assert!(!counted(cx, |this, cx| this.undo(cx)));
        assert!(counted(cx, |this, cx| this.undo(cx)));
        assert!(counted(cx, |this, cx| this.add_profile(
            "Mine",
            Curve::bands(&[3.]),
            cx
        )));
        assert!(!counted(cx, |this, cx| this.save_as("Copy", cx)));
        assert!(counted(cx, |this, cx| this.roll(cx)));
    }

    #[gpui::test]
    fn worn_headphones_lower_the_preamp_heard_and_not_the_one_stored(cx: &mut TestAppContext) {
        let root = tempfile::tempdir().unwrap();
        let settings = cx.new(|_| AppSettings::scratch(root.path()));
        let equalizer = cx.new(|cx| Equalizer::new(settings.clone(), cx));
        let filters = Curve::bands(&[8.5, 7.5, 6.5, 2.5, 1.]).filters().to_vec();
        let curve = Curve::new(Preamp::Manual(2.2), filters).unwrap();
        let output = OutputId {
            id: "headset".to_owned(),
            name: "Headset".to_owned(),
        };
        equalizer.update(cx, |equalizer, cx| {
            equalizer.add_profile("Mine", curve.clone(), cx);
            equalizer.set_enabled(true, cx);
        });
        let line = |cx: &mut TestAppContext| equalizer.read_with(cx, |this, _| this.preamp_db());
        assert!((line(cx) - 2.2).abs() < 0.01);

        settings.update(cx, |settings, cx| {
            settings.set_equalizer_headphones(worn(&output, 1.), cx)
        });
        equalizer.update(cx, |equalizer, cx| equalizer.follow_output(output, cx));

        assert!((line(cx) - 1.2).abs() < 0.01, "{}", line(cx));
        equalizer.read_with(cx, |this, _| {
            assert_eq!(this.own_preamp_db(), 2.2);
            assert_eq!(this.curve(), &curve);
        });
        settings.read_with(cx, |settings, _| {
            assert_eq!(settings.equalizer_curve(), curve);
        });
    }
}
