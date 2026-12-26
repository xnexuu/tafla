mod language;

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentResource, FluentValue};
use gpui::SharedString;

pub use fluent_bundle::FluentArgs;
pub use language::{AUTO, Language, resolve};

/// A locale bundle that can be shared across threads.
type Bundle = FluentBundle<FluentResource>;

static ACTIVE: AtomicUsize = AtomicUsize::new(0);
/// One bundle per locale, each parsed the first time a lookup needs it. An ordinary run only
/// ever parses the active language and the English fallback.
static BUNDLES: [OnceLock<Bundle>; Language::ALL.len()] =
    [const { OnceLock::new() }; Language::ALL.len()];
/// Keys already reported missing from English, so a key that renders every frame warns once.
/// Keys with an English fallback bypass this lock.
static UNKNOWN: Mutex<BTreeSet<Box<str>>> = Mutex::new(BTreeSet::new());

pub trait Value<'a> {
    fn value(self) -> FluentValue<'a>;
}

macro_rules! values {
    ($($type:ty),* $(,)?) => {
        $(
            impl<'a> Value<'a> for $type {
                fn value(self) -> FluentValue<'a> {
                    FluentValue::from(self)
                }
            }
        )*
    };
}

values![i8, i16, i32, i64, isize, u8, u16, u32, u64, usize, f32, f64];

impl<'a> Value<'a> for String {
    fn value(self) -> FluentValue<'a> {
        text(Cow::Owned(self))
    }
}

impl<'a> Value<'a> for &'a str {
    fn value(self) -> FluentValue<'a> {
        text(Cow::Borrowed(self))
    }
}

impl<'a> Value<'a> for &'a String {
    fn value(self) -> FluentValue<'a> {
        text(Cow::Borrowed(self.as_str()))
    }
}

impl<'a> Value<'a> for &'a SharedString {
    fn value(self) -> FluentValue<'a> {
        text(Cow::Borrowed(self.as_ref()))
    }
}

/// Opens a stretch of text whose direction is its own, whatever stands around it.
const ISOLATE: char = '\u{2068}';
/// Closes the stretch [`ISOLATE`] opened, and every override left open inside it.
const ISOLATE_END: char = '\u{2069}';
const RIGHT_TO_LEFT: char = '\u{200F}';

