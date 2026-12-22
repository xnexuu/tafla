//! The sliders of the equalizer tab: Bass, Mids and Treble over the bands each covers, then every
//! band on its own and the preamp beside them. They all write the one playing curve through
//! [`Bands`], so moving any of them moves whatever else shows it.

use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{AnyElement, App, ClickEvent, Context, Div, Pixels, SharedString, div, px, relative};
use i18n::t;
use music::equalizer::{Curve, PREAMP_RANGE, Preamp, Preset, TONE_RANGE, Tone};
use ui::{ActiveTheme as _, Button, Label, Notice, Scrubber, ScrubberState, Text, tabular};

use super::bands::{Bands, Region, detented, fraction, frequencies};
use super::rows::figure;
use super::{EqualizerView, graph, heading};

/// How wide a simple slider's name stands and the gain at its end, in cover sizes.
const NAME: f32 = 0.6;
const VALUE: f32 = 0.6;
/// How tall the band sliders are, in cover sizes.
const TALL: f32 = 1.2;
/// How much thicker a simple slider's track and thumb are than any other's.
const TRACK: f32 = 1.5;
const THUMB: f32 = 1.3;
/// The mark behind a slider where it rests at 0 dB, and how strongly it shows.
const TICK: Pixels = px(1.);
const TICK_INK: f32 = 0.5;

/// What the sliders keep between frames.
pub(super) struct Sliders {
    regions: [ScrubberState; Region::ALL.len()],
    bands: Vec<ScrubberState>,
    preamp: ScrubberState,
    /// The drag of a simple slider under way, or the last one.
    tilt: Option<Tilt>,
}

/// A drag of a simple slider: the bands it started from and those it last put in place. A band
/// that stopped at the end of its slider goes back to its place among the others as the drag
/// turns around, since every step starts over from where the drag began.
struct Tilt {
    region: Region,
    from: Bands,
    shown: Bands,
}

impl Default for Sliders {
    fn default() -> Self {
        Self {
            regions: Region::ALL.map(|region| ScrubberState::new(key(region))),
            bands: frequencies()
                .iter()
                .enumerate()
                .map(|(index, _)| ScrubberState::new(format!("equalizer-band-{index}")))
                .collect(),
            preamp: ScrubberState::new("equalizer-preamp-slider"),
            tilt: None,
        }
    }
}

