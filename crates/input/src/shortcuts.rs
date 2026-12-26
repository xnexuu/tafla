//! The shortcuts a user can bind to keys of their own under Settings, Keybinds. Each one names
//! an action, the keys it has out of the box and where it listens. The user's choices are kept
//! as a map from shortcut id to keystrokes, which [`bindings`] turns into key bindings.

use std::{collections::BTreeMap, rc::Rc};

use gpui::{
    Action, App, Global, KeyBinding, KeyBindingContextPredicate, Keystroke, OperatingSystem,
};
use ui::{FORM_CONTEXT, INPUT_CONTEXT, MENU_CONTEXT, TABLE_CONTEXT};

use crate::{
    CycleRepeat, DecreaseFontSize, HOLD_CONTEXT, IncreaseFontSize, NavigateBack, NavigateForward,
    OpenAlbums, OpenArtists, OpenFilter, OpenHistory, OpenHome, OpenPlaylists, OpenRadio,
    OpenSearch, OpenSettings, OpenSongs, POWERBAR_CONTEXT, Refresh, ResetFontSize, SEARCH_CONTEXT,
    SeekBack, SeekForward, SongNext, SongPrevious, ToggleFullscreen, ToggleLyrics, TogglePlayback,
    TogglePowerbar, ToggleQueue, ToggleShuffle, ToggleSidebar, ToggleWindowFullscreen, VolumeDown,
    VolumeUp, WORKSPACE_CONTEXT,
};

/// The modifiers that make a keystroke a command rather than typing. A key pressed without any
/// of them would type into a field, so it only works away from text.
const COMMAND_MODIFIERS: [&str; 6] = ["ctrl", "alt", "cmd", "super", "win", "fn"];

/// The system keystrokes are spelled for, which decides whether `secondary-` means ⌘ or Ctrl.
const HOST: OperatingSystem = if cfg!(target_os = "macos") {
    OperatingSystem::Mac
} else if cfg!(target_os = "windows") {
    OperatingSystem::Windows
} else if cfg!(target_os = "freebsd") {
    OperatingSystem::FreeBsd
} else {
    OperatingSystem::Linux
};

/// Builds the binding of one keystroke to a shortcut's action in a context, or `None` when the
/// keystroke does not parse.
type Bind = fn(&str, Option<&str>, &App) -> Option<KeyBinding>;

/// The group a shortcut is listed under in settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Playback,
    Navigation,
    View,
    System,
}

impl Section {
    pub const ALL: [Self; 4] = [Self::Playback, Self::Navigation, Self::View, Self::System];

    /// The Fluent key of the group's heading.
    pub fn key(self) -> &'static str {
        match self {
            Self::Playback => "keybinds-group-playback",
            Self::Navigation => "keybinds-group-navigation",
            Self::View => "keybinds-group-view",
            Self::System => "keybinds-group-system",
        }
    }

    /// The icon before the group's heading.
    pub fn icon(self) -> &'static str {
        match self {
            Self::Playback => "icons/play.svg",
            Self::Navigation => "icons/arrow-right-left.svg",
            Self::View => "icons/monitor.svg",
            Self::System => "icons/keyboard.svg",
        }
    }
}

/// Where a shortcut's keys are heard.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    /// Anywhere in the app, while typing in a field too.
    Anywhere,
    /// Anywhere in the workspace except a text field, for keys a field would take as typing.
    AwayFromText,
    /// Only where no text field, list, menu, form, search or powerbar has the keys, so the page
    /// keeps its own use of arrow keys. Keys a list takes for moving through rows stay with it.
    Browsing,
    #[cfg_attr(not(windows), allow(dead_code))]
    System,
}

pub const SUMMON: &str = "summon-powerbar";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SystemKey {
    #[default]
    Off,
    Heard,
    Taken,
    Refused,
}

impl Global for SystemKey {}

impl SystemKey {
    pub fn get(cx: &App) -> Self {
        cx.try_global::<Self>().copied().unwrap_or_default()
    }
}

/// One action the user can bind to keys of their own.
pub struct Shortcut {
    /// The id the user's choice is saved under in `settings.toml`.
    pub id: &'static str,
    /// The Fluent key of what the shortcut does.
    pub key: &'static str,
    pub section: Section,
    scope: Scope,
    bind: Bind,
    /// The keys it has out of the box on every platform.
    defaults: &'static [&'static str],
    /// The keys it has out of the box on macOS only, after `defaults`.
    mac: &'static [&'static str],
}

