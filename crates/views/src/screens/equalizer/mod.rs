use std::time::Duration;

use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Div, Entity, FocusHandle, Focusable as _, Pixels, Point, Render,
    ScrollHandle, SharedString, Task, Window, div,
};
use i18n::t;
use music::effects::Doses;
use music::equalizer::{Curve, MAX_FILTERS, PREAMP_RANGE, Preamp, Preset, Tone};
use music::output::{DeviceOption, OutputId, Port};
use music::speed::Tempo;
use music::takeover;
use router::{Destination, EqualizerPage};
use state::{
    AppSettings, Audition, Effects, Equalizer, Fetch, Outputs, PaceBound, RuleDevice, Signal,
    Soloist, Sonora, Sound, SoundView, Worn, equalizer_profile_label,
};
use ui::{
    ActiveTheme as _, Button, Dismiss, FORM_CONTEXT, Field, Form, Input, Lazy, Menu, MenuItem,
    Modal, ModalFocus, Picker, Popovers, Popup, Room, Scrollbar, Submit, Switch,
};

use crate::screens::settings::{self, Row};
use crate::shared::confirm::{self, Confirm};
use crate::shared::device_menu::DeviceMenu;
use crate::shared::equalizer::{OwnSound, preset_key, sound_name};
use crate::shared::part::Part;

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
use view::Opened;

mod actions;
mod bands;
mod console;
mod effects;
mod graph;
mod headphones;
mod knob;
mod links;
mod matching;
mod menu;
mod meter;
mod page;
mod platter;
mod rows;
mod rules;
mod sliders;
mod sounds;
mod spotify;
mod tempo;
mod toolbar;
mod transfer;
mod turntable;
mod view;

