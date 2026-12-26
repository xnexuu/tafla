mod link;
mod navigation;

pub use link::Link;
pub use navigation::{Navigation, NavigationEvent};

use gpui::{App, AppContext as _, Entity, Global, SharedString};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryTab {
    Songs,
    Albums,
    Playlists,
    Artists,
}

impl LibraryTab {
    /// The glyph of what the tab lists, the same one a pin of that kind falls back to.
    pub const fn icon(self) -> &'static str {
        match self {
            Self::Songs => ui::PinKind::Song.icon(),
            Self::Albums => ui::PinKind::Album.icon(),
            Self::Playlists => ui::PinKind::Playlist.icon(),
            Self::Artists => ui::PinKind::Artist.icon(),
        }
    }
}

/// A row the sidebar can hide from Settings. The four library pages are rows of their own,
/// each opening its page of the merged streaming and local library. History and Settings always
/// sit in the account menu, so their rows are optional and stay out of the sidebar until asked for.
/// Radio follows the library rows, but only while there is a station to play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavEntry {
    Home,
    /// The provider's page of what its editors picked as new, labelled Editors' Picks and shown
    /// only where the provider has one.
    New,
    Search,
    Songs,
    Albums,
    Artists,
    Playlists,
    Radio,
    History,
    Statistics,
    Releases,
    Settings,
    Pins,
}

impl NavEntry {
    pub const ALL: [Self; 13] = [
        Self::Home,
        Self::Search,
        Self::New,
        Self::Releases,
        Self::History,
        Self::Statistics,
        Self::Settings,
        Self::Songs,
        Self::Albums,
        Self::Artists,
        Self::Playlists,
        Self::Radio,
        Self::Pins,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::New => "new",
            Self::Search => "search",
            Self::Songs => "songs",
            Self::Albums => "albums",
            Self::Artists => "artists",
            Self::Playlists => "playlists",
            Self::Radio => "radio",
            Self::History => "history",
            Self::Statistics => "statistics",
            Self::Releases => "releases",
            Self::Settings => "settings",
            Self::Pins => "sidebar-pins",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Home => "nav-home",
            Self::New => "nav-new",
            Self::Search => "nav-search",
            Self::Songs => "nav-songs",
            Self::Albums => "nav-albums",
            Self::Artists => "nav-artists",
            Self::Playlists => "nav-playlists",
            Self::Radio => "nav-radio",
            Self::History => "nav-history",
            Self::Statistics => "nav-statistics",
            Self::Releases => "nav-releases",
            Self::Settings => "nav-settings",
            Self::Pins => "nav-pinned",
        }
    }

    /// Whether the row stays out of the sidebar until the listener adds it, rather than showing
    /// until hidden.
    pub fn optional(self) -> bool {
        matches!(self, Self::Settings)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Home,
    Search,
    History,
    Songs,
    Albums,
    Playlists,
    Artists,
}

