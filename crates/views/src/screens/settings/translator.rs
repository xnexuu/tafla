use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Entity, SharedString, div};
use i18n::t;
use state::{KEYS_PAGE, KeyState, KeyTrouble, ModelChoice, ModelOffer, OpenRouter, Translator};
use ui::{ActiveTheme as _, Button, Field, Form, Label, MenuItem, Picker, Text};

use super::{Row, SettingsView, Slot};

const LEAST_PRICE: f64 = 0.001;
const CENT: f64 = 0.01;

impl SettingsView {
    pub(super) fn translator_slots(&self, cx: &App) -> Vec<Slot> {
        let mut slots = vec![Slot::Translator];
        if self.settings.read(cx).lyrics_translator() == Translator::OpenRouter {
            slots.extend([Slot::OpenRouterKey, Slot::TranslationModel]);
            slots.extend(self.other_model_open.then_some(Slot::OtherTranslationModel));
        }
        slots
    }

    fn openrouter(&self, cx: &App) -> Option<Entity<OpenRouter>> {
        self.translations.read(cx).openrouter().cloned()
    }

    pub(super) fn visit_translator(&mut self, cx: &mut Context<Self>) {
        if let Some(openrouter) = self.openrouter(cx) {
            openrouter.update(cx, |openrouter, cx| openrouter.visit(cx));
        }
    }

    pub(super) fn forget_typed_key(&mut self, cx: &mut Context<Self>) {
        let kept = self.openrouter(cx).is_some_and(|openrouter| {
            let openrouter = openrouter.read(cx);
            matches!(openrouter.key(), KeyState::Kept(_)) && !openrouter.changing()
        });
        if kept && !self.openrouter_key.read(cx).text().is_empty() {
            self.openrouter_key
                .update(cx, |input, cx| input.set_text(String::new(), cx));
        }
    }