impl Shortcut {
    /// The keys the shortcut has out of the box on this platform.
    pub fn defaults(&self) -> Vec<&'static str> {
        let mut keys = self.defaults.to_vec();
        if cfg!(target_os = "macos") {
            keys.extend(self.mac);
        }
        keys
    }

    /// The keys the shortcut answers to now: the user's own when they chose any, otherwise its
    /// defaults less any the user gave to another shortcut, so a shortcut added later never
    /// takes their key. Settings shows these, so it never lists a key that does something else.
    pub fn keys(&self, overrides: &BTreeMap<String, Vec<String>>) -> Vec<String> {
        if let Some(keys) = overrides.get(self.id) {
            return keys.clone();
        }
        let claimed = |key: &str| overrides.values().flatten().any(|own| same(own, key));
        self.defaults()
            .into_iter()
            .filter(|key| !claimed(key))
            .map(str::to_owned)
            .collect()
    }

    pub fn system(&self) -> bool {
        self.scope == Scope::System
    }

    pub fn accepts(&self, keystroke: &str) -> bool {
        !self.system() || !(plain(keystroke) || types(keystroke))
    }

    /// Whether the user changed the shortcut's keys from its defaults.
    pub fn changed(&self, overrides: &BTreeMap<String, Vec<String>>) -> bool {
        overrides.contains_key(self.id)
    }

    /// The context `keystroke` is bound in. A key with no command modifier only works away from
    /// text whatever the shortcut's scope, so binding a letter never stops it from typing.
    fn context(&self, keystroke: &str) -> Option<String> {
        match (self.scope, plain(keystroke)) {
            (Scope::Anywhere, false) => None,
            (Scope::Browsing, _) => Some(browsing_context()),
            _ => Some(format!("{WORKSPACE_CONTEXT} && !{INPUT_CONTEXT}")),
        }
    }
}