impl Screen {
    pub const ALL: [Self; 7] = [
        Self::Home,
        Self::Search,
        Self::Songs,
        Self::Albums,
        Self::Artists,
        Self::Playlists,
        Self::History,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Search => "search",
            Self::History => "history",
            Self::Songs => "songs",
            Self::Albums => "albums",
            Self::Playlists => "playlists",
            Self::Artists => "artists",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Home => "nav-home",
            Self::Search => "nav-search",
            Self::History => "nav-history",
            Self::Songs => "nav-songs",
            Self::Albums => "nav-albums",
            Self::Playlists => "nav-playlists",
            Self::Artists => "nav-artists",
        }
    }

    /// The screen a stored id names. The local music screen joined Songs, so its old id opens there.
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "imported" => Some(Self::Songs),
            id => Self::ALL.into_iter().find(|screen| screen.id() == id),
        }
    }

    pub fn destination(self) -> Destination {
        match self {
            Self::Home => Destination::Home,
            Self::Search => Destination::Search,
            Self::History => Destination::History,
            Self::Songs => Destination::Library(LibraryTab::Songs),
            Self::Albums => Destination::Library(LibraryTab::Albums),
            Self::Playlists => Destination::Library(LibraryTab::Playlists),
            Self::Artists => Destination::Library(LibraryTab::Artists),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsPage {
    Providers,
    General,
    Appearance,
    PlayerBar,
    NowPlaying,
    Lyrics,
    Playback,
    Sound,
    Storage,
    Discord,
    Scrobbling,
    About,
    Keybinds,
    LyricsSources,
    MusicFolders,
    RadioStations,
    Accounts,
    Themes,
    ThemeEditor,
}

impl SettingsPage {
    /// Every page, the sections first and the drill-ins after them.
    pub const ALL: [Self; 19] = [
        Self::Providers,
        Self::General,
        Self::Appearance,
        Self::PlayerBar,
        Self::NowPlaying,
        Self::Lyrics,
        Self::Playback,
        Self::Sound,
        Self::Storage,
        Self::Discord,
        Self::Scrobbling,
        Self::About,
        Self::Keybinds,
        Self::LyricsSources,
        Self::MusicFolders,
        Self::RadioStations,
        Self::Accounts,
        Self::Themes,
        Self::ThemeEditor,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Providers => "providers",
            Self::General => "general",
            Self::Appearance => "appearance",
            Self::PlayerBar => "player-bar",
            Self::NowPlaying => "now-playing",
            Self::Lyrics => "lyrics",
            Self::Playback => "playback",
            Self::Sound => "sound",
            Self::Storage => "storage",
            Self::Discord => "discord",
            Self::Scrobbling => "scrobbling",
            Self::About => "about",
            Self::Keybinds => "keybinds",
            Self::LyricsSources => "lyrics-sources",
            Self::MusicFolders => "music-folders",
            Self::RadioStations => "radio-stations",
            Self::Accounts => "accounts",
            Self::Themes => "themes",
            Self::ThemeEditor => "theme-editor",
        }
    }

    /// The Fluent key of the page's name.
    pub fn key(self) -> &'static str {
        match self {
            Self::Providers => "settings-page-providers",
            Self::General => "settings-page-general",
            Self::Appearance => "settings-page-appearance",
            Self::PlayerBar => "settings-page-player-bar",
            Self::NowPlaying => "settings-page-now-playing",
            Self::Lyrics => "settings-page-lyrics",
            Self::Playback => "settings-page-playback",
            Self::Sound => "settings-page-sound",
            Self::Storage => "settings-page-storage",
            Self::Discord => "settings-page-discord",
            Self::Scrobbling => "settings-page-scrobbling",
            Self::About => "settings-page-about",
            Self::Keybinds => "settings-page-keybinds",
            Self::LyricsSources => "settings-lyrics-sources",
            Self::MusicFolders => "settings-music-folders",
            Self::RadioStations => "settings-radio-stations",
            Self::Accounts => "settings-accounts",
            Self::Themes => "settings-themes",
            Self::ThemeEditor => "settings-theme-editor",
        }
    }

    /// The page a drill-in returns to, or `None` for a section of a tab.
    pub fn parent(self) -> Option<Self> {
        match self {
            Self::LyricsSources => Some(Self::Lyrics),
            Self::Themes => Some(Self::Appearance),
            Self::ThemeEditor => Some(Self::Themes),
            Self::MusicFolders | Self::RadioStations | Self::Accounts => Some(Self::Providers),
            _ => None,
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|page| page.id() == id)
    }

    /// The tab the page shows in. A drill-in belongs to its parent's tab.
    pub fn tab(self) -> SettingsTab {
        match self {
            Self::Providers
            | Self::MusicFolders
            | Self::RadioStations
            | Self::Accounts
            | Self::General
            | Self::About => SettingsTab::General,
            Self::Appearance
            | Self::PlayerBar
            | Self::NowPlaying
            | Self::Themes
            | Self::ThemeEditor => SettingsTab::Appearance,
            Self::Lyrics | Self::LyricsSources => SettingsTab::Lyrics,
            Self::Playback | Self::Sound | Self::Storage => SettingsTab::Playback,
            Self::Discord | Self::Scrobbling => SettingsTab::Integrations,
            Self::Keybinds => SettingsTab::Keybinds,
        }
    }
}

