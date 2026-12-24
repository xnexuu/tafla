use std::time::Duration;

use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Div, Entity, FocusHandle, Focusable as _, MouseButton,
    MouseDownEvent, Pixels, Point, Render, ScrollHandle, SharedString, StyleRefinement, Task,
    Window, div,
};
use i18n::t;
use music::Quality;
use music::effects::Doses;
use music::equalizer::{Curve, MAX_FILTERS, PREAMP_RANGE, Preamp, Preset, Tone};
use music::output::{DeviceOption, OutputId, Port};
use music::speed::Tempo;
use music::takeover::{self, Standing};
use router::Destination;
use state::{
    AppSettings, Audition, Effects, Equalizer, Fetch, Outputs, PaceBound, RuleDevice, Signal,
    Soloist, Sonora, Sound, Worn, equalizer_profile_label,
};
use ui::{
    ActiveTheme as _, Button, Dismiss, FORM_CONTEXT, Field, Form, Input, Lazy, Menu, MenuItem,
    Modal, ModalFocus, Notice, Picker, Popovers, Popup, Room, Scrollbar, Submit, Switch, Text,
};

use crate::screens::settings::{self, Row};
use crate::shared::confirm::{self, Confirm};
use crate::shared::device_menu::DeviceMenu;
use crate::shared::equalizer::{OwnSound, preset_key, sound_chips, sound_picker};
use crate::shared::part::Part;

use bands::Bands;
pub(crate) use category::Category;
use category::Landing;
use effects::Strengths;
pub(crate) use effects::{effect_name, effects_text};
use graph::{EqualizerGraph, EqualizerSpectrum};
use headphones::Shelf;
use knob::DjKnob;
use matching::Hearing;
use meter::OutputMeter;
use rows::{Fields, figure, figure_cell};
use sliders::Sliders;
use tempo::TempoSliders;
use turntable::Turntable;

mod actions;
mod bands;
mod category;
mod console;
mod effects;
mod graph;
mod headphones;
mod knob;
mod matching;
mod meter;
mod platter;
mod rows;
mod rules;
mod sliders;
mod tempo;
mod toolbar;
mod transfer;
mod turntable;

const SOUND: &str = "equalizer-sound";
const PREAMP: &str = "equalizer-preamp";
/// How wide a number field is, in cover sizes.
const FIELD: f32 = 0.6;
/// How wide the name dialog is, in cover sizes.
const DIALOG: f32 = 2.8;
/// How wide the sound picker and its menu are in a wide room, in cover sizes. A narrower room
/// lets the picker fill its row instead.
const SOUND_WIDTH: f32 = 2.2;
/// The icons before the sound group's heading and the filter group's.
const SOUND_ICON: &str = "icons/sliders-horizontal.svg";
const FILTERS_ICON: &str = "icons/funnel.svg";
const REACH_CHECK: Duration = Duration::from_millis(250);
const IDLE_CHECK: Duration = Duration::from_secs(3);
/// The equalizer's tab of settings. From the top it holds the presets and saved profiles as chips,
/// three sliders for bass, mids and treble, a slider for every band and the preamp, and the output
/// meter. The full editor folds out under those: the profiles, the response graph, the preamp, the
/// limiter and a group each for the filters, the device rules and Equalizer APO text in and out.
/// It stays open for a sound whose filters the sliders cannot show.
pub(crate) struct EqualizerView {
    equalizer: Entity<Equalizer>,
    effects: Entity<Effects>,
    audition: Entity<Audition>,
    hold: FocusHandle,
    keyed: bool,
    matching: bool,
    match_focus: ModalFocus,
    category: Category,
    strengths: Strengths,
    tempo: TempoSliders,
    knob: Entity<DjKnob>,
    turntable: Entity<Turntable>,
    settings: Entity<AppSettings>,
    signal: Entity<Signal>,
    outputs: Entity<Outputs>,
    popovers: Popovers,
    scrollbar: Entity<Scrollbar>,
    preamp: Entity<Input>,
    rows: Vec<Fields>,
    sliders: Sliders,
    soloist: Entity<Soloist>,
    name: Entity<Input>,
    /// What the name dialog is open for, while it is.
    naming: Option<Naming>,
    sound_menu: Option<(OwnSound, Point<Pixels>)>,
    /// The device and the sound chosen in the row that adds a device rule, until it is added.
    rule_device: Option<RuleDevice>,
    rule_sound: Option<Sound>,
    shelf: Shelf,
    /// The add row's device menu, the same one the output picker opens.
    device_menu: DeviceMenu,
    /// The name dialog's own focus, and what had focus before it opened, given back on close.
    focus: FocusHandle,
    restore: Option<FocusHandle>,
    /// The curve the fields were last filled from, so they are only rewritten when it changes.
    shown: Option<Curve>,
    graph: Entity<EqualizerGraph>,
    /// The spectrum under the graph, which redraws on its own with every read.
    spectrum: Entity<EqualizerSpectrum>,
    /// The rest of the page in parts drawn as views of their own, made on the first render.
    parts: Option<Parts>,
    /// The level meter and clip warning under the graph, which redraw on their own.
    meter: Entity<OutputMeter>,
    /// What the screen last drew from the equalizer and the output, so a notify
    /// from them that changed none of it draws nothing.
    drawn: Option<Drawn>,
    /// The spectrum's, the output meter's and the signal path's reads, held while the screen is
    /// the one shown and dropped with it.
    watch: Option<Task<()>>,
    reach_watch: Option<Task<()>>,
    idle_watch: Option<Task<()>>,
    /// The file being read in or written out.
    file: Option<Task<()>>,
}

