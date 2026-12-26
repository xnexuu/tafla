use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, StyleRefinement, Window, div};
use i18n::t;
use music::equalizer::{Curve, Preamp, Preset};
use state::SoundView;
use ui::{ActiveTheme as _, Button, ClippedText, Label, Room, TabBar, Text};

use super::bands::Bands;
use super::{EqualizerView, Parts, SOUND, SOUND_WIDTH, graph, surface};
use crate::screens::settings;
use crate::shared::equalizer::{sound_name, sound_picker};
use crate::shared::part::Part;

const NAME: f32 = 1.4;
const GAP: f32 = 1.5;

fn needed(curve: &Curve) -> SoundView {
    match Bands::of(curve) {
        Some(_) => SoundView::Bands,
        None => SoundView::Advanced,
    }
}

fn first(playing: &Curve, named: bool, own: impl IntoIterator<Item = Curve>) -> SoundView {
    let playing = needed(playing);
    if named || playing == SoundView::Advanced {
        return playing;
    }
    own.into_iter()
        .map(|curve| needed(&curve))
        .reduce(|held, view| match view {
            SoundView::Bands => view,
            _ => held,
        })
        .unwrap_or(SoundView::Simple)
}

impl EqualizerView {
    pub(super) fn view(&self, cx: &gpui::App) -> SoundView {
        self.settings
            .read(cx)
            .equalizer_view()
            .unwrap_or(SoundView::Simple)
    }

    pub(super) fn settle_view(&self, cx: &mut Context<Self>) {
        let settings = self.settings.read(cx);
        if settings.equalizer_view().is_some() {
            return;
        }
        let scratch = settings.equalizer_scratch();
        let own = (0..settings.equalizer_profiles().count())
            .filter(|index| Some(*index) != scratch)
            .filter_map(|index| settings.equalizer_profile_curve(index));
        let named = Some(settings.equalizer_profile()) != scratch;
        let view = first(self.equalizer.read(cx).curve(), named, own);
        self.show_view(view, cx);
    }

    pub(super) fn show_view(&self, view: SoundView, cx: &mut Context<Self>) {
        self.settings
            .update(cx, |settings, cx| settings.set_equalizer_view(view, cx));
    }

    pub(super) fn card(&self, parts: &Parts, room: Room, cx: &mut Context<Self>) -> AnyElement {
        let card = surface(cx)
            .id("equalizer-now")
            .role(Role::Group)
            .aria_label(t!("equalizer-now"))
            .gap(cx.theme().metrics.pad * GAP)
            .child(Part::shown(&parts.head, cx));
        let foot = self.foot(room, cx);
        match self.view(cx) {
            SoundView::Simple => card.child(Part::shown(&parts.simple, cx)).child(foot),
            SoundView::Bands => card.child(Part::shown(&parts.bands, cx)).child(foot),
            SoundView::Advanced => card
                .child(graph::live(
                    &self.spectrum,
                    self.graph.clone().into(),
                    graph::height(room, cx),
                ))
                .child(foot)
                .child(Part::shown(&parts.levels, cx))
                .child(Part::shown(&parts.filters, cx)),
        }
        .into_any_element()
    }

