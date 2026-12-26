use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Div, Entity, SharedString, Window, div};
use i18n::t;
use music::equalizer::{Curve, Preamp};
use router::{Destination, EqualizerPage, navigate};
use state::{Fetch, HeadphoneModel, Headphones, Worn};
use ui::{ActiveTheme as _, Button, Menu, MenuItem, MenuSearch, Picker, Scrollbar, Switch, Text};

use super::{EqualizerView, surface};
use crate::screens::settings::Row;
use crate::shared::equalizer::{SOUND_MENU_HEIGHT, sketch};

const MODEL: &str = "equalizer-headphones-model";
const LISTED: usize = 40;
const MENU_WIDTH: f32 = 2.6;
const SUGGESTION_WIDTH: f32 = 1.5;

pub(super) struct Shelf {
    search: MenuSearch,
    scrollbar: Entity<Scrollbar>,
}

impl Shelf {
    pub(super) fn new(cx: &mut Context<EqualizerView>) -> Self {
        let id = cx.entity_id();
        Self {
            search: MenuSearch::new("equalizer-headphones-search", cx),
            scrollbar: cx.new(|_| Scrollbar::inset().watching(id)),
        }
    }
}

pub(super) fn preload(cx: &App) {
    cx.background_spawn(async {
        Headphones::bundled();
    })
    .detach();
}

impl EqualizerView {
    pub(super) fn headphones_card(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.theme();
        if !self.popovers.shows(MODEL) {
            self.shelf.search.put_away(window, cx);
        }
        let equalizer = self.equalizer.read(cx);
        let worn = equalizer.headphones(cx);
        let card = match worn {
            Some(worn) => self.worn_card(worn, cx),
            None => self.bare_card(cx),
        };
        let pick = self.pick_line(cx);
        let privacy = t!("equalizer-headphones-privacy");
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(card.children(pick))
            .child(
                note("equalizer-headphones-privacy", privacy, cx)
                    .text_size(theme.text(Text::Small)),
            )
            .into_any_element()
    }

    pub(super) fn offer(&self, cx: &mut Context<Self>) -> Option<Div> {
        if let Some(pick) = self.pick_line(cx) {
            return Some(pick);
        }
        let equalizer = self.equalizer.read(cx);
        if equalizer.headphones(cx).is_some() {
            return None;
        }
        let suggested = equalizer.suggested(cx);
        self.suggestion(&suggested, cx)
    }

    fn bare_card(&self, cx: &mut Context<Self>) -> Div {
        let equalizer = self.equalizer.read(cx);
        let known = equalizer.output().is_some();
        let picking = equalizer.picking().is_some();
        let suggested = equalizer.suggested(cx);
        let status = match known {
            true => (!picking && suggested.is_empty()).then(|| t!("equalizer-headphones-none")),
            false => Some(t!("equalizer-headphones-no-output")),
        };
        let picker = self
            .model_picker(None, cx)
            .disabled(!known)
            .into_any_element();
        let row =
            Row::new(t!("equalizer-headphones"), picker).detail(t!("equalizer-headphones-detail"));
        let suggestion = self.suggestion(&suggested, cx);
        surface(cx)
            .child(match status {
                Some(status) => row.status(status),
                None => row,
            })
            .children(suggestion)
    }

    fn worn_card(&self, worn: Worn, cx: &mut Context<Self>) -> Div {
        let theme = *cx.theme();
        let equalizer = self.equalizer.read(cx);
        let on = worn.on;
        let status = match (on, equalizer.enabled()) {
            (false, _) => t!("equalizer-headphones-off"),
            (true, false) => t!("equalizer-headphones-equalizer-off"),
            (true, true) => t!(
                "equalizer-headphones-on",
                output = equalizer
                    .output()
                    .map(|output| output.name.clone())
                    .unwrap_or_default()
            ),
        };
        let switch = Switch::new("equalizer-headphones-on", on).on_click(cx.listener(
            move |this, _, _, cx| {
                this.equalizer
                    .update(cx, |equalizer, cx| equalizer.set_corrected(!on, cx))
            },
        ));
        let credit = t!("equalizer-headphones-credit", source = worn.source.clone());
        let picker = self.model_picker(Some(&worn), cx).left().flex_1().min_w_0();
        let remove = Button::new("equalizer-headphones-remove")
            .ghost()
            .icon("icons/x.svg")
            .tooltip("equalizer-headphones-remove")
            .on_click(cx.listener(|this, _, _, cx| {
                this.equalizer
                    .update(cx, |equalizer, cx| equalizer.take_off_headphones(cx))
            }));

        surface(cx)
            .child(
                Row::switch(t!("equalizer-headphones"), switch)
                    .detail(t!("equalizer-headphones-detail"))
                    .status(status),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(picker)
                    .child(remove),
            )
            .child(
                note("equalizer-headphones-credit", credit, cx).text_size(theme.text(Text::Small)),
            )
    }