/// What the name dialog is open for.
#[derive(Clone)]
enum Naming {
    /// Saving the playing sound as a new profile.
    Save,
    /// Renaming the profile at this index, by its stored name then, so a profile list that
    /// changed meanwhile renames nothing.
    Rename(usize, String),
}

/// What the screen shows from the equalizer and the output. Position ticks and
/// meter reads that leave all of it as it was do not redraw the screen, and the level meter and
/// clip warning redraw on their own.
#[derive(PartialEq)]
struct Drawn {
    curve: Curve,
    tone: Tone,
    on: bool,
    history: (bool, bool),
    preamp: f64,
    limiter: bool,
    headphones: Option<Worn>,
    picking: Option<(&'static str, Fetch)>,
    suggested: Vec<&'static str>,
    doses: Doses,
    timing: (Tempo, Option<PaceBound>),
    hearing: Option<Hearing>,
    scratching: Option<Hearing>,
    parked: bool,
    output: Option<OutputId>,
    port: Option<Port>,
    reach: Option<Reach>,
    /// What the device rules' menu offers.
    devices: Vec<DeviceOption>,
}

#[derive(Clone, Copy, PartialEq)]
enum Reach {
    Unsupported,
    Off,
    EqualizerOff,
    Direct,
    Waiting,
    Active,
    Failed,
}

/// The parts of the page that are views of their own.
#[derive(Clone)]
struct Parts {
    simple: Entity<Part<EqualizerView>>,
    fold: Entity<Part<EqualizerView>>,
    controls: Entity<Part<EqualizerView>>,
    below: Entity<Part<EqualizerView>>,
    advanced: Entity<Part<EqualizerView>>,
    effects: Entity<Part<EqualizerView>>,
    filter: Entity<Part<EqualizerView>>,
}

impl EqualizerView {
    pub(crate) fn new(
        equalizer: Entity<Equalizer>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let settings = Sonora::global(cx).settings.clone();
        let effects = Sonora::global(cx).effects.clone();
        let audition = Sonora::global(cx).audition.clone();
        let signal = Sonora::global(cx).signal.clone();
        let outputs = Sonora::global(cx).outputs.clone();
        let soloist = Sonora::global(cx).soloist.clone();
        let session = Sonora::global(cx).session.clone();
        let id = cx.entity_id();
        let preamp = cx.new(|cx| {
            Input::new("equalizer-decibels", cx)
                .compact()
                .align_end()
                .suffix("equalizer-decibels")
        });
        let rows = (0..MAX_FILTERS).map(|_| Fields::new(cx)).collect();
        let meter = cx.new(|cx| OutputMeter::new(equalizer.clone(), signal.clone(), cx));
        let graph = cx.new(|cx| EqualizerGraph::new(equalizer.clone(), outputs.clone(), cx));
        let spectrum = cx.new(|cx| EqualizerSpectrum::new(signal.clone(), cx));

        cx.observe(&equalizer, |this, _, cx| {
            this.show_curve(cx);
            this.redraw(cx);
        })
        .detach();
        cx.observe(&settings, |_, _, cx| cx.notify()).detach();
        cx.observe(&effects, |this, effects, cx| {
            if !effects.read(cx).holds_deck() {
                this.turntable
                    .update(cx, |turntable, cx| turntable.taken_off(cx));
            }
            this.redraw(cx);
        })
        .detach();
        cx.observe(&audition, |this, _, cx| {
            this.redraw(cx);
            cx.notify();
        })
        .detach();
        let playback = Sonora::global(cx).playback.clone();
        cx.observe(&playback, |this, _, cx| {
            if this.matching || this.scratching() || this.category == Category::Effects {
                this.redraw(cx);
            }
        })
        .detach();
        cx.observe_global::<Landing>(|this, cx| this.land(cx))
            .detach();
        cx.observe(&outputs, |this, _, cx| this.redraw(cx)).detach();
        cx.subscribe(&graph, |_, _, _: &graph::Selected, cx| cx.notify())
            .detach();
        cx.observe(&soloist, |this, _, cx| this.redraw(cx)).detach();
        cx.observe(&session, |this, _, cx| this.redraw(cx)).detach();

        let knob = cx.new(|cx| DjKnob::new(effects.clone(), cx));
        let turntable = cx.new(|cx| Turntable::new(window, cx));
        cx.subscribe(&turntable, |this, _, touch, cx| this.touched(*touch, cx))
            .detach();

        let mut view = Self {
            equalizer,
            effects,
            audition,
            hold: cx.focus_handle().tab_stop(true),
            keyed: false,
            matching: false,
            match_focus: ModalFocus::new(cx),
            knob,
            turntable,
            category: Category::default(),
            strengths: Strengths::default(),
            tempo: TempoSliders::default(),
            settings,
            signal,
            outputs,
            popovers: Popovers::default(),
            scrollbar: cx.new(|_| Scrollbar::new(ScrollHandle::new()).watching(id)),
            preamp,
            rows,
            sliders: Sliders::default(),
            soloist,
            name: cx.new(|cx| Input::new("equalizer-profile-name-hint", cx)),
            naming: None,
            sound_menu: None,
            rule_device: None,
            rule_sound: None,
            shelf: Shelf::new(cx),
            device_menu: DeviceMenu::new(cx),
            focus: cx.focus_handle(),
            restore: None,
            shown: None,
            graph,
            spectrum,
            parts: None,
            meter,
            drawn: None,
            watch: None,
            reach_watch: None,
            idle_watch: None,
            file: None,
        };
        let fields: Vec<_> = view
            .fields()
            .map(|(field, input)| (field, input.read(cx).focus_handle(cx)))
            .collect();
        for (field, focus) in fields {
            cx.on_blur(&focus, window, move |this, _, cx| this.commit(field, cx))
                .detach();
        }
        cx.observe_window_visibility(window, |this, visibility, _, cx| {
            if this.watch.is_some() {
                this.watch = Some(match visibility.is_visible() {
                    true => this.signal.update(cx, |signal, cx| signal.watch(cx)),
                    false => Task::ready(()),
                });
            }
        })
        .detach();
        view.watch_hold(window, cx);
        view.show_curve(cx);
        view.drawn = Some(view.drawing(cx));
        view
    }

