use gpui::{App, SharedString};
use i18n::{Language, t};
use state::{SongLanguage, Sonora, TranslatorTrouble, language_name};

const MEGABYTE: u64 = 1_000_000;

pub(crate) fn toggle_translation(cx: &mut App) {
    let settings = Sonora::global(cx).settings.clone();
    settings.update(cx, |settings, cx| {
        let on = settings.lyrics_translation();
        settings.set_lyrics_translation(!on, cx);
    });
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
}