const SOUND: &str = "equalizer-sound";
const PREAMP: &str = "equalizer-preamp";
/// How wide a number field is, in cover sizes.
const FIELD: f32 = 0.6;
/// How wide the name dialog is, in cover sizes.
const DIALOG: f32 = 2.8;
/// How wide the sound picker and its menu are in a wide room, in cover sizes. A narrower room
/// lets the picker fill its row instead.
const SOUND_WIDTH: f32 = 2.2;
const FILTERS_ICON: &str = "icons/funnel.svg";
const REACH_CHECK: Duration = Duration::from_millis(250);
const IDLE_CHECK: Duration = Duration::from_secs(3);
/// The equalizer's tab of settings. From the top it holds a card with the playing sound in the view
/// chosen for it, the saved and built-in sounds as chips, and rows that open the headphones, the
/// effects and the device rules on pages of their own.
pub(crate) struct EqualizerView {
    equalizer: Entity<Equalizer>,
    effects: Entity<Effects>,
    audition: Entity<Audition>,
    hold: FocusHandle,
    keyed: bool,
    matching: bool,
    match_focus: ModalFocus,
    page: EqualizerPage,
    strengths: Strengths,
    tempo: TempoSliders,
    knob: Entity<DjKnob>,
    turntable: Entity<Turntable>,
    settings: Entity<AppSettings>,
    signal: Entity<Signal>,
    outputs: Entity<Outputs>,
    popovers: Popovers,
    scrollbar: Entity<Scrollbar>,
    inner_scrollbar: Entity<Scrollbar>,
    preamp: Entity<Input>,
    rows: Vec<Fields>,
    sliders: Sliders,
    opened: Opened,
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
    past_spotify: bool,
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
    head: Entity<Part<EqualizerView>>,
    simple: Entity<Part<EqualizerView>>,
    bands: Entity<Part<EqualizerView>>,
    levels: Entity<Part<EqualizerView>>,
    filters: Entity<Part<EqualizerView>>,
    sounds: Entity<Part<EqualizerView>>,
    links: Entity<Part<EqualizerView>>,
    headphones: Entity<Part<EqualizerView>>,
    rules: Entity<Part<EqualizerView>>,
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
            this.follow_sound(cx);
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
            let past = this.past_spotify(cx);
            let turned = this
                .drawn
                .as_ref()
                .is_some_and(|drawn| drawn.past_spotify != past);
            if this.matching || this.scratching() || this.page == EqualizerPage::Effects || turned {
                this.redraw(cx);
            }
        })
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
            page: EqualizerPage::default(),
            strengths: Strengths::default(),
            tempo: TempoSliders::default(),
            settings,
            signal,
            outputs,
            popovers: Popovers::default(),
            scrollbar: cx.new(|_| Scrollbar::new(ScrollHandle::new()).watching(id)),
            inner_scrollbar: cx.new(|_| Scrollbar::new(ScrollHandle::new()).watching(id)),
            preamp,
            rows,
            sliders: Sliders::default(),
            opened: Opened::default(),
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
            if let rows::Field::Filter(index, _) = field {
                cx.on_focus(&focus, window, move |this, _, cx| {
                    this.graph
                        .update(cx, |graph, cx| graph.select_index(index, cx))
                })
                .detach();
            }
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
        view.follow_sound(cx);
        view.show_curve(cx);
        view.drawn = Some(view.drawing(cx));
        view
    }

    /// The page's parts, made the first time the page draws, when it can be observed.
    fn parts(&mut self, cx: &mut Context<Self>) -> Parts {
        let page = cx.entity();
        self.parts
            .get_or_insert_with(|| Parts {
                head: cx.new(|cx| Part::new(&page, Self::head, cx)),
                simple: cx.new(|cx| Part::new(&page, Self::simple, cx)),
                bands: cx.new(|cx| Part::new(&page, Self::bands, cx)),
                levels: cx.new(|cx| Part::new(&page, Self::levels, cx)),
                filters: cx.new(|cx| Part::new(&page, Self::filter_list, cx)),
                sounds: cx.new(|cx| Part::new(&page, Self::sounds, cx)),
                links: cx.new(|cx| Part::new(&page, Self::links, cx)),
                headphones: cx.new(|cx| Part::new(&page, Self::headphones_card, cx)),
                rules: cx.new(|cx| Part::new(&page, Self::rules, cx)),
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
            past_spotify: self.past_spotify(cx),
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
    fn set_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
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

    fn unsaved(&self, index: usize, cx: &App) -> bool {
        let settings = self.settings.read(cx);
        [settings.equalizer_unsaved(), settings.equalizer_scratch()].contains(&Some(index))
    }

    fn sound_popup(&self, cx: &mut Context<Self>) -> Option<Popup> {
        let (own, at) = self.sound_menu.clone()?;
        let only = self.settings.read(cx).equalizer_profiles().count() < 2;
        let renamed = own.clone();
        let coded = own.clone();
        let (name, icon) = match self.unsaved(own.index, cx) {
            true => (t!("equalizer-save-as"), "icons/plus.svg"),
            false => (t!("equalizer-rename"), "icons/pencil.svg"),
        };
        let menu = Menu::new("equalizer-sound-menu")
            .item(
                MenuItem::new("equalizer-sound-rename", name)
                    .icon(icon)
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
            Naming::Rename(index, from) => self.equalizer.update(cx, |equalizer, cx| {
                equalizer.rename_profile(index, &from, &name, cx)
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
        let label = sound_name(settings);
        self.confirm_delete(index, name, label, cx);
    }

    fn confirm_delete(
        &mut self,
        index: usize,
        name: String,
        label: SharedString,
        cx: &mut Context<Self>,
    ) {
        if self.settings.read(cx).equalizer_unsaved() == Some(index) {
            self.equalizer.update(cx, |equalizer, cx| {
                equalizer.remove_profile(index, &name, cx)
            });
            return;
        }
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

    fn levels(&mut self, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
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

    fn filter_list(&mut self, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let view = cx.entity();
        card(&view, "equalizer-filters", |this, window, cx| {
            let row = settings::Layout::of(window, cx).room();
            let filters = this.filters(row.fits(Room::Roomy), cx);
            let fields = this.filter_focus(cx);
            form("equalizer-filters-form", filters, fields, cx).into_any_element()
        })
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
            Naming::Rename(index, _) if self.unsaved(*index, cx) => t!("equalizer-save-as"),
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
        let parts = self.parts(cx);
        let gap = cx.theme().metrics.pad * 2.;
        let page = self.page;
        if page != EqualizerPage::Sound || self.view(cx) != SoundView::Advanced {
            self.spectrum
                .update(cx, |spectrum, _| spectrum.set_on_screen(false));
        }
        let body = div().flex().flex_col();
        let body = match page {
            EqualizerPage::Sound => body
                .gap(gap)
                .children(self.trouble(cx))
                .children(self.past_notice("equalizer-soloist-title", cx))
                .child(self.card(&parts, room, cx))
                .child(Part::shown(&parts.sounds, cx))
                .child(Part::shown(&parts.links, cx)),
            EqualizerPage::Headphones => body.child(Part::shown(&parts.headphones, cx)),
            EqualizerPage::Effects => body
                .children(
                    self.past_notice("equalizer-effects-past-title", cx)
                        .map(|notice| div().mb(gap).child(notice)),
                )
                .child(self.console(&parts.filter, room, cx))
                .child(Part::shown(&parts.effects, cx))
                .child(div().mt_3().child(self.strip(cx))),
            EqualizerPage::Rules => body.child(Part::shown(&parts.rules, cx)),
        };

        div()
            .relative()
            .size_full()
            .on_mouse_move(cx.listener(|this, event, _, cx| this.let_go(event, cx)))
            .child(
                settings::SettingsFrame::new(
                    match page.parent() {
                        None => "equalizer-page",
                        Some(_) => "equalizer-inner-page",
                    },
                    self.scrollbar(),
                    Destination::Equalizer(page),
                )
                .when_some(self.trailing(window, cx), |frame, trailing| {
                    frame.trailing(trailing)
                })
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