    /// The page's parts, made the first time the page draws, when it can be observed.
    fn parts(&mut self, cx: &mut Context<Self>) -> Parts {
        let page = cx.entity();
        self.parts
            .get_or_insert_with(|| Parts {
                simple: cx.new(|cx| Part::new(&page, Self::simple, cx)),
                fold: cx.new(|cx| Part::new(&page, Self::fold, cx)),
                controls: cx.new(|cx| Part::new(&page, Self::controls, cx)),
                below: cx.new(|cx| Part::new(&page, Self::below, cx)),
                advanced: cx.new(|cx| Part::new(&page, Self::advanced, cx)),
                effects: cx.new(|cx| Part::new(&page, Self::effects, cx)),
                filter: cx.new(|cx| Part::new(&page, Self::filter, cx)),
            })
            .clone()
    }

    /// What the screen shows from the equalizer and the output right now.
    fn drawing(&self, cx: &App) -> Drawn {
        let equalizer = self.equalizer.read(cx);
        let outputs = self.outputs.read(cx);
        Drawn {
            curve: equalizer.curve().clone(),
            tone: equalizer.tone(),
            on: equalizer.enabled(),
            history: equalizer.history(),
            preamp: equalizer.preamp_db(),
            limiter: equalizer.limiter(),
            headphones: equalizer.headphones(cx),
            picking: equalizer
                .picking()
                .map(|(model, state)| (model.name(), state)),
            suggested: equalizer
                .suggested(cx)
                .iter()
                .map(|model| model.name())
                .collect(),
            doses: *self.effects.read(cx).doses(),
            timing: (self.effects.read(cx).tempo(), self.pace_bound(cx)),
            hearing: self.matching.then(|| self.hearing(cx)),
            scratching: self.scratching().then(|| self.record_hearing(cx)),
            parked: self.effects.read(cx).knob_parked(),
            output: outputs.binding_key(),
            port: outputs
                .playing_sink()
                .and_then(|sink| sink.shown_port().cloned()),
            reach: self.reach(cx),
            devices: outputs.devices().to_vec(),
        }
    }

    /// Redraws the screen when anything it shows from the equalizer or the output changed since
    /// it last drew.
    fn redraw(&mut self, cx: &mut Context<Self>) {
        let drawn = self.drawing(cx);
        if self.drawn.as_ref() != Some(&drawn) {
            self.drawn = Some(drawn);
            cx.notify();
        }
        if !self.comparable(cx) {
            self.compare(false, cx);
        }
        self.follow_match(cx);
        self.follow_record(cx);
    }