impl EqualizerView {
    /// The simple sliders over the band sliders, or what to do about a sound with filters no
    /// slider can show.
    pub(super) fn sliders(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(bands) = Bands::of(self.equalizer.read(cx).curve()) else {
            return self.unfit(cx);
        };
        div()
            .flex()
            .flex_col()
            .gap(cx.theme().metrics.inset)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .children(Region::ALL.map(|region| self.region_row(region, &bands, cx))),
            )
            .child(self.band_group(&bands, cx))
            .into_any_element()
    }

    /// One simple slider's row: its name, the slider and the gain it is at, which puts it back to
    /// 0 dB when pressed, as a double click on the slider does.
    fn region_row(&self, region: Region, bands: &Bands, cx: &mut Context<Self>) -> Div {
        let theme = *cx.theme();
        let name = i18n::lookup(key(region), None);
        let level = bands.level(region);
        let shown = t!("unit-db", value = signed(level));
        let state = &self.sliders.regions[region as usize];

        div()
            .flex()
            .items_center()
            .gap_3()
            .min_h(theme.metrics.list_row)
            .child(
                Label::new(name.clone())
                    .flex_none()
                    .w(theme.metrics.cover * NAME)
                    .truncate(),
            )
            .child(
                div()
                    .id(SharedString::from(format!("{}-slider", key(region))))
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
                        Scrubber::new(state, fraction(level, &TONE_RANGE))
                            .name(name)
                            .value(shown.clone())
                            .thickness(TRACK)
                            .thumb_scale(THUMB)
                            .colors(theme.muted, theme.muted, theme.foreground)
                            .on_move(cx.listener(move |this, fraction: &f32, _, cx| {
                                this.tilt(region, detented(*fraction, &TONE_RANGE), cx)
                            })),
                    )
                    .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                        if doubled(event) {
                            this.tilt(region, 0., cx);
                        }
                    })),
            )
            .child(
                Button::new(SharedString::from(format!("{}-reset", key(region))))
                    .small()
                    .flex_none()
                    .w(theme.metrics.cover * VALUE)
                    .label(shown)
                    .tooltip("equalizer-tone-reset")
                    .disabled(level.abs() < 0.05)
                    .on_click(cx.listener(move |this, _, _, cx| this.tilt(region, 0., cx))),
            )
    }

    /// Every band's slider in a row with the preamp's at its end, the button that resets them all
    /// over them and a line about the preamp under them.
    fn band_group(&self, bands: &Bands, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.theme();
        let curve = self.equalizer.read(cx).curve();
        let auto = curve.preamp() == Preamp::Auto;
        let preamp = curve.preamp_db();
        let height = theme.metrics.cover * TALL;
        let reset = Button::new("equalizer-bands-reset")
            .ghost()
            .small()
            .icon("icons/undo-2.svg")
            .label(t!("equalizer-bands-reset"))
            .disabled(bands.is_flat() && auto)
            .on_click(cx.listener(|this, _, _, cx| this.apply(Preset::Flat.curve(), cx)))
            .into_any_element();

        let columns = bands
            .gains()
            .iter()
            .zip(frequencies())
            .zip(&self.sliders.bands)
            .enumerate()
            .map(|(index, ((gain, frequency), state))| {
                let gain = *gain;
                let name = t!("equalizer-band", frequency = spoken(frequency).to_string());
                let slider = Scrubber::new(state, fraction(gain, &TONE_RANGE))
                    .vertical()
                    .name(name)
                    .value(t!("unit-db", value = signed(gain)))
                    .colors(theme.muted, theme.muted, theme.foreground)
                    .on_move(cx.listener(move |this, fraction: &f32, _, cx| {
                        this.set_band(index, detented(*fraction, &TONE_RANGE), cx)
                    }));
                column(
                    ("equalizer-band-column", index),
                    signed(gain).into(),
                    short(frequency),
                    0.5,
                    slider,
                    height,
                    cx,
                )
                .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                    if doubled(event) {
                        this.set_band(index, 0., cx);
                    }
                }))
            })
            .collect::<Vec<_>>();
        let level = t!("unit-db", value = signed(preamp));
        let slider = Scrubber::new(&self.sliders.preamp, fraction(preamp, &PREAMP_RANGE))
            .vertical()
            .name(t!("equalizer-preamp"))
            .value(match auto {
                true => format!("{}, {level}", t!("equalizer-preamp-auto")).into(),
                false => level,
            })
            // The thumb is muted while the preamp follows the bands on its own.
            .colors(
                theme.muted,
                theme.muted,
                match auto {
                    true => theme.muted_foreground,
                    false => theme.foreground,
                },
            )
            .on_move(cx.listener(|this, fraction: &f32, _, cx| {
                this.hold_preamp(detented(*fraction, &PREAMP_RANGE), cx)
            }));
        let preamp = column(
            ("equalizer-band-column", columns.len()),
            signed(preamp).into(),
            t!("equalizer-preamp"),
            1. - fraction(0., &PREAMP_RANGE),
            slider,
            height,
            cx,
        )
        .on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
            if doubled(event) {
                this.set_preamp(true, cx);
            }
        }));
        let note = match auto {
            true => t!("equalizer-preamp-note-auto"),
            false => t!("equalizer-preamp-note-manual"),
        };

        div()
            .flex()
            .flex_col()
            .child(heading(
                "equalizer-bands",
                super::SOUND_ICON,
                Some(reset),
                cx,
            ))
            .child(
                div()
                    .flex()
                    .children(columns)
                    .child(div().flex_none().w(TICK).mx_1().bg(theme.border))
                    .child(preamp),
            )
            .child(
                Label::new(note)
                    .spoken("equalizer-preamp-note")
                    .mt_2()
                    .text_size(theme.text(Text::Small))
                    .text_color(theme.muted_foreground),
            )
            .into_any_element()
    }

    /// Stands in for the sliders while the sound holds filters off their bands: it says so and
    /// offers the closest match, leaving the filters to the editor below until it is taken.
    fn unfit(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap_3()
            .child(
                Notice::new(t!("equalizer-unfit-title"), t!("equalizer-unfit-detail"))
                    .icon("icons/funnel.svg")
                    .spoken("equalizer-unfit"),
            )
            .child(
                Button::new("equalizer-convert")
                    .label(t!("equalizer-convert"))
                    .on_click(cx.listener(|this, _, _, cx| this.convert(cx))),
            )
            .into_any_element()
    }

    /// The bass and treble an earlier Sonora laid over every sound, while any is left. No slider
    /// shows it, so it is named here and folded into the bands, or dropped where there are none.
    pub(super) fn leftover_tone(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let equalizer = self.equalizer.read(cx);
        let tone = equalizer.tone();
        if tone.is_flat() {
            return None;
        }
        let banded = Bands::of(equalizer.curve()).is_some();
        let theme = *cx.theme();
        Some(
            div()
                .flex()
                .items_center()
                .gap_4()
                .child(
                    Label::new(t!(
                        "equalizer-tone-note",
                        bass = signed(tone.bass()),
                        treble = signed(tone.treble())
                    ))
                    .spoken("equalizer-tone-note")
                    .flex_1()
                    .min_w_0()
                    .text_size(theme.text(Text::Small))
                    .text_color(theme.muted_foreground),
                )
                .child(
                    Button::new("equalizer-tone-clear")
                        .small()
                        .outline()
                        .flex_none()
                        .label(match banded {
                            true => t!("equalizer-tone-merge"),
                            false => t!("equalizer-tone-remove"),
                        })
                        .on_click(cx.listener(|this, _, _, cx| this.clear_tone(cx))),
                )
                .into_any_element(),
        )
    }

    /// Moves the bands of `region` until its slider stands at `level`.
    fn tilt(&mut self, region: Region, level: f64, cx: &mut Context<Self>) {
        let Some(now) = Bands::of(self.equalizer.read(cx).curve()) else {
            return;
        };
        let from = match self.sliders.tilt.take() {
            Some(tilt) if tilt.region == region && tilt.shown == now => tilt.from,
            _ => now,
        };
        let shown = from.tilted(region, level);
        self.glide(&shown, cx);
        self.sliders.tilt = Some(Tilt {
            region,
            from,
            shown,
        });
    }

    fn set_band(&mut self, index: usize, gain: f64, cx: &mut Context<Self>) {
        if let Some(bands) = Bands::of(self.equalizer.read(cx).curve()) {
            self.glide(&bands.with(index, gain), cx);
        }
    }

    /// Holds the preamp at `db` rather than letting it follow the bands.
    fn hold_preamp(&mut self, db: f64, cx: &mut Context<Self>) {
        let filters = self.equalizer.read(cx).curve().filters().to_vec();
        if let Ok(curve) = Curve::new(Preamp::Manual(db), filters) {
            self.glide_to(curve, cx);
        }
    }

    /// Plays `bands` under the sound's own preamp.
    fn glide(&mut self, bands: &Bands, cx: &mut Context<Self>) {
        let preamp = self.equalizer.read(cx).curve().preamp();
        if let Some(curve) = bands.curve(preamp) {
            self.glide_to(curve, cx);
        }
    }

    /// Plays `curve` the way a drag does, without a click, and turns the equalizer on when it was
    /// off, since a slider is only heard through it.
    fn glide_to(&mut self, curve: Curve, cx: &mut Context<Self>) {
        self.graph.update(cx, |graph, cx| graph.glide(curve, cx));
        if !self.equalizer.read(cx).enabled() {
            self.equalizer
                .update(cx, |equalizer, cx| equalizer.set_enabled(true, cx));
        }
    }

    /// Turns the sound into the bands closest to it. A named profile stays as it is and the match
    /// goes into a profile beside it, while the unnamed one takes it as an edit that can be undone.
    fn convert(&mut self, cx: &mut Context<Self>) {
        let rate = graph::rate(&self.outputs, cx);
        let curve = self.equalizer.read(cx).curve().clone();
        let Some(converted) = Bands::fitting(&curve, rate).curve(curve.preamp()) else {
            return;
        };
        let settings = self.settings.read(cx);
        let unnamed = settings.equalizer_scratch() == Some(settings.equalizer_profile());
        if unnamed {
            self.apply(converted, cx);
            return;
        }
        let name = t!(
            "equalizer-bands-profile",
            name = settings.equalizer_profile_name().to_owned()
        );
        self.equalizer.update(cx, |equalizer, cx| {
            equalizer.add_profile(&name, converted, cx)
        });
    }

    /// Takes away the bass and treble laid over every sound, moving them into the bands where the
    /// sound has them so it stays as it was. The equalizer stays on or off.
    fn clear_tone(&mut self, cx: &mut Context<Self>) {
        let rate = graph::rate(&self.outputs, cx);
        let equalizer = self.equalizer.read(cx);
        let on = equalizer.enabled();
        let preamp = equalizer.curve().preamp();
        let merged = Bands::of(equalizer.curve())
            .and_then(|_| Bands::fitting(equalizer.played(), rate).curve(preamp));
        self.equalizer.update(cx, |equalizer, cx| {
            equalizer.set_tone(Tone::default(), cx);
            if !on {
                equalizer.set_enabled(false, cx);
            }
        });
        if let Some(curve) = merged {
            self.apply(curve, cx);
        }
    }
}