/// Text filled into a message. Text that steers its own direction, as a name written with a
/// right-to-left override is, is closed off from the sentence around it, which it would turn
/// around as well when it leaves the override open.
fn text(text: Cow<'_, str>) -> FluentValue<'_> {
    let steers = |letter: char| matches!(letter, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}');
    match text.contains(steers) {
        true => FluentValue::String(Cow::Owned(format!("{ISOLATE}{text}{ISOLATE_END}"))),
        false => FluentValue::String(text),
    }
}

#[macro_export]
macro_rules! t {
    ($key:literal) => {
        $crate::lookup($key, ::std::option::Option::None)
    };
    ($key:literal, $($name:ident = $value:expr),+ $(,)?) => {{
        let mut args = $crate::FluentArgs::new();
        $(
            args.set(stringify!($name), $crate::Value::value($value));
        )+
        $crate::lookup($key, ::std::option::Option::Some(&args))
    }};
}

pub fn language() -> Language {
    Language::ALL[ACTIVE.load(Ordering::Relaxed)]
}

pub fn set(language: Language) {
    ACTIVE.store(language as usize, Ordering::Relaxed);
}

pub fn lookup(key: &str, args: Option<&FluentArgs>) -> SharedString {
    let active = language();
    if let Some(text) = format(active, key, args) {
        return text;
    }
    if active != Language::English
        && let Some(text) = format(Language::English, key, args)
    {
        return text;
    }
    warn_unknown(key);
    SharedString::from(key.to_owned())
}

pub fn translate(key: &str) -> SharedString {
    let active = language();
    if let Some(text) = format(active, key, None) {
        return text;
    }
    if active != Language::English
        && let Some(text) = format(Language::English, key, None)
    {
        return text;
    }
    SharedString::from(key.to_owned())
}

/// Logs a key that English lacks the first time it is drawn and stays quiet after.
fn warn_unknown(key: &str) {
    let Ok(mut unknown) = UNKNOWN.lock() else {
        return;
    };
    if unknown.contains(key) {
        return;
    }
    unknown.insert(key.into());
    log::warn!("i18n: {key} is missing from English");
}

fn format(language: Language, key: &str, args: Option<&FluentArgs>) -> Option<SharedString> {
    let bundle = BUNDLES
        .get(language as usize)?
        .get_or_init(|| bundle(language));
    let pattern = bundle.get_message(key)?.value()?;

    let mut errors = Vec::new();
    let text = bundle.format_pattern(pattern, args, &mut errors);
    for error in &errors {
        log::warn!("i18n: cannot format {key}: {error}");
    }
    if language == Language::Persian && starts_left_to_right(&text) {
        return Some(SharedString::from(format!("{RIGHT_TO_LEFT}{text}")));
    }
    // The bundles are never dropped, so a message with nothing to fill in is shared as is.
    Some(match text {
        Cow::Borrowed(text) => SharedString::new_static(text),
        Cow::Owned(text) => SharedString::from(text),
    })
}

fn starts_left_to_right(text: &str) -> bool {
    let mut letters = text.chars().filter(|letter| letter.is_alphabetic());
    letters.next().is_some_and(|first| !right_to_left(first)) && letters.any(right_to_left)
}

fn right_to_left(letter: char) -> bool {
    matches!(
        letter,
        '\u{0590}'..='\u{08FF}' | '\u{FB1D}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFC}'
    )
}

fn bundle(language: Language) -> Bundle {
    let mut bundle = FluentBundle::new_concurrent(vec![language.tag()]);
    bundle.set_use_isolating(false);
    // `PLATFORM()` in a message names the system, `linux`, `macos` or `windows`, for wording
    // that differs between them.
    if let Err(error) = bundle.add_function("PLATFORM", |_, _| std::env::consts::OS.into()) {
        log::error!("i18n: cannot add the PLATFORM function: {error}");
    }

    for (name, source) in language.sources() {
        match FluentResource::try_new((*source).to_owned()) {
            Ok(resource) => {
                if let Err(errors) = bundle.add_resource(resource) {
                    for error in errors {
                        log::error!("i18n: cannot load {}/{name}.ftl: {error}", language.id());
                    }
                }
            }
            Err((resource, errors)) => {
                for error in errors {
                    log::error!("i18n: cannot parse {}/{name}.ftl: {error}", language.id());
                }
                bundle.add_resource_overriding(resource);
            }
        }
    }
    if log::log_enabled!(log::Level::Warn) {
        let untranslated = untranslated(language, &bundle);
        if !untranslated.is_empty() {
            log::warn!(
                "i18n: {} draws {} keys in English",
                language.id(),
                untranslated.len()
            );
            log::debug!(
                "i18n: {} draws these keys in English: {}",
                language.id(),
                untranslated.join(", ")
            );
        }
    }
    bundle
}

/// Finds the keys that fall back to English in this locale.
fn untranslated(language: Language, bundle: &Bundle) -> Vec<&'static str> {
    if language == Language::English {
        return Vec::new();
    }
    ids(Language::English)
        .filter(|key| {
            bundle
                .get_message(key)
                .and_then(|message| message.value())
                .is_none()
        })
        .collect()
}

/// Every message id the FTL files of `language` define.
fn ids(language: Language) -> impl Iterator<Item = &'static str> {
    language
        .sources()
        .iter()
        .flat_map(|&(_, source)| messages(source))
}