    /// Reads the output meter, the signal path and the spectrum while the screen is the one
    /// shown, and the outputs the device rules offer once it comes into view.
    pub(crate) fn set_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        if visible != self.watch.is_some() {
            self.watch = visible.then(|| self.signal.update(cx, |signal, cx| signal.watch(cx)));
            self.reach_watch = (visible && takeover::SUPPORTED).then(|| self.watch_reach(cx));
            self.idle_watch = visible.then(|| self.watch_idle(cx));
            self.audition
                .update(cx, |audition, cx| audition.listen(visible, cx));
            if !visible {
                self.close_match(cx);
                self.match_focus.clear();
            }
            self.stand_by(cx);
            self.spectrum
                .update(cx, |spectrum, _| spectrum.set_on_screen(false));
            if visible {
                headphones::preload(cx);
                self.outputs.update(cx, |outputs, cx| outputs.refresh(cx));
                self.redraw(cx);
            }
        }
    }

    fn watch_idle(&self, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(IDLE_CHECK).await;
                let updated = this.update(cx, |this, cx| {
                    this.outputs
                        .update(cx, |outputs, cx| outputs.refresh_idle(cx))
                });
                if updated.is_err() {
                    break;
                }
            }
        })
    }

    fn watch_reach(&self, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            let mut known = takeover::standing();
            loop {
                cx.background_executor().timer(REACH_CHECK).await;
                let standing = takeover::standing();
                if standing == known {
                    continue;
                }
                known = standing;
                let updated = this.update(cx, |this, cx| {
                    this.signal.update(cx, |signal, cx| signal.follow_path(cx));
                    this.redraw(cx);
                });
                if updated.is_err() {
                    break;
                }
            }
        })
    }

    pub(crate) fn menu_open(&self) -> bool {
        self.popovers.any() || self.sound_menu.is_some()
    }

    /// Closes an open menu on escape. Returns false when none was open.
    pub(crate) fn escape(&mut self, cx: &mut Context<Self>) -> bool {
        let open = self.compare(false, cx)
            || self.close_match(cx)
            || self.let_go_of_record(cx)
            || self.menu_open();
        self.popovers.close();
        self.sound_menu = None;
        open
    }

    /// Plays `curve`, an edit made on this screen.
    fn apply(&mut self, curve: Curve, cx: &mut Context<Self>) {
        self.graph.update(cx, |graph, cx| graph.apply(curve, cx));
    }

    fn set_preamp(&mut self, auto: bool, cx: &mut Context<Self>) {
        let Some(curve) = self.shown.clone() else {
            return;
        };
        let preamp = self.equalizer.read(cx).own_preamp_db();
        if auto == (curve.preamp() == Preamp::Auto) {
            return;
        }
        // A manual preamp starts where the sound's automatic one was, rounded down so switching
        // never raises the level. The tone lowers both alike.
        let preamp = match auto {
            true => Preamp::Auto,
            false => Preamp::Manual(
                ((preamp * 10.).floor() / 10.).clamp(*PREAMP_RANGE.start(), *PREAMP_RANGE.end()),
            ),
        };
        if let Ok(curve) = Curve::new(preamp, curve.filters().to_vec()) {
            self.apply(curve, cx);
        }
    }

    /// A name for the playing sound: the preset it matches while it is the unnamed profile, else
    /// the first numbered profile name no profile shows yet.
    fn suggested_name(&self, cx: &App) -> SharedString {
        let settings = self.settings.read(cx);
        let preset = settings
            .equalizer_scratch()
            .filter(|scratch| *scratch == settings.equalizer_profile())
            .and_then(|_| Preset::matching(self.equalizer.read(cx).curve()));
        if let Some(preset) = preset {
            return i18n::lookup(preset_key(preset), None);
        }
        let taken: Vec<SharedString> = settings
            .equalizer_profiles()
            .map(equalizer_profile_label)
            .collect();
        (1..)
            .map(|number| t!("equalizer-profile-new", number = number))
            .find(|name| !taken.contains(name))
            .unwrap_or_default()
    }

    /// Opens the name dialog for `naming`, filled with `text` and focused.
    fn open_naming(
        &mut self,
        naming: Naming,
        text: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.restore = window.focused(cx);
        self.name.update(cx, |input, cx| {
            input.set_text(text, cx);
            input.focus(window, cx);
        });
        self.naming = Some(naming);
        cx.notify();
    }

    /// Opens the name dialog to save the playing sound as a new profile.
    fn open_save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.suggested_name(cx);
        self.open_naming(Naming::Save, name, window, cx);
    }

    /// Opens the name dialog on the playing profile, filled with the name it shows.
    fn open_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let settings = self.settings.read(cx);
        let (index, stored) = (
            settings.equalizer_profile(),
            settings.equalizer_profile_name().to_owned(),
        );
        let shown = equalizer_profile_label(&stored);
        self.open_naming(Naming::Rename(index, stored), shown, window, cx);
    }

    fn sound_popup(&self, cx: &mut Context<Self>) -> Option<Popup> {
        let (own, at) = self.sound_menu.clone()?;
        let only = self.settings.read(cx).equalizer_profiles().count() < 2;
        let renamed = own.clone();
        let coded = own.clone();
        let menu = Menu::new("equalizer-sound-menu")
            .item(
                MenuItem::new("equalizer-sound-rename", t!("equalizer-rename"))
                    .icon("icons/pencil.svg")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let naming = Naming::Rename(renamed.index, renamed.stored.clone());
                        this.open_naming(naming, renamed.label.clone(), window, cx);
                    })),
            )
            .item(
                MenuItem::new("equalizer-sound-code", t!("equalizer-code-copy"))
                    .icon("icons/copy.svg")
                    .on_click(cx.listener(move |this, _, _, cx| this.copy_own_code(&coded, cx))),
            )
            .item(
                MenuItem::new("equalizer-sound-delete", t!("equalizer-delete"))
                    .icon("icons/trash-2.svg")
                    .when(only, MenuItem::disabled)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.confirm_delete(own.index, own.stored.clone(), own.label.clone(), cx);
                    })),
            );
        Some(Popup::new(at, menu).on_close(cx.listener(|this, _, _, cx| {
            this.sound_menu = None;
            cx.notify();
        })))
    }

    fn close_naming(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.naming = None;
        if let Some(focus) = self.restore.take() {
            window.focus(&focus, cx);
        }
        cx.notify();
    }

    /// Saves or renames with the name the dialog holds. An empty name is not taken and the
    /// dialog stays open.
    fn submit_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(naming) = self.naming.clone() else {
            return;
        };
        let name = self.name.read(cx).text().to_owned();
        let done = match naming {
            Naming::Rename(index, from) => self.settings.update(cx, |settings, cx| {
                settings.rename_equalizer_profile(index, &from, &name, cx)
            }),
            Naming::Save => {
                let named = !name.trim().is_empty();
                if named {
                    self.equalizer
                        .update(cx, |equalizer, cx| equalizer.save_as(&name, cx));
                }
                named
            }
        };
        if done {
            self.close_naming(window, cx);
        }
    }

    /// Asks before deleting the playing profile, and deletes the one it asked about.
    fn delete(&mut self, cx: &mut Context<Self>) {
        let settings = self.settings.read(cx);
        let index = settings.equalizer_profile();
        let name = settings.equalizer_profile_name().to_owned();
        self.confirm_delete(index, name.clone(), name.into(), cx);
    }

    fn confirm_delete(
        &mut self,
        index: usize,
        name: String,
        label: SharedString,
        cx: &mut Context<Self>,
    ) {
        let equalizer = self.equalizer.clone();
        Confirm::ask(
            confirm::Kind::EqualizerProfile(label),
            move |cx| {
                equalizer.update(cx, |equalizer, cx| {
                    equalizer.remove_profile(index, &name, cx)
                })
            },
            cx,
        );
    }

    fn switches(&self, cx: &mut Context<Self>) -> AnyElement {
        let on = self.equalizer.read(cx).enabled();
        let (undo, redo) = match self.category {
            Category::Sound => self.equalizer.read(cx).history(),
            Category::Effects => (false, false),
        };
        let action = |id: &'static str, icon: &'static str, tooltip: &'static str| {
            Button::new(id).ghost().icon(icon).tooltip(tooltip)
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .child(
                action("equalizer-undo", "icons/undo-2.svg", "common-undo")
                    .disabled(!undo)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.equalizer
                            .update(cx, |equalizer, cx| equalizer.undo(cx))
                    })),
            )
            .child(
                action("equalizer-redo", "icons/redo-2.svg", "common-redo")
                    .disabled(!redo)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.equalizer
                            .update(cx, |equalizer, cx| equalizer.redo(cx))
                    })),
            )
            .child(
                div().ml_2().child(
                    Switch::new("equalizer-enabled", on)
                        .name(t!("settings-equalizer"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.equalizer
                                .update(cx, |equalizer, cx| equalizer.set_enabled(!on, cx))
                        })),
                ),
            )
            .into_any_element()
    }

    fn reach(&self, cx: &App) -> Option<Reach> {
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

    fn soloist_notice(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let reach = self.reach(cx)?;
        let notice = match reach {
            Reach::Unsupported => Some(
                Notice::new(
                    t!("equalizer-soloist-title"),
                    t!("equalizer-soloist-detail"),
                )
                .failed()
                .spoken("equalizer-soloist"),
            ),
            Reach::Failed => Some(
                Notice::new(
                    t!("equalizer-spotify-failed-title"),
                    t!("equalizer-spotify-failed-detail"),
                )
                .failed()
                .spoken("equalizer-spotify-failed"),
            ),
            _ => None,
        };
        let unheard = matches!(
            reach,
            Reach::Unsupported | Reach::Off | Reach::Direct | Reach::Failed
        );
        Some(
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap_3()
                .children((reach != Reach::Unsupported).then(|| self.spotify_card(reach, cx)))
                .children(notice)
                .children((unheard && !soloist::wanted()).then(|| {
                    Button::new("equalizer-soloist-switch")
                        .label(t!("equalizer-soloist-switch"))
                        .on_click(cx.listener(|this, _, _, cx| this.leave_soloist(cx)))
                }))
                .into_any_element(),
        )
    }

    fn spotify_card(&self, reach: Reach, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.theme();
        let on = reach != Reach::Off;
        let equalized = self.equalizer.read(cx).enabled();
        let status = match reach {
            Reach::Off => Some(t!("equalizer-spotify-off")),
            Reach::EqualizerOff => Some(t!("equalizer-spotify-equalizer-off")),
            Reach::Direct => Some(t!("equalizer-spotify-direct")),
            Reach::Waiting => Some(match equalized {
                true => t!("equalizer-spotify-waiting"),
                false => t!("equalizer-spotify-waiting-effects"),
            }),
            Reach::Active => Some(match equalized {
                true => t!("equalizer-spotify-active"),
                false => t!("equalizer-spotify-active-effects"),
            }),
            Reach::Unsupported | Reach::Failed => None,
        };
        let switch =
            Switch::new("equalizer-spotify", on).on_click(cx.listener(move |this, _, _, cx| {
                this.equalizer
                    .update(cx, |equalizer, cx| equalizer.set_spotify(!on, cx))
            }));
        let note = t!("equalizer-spotify-note");
        surface(cx)
            .child(
                Row::switch(t!("equalizer-spotify"), switch)
                    .when_some(status, |row, status| row.status(status)),
            )
            .child(
                div()
                    .id("equalizer-spotify-note")
                    .role(Role::Paragraph)
                    .aria_label(note.clone())
                    .text_size(theme.text(Text::Small))
                    .text_color(theme.muted_foreground)
                    .child(note),
            )
            .into_any_element()
    }

    fn leave_soloist(&mut self, cx: &mut Context<Self>) {
        self.soloist
            .update(cx, |soloist, cx| soloist.set_used(false, cx));
        let playback = Sonora::global(cx).playback.clone();
        playback.update(cx, |playback, cx| playback.set_quality(Quality::High, cx));
    }

    fn simple(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let headphones = self.headphones_card(window, cx);
        let theme = *cx.theme();
        let chips = sound_chips(&self.equalizer, &self.settings, cx)
            .into_iter()
            .map(|(chip, own)| match own {
                None => chip.into_any_element(),
                Some(own) => div()
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            window.prevent_default();
                            cx.stop_propagation();
                            this.sound_menu = Some((own.clone(), event.position));
                            cx.notify();
                        }),
                    )
                    .child(chip)
                    .into_any_element(),
            })
            .collect::<Vec<_>>();
        div()
            .flex()
            .flex_col()
            .gap(theme.metrics.inset)
            .child(headphones)
            .child(self.sound_actions(cx))
            .child(
                div()
                    .id("equalizer-sounds")
                    .role(Role::Group)
                    .aria_label(t!("equalizer-sound"))
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .children(chips),
            )
            .children(self.leftover_tone(cx))
            .child(self.sliders(cx))
            .into_any_element()
    }

    fn unfolded(&self, cx: &App) -> bool {
        self.settings.read(cx).equalizer_advanced()
            || Bands::of(self.equalizer.read(cx).curve()).is_none()
    }

    fn fold(&mut self, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let open = self.settings.read(cx).equalizer_advanced();
        let banded = Bands::of(self.equalizer.read(cx).curve()).is_some();
        let toggle = banded.then(|| {
            Button::new("equalizer-advanced-toggle")
                .ghost()
                .small()
                .expanded(open)
                .label(match open {
                    true => t!("equalizer-advanced-hide"),
                    false => t!("equalizer-advanced-show"),
                })
                .trailing(match open {
                    true => "icons/chevron-up.svg",
                    false => "icons/chevron-down.svg",
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.settings.update(cx, |settings, cx| {
                        settings.set_equalizer_advanced(!open, cx)
                    })
                }))
                .into_any_element()
        });
        div()
            .flex()
            .flex_col()
            .child(
                heading("equalizer-advanced", FILTERS_ICON, toggle, cx)
                    .h(cx.theme().metrics.control_small),
            )
            .into_any_element()
    }

    fn controls(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let room = settings::Layout::of(window, cx).room();
        let theme = *cx.theme();
        let settings = self.settings.read(cx);
        let only = settings.equalizer_profiles().count() < 2;
        let built_in = settings.equalizer_scratch() == Some(settings.equalizer_profile());
        let width = theme.metrics.cover * SOUND_WIDTH;

        let picker = sound_picker(SOUND, &self.popovers, &self.equalizer, &self.settings, cx)
            .large()
            .left()
            .width(width)
            .map(|picker| match room {
                Room::Wide | Room::Vast | Room::Grand => picker.w(width),
                Room::Roomy => picker.flex_1().min_w_0(),
                Room::Tight | Room::Snug => picker.w_full(),
            });
        let action = |id: &'static str, icon: &'static str, tooltip: &'static str| {
            Button::new(id).ghost().icon(icon).tooltip(tooltip)
        };
        let manage = div()
            .flex()
            .items_center()
            .gap_1()
            .ml_auto()
            .child(
                action("equalizer-save-as", "icons/plus.svg", "equalizer-save-as")
                    .on_click(cx.listener(|this, _, window, cx| this.open_save(window, cx))),
            )
            .child(
                action("equalizer-rename", "icons/pencil.svg", "equalizer-rename")
                    .disabled(built_in)
                    .on_click(cx.listener(|this, _, window, cx| this.open_rename(window, cx))),
            )
            .child(
                action("equalizer-delete", "icons/trash-2.svg", "equalizer-delete")
                    .disabled(only || built_in)
                    .on_click(cx.listener(|this, _, _, cx| this.delete(cx))),
            );

        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x_2()
            .gap_y_3()
            .child(picker)
            .child(manage)
            .into_any_element()
    }

    fn below(&mut self, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .child(self.preamp_row(cx))
            .child(self.limiter_row(cx))
            .into_any_element()
    }

    /// The limiter's row, which turns peaks over full scale down instead of letting them clip.
    fn limiter_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let on = self.equalizer.read(cx).limiter();
        let switch =
            Switch::new("equalizer-limiter", on).on_click(cx.listener(move |this, _, _, cx| {
                this.equalizer
                    .update(cx, |equalizer, cx| equalizer.set_limiter(!on, cx))
            }));
        Row::switch(t!("equalizer-limiter"), switch)
            .detail(t!("equalizer-limiter-detail"))
            .into_any_element()
    }

    /// The groups at the foot of the full editor, the filters, the device rules and Equalizer APO text
    /// in and out, each built only while it is on screen.
    fn advanced(&mut self, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let view = cx.entity();
        div()
            .flex()
            .flex_col()
            .gap(settings::GROUPS)
            .child(card(&view, "equalizer-filters", |this, window, cx| {
                let row = settings::Layout::of(window, cx).room();
                let filters = this.filters(row.fits(Room::Roomy), cx);
                let fields = this.filter_focus(cx);
                form("equalizer-filters-form", filters, fields, cx).into_any_element()
            }))
            .child(card(&view, "equalizer-rules", |this, _, cx| this.rules(cx)))
            .child(card(&view, "equalizer-transfer", |this, _, cx| {
                this.transfer(cx)
            }))
            .into_any_element()
    }

    /// The preamp's row: whether it follows the filters on its own or holds a level, and that
    /// level, in a field while it is held and as a figure in the field's place while automatic.
    /// It is the sound's own preamp, before the tone lowers it further.
    fn preamp_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.theme();
        let curve = self.equalizer.read(cx).curve();
        let auto = curve.preamp() == Preamp::Auto;
        let resolved = self.equalizer.read(cx).own_preamp_db();
        let mode = Picker::new(
            PREAMP,
            &self.popovers,
            match auto {
                true => t!("equalizer-preamp-auto"),
                false => t!("equalizer-preamp-manual"),
            },
        )
        .name(t!("equalizer-preamp"))
        .width(Picker::NARROW)
        .items(
            [
                (true, t!("equalizer-preamp-auto")),
                (false, t!("equalizer-preamp-manual")),
            ]
            .map(|(choice, label)| {
                MenuItem::new(("equalizer-preamp-mode", usize::from(choice)), label)
                    .selected(choice == auto)
                    .on_click(cx.listener(move |this, _, _, cx| this.set_preamp(choice, cx)))
            }),
        );
        let level = t!("unit-db", value = figure(resolved, 1));
        let value = match auto {
            true => figure_cell(
                "equalizer-preamp-value",
                level.clone(),
                level,
                theme.metrics.cover * FIELD,
                cx,
            ),
            false => div()
                .id("equalizer-preamp-field")
                .role(Role::Group)
                .aria_label(t!("equalizer-preamp-level"))
                .flex_none()
                .w(theme.metrics.cover * FIELD)
                .child(self.preamp.clone())
                .into_any_element(),
        };
        let controls = div()
            .flex()
            .items_center()
            .gap_2()
            .child(mode)
            .child(value)
            .into_any_element();

        let preamp = vec![self.preamp.read(cx).focus_handle(cx)];
        form(
            "equalizer-preamp-form",
            Row::new(t!("equalizer-preamp"), controls),
            preamp,
            cx,
        )
        .into_any_element()
    }

    /// The dialog that names a profile, titled for saving or renaming.
    fn name_dialog(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let title = match self.naming.as_ref()? {
            Naming::Save => t!("equalizer-save-as"),
            Naming::Rename(..) => t!("equalizer-rename"),
        };
        let theme = *cx.theme();
        let modal = Modal::new("equalizer-name-dialog", title)
            .w(theme.metrics.cover * DIALOG)
            .child(Form::new("equalizer-name-form").field(Field::new(&self.name, cx)))
            .action(
                Button::new("equalizer-name-cancel")
                    .ghost()
                    .label(t!("common-cancel"))
                    .on_click(cx.listener(|this, _, window, cx| this.close_naming(window, cx))),
            )
            .action(
                Button::new("equalizer-name-save")
                    .primary()
                    .label(t!("common-save"))
                    .on_click(cx.listener(|this, _, window, cx| this.submit_name(window, cx))),
            )
            .on_dismiss(cx.listener(|this, _, window, cx| this.close_naming(window, cx)));

        Some(
            div()
                .absolute()
                .inset_0()
                .key_context(FORM_CONTEXT)
                .track_focus(&self.focus)
                .on_action(cx.listener(|this, _: &Dismiss, window, cx| {
                    cx.stop_propagation();
                    this.close_naming(window, cx);
                }))
                .on_action(cx.listener(|this, _: &Submit, window, cx| {
                    cx.stop_propagation();
                    this.submit_name(window, cx);
                }))
                .child(modal)
                .into_any_element(),
        )
    }
}

