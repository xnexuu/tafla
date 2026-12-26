use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, Pixels, SharedString, Window, div, px, relative,
    transparent_black,
};
use i18n::t;
use music::equalizer::{Curve, PREAMP_RANGE, Preamp, TONE_RANGE, Tone};
use state::SoundView;
use ui::{ActiveTheme as _, Button, Label, Notice, Scrubber, ScrubberState, Text, tabular};

use super::bands::{Bands, Region, detented, fraction, frequencies};
use super::rows::figure;
use super::{EqualizerView, graph};
use crate::screens::settings;

const NAME: f32 = 0.6;
const VALUE: f32 = 0.6;
const TALL: f32 = 1.2;
const SHORT: f32 = 0.9;
const TALL_PANE: Pixels = px(680.);
const TRACK: f32 = 1.5;
const THUMB: f32 = 1.3;
pub(super) const TICK: Pixels = px(1.);
const TICK_INK: f32 = 0.5;

pub(super) struct Sliders {
    regions: [ScrubberState; Region::ALL.len()],
    bands: Vec<ScrubberState>,
    preamp: ScrubberState,
    tilt: Option<Tilt>,
}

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
    pub(super) fn simple(&mut self, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.theme();
        let Some(bands) = Bands::of(self.equalizer.read(cx).curve()) else {
            return self.unfit(cx);
        };
        div()
            .flex()
            .flex_col()
            .children(Region::ALL.map(|region| self.region_row(region, &bands, cx)))
            .when(!bands.is_even(), |sliders| {
                sliders.child(
                    Label::new(t!("equalizer-simple-uneven"))
                        .spoken("equalizer-simple-uneven")
                        .mt_2()
                        .text_size(theme.text(Text::Small))
                        .text_color(theme.muted_foreground),
                )
            })
            .into_any_element()
    }

    pub(super) fn bands(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match Bands::of(self.equalizer.read(cx).curve()) {
            Some(bands) => {
                let tall = match settings::Layout::of(window, cx).height >= TALL_PANE {
                    true => TALL,
                    false => SHORT,
                };
                self.band_group(&bands, cx.theme().metrics.cover * tall, cx)
            }
            None => self.unfit(cx),
        }
    }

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

    fn band_group(&self, bands: &Bands, height: Pixels, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.theme();
        let curve = self.equalizer.read(cx).curve();
        let auto = curve.preamp() == Preamp::Auto;
        let preamp = self.equalizer.read(cx).own_preamp_db();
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
                    [short(frequency), short(frequency)],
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
            [t!("equalizer-preamp"), t!("equalizer-preamp-short")],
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
        let note = match (auto, self.equalizer.read(cx).limiter()) {
            (true, true) => t!("equalizer-preamp-note-limiter"),
            (true, false) => t!("equalizer-preamp-note-auto"),
            (false, _) => t!("equalizer-preamp-note-manual"),
        };

        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .id("equalizer-bands")
                    .role(Role::Group)
                    .aria_label(t!("equalizer-bands"))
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

    fn unfit(&self, cx: &mut Context<Self>) -> AnyElement {
        let detail = match self.settings.read(cx).equalizer_saved() {
            true => t!("equalizer-unfit-detail"),
            false => t!("equalizer-unfit-detail-unsaved"),
        };
        unfit_card(
            Notice::new(t!("equalizer-unfit-title"), detail)
                .icon("icons/funnel.svg")
                .spoken("equalizer-unfit"),
            [
                Button::new("equalizer-unfit-open")
                    .small()
                    .outline()
                    .label(t!("equalizer-unfit-open"))
                    .on_click(
                        cx.listener(|this, _, _, cx| this.show_view(SoundView::Advanced, cx)),
                    ),
                Button::new("equalizer-convert")
                    .small()
                    .outline()
                    .label(t!("equalizer-convert"))
                    .on_click(cx.listener(|this, _, _, cx| this.convert(cx))),
            ],
        )
        .into_any_element()
    }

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

    fn hold_preamp(&mut self, db: f64, cx: &mut Context<Self>) {
        let filters = self.equalizer.read(cx).curve().filters().to_vec();
        if let Ok(curve) = Curve::new(Preamp::Manual(db), filters) {
            self.glide_to(curve, cx);
        }
    }

    fn glide(&mut self, bands: &Bands, cx: &mut Context<Self>) {
        let preamp = self.equalizer.read(cx).curve().preamp();
        if let Some(curve) = bands.curve(preamp) {
            self.glide_to(curve, cx);
        }
    }

    fn glide_to(&mut self, curve: Curve, cx: &mut Context<Self>) {
        self.graph.update(cx, |graph, cx| graph.glide(curve, cx));
        if !self.equalizer.read(cx).enabled() {
            self.equalizer
                .update(cx, |equalizer, cx| equalizer.set_enabled(true, cx));
        }
    }

    fn convert(&mut self, cx: &mut Context<Self>) {
        let rate = graph::rate(&self.outputs, cx);
        let curve = self.equalizer.read(cx).curve().clone();
        let Some(converted) = Bands::fitting(&curve, rate).curve(curve.preamp()) else {
            return;
        };
        let settings = self.settings.read(cx);
        if !settings.equalizer_saved() {
            self.apply(converted, cx);
            return;
        }
        let name = t!(
            "equalizer-bands-profile",
            name = settings.equalizer_profile_name().to_owned()
        );
        self.equalizer.update(cx, |equalizer, cx| {
            equalizer.play_copy(&name, converted, cx)
        });
    }

    fn clear_tone(&mut self, cx: &mut Context<Self>) {
        let rate = graph::rate(&self.outputs, cx);
        let equalizer = self.equalizer.read(cx);
        let on = equalizer.enabled();
        let preamp = equalizer.curve().preamp();
        let merged = Bands::of(equalizer.curve())
            .and_then(|_| Bands::fitting(equalizer.shaped(), rate).curve(preamp));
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

fn unfit_card(notice: Notice, actions: [Button; 2]) -> Div {
    div()
        .min_w_0()
        .max_w_full()
        .flex()
        .flex_col()
        .items_start()
        .gap_3()
        .child(notice.p_0().border_0().bg(transparent_black()))
        .child(div().flex().flex_wrap().gap_2().children(actions))
}

fn column(
    id: impl Into<gpui::ElementId>,
    level: SharedString,
    [name, caption_name]: [SharedString; 2],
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
        .aria_label(name)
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
                .child(caption_name),
        )
}

pub(super) fn tick(cx: &App) -> Div {
    div()
        .absolute()
        .bg(cx.theme().muted_foreground.opacity(TICK_INK))
}

pub(super) fn doubled(event: &ClickEvent) -> bool {
    event.click_count() > 1
}

fn key(region: Region) -> &'static str {
    match region {
        Region::Bass => "equalizer-bass",
        Region::Mids => "equalizer-mids",
        Region::Treble => "equalizer-treble",
    }
}