/// One tab of the settings header. A tab is one scrolling page of its sections, each a former
/// page under its own title, apart from the equalizer, which is a screen of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsTab {
    General,
    Appearance,
    Lyrics,
    Playback,
    Equalizer,
    Integrations,
    Keybinds,
}

impl SettingsTab {
    /// Every tab, in the order the header shows them.
    pub const ALL: [Self; 7] = [
        Self::General,
        Self::Appearance,
        Self::Lyrics,
        Self::Playback,
        Self::Equalizer,
        Self::Integrations,
        Self::Keybinds,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Appearance => "appearance",
            Self::Lyrics => "lyrics",
            Self::Playback => "playback",
            Self::Equalizer => "equalizer",
            Self::Integrations => "integrations",
            Self::Keybinds => "keybinds",
        }
    }

    /// The Fluent key of the tab's name.
    pub fn key(self) -> &'static str {
        match self {
            Self::General => "settings-page-general",
            Self::Appearance => "settings-page-appearance",
            Self::Lyrics => "settings-page-lyrics",
            Self::Playback => "settings-page-playback",
            Self::Equalizer => "settings-equalizer",
            Self::Integrations => "settings-tab-integrations",
            Self::Keybinds => "settings-page-keybinds",
        }
    }

    /// The icon before the tab's name in the header, and beside a search result found in it.
    pub fn icon(self) -> &'static str {
        match self {
            Self::General => "icons/settings.svg",
            Self::Appearance => "icons/palette.svg",
            Self::Lyrics => "icons/mic-vocal.svg",
            Self::Playback => "icons/play.svg",
            Self::Equalizer => "icons/sliders-horizontal.svg",
            Self::Integrations => "icons/link.svg",
            Self::Keybinds => "icons/keyboard.svg",
        }
    }

    pub fn sections(self) -> &'static [SettingsPage] {
        match self {
            Self::General => &[
                SettingsPage::Providers,
                SettingsPage::General,
                SettingsPage::About,
            ],
            Self::Appearance => &[
                SettingsPage::Appearance,
                SettingsPage::PlayerBar,
                SettingsPage::NowPlaying,
            ],
            Self::Lyrics => &[SettingsPage::Lyrics],
            Self::Playback => &[
                SettingsPage::Playback,
                SettingsPage::Sound,
                SettingsPage::Storage,
            ],
            Self::Equalizer => &[],
            Self::Integrations => &[SettingsPage::Discord, SettingsPage::Scrobbling],
            Self::Keybinds => &[SettingsPage::Keybinds],
        }
    }

    pub fn lead(self) -> Option<SettingsPage> {
        self.sections().first().copied()
    }

    pub fn destination(self) -> Destination {
        self.lead().map_or(
            Destination::Equalizer(EqualizerPage::Sound),
            Destination::Settings,
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EqualizerPage {
    #[default]
    Sound,
    Headphones,
    Effects,
    Rules,
}

impl EqualizerPage {
    pub fn key(self) -> &'static str {
        match self {
            Self::Sound => "settings-equalizer",
            Self::Headphones => "equalizer-headphones",
            Self::Effects => "equalizer-effects",
            Self::Rules => "equalizer-rules",
        }
    }

    pub fn parent(self) -> Option<Self> {
        (self != Self::Sound).then_some(Self::Sound)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BesideKind {
    Artist,
    Album,
    Playlist,
    ArtistOf(usize),
    AlbumOf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Destination {
    Home,
    History,
    Statistics,
    /// The new releases of the followed artists, day by day.
    Releases,
    Library(LibraryTab),
    Album(SharedString),
    Song(SharedString),
    Playlist(SharedString),
    /// A folder of playlists, by the id its provider's library gives it.
    Folder(SharedString),
    Artist(SharedString),
    Beside(BesideKind, SharedString),
    User(SharedString),
    Genre(SharedString),
    /// The provider's page of what its editors picked as new.
    Picks,
    /// A shelf of the provider's home feed in full, by the provider's id of the shelf.
    Shelf(SharedString),
    /// The internet radio stations Sonora and the signed-in server keep.
    Radio,
    Search,
    Settings(SettingsPage),
    Equalizer(EqualizerPage),
    Fullscreen,
    /// The page that arranges the title bar, the sidebar and the player bar. The bars stand
    /// ready to take and give up items for as long as it shows.
    Customize,
}

impl From<&ui::Pin> for Destination {
    fn from(pin: &ui::Pin) -> Self {
        let id = SharedString::from(pin.id.clone());
        match pin.kind {
            ui::PinKind::Album => Destination::Album(id),
            ui::PinKind::Artist => Destination::Artist(id),
            ui::PinKind::Playlist => Destination::Playlist(id),
            ui::PinKind::Folder => Destination::Folder(id),
            ui::PinKind::Song => Destination::Song(id),
            ui::PinKind::Liked => Destination::Library(LibraryTab::Songs),
            ui::PinKind::Radio => Destination::Radio,
            // A provider's station has no page, and Home is where its stations are listed.
            ui::PinKind::Station => Destination::Home,
        }
    }
}

impl Destination {
    /// Whether the sidebar row leading to `self` is lit while `other` is open. Every settings page
    /// lights the one Settings row, and every other row is lit only on its own page.
    pub fn same_section(&self, other: &Destination) -> bool {
        (self.in_settings() && other.in_settings()) || self == other
    }

    /// Whether this destination is a settings page, the equalizer included.
    pub fn in_settings(&self) -> bool {
        matches!(self, Destination::Settings(_) | Destination::Equalizer(_))
    }

    /// The settings page a drill-in's back button returns to. Only drill-ins have one.
    pub fn parent(&self) -> Option<Destination> {
        match self {
            Destination::Settings(page) => page.parent().map(Destination::Settings),
            Destination::Equalizer(page) => page.parent().map(Destination::Equalizer),
            _ => None,
        }
    }

    pub fn settings_tab(&self) -> Option<SettingsTab> {
        match self {
            Destination::Equalizer(_) => Some(SettingsTab::Equalizer),
            Destination::Settings(page) => Some(page.tab()),
            _ => None,
        }
    }

    /// Whether this page shows provider data that Refresh can load again. Settings, search and
    /// the fullscreen player have nothing to reload, so they get no refresh button.
    pub fn refreshes(&self) -> bool {
        !matches!(
            self,
            Destination::Search
                | Destination::Settings(_)
                | Destination::Equalizer(_)
                | Destination::Fullscreen
                | Destination::Customize
        )
    }
}

#[derive(Clone)]
struct Router(Entity<Navigation>);

impl Global for Router {}

pub fn init(start: Destination, cx: &mut App) {
    let navigation = cx.new(|_| Navigation::new(start));
    cx.set_global(Router(navigation));
}

pub fn trail(cx: &App) -> Entity<Navigation> {
    cx.global::<Router>().0.clone()
}

pub fn navigate(destination: Destination, cx: &mut App) {
    trail(cx).update(cx, |navigation, cx| navigation.go(destination, cx));
}

/// Replaces the current destination so Back and Forward do not revisit a page that disappeared.
pub fn replace(destination: Destination, cx: &mut App) {
    trail(cx).update(cx, |navigation, cx| navigation.replace(destination, cx));
}

pub fn replace_page(destination: Destination, cx: &mut App) {
    trail(cx).update(cx, |navigation, cx| {
        navigation.replace_page(destination, cx)
    });
}

pub fn back(cx: &mut App) {
    trail(cx).update(cx, |navigation, cx| navigation.back(cx));
}

pub fn forward(cx: &mut App) {
    trail(cx).update(cx, |navigation, cx| navigation.forward(cx));
}

/// Steps up from a drill-in to `parent`, going back when it is the page before so the history
/// holds no loop, and replacing the drill-in otherwise.
pub fn up(parent: Destination, cx: &mut App) {
    trail(cx).update(cx, |navigation, cx| navigation.up(parent, cx));
}

pub fn close_settings(cx: &mut App) {
    trail(cx).update(cx, |navigation, cx| navigation.close_settings(cx));
}

/// Opens settings on the page they last showed, or on General the first time.
pub fn open_settings(cx: &mut App) {
    trail(cx).update(cx, |navigation, cx| navigation.open_settings(cx));
}