impl Render for EqualizerView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let room = settings::Layout::of(window, cx).room();
        let unfolded = self.unfolded(cx);
        let parts = self.parts(cx);
        let theme = *cx.theme();
        let sound = self.category == Category::Sound;
        if !(sound && unfolded) {
            self.spectrum
                .update(cx, |spectrum, _| spectrum.set_on_screen(false));
        }
        let page = match sound {
            true => &parts.simple,
            false => &parts.effects,
        };
        let page = Part::shown(page, cx);
        let console = (!sound).then(|| self.console(&parts.filter, room, cx));
        let simple = div().flex().flex_col().children(console).child(page).child(
            self.meter.clone().cached(
                StyleRefinement::default()
                    .w_full()
                    .h(theme.metrics.control_small)
                    .mt_3(),
            ),
        );
        let editor = div()
            .flex()
            .flex_col()
            .child(Part::shown(&parts.fold, cx))
            .when(unfolded, |this| {
                this.child(Part::shown(&parts.controls, cx))
                    .child(graph::live(
                        &self.spectrum,
                        self.graph.clone().into(),
                        graph::height(room, cx),
                    ))
                    .child(Part::shown(&parts.below, cx))
            });
        let body = div()
            .flex()
            .flex_col()
            .gap(settings::GROUPS)
            .children(self.soloist_notice(cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme.metrics.inset)
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(self.categories(cx))
                            .child(div().flex_none().ml_auto().child(self.compare_button(cx))),
                    )
                    .child(simple),
            )
            .when(sound, |this| this.child(editor))
            .when(sound && unfolded, |this| {
                this.child(Part::shown(&parts.advanced, cx))
            });

        div()
            .relative()
            .size_full()
            .on_mouse_move(cx.listener(|this, event, _, cx| this.let_go(event, cx)))
            .child(
                settings::SettingsFrame::new(
                    "equalizer-page",
                    &self.scrollbar,
                    Destination::Equalizer,
                )
                .trailing(self.switches(cx))
                .child(body),
            )
            .children(self.sound_popup(cx))
            .children(self.name_dialog(cx))
            .children(self.match_dialog(window, cx))
    }
}