pub(super) fn signed(db: f64) -> String {
    let shown = figure(db, 1);
    match db > 0. && shown != "0" {
        true => format!("+{shown}"),
        false => shown,
    }
}

fn short(frequency: f64) -> SharedString {
    match frequency < 1_000. {
        true => format!("{}", frequency.floor()).into(),
        false => format!("{}k", figure(frequency / 1_000., 1)).into(),
    }
}

fn spoken(frequency: f64) -> SharedString {
    match frequency < 1_000. {
        true => t!("unit-hz", value = figure(frequency, 1)),
        false => t!("unit-khz", value = figure(frequency / 1_000., 1)),
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Context, TestAppContext, size};

    use super::*;

    struct Overlay;

    impl Render for Overlay {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let notice = Notice::new(
                "This sound has filters of its own",
                "They do not fit the ten bands, so they are edited below. ".repeat(3),
            );
            div().flex().justify_center().size_full().child(
                unfit_card(
                    notice,
                    ["open", "convert"].map(|id| Button::new(id).label("Convert")),
                )
                .debug_selector(|| "unfit".into()),
            )
        }
    }

    #[gpui::test]
    fn the_unfit_notice_stays_inside_a_narrow_page(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_global(ui::Theme::dark()));
        let (_, cx) = cx.add_window_view(|_, _| Overlay);

        for width in [320., 420., 500., 900.] {
            cx.simulate_resize(size(px(width), px(600.)));
            cx.run_until_parked();
            let card = cx.debug_bounds("unfit").unwrap();

            assert!(card.left() >= px(0.), "cut on the left at {width}");
            assert!(card.right() <= px(width), "cut on the right at {width}");
        }
    }
}