    fn suggestion(
        &self,
        suggested: &[&'static HeadphoneModel],
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let text = match suggested {
            [] => return None,
            [only] => t!("equalizer-headphones-detected", model = only.name()),
            _ => t!("equalizer-headphones-detected-several"),
        };
        let single = suggested.len() == 1;
        let choices: Vec<Button> = suggested
            .iter()
            .map(|&model| {
                let id = SharedString::from(format!("equalizer-headphones-use-{}", model.name()));
                let label = match single {
                    true => t!("equalizer-headphones-use"),
                    false => SharedString::from(model.name().to_owned()),
                };
                Button::new(id)
                    .outline()
                    .small()
                    .label(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.equalizer
                            .update(cx, |equalizer, cx| equalizer.wear(model, cx))
                    }))
            })
            .collect();
        let search = (!single).then(|| {
            Button::new("equalizer-headphones-search-all")
                .ghost()
                .small()
                .label(t!("equalizer-headphones-search-all"))
                .on_click(cx.listener(|this, _, _, cx| {
                    if this.page != EqualizerPage::Headphones {
                        navigate(Destination::Equalizer(EqualizerPage::Headphones), cx);
                        return;
                    }
                    this.shelf.search.reset();
                    this.popovers.open(MODEL);
                    cx.notify();
                }))
        });
        let dismiss = Button::new("equalizer-headphones-dismiss")
            .ghost()
            .small()
            .icon("icons/x.svg")
            .tooltip("equalizer-headphones-dismiss")
            .on_click(cx.listener(|this, _, _, cx| {
                this.equalizer
                    .update(cx, |equalizer, cx| equalizer.dismiss_suggestion(cx))
            }));
        Some(
            suggestion_row(note("equalizer-headphones-detected", text, cx), cx)
                .children(choices)
                .children(search)
                .child(dismiss),
        )
    }

    fn pick_line(&self, cx: &mut Context<Self>) -> Option<Div> {
        let (model, state) = self.equalizer.read(cx).picking()?;
        let model = model.name();
        let text = match state {
            Fetch::Loading => t!("equalizer-headphones-loading", model = model),
            Fetch::Offline => t!("equalizer-headphones-offline", model = model),
            Fetch::Unreachable => t!("equalizer-headphones-unreachable", model = model),
            Fetch::Unusable => t!("equalizer-headphones-unusable", model = model),
        };
        let retry = (state != Fetch::Loading).then(|| {
            Button::new("equalizer-headphones-retry")
                .outline()
                .small()
                .label(t!("equalizer-headphones-retry"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.equalizer
                        .update(cx, |equalizer, cx| equalizer.retry_headphones(cx))
                }))
        });
        let cancel = Button::new("equalizer-headphones-cancel")
            .ghost()
            .small()
            .icon("icons/x.svg")
            .tooltip("equalizer-headphones-cancel")
            .on_click(cx.listener(|this, _, _, cx| {
                this.equalizer
                    .update(cx, |equalizer, cx| equalizer.cancel_headphones(cx))
            }));
        Some(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(note("equalizer-headphones-pick", text, cx).flex_1())
                .children(retry)
                .child(cancel),
        )
    }

    fn model_picker(&self, worn: Option<&Worn>, cx: &mut Context<Self>) -> Picker {
        let theme = *cx.theme();
        let shape = worn
            .and_then(|worn| Curve::new(Preamp::Auto, worn.correction.filters().to_vec()).ok())
            .map(|curve| sketch(&curve));
        let worn = worn.map(|worn| worn.model.as_str());
        let label = match worn {
            Some(name) => SharedString::from(name.to_owned()),
            None => t!("equalizer-headphones-choose"),
        };
        let menu = Menu::new("equalizer-headphones-menu")
            .w(theme.metrics.cover * MENU_WIDTH)
            .max_h(theme.metrics.cover * SOUND_MENU_HEIGHT)
            .scrollbar(self.shelf.scrollbar.clone())
            .search(self.shelf.search.clone());
        let items = match self.popovers.shows(MODEL) {
            true => self.model_items(worn, cx),
            false => Vec::new(),
        };
        let search = self.shelf.search.clone();
        Picker::new(MODEL, &self.popovers, label)
            .name(t!("equalizer-headphones"))
            .when_some(shape, Picker::leading)
            .on_open(move |_, _, _| search.reset())
            .menu(menu)
            .items(items)
    }

    fn model_items(&self, worn: Option<&str>, cx: &mut Context<Self>) -> Vec<MenuItem> {
        let theme = *cx.theme();
        let headphones = Headphones::bundled();
        let query = self.shelf.search.query(cx);
        let guesses = match query.is_empty() {
            true => self
                .equalizer
                .read(cx)
                .output()
                .map(|output| headphones.guess(&output.name))
                .unwrap_or_default(),
            false => Vec::new(),
        };
        let found = headphones.search(&query);
        let more = found.len().saturating_sub(LISTED);
        let item = |list: &str, model: &'static HeadphoneModel| {
            let id = SharedString::from(format!("equalizer-headphones-{list}-{}", model.name()));
            let source = SharedString::from(model.source().to_owned());
            MenuItem::new(id, model.name().to_owned())
                .selected(worn == Some(model.name()))
                .detail(
                    div()
                        .text_size(theme.text(Text::Small))
                        .text_color(theme.muted_foreground)
                        .child(source),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.equalizer
                        .update(cx, |equalizer, cx| equalizer.wear(model, cx))
                }))
        };
        let divider =
            (!guesses.is_empty()).then(|| MenuItem::separator("equalizer-headphones-guessed"));
        let nothing = found
            .is_empty()
            .then(|| MenuItem::new("equalizer-headphones-nothing", t!("search-no-matches")));
        let rest = (more > 0).then(|| {
            MenuItem::new(
                "equalizer-headphones-more",
                t!("equalizer-headphones-more", count = more),
            )
        });
        guesses
            .into_iter()
            .map(|model| item("guess", model))
            .chain(divider)
            .chain(
                found
                    .into_iter()
                    .take(LISTED)
                    .map(|model| item("model", model)),
            )
            .chain(nothing.map(MenuItem::disabled))
            .chain(rest.map(MenuItem::disabled))
            .collect()
    }
}