const SHORTCUTS: &[Shortcut] = &[
    Shortcut {
        id: "toggle-playback",
        key: "keybind-toggle-playback",
        section: Section::Playback,
        scope: Scope::AwayFromText,
        bind: bind::<TogglePlayback>,
        defaults: &["space"],
        mac: &[],
    },
    Shortcut {
        id: "song-previous",
        key: "keybind-song-previous",
        section: Section::Playback,
        scope: Scope::AwayFromText,
        bind: bind::<SongPrevious>,
        defaults: &["ctrl-left"],
        mac: &["cmd-left"],
    },
    Shortcut {
        id: "song-next",
        key: "keybind-song-next",
        section: Section::Playback,
        scope: Scope::AwayFromText,
        bind: bind::<SongNext>,
        defaults: &["ctrl-right"],
        mac: &["cmd-right"],
    },
    Shortcut {
        id: "volume-up",
        key: "keybind-volume-up",
        section: Section::Playback,
        scope: Scope::Browsing,
        bind: bind::<VolumeUp>,
        defaults: &["up"],
        mac: &[],
    },
    Shortcut {
        id: "volume-down",
        key: "keybind-volume-down",
        section: Section::Playback,
        scope: Scope::Browsing,
        bind: bind::<VolumeDown>,
        defaults: &["down"],
        mac: &[],
    },
    Shortcut {
        id: "seek-back",
        key: "keybind-seek-back",
        section: Section::Playback,
        scope: Scope::Browsing,
        bind: bind::<SeekBack>,
        defaults: &["left"],
        mac: &[],
    },
    Shortcut {
        id: "seek-forward",
        key: "keybind-seek-forward",
        section: Section::Playback,
        scope: Scope::Browsing,
        bind: bind::<SeekForward>,
        defaults: &["right"],
        mac: &[],
    },
    Shortcut {
        id: "toggle-shuffle",
        key: "keybind-toggle-shuffle",
        section: Section::Playback,
        scope: Scope::Anywhere,
        bind: bind::<ToggleShuffle>,
        defaults: &[],
        mac: &[],
    },
    Shortcut {
        id: "toggle-repeat",
        key: "keybind-toggle-repeat",
        section: Section::Playback,
        scope: Scope::Anywhere,
        bind: bind::<CycleRepeat>,
        defaults: &[],
        mac: &[],
    },
    Shortcut {
        id: "navigate-back",
        key: "keybind-navigate-back",
        section: Section::Navigation,
        scope: Scope::Anywhere,
        bind: bind::<NavigateBack>,
        defaults: &["alt-left", "back"],
        mac: &["cmd-["],
    },
    Shortcut {
        id: "navigate-forward",
        key: "keybind-navigate-forward",
        section: Section::Navigation,
        scope: Scope::Anywhere,
        bind: bind::<NavigateForward>,
        defaults: &["alt-right", "forward"],
        mac: &["cmd-]"],
    },
    Shortcut {
        id: "open-home",
        key: "keybind-open-home",
        section: Section::Navigation,
        scope: Scope::Anywhere,
        bind: bind::<OpenHome>,
        defaults: &["ctrl-`"],
        mac: &[],
    },
    Shortcut {
        id: "open-search",
        key: "keybind-open-search",
        section: Section::Navigation,
        scope: Scope::Anywhere,
        bind: bind::<OpenSearch>,
        defaults: &["cmd-shift-f", "ctrl-shift-f"],
        mac: &[],
    },
    Shortcut {
        id: "open-history",
        key: "keybind-open-history",
        section: Section::Navigation,
        scope: Scope::Anywhere,
        bind: bind::<OpenHistory>,
        defaults: &["ctrl-h"],
        mac: &[],
    },
    Shortcut {
        id: "open-songs",
        key: "keybind-open-songs",
        section: Section::Navigation,
        scope: Scope::Anywhere,
        bind: bind::<OpenSongs>,
        defaults: &["cmd-1", "ctrl-1"],
        mac: &[],
    },
    Shortcut {
        id: "open-albums",
        key: "keybind-open-albums",
        section: Section::Navigation,
        scope: Scope::Anywhere,
        bind: bind::<OpenAlbums>,
        defaults: &["cmd-2", "ctrl-2"],
        mac: &[],
    },
    Shortcut {
        id: "open-artists",
        key: "keybind-open-artists",
        section: Section::Navigation,
        scope: Scope::Anywhere,
        bind: bind::<OpenArtists>,
        defaults: &["cmd-3", "ctrl-3"],
        mac: &[],
    },
    Shortcut {
        id: "open-playlists",
        key: "keybind-open-playlists",
        section: Section::Navigation,
        scope: Scope::Anywhere,
        bind: bind::<OpenPlaylists>,
        defaults: &["cmd-4", "ctrl-4"],
        mac: &[],
    },
    Shortcut {
        id: "open-radio",
        key: "keybind-open-radio",
        section: Section::Navigation,
        scope: Scope::Anywhere,
        bind: bind::<OpenRadio>,
        defaults: &["cmd-5", "ctrl-5"],
        mac: &[],
    },
    Shortcut {
        id: "toggle-powerbar",
        key: "keybind-toggle-powerbar",
        section: Section::Navigation,
        scope: Scope::Anywhere,
        bind: bind::<TogglePowerbar>,
        defaults: &["cmd-k", "ctrl-k"],
        mac: &[],
    },
    Shortcut {
        id: "open-filter",
        key: "keybind-open-filter",
        section: Section::Navigation,
        scope: Scope::Anywhere,
        bind: bind::<OpenFilter>,
        defaults: &["/", "cmd-f", "ctrl-f"],
        mac: &[],
    },
    Shortcut {
        id: "open-settings",
        key: "keybind-open-settings",
        section: Section::Navigation,
        scope: Scope::Anywhere,
        bind: bind::<OpenSettings>,
        defaults: &["ctrl-,", "cmd-,"],
        mac: &[],
    },
    Shortcut {
        id: "refresh",
        key: "keybind-refresh",
        section: Section::Navigation,
        scope: Scope::Anywhere,
        bind: bind::<Refresh>,
        defaults: &["cmd-r", "ctrl-r"],
        mac: &[],
    },
    Shortcut {
        id: "toggle-fullscreen",
        key: "keybind-toggle-fullscreen",
        section: Section::View,
        scope: Scope::AwayFromText,
        bind: bind::<ToggleFullscreen>,
        defaults: &["f"],
        mac: &[],
    },
    Shortcut {
        id: "toggle-queue",
        key: "keybind-toggle-queue",
        section: Section::View,
        scope: Scope::Anywhere,
        bind: bind::<ToggleQueue>,
        defaults: &["q"],
        mac: &[],
    },
    Shortcut {
        id: "toggle-lyrics",
        key: "keybind-toggle-lyrics",
        section: Section::View,
        scope: Scope::Anywhere,
        bind: bind::<ToggleLyrics>,
        defaults: &["l"],
        mac: &[],
    },
    Shortcut {
        id: "toggle-sidebar",
        key: "keybind-toggle-sidebar",
        section: Section::View,
        scope: Scope::Anywhere,
        bind: bind::<ToggleSidebar>,
        defaults: &["cmd-b", "ctrl-b"],
        mac: &[],
    },
    Shortcut {
        id: "toggle-window-fullscreen",
        key: "keybind-toggle-window-fullscreen",
        section: Section::View,
        scope: Scope::Anywhere,
        bind: bind::<ToggleWindowFullscreen>,
        defaults: &["f11"],
        mac: &["ctrl-cmd-f"],
    },
    Shortcut {
        id: "increase-font-size",
        key: "keybind-increase-font-size",
        section: Section::View,
        scope: Scope::Anywhere,
        bind: bind::<IncreaseFontSize>,
        defaults: &["cmd-=", "ctrl-=", "cmd-+", "ctrl-+"],
        mac: &[],
    },
    Shortcut {
        id: "decrease-font-size",
        key: "keybind-decrease-font-size",
        section: Section::View,
        scope: Scope::Anywhere,
        bind: bind::<DecreaseFontSize>,
        defaults: &["cmd--", "ctrl--"],
        mac: &[],
    },
    Shortcut {
        id: "reset-font-size",
        key: "keybind-reset-font-size",
        section: Section::View,
        scope: Scope::Anywhere,
        bind: bind::<ResetFontSize>,
        defaults: &["cmd-0", "ctrl-0"],
        mac: &[],
    },
    #[cfg(windows)]
    Shortcut {
        id: SUMMON,
        key: "keybind-summon-powerbar",
        section: Section::System,
        scope: Scope::System,
        bind: bind::<TogglePowerbar>,
        defaults: &[],
        mac: &[],
    },
];