    pub(super) fn translator_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let chosen = self.settings.read(cx).lyrics_translator();
        let name = |translator| match translator {
            Translator::Computer => t!("settings-translator-computer"),
            Translator::OpenRouter => t!("settings-translator-large"),
        };
        let item = |id, translator, cx: &mut Context<Self>| {
            MenuItem::new(id, name(translator))
                .selected(chosen == translator)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.settings.update(cx, |settings, cx| {
                        settings.set_lyrics_translator(translator, cx);
                    });
                    this.popovers.close();
                    this.visit_translator(cx);
                    this.remeasure(cx);
                }))
        };
        let picker = Picker::new("translator", &self.popovers, name(chosen))
            .width(Picker::WIDE)
            .item(item("translator-computer", Translator::Computer, cx))
            .item(item("translator-openrouter", Translator::OpenRouter, cx));
        let row = Row::picker(t!("settings-translator"), picker);
        match chosen {
            Translator::Computer => row,
            Translator::OpenRouter => row.status(t!("settings-translator-large-detail")),
        }
        .map(spaced)
    }

    pub(super) fn openrouter_key_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(openrouter) = self.openrouter(cx) else {
            return div().into_any_element();
        };
        let openrouter = openrouter.read(cx);
        let (key, busy) = (openrouter.key(), openrouter.changing());
        let trouble = openrouter.key_trouble().map(|trouble| match trouble {
            KeyTrouble::Wrong => t!("settings-openrouter-key-wrong"),
            KeyTrouble::Unchecked => t!("settings-openrouter-key-unchecked"),
            KeyTrouble::Vault => t!("settings-openrouter-key-vault"),
        });
        let title = t!("settings-openrouter-key");
        if let KeyState::Kept(tail) = key {
            let told = t!("settings-openrouter-key-kept", tail = &tail);
            let remove = Button::new("openrouter-key-remove")
                .ghost()
                .small()
                .icon("icons/trash-2.svg")
                .tooltip("settings-openrouter-key-remove")
                .disabled(busy)
                .on_click(cx.listener(|this, _, _, cx| {
                    if let Some(openrouter) = this.openrouter(cx) {
                        openrouter.update(cx, |openrouter, cx| openrouter.remove_key(cx));
                    }
                }));
            let held = div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .id("openrouter-key-held")
                        .role(Role::Label)
                        .aria_label(told)
                        .text_color(cx.theme().muted_foreground)
                        .child(Label::new(SharedString::from(format!("•••• {tail}")))),
                )
                .child(remove);
            let row = Row::new(title, held);
            return match trouble {
                Some(trouble) => row.status(trouble),
                None => row,
            }
            .into_any_element();
        }

        let save = Button::new("openrouter-key-save")
            .flex_none()
            .secondary()
            .small()
            .label(t!("common-save"))
            .disabled(busy || key == KeyState::Reading)
            .on_click(cx.listener(|this, _, _, cx| this.save_openrouter_key(cx)));
        let get = Button::new("openrouter-key-get")
            .flex_none()
            .ghost()
            .small()
            .icon("icons/external-link.svg")
            .label(t!("settings-openrouter-key-get"))
            .on_click(|_, _, cx| cx.open_url(KEYS_PAGE));
        let field = Field::new(&self.openrouter_key, cx)
            .end(save)
            .note(t!("settings-openrouter-key-missing"))
            .error(trouble);
        let form = Form::new("settings-openrouter-key-form")
            .field(field)
            .on_submit(cx.listener(|this, _, _, cx| this.save_openrouter_key(cx)));
        div()
            .flex()
            .flex_col()
            .pb_2()
            .child(Row::new(title, get))
            .child(form)
            .into_any_element()
    }

    fn save_openrouter_key(&mut self, cx: &mut Context<Self>) {
        let typed = self.openrouter_key.read(cx).text().trim().to_owned();
        let Some(openrouter) = self.openrouter(cx) else {
            return;
        };
        if typed.is_empty() || openrouter.read(cx).changing() {
            return;
        }
        openrouter.update(cx, |openrouter, cx| openrouter.save_key(&typed, cx));
    }

    pub(super) fn translation_model_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(openrouter) = self.openrouter(cx) else {
            return div().into_any_element();
        };
        let openrouter = openrouter.read(cx);
        let (chosen, gone) = (openrouter.choice().clone(), openrouter.model_gone());
        let mut offers = openrouter.offers();
        let current = match &chosen {
            ModelChoice::Free => None,
            ModelChoice::Model(id) => openrouter.offer(id),
        };
        if let ModelChoice::Model(id) = &chosen
            && !offers.iter().any(|offer| offer.choice == chosen)
        {
            offers.push(current.clone().unwrap_or_else(|| ModelOffer {
                choice: chosen.clone(),
                name: id.clone(),
                cost: f64::NAN,
            }));
        }
        let name = match (&chosen, &current) {
            (ModelChoice::Free, _) => t!("settings-translation-model-free"),
            (_, Some(offer)) => SharedString::from(offer.name.clone()),
            (ModelChoice::Model(id), None) => SharedString::from(id.clone()),
        };
        let theme = *cx.theme();
        let detail = |text: SharedString| {
            div()
                .text_color(theme.muted_foreground)
                .text_size(theme.text(Text::Small))
                .child(text)
        };
        let free = MenuItem::new(
            "translation-model-free",
            t!("settings-translation-model-free"),
        )
        .detail(detail(t!("settings-translation-model-free-detail")))
        .selected(chosen == ModelChoice::Free)
        .on_click(cx.listener(|this, _, _, cx| {
            this.choose_translation_model(ModelChoice::Free, cx);
        }));
        let offers = offers.into_iter().map(|offer| {
            let id = SharedString::from(offer.choice.as_str().to_owned());
            let item = MenuItem::new(id, SharedString::from(offer.name))
                .selected(chosen == offer.choice)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.choose_translation_model(offer.choice.clone(), cx);
                }));
            match price(offer.cost) {
                Some(price) => item.detail(detail(price)),
                None => item,
            }
        });
        let offers = offers.collect::<Vec<_>>();
        let other = MenuItem::new(
            "translation-model-other",
            t!("settings-translation-model-other"),
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.other_model_open = true;
            this.popovers.close();
            this.remeasure(cx);
        }));
        let picker = Picker::new("translation-model", &self.popovers, name)
            .width(Picker::WIDE)
            .item(free)
            .items(offers)
            .item(MenuItem::separator("translation-model-end"))
            .item(other);
        let status = match (gone, current) {
            (true, _) => Some(t!("settings-translation-model-gone")),
            (false, Some(offer)) => price(offer.cost),
            (false, None) if chosen == ModelChoice::Free => {
                Some(t!("settings-translation-model-free-detail"))
            }
            (false, None) => None,
        };
        let row = Row::picker(t!("settings-translation-model"), picker);
        match status {
            Some(status) => row.status(status),
            None => row,
        }
        .map(spaced)
    }

    fn choose_translation_model(&mut self, choice: ModelChoice, cx: &mut Context<Self>) {
        if let Some(openrouter) = self.openrouter(cx) {
            openrouter.update(cx, |openrouter, cx| openrouter.choose(choice, cx));
        }
        self.other_model_open = false;
        self.other_model_wrong = false;
        self.popovers.close();
        self.remeasure(cx);
    }

    pub(super) fn other_translation_model_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let save = Button::new("other-model-save")
            .flex_none()
            .secondary()
            .small()
            .label(t!("common-save"))
            .on_click(cx.listener(|this, _, _, cx| this.save_other_model(cx)));
        let wrong = self
            .other_model_wrong
            .then(|| t!("settings-translation-model-unknown"));
        Row::new(
            t!("settings-translation-model-other-name"),
            div().flex_1().min_w_0().flex().justify_end().child(
                Form::new("settings-other-model-form")
                    .flex_1()
                    .min_w_0()
                    .max_w(Picker::WIDE)
                    .field(Field::new(&self.other_model, cx).end(save).error(wrong))
                    .on_submit(cx.listener(|this, _, _, cx| this.save_other_model(cx))),
            ),
        )
        .yielding()
        .into_any_element()
    }

    fn save_other_model(&mut self, cx: &mut Context<Self>) {
        let typed = self.other_model.read(cx).text().trim().to_owned();
        let Some(openrouter) = self.openrouter(cx) else {
            return;
        };
        if typed.is_empty() {
            return;
        }
        let choice = ModelChoice::read(&typed)
            .filter(|choice| openrouter.read(cx).has_model(choice.as_str()));
        match choice {
            Some(choice) => {
                self.other_model
                    .update(cx, |input, cx| input.set_text(String::new(), cx));
                self.choose_translation_model(choice, cx);
            }
            None => {
                self.other_model_wrong = true;
                self.remeasure(cx);
            }
        }
    }
}

fn spaced(row: Row) -> AnyElement {
    div().py_2().child(row).into_any_element()
}

fn price(cost: f64) -> Option<SharedString> {
    let written = |cost: f64, places: usize| {
        let separator = i18n::language().decimal_separator().to_string();
        format!("{cost:.places$}").replace('.', &separator)
    };
    if !cost.is_finite() {
        return None;
    }
    Some(match cost {
        cost if cost < LEAST_PRICE / 2. => {
            t!(
                "settings-translation-price-least",
                price = written(LEAST_PRICE, 3)
            )
        }
        cost if cost < CENT => t!("settings-translation-price", price = written(cost, 3)),
        cost => t!("settings-translation-price", price = written(cost, 2)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_price_is_told_in_as_few_digits_as_it_needs() {
        let told = |cost| price(cost).map(|told| told.replace(['\u{2068}', '\u{2069}'], ""));
        assert_eq!(told(0.000_12).unwrap(), "Less than $0.001 a song");
        assert_eq!(told(0.000_95).unwrap(), "About $0.001 a song");
        assert_eq!(told(0.029).unwrap(), "About $0.03 a song");
        assert_eq!(told(f64::NAN), None);
    }
}