fn surface(cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_2()
        .p(theme.metrics.pad * 1.5)
        .rounded(theme.radius)
        .border_1()
        .border_color(theme.border)
        .bg(theme.secondary.opacity(0.45))
}

/// A group's heading as every settings page draws it, its icon before an uppercase eyebrow, with
/// `action` at the end of its line when the group has one.
fn heading(
    key: &'static str,
    icon: &'static str,
    action: Option<AnyElement>,
    cx: &App,
) -> gpui::Stateful<Div> {
    let theme = cx.theme();
    let label = i18n::lookup(key, None);
    div()
        .id(SharedString::from(key))
        .role(Role::Heading)
        .aria_level(2)
        .aria_label(label.clone())
        .flex()
        .items_center()
        .justify_between()
        .gap_4()
        .mb(theme.metrics.pad)
        .child(ui::Label::new(label).eyebrow().icon(icon))
        .children(action)
}

/// Gives `content` the form keys of the number fields in it: Enter commits the focused field,
/// Escape puts it back and Tab moves along `fields`, committing the one it leaves.
fn form(
    id: &'static str,
    content: impl IntoElement,
    fields: Vec<FocusHandle>,
    cx: &mut Context<EqualizerView>,
) -> Form {
    Form::new(id)
        .placed(fields)
        .child(content)
        .on_submit(cx.listener(|this, _, window, cx| this.submit(window, cx)))
        .on_dismiss(cx.listener(|this, _, window, cx| this.revert(window, cx)))
}

/// A group of the full editor that is built and laid out only while it is on screen, so scrolling the
/// long page costs what shows rather than every group on it.
fn card(
    view: &Entity<EqualizerView>,
    id: &'static str,
    build: impl FnOnce(&mut EqualizerView, &mut Window, &mut Context<EqualizerView>) -> AnyElement
    + 'static,
) -> Lazy {
    let view = view.clone();
    Lazy::new(id, move |window, cx| {
        view.update(cx, |this, cx| build(this, window, cx))
    })
}