    pub(super) fn head(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.theme();
        let room = settings::Layout::of(window, cx).room();
        let view = self.view(cx);
        let said = match self.equalizer.read(cx).enabled() {
            true => t!("equalizer-now"),
            false => t!("equalizer-now-off"),
        };
        let name = match view {
            SoundView::Advanced => {
                let width = theme.metrics.cover * SOUND_WIDTH;
                sound_picker(SOUND, &self.popovers, &self.equalizer, &self.settings, cx)
                    .left()
                    .width(width)
                    .w_full()
                    .max_w(width)
                    .into_any_element()
            }
            SoundView::Simple | SoundView::Bands => {
                let name = sound_name(self.settings.read(cx));
                div()
                    .id("equalizer-now-name")
                    .role(Role::Heading)
                    .aria_level(2)
                    .aria_label(name.clone())
                    .min_w_0()
                    .h(theme.metrics.control_small)
                    .flex()
                    .items_center()
                    .text_size(theme.text(Text::Large))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .child(ClippedText::new("name", name)),
                    )
                    .into_any_element()
            }
        };
        let saved = self.settings.read(cx).equalizer_saved();
        let page = cx.entity().downgrade();
        let views = TabBar::segmented(
            "equalizer-view",
            [
                (SoundView::Simple, t!("equalizer-simple")),
                (SoundView::Bands, t!("equalizer-bands")),
                (SoundView::Advanced, t!("equalizer-advanced")),
            ],
            view,
            move |view, _, cx| {
                page.update(cx, |this, cx| this.show_view(*view, cx)).ok();
            },
        )
        .name(t!("equalizer-views"))
        .flex_none()
        .max_w_full();
        let beside = room.fits(Room::Snug);
        div()
            .flex()
            .flex_col()
            .gap(theme.metrics.pad * GAP)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_x_4()
                    .gap_y_3()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .map(|side| match beside {
                                true => side.flex_1().min_w(theme.metrics.cover * NAME),
                                false => side.w_full(),
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .text_size(theme.text(Text::Small))
                                    .child(
                                        Label::new(said)
                                            .spoken("equalizer-now-said")
                                            .text_color(theme.muted_foreground),
                                    )
                                    .when(!saved, |line| {
                                        line.child(
                                            Label::new(t!("equalizer-unsaved"))
                                                .spoken("equalizer-unsaved")
                                                .text_color(theme.primary),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_3()
                                    .min_w_0()
                                    .child(name)
                                    .when(!saved, |line| line.child(self.save_button(cx))),
                            ),
                    )
                    .child(views),
            )
            .children(self.leftover_tone(cx))
            .into_any_element()
    }

    fn save_button(&self, cx: &mut Context<Self>) -> Button {
        Button::new("equalizer-save")
            .outline()
            .small()
            .flex_none()
            .label(t!("common-save"))
            .name(t!("equalizer-save-as"))
            .on_click(cx.listener(|this, _, window, cx| this.open_save(window, cx)))
    }

    fn foot(&self, room: Room, cx: &mut Context<Self>) -> Div {
        let beside = room.fits(Room::Roomy);
        div()
            .flex()
            .items_center()
            .gap_x_4()
            .gap_y_2()
            .when(!beside, |foot| foot.flex_col().items_stretch())
            .child(
                div()
                    .min_w_0()
                    .when(beside, |strip| strip.flex_1())
                    .child(self.strip(cx)),
            )
            .child(self.reset(cx).flex_none().self_end())
    }

    pub(super) fn strip(&self, cx: &gpui::App) -> impl IntoElement + use<> {
        self.meter.clone().cached(
            StyleRefinement::default()
                .w_full()
                .h(cx.theme().metrics.control_small),
        )
    }

    fn reset(&self, cx: &mut Context<Self>) -> Button {
        let curve = self.equalizer.read(cx).curve();
        let bands = Bands::of(curve);
        let flat = bands.as_ref().is_some_and(Bands::is_flat) && curve.preamp() == Preamp::Auto;
        let hidden = bands.is_none() && self.view(cx) != SoundView::Advanced;
        Button::new("equalizer-bands-reset")
            .outline()
            .small()
            .icon("icons/undo-2.svg")
            .label(t!("equalizer-bands-reset"))
            .disabled(flat || hidden)
            .on_click(cx.listener(|this, _, _, cx| this.apply(Preset::Flat.curve(), cx)))
    }
}

#[cfg(test)]
mod tests {
    use music::equalizer::{Curve, Filter, Kind, Preamp, Preset, Width};
    use state::SoundView;

    use super::first;

    fn filtered() -> Curve {
        let shelf = Filter::new(Kind::LowShelf, 100., 6., Width::Q(0.7), true).unwrap();
        Curve::new(Preamp::Auto, vec![shelf]).unwrap()
    }

    #[test]
    fn the_first_view_shows_what_someone_already_works_with() {
        let flat = Preset::Flat.curve();
        let banded = Curve::bands(&[5., 3.]);

        assert_eq!(first(&flat, false, []), SoundView::Simple);
        assert_eq!(first(&Preset::Rock.curve(), false, []), SoundView::Simple);
        assert_eq!(
            first(&banded, true, [filtered(), banded.clone()]),
            SoundView::Bands
        );
        assert_eq!(
            first(&filtered(), true, [filtered(), banded.clone()]),
            SoundView::Advanced
        );
        assert_eq!(first(&filtered(), false, []), SoundView::Advanced);
        assert_eq!(first(&flat, false, [filtered()]), SoundView::Advanced);
        for own in [[filtered(), banded.clone()], [banded, filtered()]] {
            assert_eq!(first(&flat, false, own), SoundView::Bands);
        }
    }
}