fn suggestion_row(text: gpui::Stateful<Div>, cx: &App) -> Div {
    let least = cx.theme().metrics.cover * SUGGESTION_WIDTH;
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_2()
        .child(text.flex_1().min_w(least))
}

fn note(id: &'static str, text: SharedString, cx: &App) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .role(Role::Paragraph)
        .aria_label(text.clone())
        .min_w_0()
        .text_color(cx.theme().muted_foreground)
        .child(text)
}

#[cfg(test)]
mod tests {
    use gpui::{Context, TestAppContext, Window, px, size};

    use super::*;

    struct Card;

    impl Render for Card {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let text = note(
                "detected",
                "Which of these headphones are you wearing?".into(),
                cx,
            )
            .debug_selector(|| "text".into());
            let choices = ["first", "second", "third"].map(|id| {
                Button::new(id)
                    .small()
                    .label("Sony WH-1000XM4 wireless")
                    .debug_selector(move || id.into())
            });
            div()
                .size_full()
                .child(suggestion_row(text, cx).children(choices))
        }
    }

    #[gpui::test]
    fn several_suggestions_wrap_instead_of_crushing_their_question(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_global(ui::Theme::dark()));
        let (_, cx) = cx.add_window_view(|_, _| Card);

        for width in [320., 420., 500.] {
            cx.simulate_resize(size(px(width), px(600.)));
            cx.run_until_parked();
            let text = cx.debug_bounds("text").unwrap();

            assert!(text.size.width >= px(210.), "crushed at {width}");
            for id in ["first", "second", "third"] {
                let choice = cx.debug_bounds(id).unwrap();
                assert!(choice.right() <= px(width), "{id} cut at {width}");
            }
        }
    }
}