/// Every shortcut, in the order settings lists them.
pub fn shortcuts() -> impl Iterator<Item = &'static Shortcut> {
    SHORTCUTS.iter()
}

/// The shortcut saved under `id`.
pub fn shortcut(id: &str) -> Option<&'static Shortcut> {
    shortcuts().find(|shortcut| shortcut.id == id)
}

/// The keystroke to show for the shortcut `id`: the first of the user's keys, or the default
/// this platform's users know best, which on macOS is the one with ⌘ and elsewhere the one
/// without the Super key, leaving out any the user gave to another shortcut. `None` when the
/// shortcut has no key.
pub fn shown(id: &str, overrides: &BTreeMap<String, Vec<String>>) -> Option<String> {
    let shortcut = shortcut(id)?;
    let keys = shortcut.keys(overrides);
    if shortcut.changed(overrides) {
        return keys.into_iter().next();
    }
    let mac = cfg!(target_os = "macos");
    keys.iter()
        .find(|key| key.split('-').any(|part| part == "cmd") == mac)
        .or_else(|| keys.first())
        .cloned()
}

/// The bindings of every shortcut, each to the keys it is bound to now. A saved key that does
/// not parse, from a hand edit of `settings.toml`, is skipped.
pub(crate) fn bindings(overrides: &BTreeMap<String, Vec<String>>, cx: &App) -> Vec<KeyBinding> {
    shortcuts()
        .filter(|shortcut| !shortcut.system())
        .flat_map(|shortcut| {
            shortcut
                .keys(overrides)
                .into_iter()
                .filter(|key| parse(key).is_some())
                .filter_map(|key| (shortcut.bind)(&key, shortcut.context(&key).as_deref(), cx))
        })
        .collect()
}

/// The keystroke a key press spells, in the form bindings and settings store, or `None` for a
/// press of a modifier on its own.
pub fn keystroke_of(keystroke: &Keystroke) -> Option<String> {
    let modifier = matches!(
        keystroke.key.as_str(),
        "shift" | "control" | "ctrl" | "alt" | "platform" | "cmd" | "super" | "win" | "function"
    );
    (!modifier && !keystroke.key.is_empty()).then(|| keystroke.unparse(HOST))
}