/// Finds message ids in Fluent source. Each starts at the beginning of a line with an
/// identifier followed by `=`.
fn messages(source: &'static str) -> impl Iterator<Item = &'static str> {
    source.lines().filter_map(|line| {
        let end = line
            .find(|letter: char| {
                !(letter.is_ascii_alphanumeric() || letter == '-' || letter == '_')
            })
            .unwrap_or(line.len());
        let (id, rest) = line.split_at(end);
        let named = id.starts_with(|letter: char| letter.is_ascii_alphabetic());
        (named && rest.trim_start_matches(' ').starts_with('=')).then_some(id)
    })
}

#[cfg(test)]
fn keys(language: Language) -> Vec<&'static str> {
    let mut keys: Vec<&str> = ids(language).collect();
    keys.sort_unstable();
    keys
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_carries_every_key() {
        let english = keys(Language::English);
        assert!(english.len() > 100);
    }

    #[test]
    fn no_locale_invents_a_key() {
        let english = keys(Language::English);

        for language in Language::ALL {
            let extra: Vec<&str> = keys(language)
                .into_iter()
                .filter(|key| !english.contains(key))
                .collect();

            assert!(extra.is_empty(), "{} has extra {extra:?}", language.id());
        }
    }

    #[test]
    fn a_language_code_is_two_letters() {
        for language in Language::ALL {
            assert_eq!(language.code().len(), 2, "{}", language.id());
        }
        assert_eq!(Language::PortugueseBrazilian.code(), "pt");
    }

    #[test]
    fn every_message_resolves() {
        for language in Language::ALL {
            for key in keys(language) {
                assert!(format(language, key, None).is_some(), "{key} has no value");
            }
        }
    }

    #[test]
    fn a_name_that_overrides_direction_is_closed_off() {
        assert_eq!(t!("likers-one", first = "Ada").as_ref(), "Liked by Ada");
        // the override is never closed, so the rest of the sentence would read backwards
        assert_eq!(
            t!("likers-one", first = "\u{202E}adA").as_ref(),
            "Liked by \u{2068}\u{202E}adA\u{2069}"
        );
    }

    #[test]
    fn a_persian_sentence_reads_from_the_right_whatever_it_begins_with() {
        let mut args = FluentArgs::new();
        args.set("name", "Skyfall".value());
        let queued = format(Language::Persian, "toast-queued-track", Some(&args)).unwrap();
        assert!(queued.starts_with("\u{200F}Skyfall"), "{queued}");

        for key in keys(Language::Persian) {
            let text = format(Language::Persian, key, None).unwrap();
            assert!(
                text.starts_with(RIGHT_TO_LEFT) || !starts_left_to_right(&text),
                "{key} reads from the left"
            );
        }

        let mut args = FluentArgs::new();
        args.set("name", "سلام".value());
        let hint = format(Language::English, "toast-queued-track", Some(&args)).unwrap();
        assert!(!hint.contains(RIGHT_TO_LEFT));
        let address = format(Language::Persian, "login-server-hint", None).unwrap();
        assert!(address.starts_with("https://"), "{address}");
    }

    #[test]
    fn plurals_pick_the_right_category() {
        let cases = [
            (Language::English, ["1 song", "2 songs", "5 songs"]),
            (Language::Russian, ["1 трек", "2 трека", "5 треков"]),
            (Language::Ukrainian, ["1 трек", "2 треки", "5 треків"]),
            (Language::Polish, ["1 utwór", "2 utwory", "5 utworów"]),
            (Language::Czech, ["1 skladba", "2 skladby", "5 skladeb"]),
            (Language::Persian, ["1 آهنگ", "2 آهنگ", "5 آهنگ"]),
        ];

        for (language, expected) in cases {
            for (count, text) in [1, 2, 5].into_iter().zip(expected) {
                let mut args = FluentArgs::new();
                args.set("count", count);
                assert_eq!(format(language, "count-songs", Some(&args)).unwrap(), text);
            }
        }
    }

    #[test]
    fn a_service_name_is_declined_only_where_polish_knows_how() {
        for (language, name, text) in [
            (
                Language::English,
                "SoundCloud",
                "Add SoundCloud likes to the queue",
            ),
            (
                Language::Polish,
                "SoundCloud",
                "Dodaj polubione z SoundClouda do kolejki",
            ),
            (
                Language::Polish,
                "Tidal",
                "Dodaj polubione z Tidal do kolejki",
            ),
        ] {
            let mut args = FluentArgs::new();
            args.set("name", name);
            assert_eq!(
                format(language, "account-side-likes", Some(&args)).unwrap(),
                text
            );
        }
    }

    #[test]
    fn polish_declines_soundcloud_in_every_sentence_about_all_services() {
        let cases = [
            ("account-all-services-note", "names", "z SoundClouda"),
            ("all-services-sign-in", "names", "do SoundClouda"),
            ("all-services-sign-in-first", "names", "do SoundClouda"),
            ("side-waking", "name", "do SoundClouda"),
            ("side-signed-in", "name", "do SoundClouda"),
            ("side-signing-in", "name", "do SoundClouda"),
            ("side-unreachable", "name", "z SoundCloudem"),
            ("side-from", "name", "Z SoundClouda"),
            ("side-likes-reading", "name", "z SoundClouda"),
            ("side-likes-queued", "name", "z SoundClouda"),
            ("side-cut", "name", "z SoundClouda"),
        ];
        for (key, argument, expected) in cases {
            let mut args = FluentArgs::new();
            args.set(argument, "SoundCloud");
            args.set("count", 500);
            let text = format(Language::Polish, key, Some(&args)).unwrap();
            assert!(text.contains(expected), "{key}: {text}");
        }
    }

    #[test]
    fn polish_declines_soundcloud_in_the_texts_of_a_search() {
        let cases = [
            ("search-service-asking", "w SoundCloudzie…"),
            ("search-service-lost", "z SoundCloudem."),
            ("search-service-found", "SoundCloud: 22 wyniki"),
            ("search-plays-from", "Zagra z SoundClouda"),
            ("search-service-checked", "SoundCloud chce"),
            ("side-checked", "SoundCloud chce"),
            ("side-resting", "SoundCloud prosi"),
        ];
        for (key, expected) in cases {
            let mut args = FluentArgs::new();
            args.set("name", "SoundCloud");
            args.set("count", 22);
            let text = format(Language::Polish, key, Some(&args)).unwrap();
            let text = text.replace(['\u{2068}', '\u{2069}'], "");
            assert!(text.contains(expected), "{key}: {text}");
        }
    }

    #[test]
    fn several_services_are_listed_undeclined() {
        let names = "YouTube Music, SoundCloud";
        for (language, key, text) in [
            (
                Language::English,
                "account-all-services-note",
                "Works with: YouTube Music, SoundCloud",
            ),
            (
                Language::Polish,
                "account-all-services-note",
                "Działa z serwisami: YouTube Music, SoundCloud",
            ),
            (
                Language::English,
                "all-services-sign-in",
                "Sign in to one of these as well: YouTube Music, SoundCloud",
            ),
            (
                Language::Polish,
                "all-services-sign-in",
                "Zaloguj się też do jednego z tych serwisów: YouTube Music, SoundCloud",
            ),
        ] {
            let mut args = FluentArgs::new();
            args.set("names", names);
            assert_eq!(format(language, key, Some(&args)).unwrap(), text);
        }
    }

    #[test]
    fn polish_declines_soundcloud_in_every_sentence_about_kept_songs() {
        let cases = [
            ("menu-service-playlists", "Playlisty SoundClouda"),
            ("menu-service-playlists-detail", "z SoundClouda"),
            ("menu-new-service-playlist", "na SoundCloudzie"),
            ("playlist-create-on-service", "na SoundCloudzie"),
            ("kept-unnamed", "z SoundClouda"),
            ("kept-away-signed-out", "do SoundClouda"),
            ("kept-why-switch-off", "Z SoundClouda"),
            ("kept-why-signed-out", "do SoundClouda"),
            ("kept-why-gone", "na SoundCloudzie"),
        ];
        for (key, expected) in cases {
            for count in [1, 2, 5] {
                let mut args = FluentArgs::new();
                args.set("name", "SoundCloud");
                args.set("count", count);
                let text = format(Language::Polish, key, Some(&args)).unwrap();
                assert!(text.contains(expected), "{key}: {text}");
            }
        }
    }

    #[test]
    fn translate_resolves_known_key_or_preserves_literal() {
        assert_eq!(translate("home-quick-picks"), "Quick picks");
        assert_eq!(translate("home-recently-added"), "Recently added");
        assert_eq!(translate("Top 50 - Global"), "Top 50 - Global");
    }
}
