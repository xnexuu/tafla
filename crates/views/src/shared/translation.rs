use gpui::prelude::*;
use gpui::{App, SharedString, div};
use i18n::{Language, t};
use state::{
    KeyState, ModelChoice, ModelOffer, OpenRouter, SongLanguage, Sonora, Translator,
    TranslatorTrouble, language_name,
};
use ui::{ActiveTheme as _, Menu, MenuItem, Picker, Text};

const MEGABYTE: u64 = 1_000_000;
const LEAST_PRICE: f64 = 0.001;
const CENT: f64 = 0.01;

pub(crate) fn toggle_translation(cx: &mut App) {
    let settings = Sonora::global(cx).settings.clone();
    settings.update(cx, |settings, cx| {
        let on = settings.lyrics_translation();
        settings.set_lyrics_translation(!on, cx);
    });
}

pub(crate) fn offered_models(openrouter: &OpenRouter) -> Vec<ModelOffer> {
    let mut offers = openrouter.offers();
    let chosen = openrouter.choice();
    if let ModelChoice::Model(id) = chosen
        && !offers.iter().any(|offer| offer.choice == *chosen)
    {
        offers.push(openrouter.offer(id).unwrap_or_else(|| ModelOffer {
            choice: chosen.clone(),
            name: id.clone(),
            cost: f64::NAN,
        }));
    }
    offers
}

pub(crate) fn unlock_translator(cx: &mut App) {
    let translations = Sonora::global(cx).translations.clone();
    if let Some(openrouter) = translations.read(cx).openrouter().cloned() {
        openrouter.update(cx, |openrouter, cx| openrouter.open_menu(cx));
    }
}

pub(crate) fn without_key(cx: &App) -> bool {
    let openrouter = Sonora::global(cx).translations.read(cx).openrouter();
    openrouter.is_none_or(|openrouter| openrouter.read(cx).key() == KeyState::Missing)
}

pub(crate) fn translator_menu(cx: &App) -> Option<Menu> {
    let sonora = Sonora::global(cx);
    let translations = sonora.translations.read(cx);
    let openrouter = translations.openrouter()?.read(cx);
    if !matches!(openrouter.key(), KeyState::Kept(_)) {
        return None;
    }
    let theme = *cx.theme();
    let settings = sonora.settings.read(cx);
    let large = settings.lyrics_translator() == Translator::OpenRouter;
    let on = settings.lyrics_translation();
    let chosen = openrouter.choice().clone();
    let free = ModelOffer {
        choice: ModelChoice::Free,
        name: t!("settings-translation-model-free").to_string(),
        cost: f64::NAN,
    };
    let models = std::iter::once(free).chain(offered_models(openrouter));
    let models = models.map(|offer| {
        let id = SharedString::from(format!("translate-with-{}", offer.choice.as_str()));
        let price = song_price(offer.cost).map(|price| {
            div()
                .text_color(theme.muted_foreground)
                .text_size(theme.text(Text::Small))
                .child(price)
        });
        MenuItem::new(id, SharedString::from(offer.name))
            .selected(on && large && offer.choice == chosen)
            .when_some(price, |item, price| item.detail(price))
            .on_click(move |_, _, cx| translate_with(Some(offer.choice.clone()), cx))
    });
    let menu = Menu::new("translator-menu")
        .name(t!("settings-translator"))
        .w(Picker::WIDE)
        .item(
            MenuItem::new("translate-here", t!("settings-translator-computer"))
                .selected(on && !large)
                .on_click(|_, _, cx| translate_with(None, cx)),
        )
        .items(models);
    if !translations.can_repeat() {
        return Some(menu);
    }
    Some(
        menu.item(MenuItem::separator("translate-again-above"))
            .item(
                MenuItem::new("translate-again", t!("lyrics-translate-again"))
                    .icon("icons/refresh-cw.svg")
                    .on_click(|_, _, cx| {
                        let translations = Sonora::global(cx).translations.clone();
                        translations.update(cx, |all, cx| all.repeat(cx));
                    }),
            ),
    )
}

fn translate_with(model: Option<ModelChoice>, cx: &mut App) {
    let sonora = Sonora::global(cx);
    let (settings, translations) = (sonora.settings.clone(), sonora.translations.clone());
    let openrouter = translations.read(cx).openrouter().cloned();
    let translator = match model {
        Some(_) => Translator::OpenRouter,
        None => Translator::Computer,
    };
    settings.update(cx, |settings, cx| {
        settings.set_lyrics_translator(translator, cx);
        settings.set_lyrics_translation(true, cx);
    });
    if let (Some(model), Some(openrouter)) = (model, openrouter) {
        openrouter.update(cx, |openrouter, cx| openrouter.choose(model, cx));
    }
}

pub(crate) fn song_price(cost: f64) -> Option<SharedString> {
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

pub(crate) fn megabytes(bytes: u64) -> u64 {
    bytes.div_ceil(MEGABYTE)
}

pub(crate) fn spoken_language(language: SongLanguage) -> String {
    let name = language_name(language);
    match i18n::language() {
        Language::English | Language::German | Language::Indonesian | Language::Turkish => {
            name.to_string()
        }
        _ => lowered(&name),
    }
}

pub(crate) fn trouble_text(trouble: TranslatorTrouble) -> SharedString {
    match trouble {
        TranslatorTrouble::WrongKey => t!("lyrics-large-wrong-key"),
        TranslatorTrouble::NoCredits => t!("lyrics-large-no-credits"),
        TranslatorTrouble::Limit => t!("lyrics-large-limit"),
        TranslatorTrouble::Busy => t!("lyrics-large-busy"),
        TranslatorTrouble::Slow => t!("lyrics-large-slow"),
        TranslatorTrouble::Offline => t!("lyrics-large-offline"),
        TranslatorTrouble::Refused => t!("lyrics-large-refused"),
        TranslatorTrouble::Privacy => t!("lyrics-large-privacy"),
        TranslatorTrouble::Muddled => t!("lyrics-large-muddled"),
        TranslatorTrouble::Gone => t!("lyrics-large-gone"),
    }
}

fn lowered(name: &str) -> String {
    let mut letters = name.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_lowercase().chain(letters).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_inside_a_sentence_starts_small() {
        assert_eq!(lowered("Łaciński (stary)"), "łaciński (stary)");
        assert_eq!(lowered("英語"), "英語");
        assert_eq!(lowered(""), "");
    }

    #[test]
    fn a_size_is_never_told_as_nothing() {
        assert_eq!([0, 1, 23_000_001].map(megabytes), [0, 1, 24]);
    }

    #[test]
    fn a_price_is_told_in_as_few_digits_as_it_needs() {
        let told = |cost| song_price(cost).map(|told| told.replace(['\u{2068}', '\u{2069}'], ""));
        assert_eq!(told(0.000_12).unwrap(), "Less than $0.001 a song");
        assert_eq!(told(0.000_95).unwrap(), "About $0.001 a song");
        assert_eq!(told(0.029).unwrap(), "About $0.03 a song");
        assert_eq!(told(f64::NAN), None);
    }
}