/// One vertical slider with its level over it and its name under it, and a mark `rest` of the way
/// down where it stands at 0 dB.
fn column(
    id: impl Into<gpui::ElementId>,
    level: SharedString,
    name: SharedString,
    rest: f32,
    slider: Scrubber,
    height: Pixels,
    cx: &App,
) -> gpui::Stateful<Div> {
    let theme = cx.theme();
    let caption = || {
        div()
            .w_full()
            .text_center()
            .whitespace_nowrap()
            .font_features(tabular())
            .text_size(theme.text(Text::Tiny))
    };
    div()
        .id(id)
        .role(Role::Group)
        .aria_label(name.clone())
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .items_center()
        .gap_1()
        .child(caption().child(level))
        .child(
            div()
                .relative()
                .w_full()
                .h(height)
                .flex()
                .justify_center()
                .child(
                    tick(cx)
                        .left_1()
                        .right_1()
                        .top(relative(rest))
                        .mt(-TICK / 2.)
                        .h(TICK),
                )
                .child(slider),
        )
        .child(
            caption()
                .overflow_hidden()
                .text_ellipsis()
                .text_color(theme.muted_foreground)
                .child(name),
        )
}

/// The mark behind a slider at 0 dB, which the caller places and sizes.
fn tick(cx: &App) -> Div {
    div()
        .absolute()
        .bg(cx.theme().muted_foreground.opacity(TICK_INK))
}

fn doubled(event: &ClickEvent) -> bool {
    event.click_count() > 1
}

/// The Fluent key naming `region`, which its elements take their ids from.
fn key(region: Region) -> &'static str {
    match region {
        Region::Bass => "equalizer-bass",
        Region::Mids => "equalizer-mids",
        Region::Treble => "equalizer-treble",
    }
}

/// A gain to a tenth, with the sign of a boost written out.
fn signed(db: f64) -> String {
    let shown = figure(db, 1);
    match db > 0. && shown != "0" {
        true => format!("+{shown}"),
        false => shown,
    }
}

/// A band's frequency as short as a graphic equalizer writes it: 31, 500, 16k.
fn short(frequency: f64) -> SharedString {
    match frequency < 1_000. {
        true => format!("{}", frequency.floor()).into(),
        false => format!("{}k", figure(frequency / 1_000., 1)).into(),
    }
}

/// A band's frequency with its unit, as a screen reader says it.
fn spoken(frequency: f64) -> SharedString {
    match frequency < 1_000. {
        true => t!("unit-hz", value = figure(frequency, 1)),
        false => t!("unit-khz", value = figure(frequency / 1_000., 1)),
    }
}