/// Gives the shortcut `id` the key `keystroke` alone, and takes that key from every other
/// shortcut that had it, so one key never does two things. Returns the shortcuts it was taken
/// from. A shortcut whose keys come back to its defaults drops out of `overrides`.
pub fn assign(
    overrides: &mut BTreeMap<String, Vec<String>>,
    id: &str,
    keystroke: &str,
) -> Vec<&'static Shortcut> {
    let taken = take(overrides, id, &[keystroke]);
    overrides.insert(id.to_owned(), vec![keystroke.to_owned()]);
    settle(overrides);
    taken
}

/// Sets the shortcut `id` back to its defaults, taking them from any other shortcut the user
/// gave one of them to since. Returns the shortcuts they were taken from.
pub fn reset(overrides: &mut BTreeMap<String, Vec<String>>, id: &str) -> Vec<&'static Shortcut> {
    let defaults = shortcut(id).map(Shortcut::defaults).unwrap_or_default();
    let taken = take(overrides, id, &defaults);
    overrides.remove(id);
    settle(overrides);
    taken
}

/// Takes every one of `keystrokes` from each shortcut but `id` that answers to it, and returns
/// those shortcuts. Each shortcut's keys are read as they were before the call, so a key taken
/// from one shortcut never shows up among the defaults of a later one.
fn take(
    overrides: &mut BTreeMap<String, Vec<String>>,
    id: &str,
    keystrokes: &[&str],
) -> Vec<&'static Shortcut> {
    let wanted = |key: &String| keystrokes.iter().any(|keystroke| same(key, keystroke));
    let before = overrides.clone();
    let mut taken = Vec::new();
    for other in shortcuts().filter(|other| other.id != id) {
        let keys = other.keys(&before);
        if keys.iter().any(wanted) {
            let left = keys.into_iter().filter(|key| !wanted(key)).collect();
            overrides.insert(other.id.to_owned(), left);
            taken.push(other);
        }
    }
    taken
}

/// Takes every key from the shortcut `id`, so it does nothing until bound again.
pub fn clear(overrides: &mut BTreeMap<String, Vec<String>>, id: &str) {
    overrides.insert(id.to_owned(), Vec::new());
    settle(overrides);
}

/// Drops every choice that matches its shortcut's defaults again, and any for a shortcut that
/// no longer exists.
fn settle(overrides: &mut BTreeMap<String, Vec<String>>) {
    overrides.retain(|id, keys| {
        let Some(shortcut) = shortcut(id) else {
            return false;
        };
        let defaults = shortcut.defaults();
        let matches = keys.len() == defaults.len()
            && keys
                .iter()
                .all(|key| defaults.iter().any(|default| same(key, default)));
        !matches
    });
}

/// Whether two spelled keystrokes press the same keys, so `secondary-q` and `ctrl-q` match off
/// macOS.
fn same(left: &str, right: &str) -> bool {
    match (parse(left), parse(right)) {
        (Some(left), Some(right)) => left.modifiers == right.modifiers && left.key == right.key,
        _ => left == right,
    }
}

pub fn types(keystroke: &str) -> bool {
    let holds = |name: &str| keystroke.split('-').any(|part| part == name);
    let key = keystroke.rsplit('-').next().unwrap_or_default();
    holds("ctrl") && holds("alt") && !holds("win") && key.chars().count() <= 1
}

fn plain(keystroke: &str) -> bool {
    !keystroke
        .split('-')
        .any(|part| COMMAND_MODIFIERS.contains(&part))
}

/// The keystroke `key` spells, or `None` when it is not one. A chord of several keystrokes is
/// not a shortcut settings can record, so it is refused too.
fn parse(key: &str) -> Option<Keystroke> {
    match key.contains(' ') {
        true => None,
        false => Keystroke::parse_with_os(key, HOST).ok(),
    }
}

/// Binds `keystroke` to a fresh `A` in `context`, or `None` when the keystroke does not parse.
fn bind<A: Action + Default>(
    keystroke: &str,
    context: Option<&str>,
    cx: &App,
) -> Option<KeyBinding> {
    let predicate = context.map(|context| {
        Rc::new(KeyBindingContextPredicate::parse(context).expect("a valid shortcut context"))
    });
    KeyBinding::load(
        keystroke,
        Box::new(A::default()),
        predicate,
        false,
        None,
        cx,
    )
    .ok()
}

/// The context of a [`Scope::Browsing`] shortcut: the workspace with no text field, list, menu,
/// form, search or powerbar in the focus path.
fn browsing_context() -> String {
    format!(
        "{WORKSPACE_CONTEXT} && !{INPUT_CONTEXT} && !{MENU_CONTEXT} && !{FORM_CONTEXT} && !{TABLE_CONTEXT} && !{SEARCH_CONTEXT} && !{POWERBAR_CONTEXT} && !{HOLD_CONTEXT}"
    )
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use gpui::{KeyContext, TestAppContext};

    use super::*;

    /// The binding the default keymap gives action `A`.
    fn binding_of<A: Action>(cx: &App) -> KeyBinding {
        crate::bindings(&BTreeMap::new(), cx)
            .into_iter()
            .find(|binding| binding.action().as_any().is::<A>())
            .expect("the action has a default binding")
    }

    /// A context stack with one entry per name, as the focus path of a window gives it.
    fn stack(names: &[&str]) -> Vec<KeyContext> {
        names
            .iter()
            .map(|name| KeyContext::parse(name).expect("a valid context name"))
            .collect()
    }

    #[test]
    fn arrow_keys_default_to_volume_and_seek() {
        assert_eq!(
            shortcut("volume-up").map(Shortcut::defaults),
            Some(vec!["up"])
        );
        assert_eq!(
            shortcut("volume-down").map(Shortcut::defaults),
            Some(vec!["down"])
        );
        assert_eq!(
            shortcut("seek-back").map(Shortcut::defaults),
            Some(vec!["left"])
        );
        assert_eq!(
            shortcut("seek-forward").map(Shortcut::defaults),
            Some(vec!["right"])
        );
    }

    #[test]
    fn changing_songs_shows_a_key_macos_leaves_to_apps() {
        let shown = |id| crate::shown(id, &BTreeMap::new());
        let (previous, next) = match cfg!(target_os = "macos") {
            true => ("cmd-left", "cmd-right"),
            false => ("ctrl-left", "ctrl-right"),
        };
        assert_eq!(shown("song-previous").as_deref(), Some(previous));
        assert_eq!(shown("song-next").as_deref(), Some(next));
    }

    #[test]
    fn no_default_key_belongs_to_two_shortcuts() {
        let all: Vec<_> = shortcuts()
            .flat_map(|shortcut| {
                shortcut
                    .defaults()
                    .into_iter()
                    .map(move |key| (shortcut.id, key))
            })
            .collect();
        for (index, (id, key)) in all.iter().enumerate() {
            for (other, other_key) in &all[index + 1..] {
                assert!(
                    !same(key, other_key),
                    "{key} is a default of both {id} and {other}"
                );
            }
        }
    }

    #[test]
    fn arrow_shortcuts_are_listed_under_playback() {
        for id in ["volume-up", "volume-down", "seek-back", "seek-forward"] {
            assert_eq!(
                shortcut(id).map(|shortcut| shortcut.section),
                Some(Section::Playback)
            );
        }
    }

    #[gpui::test]
    fn the_page_filter_opens_with_ctrl_f_and_not_the_search_page(cx: &mut TestAppContext) {
        let pressed = Keystroke::parse_with_os("ctrl-f", HOST).expect("a valid keystroke");
        let actions = cx.update(|cx| {
            super::bindings(&BTreeMap::new(), cx)
                .into_iter()
                .filter(|binding| {
                    binding.match_keystrokes(std::slice::from_ref(&pressed)) == Some(false)
                })
                .map(|binding| binding.action().name())
                .collect::<Vec<_>>()
        });
        assert_eq!(actions, [OpenFilter.name()]);
        assert_eq!(
            crate::shown("open-filter", &BTreeMap::new()).as_deref(),
            Some(match cfg!(target_os = "macos") {
                true => "cmd-f",
                false => "/",
            })
        );
    }

    #[gpui::test]
    fn the_sidebar_toggles_while_a_text_field_has_focus(cx: &mut TestAppContext) {
        let binding = cx.update(|cx| binding_of::<ToggleSidebar>(cx));
        assert!(binding.predicate().is_none());
    }

    #[gpui::test]
    fn a_new_default_leaves_a_key_the_user_gave_another_shortcut(cx: &mut TestAppContext) {
        let overrides = BTreeMap::from([(
            "toggle-powerbar".to_owned(),
            vec!["cmd-b".to_owned(), "ctrl-b".to_owned()],
        )]);
        let sidebar = cx.update(|cx| {
            crate::bindings(&overrides, cx)
                .into_iter()
                .filter(|binding| binding.action().as_any().is::<ToggleSidebar>())
                .count()
        });
        assert_eq!(sidebar, 0);
    }

    #[test]
    fn settings_shows_no_key_the_user_gave_another_shortcut() {
        let overrides = BTreeMap::from([(
            "toggle-powerbar".to_owned(),
            vec!["cmd-b".to_owned(), "ctrl-b".to_owned()],
        )]);
        assert_eq!(crate::shown("toggle-sidebar", &overrides), None);
        assert!(crate::shown("toggle-sidebar", &BTreeMap::new()).is_some());
    }

    #[test]
    fn taking_a_default_never_hands_over_a_key_the_user_gave_another_shortcut() {
        let mut overrides =
            BTreeMap::from([("toggle-powerbar".to_owned(), vec!["ctrl-b".to_owned()])]);
        crate::assign(&mut overrides, "refresh", "cmd-b");
        let sidebar = overrides.get("toggle-sidebar").cloned().unwrap_or_default();
        assert!(!sidebar.iter().any(|key| key == "ctrl-b"));
        assert_eq!(crate::shown("toggle-sidebar", &overrides), None);
    }

    #[cfg(windows)]
    #[gpui::test]
    fn a_key_the_system_listens_for_is_never_bound_in_the_app(cx: &mut TestAppContext) {
        let summon = shortcut(SUMMON).expect("Windows has the shortcut");
        assert!(summon.defaults().is_empty(), "it is off out of the box");
        assert!(!summon.accepts("k") && !summon.accepts("shift-k"));
        assert!(summon.accepts("ctrl-shift-k"));
        assert!(!summon.accepts("ctrl-alt-l") && !summon.accepts("ctrl-alt-shift-l"));
        assert!(summon.accepts("ctrl-alt-f9") && summon.accepts("alt-l"));

        let mut overrides = BTreeMap::new();
        assign(&mut overrides, SUMMON, "ctrl-shift-k");
        assert_eq!(shown(SUMMON, &overrides).as_deref(), Some("ctrl-shift-k"));
        let count = |overrides: &BTreeMap<String, Vec<String>>, cx: &App| {
            crate::bindings(overrides, cx)
                .iter()
                .filter(|binding| binding.action().as_any().is::<TogglePowerbar>())
                .count()
        };
        cx.update(|cx| assert_eq!(count(&overrides, cx), count(&BTreeMap::new(), cx)));
    }

    #[gpui::test]
    fn arrow_keys_do_nothing_while_a_text_field_has_focus(cx: &mut TestAppContext) {
        let predicates = cx.update(|cx| {
            [
                binding_of::<VolumeUp>(cx),
                binding_of::<VolumeDown>(cx),
                binding_of::<SeekBack>(cx),
                binding_of::<SeekForward>(cx),
            ]
        });
        for binding in &predicates {
            let predicate = binding.predicate().expect("bound in a context");
            assert!(!predicate.eval(&stack(&["Workspace", INPUT_CONTEXT])));
            assert!(!predicate.eval(&stack(&["Workspace", "Page", INPUT_CONTEXT])));
        }
    }

    #[gpui::test]
    fn arrow_keys_work_on_the_bare_workspace(cx: &mut TestAppContext) {
        let predicates = cx.update(|cx| {
            [
                binding_of::<VolumeUp>(cx),
                binding_of::<VolumeDown>(cx),
                binding_of::<SeekBack>(cx),
                binding_of::<SeekForward>(cx),
            ]
        });
        for binding in &predicates {
            let predicate = binding.predicate().expect("bound in a context");
            assert!(predicate.eval(&stack(&["Workspace"])));
        }
    }

    #[gpui::test]
    fn arrow_keys_yield_to_lists_menus_forms_search_and_the_powerbar(cx: &mut TestAppContext) {
        let predicates = cx.update(|cx| {
            [
                binding_of::<VolumeUp>(cx),
                binding_of::<VolumeDown>(cx),
                binding_of::<SeekBack>(cx),
                binding_of::<SeekForward>(cx),
            ]
        });
        let owners = [
            TABLE_CONTEXT,
            MENU_CONTEXT,
            FORM_CONTEXT,
            SEARCH_CONTEXT,
            POWERBAR_CONTEXT,
            HOLD_CONTEXT,
        ];
        for binding in &predicates {
            let predicate = binding.predicate().expect("bound in a context");
            for owner in owners {
                assert!(!predicate.eval(&stack(&["Workspace", owner])));
            }
        }
    }
}
