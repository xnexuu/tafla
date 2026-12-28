use gpui::{AnyView, Context, Entity, MouseButton, NavigationDirection, Render, Task};
use gpui::{App, Font, FontFallbacks, SharedString, StyleRefinement, font, prelude::*};
use gpui::{Pixels, Window, deferred, div};
use input::{
    CloseWindow, MinimizeWindow, NavigateBack, NavigateForward, OpenAlbums, OpenArtists,
    OpenFilter, OpenHistory, OpenHome, OpenPlaylists, OpenRadio, OpenSearch, OpenSettings,
    OpenSongs, Redo, Refresh, ShowMembers, Throttle as _, ToggleComments, ToggleFriends,
    ToggleFullscreen, ToggleLyrics, ToggleMembers, ToggleNowPlaying, TogglePowerbar, ToggleQueue,
    ToggleSidebar, ToggleWindowFullscreen, Undo, ZoomWindow,
};
use music::TrackId;
use music::features::Playcounts;
use router::{Destination, LibraryTab, NavigationEvent, SettingsPage, back, forward, navigate};
use state::{
    ArtistDetail, BrowsePage, Detail, FolderShuffle, GenreDetails, Genres, HistoryState, Home, Io,
    Library, LibraryState, Network, Playback, Profile, Queue, Reconnected, SYSTEM_FONT, Scan,
    Search, Session, SessionEvent, SessionState, Shelf, SidePages, SideTab, SongDetail, Sonora,
};
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
use ui::WindowFrame;
use ui::{
    ActiveTheme as _, Dismiss, Entrance, INPUT_CONTEXT, Look, NextField, PreviousField, Springs,
    Sprung, Stillness, Theme, ThemeKind, Themed, clear_listing,
};

use crate::chrome::{
    AppNotice, Busy, Chrome, Footing, JamCode, JamInvite, JamJoin, NewsDialog, PhoneRemote,
    PlayerBar, SessionCode, SessionJoin, ThemeInvite, TitleBar, TitleBarEvent, TitleBarOptions,
    ToastStack, Toolbar, Tooled, Wallpaper, foot_radius, startup_page,
};
use crate::screens::beside::BesideView;
use crate::screens::customize::{self, CustomizeView};
use crate::screens::radio::RadioView;
use crate::screens::search::SearchView;
use crate::screens::settings::SettingsWindow;
use crate::screens::statistics::StatisticsView;
use crate::shared::adaptive;
use crate::shared::ambient::{self, Ambient};
use crate::shared::beside;
use crate::shared::confirm::Confirm;
use crate::shared::menus::CardMenu;
use crate::shared::overlay::Overlays;
use crate::shared::participants::ParticipantsWindow;
use crate::shared::playlist_editor::PlaylistEditor;
use crate::shared::powerbar::{Powerbar, PowerbarEvent};
use crate::shared::shell_swap::{Phase, ShellSwap};
use crate::shared::shelved::routed;
use crate::shared::smart_playlist::SmartPlaylistEditor;
use crate::shared::soloist::SoloistSetup;
use crate::shared::station_editor::StationEditor;
use crate::shared::tag_editor::TagEditor;
use crate::shared::tracks::{LIBRARY_COLUMNS, album_columns};
use crate::shared::transfer::TransferWindow;
use crate::shared::widevine::WidevinePrompt;
use crate::shells::Shell;
use crate::shells::workspace::Workspace;
use crate::{
    Adaptive, ArtistView, DetailView, FolderView, FullscreenView, GenreView, HistoryView, HomeView,
    LibraryView, LoginView, ReleasesView, SongView, UserView,
};

/// How much smaller than its size the fullscreen player starts as it opens, zooming up to fill
/// the window.
const SHELL_ZOOM: f32 = 0.03;
/// How close the opening zoom comes to its end before it counts as landed.
const SHELL_ZOOM_REST: f32 = 1e-3;
/// The most a fading layer shows of itself. It still lands every pixel whole yet keeps the layer
/// a backdrop root, which a layer at full opacity is not.
const NEARLY_WHOLE: f32 = 0.9999;
/// The paint layer toasts take. Dialogs paint at 0 and menus at 1, so a toast shows over an
/// open dialog and a menu opened after it still shows over the toast.
const TOAST_LAYER: usize = 2;

struct Screens {
    home: Entity<HomeView>,
    history: Entity<HistoryView>,
    releases: Entity<ReleasesView>,
    statistics: Entity<StatisticsView>,
    customize: Entity<CustomizeView>,
    library: Entity<LibraryView>,
    radio: Entity<RadioView>,
    artist: Option<Entity<ArtistView>>,
    artist_detail: Option<Entity<ArtistDetail>>,
    album: Option<Entity<DetailView>>,
    album_detail: Option<Entity<Detail>>,
    song: Entity<SongView>,
    song_detail: Entity<SongDetail>,
    user: Entity<UserView>,
    user_profile: Entity<Profile>,
    playlist: Option<Entity<DetailView>>,
    playlist_detail: Option<Entity<Detail>>,
    folder: Option<Entity<FolderView>>,
    search: Entity<SearchView>,
    genres: Entity<Genres>,
    genre: Option<Entity<GenreView>>,
    genre_detail: Option<Entity<GenreDetails>>,
    settings: Entity<SettingsWindow>,
    beside: Option<(Entity<BesideView>, Entity<SidePages>)>,
}

struct Shells {
    workspace: Entity<Workspace>,
    fullscreen: Entity<FullscreenView>,
}

/// The dialogs a track, playback or account action raises. The root draws them over whichever
/// shell is up, so one raised from the fullscreen player opens there.
struct Dialogs {
    playlist_editor: Entity<PlaylistEditor>,
    smart_playlist_editor: Entity<SmartPlaylistEditor>,
    station_editor: Entity<StationEditor>,
    transfer: Entity<TransferWindow>,
    participants: Entity<ParticipantsWindow>,
    tag_editor: Entity<TagEditor>,
    confirm: Entity<Confirm>,
    widevine: Entity<WidevinePrompt>,
    soloist: Entity<SoloistSetup>,
    jam_join: Entity<JamJoin>,
    jam_code: Entity<JamCode>,
    session_join: Entity<SessionJoin>,
    session_code: Entity<SessionCode>,
    phone_remote: Entity<PhoneRemote>,
    news: Entity<NewsDialog>,
}

impl Dialogs {
    fn new(cx: &mut App) -> Self {
        Self {
            playlist_editor: PlaylistEditor::entity(cx),
            smart_playlist_editor: SmartPlaylistEditor::entity(cx),
            station_editor: StationEditor::entity(cx),
            transfer: TransferWindow::entity(cx),
            participants: ParticipantsWindow::entity(cx),
            tag_editor: TagEditor::entity(cx),
            confirm: Confirm::entity(cx),
            widevine: cx.new(WidevinePrompt::new),
            soloist: cx.new(SoloistSetup::new),
            jam_join: cx.new(JamJoin::new),
            jam_code: cx.new(JamCode::new),
            session_join: cx.new(SessionJoin::new),
            session_code: cx.new(SessionCode::new),
            phone_remote: cx.new(PhoneRemote::new),
            news: cx.new(NewsDialog::new),
        }
    }

    /// The dialogs open now, in the order they stack. See [`Overlays`].
    fn mount(&self, overlays: &mut Overlays, window: &Window, cx: &App) -> Vec<AnyView> {
        [
            overlays.mount(&self.playlist_editor, window, cx),
            overlays.mount(&self.smart_playlist_editor, window, cx),
            overlays.mount(&self.station_editor, window, cx),
            overlays.mount(&self.transfer, window, cx),
            overlays.mount(&self.participants, window, cx),
            overlays.mount(&self.tag_editor, window, cx),
            overlays.mount(&self.confirm, window, cx),
            overlays.mount(&self.widevine, window, cx),
            overlays.mount(&self.soloist, window, cx),
            overlays.mount(&self.jam_join, window, cx),
            overlays.mount(&self.jam_code, window, cx),
            overlays.mount(&self.session_join, window, cx),
            overlays.mount(&self.session_code, window, cx),
            overlays.mount(&self.phone_remote, window, cx),
            overlays.mount(&self.news, window, cx),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

/// Which shell fills the window.
#[derive(Clone, Copy, PartialEq, Eq)]
enum RootView {
    Workspace,
    Fullscreen,
}

impl RootView {
    /// The shell that draws `destination`.
    fn of(destination: &Destination) -> Self {
        match destination {
            Destination::Fullscreen => Self::Fullscreen,
            _ => Self::Workspace,
        }
    }
}

enum Focus {
    Search,
    Workspace,
    Settings,
    Fullscreen,
}

/// What a shell on its way out stands on, since neither shell paints a background of its own.
enum Ground {
    /// The page colour of the theme it wore.
    Page,
    /// The chrome's colour along the title bar's strip, for a workspace on a see-through window,
    /// which paints the rest of its ground itself.
    Bar,
    /// The ambient field fullscreen was drawn over.
    Field(Entity<Ambient>),
}

pub struct Root {
    session: Entity<Session>,
    playback: Entity<Playback>,
    io: Io,
    login: Entity<LoginView>,
    login_notice: Entity<AppNotice>,
    title_bar: Entity<TitleBar>,
    ambient: Entity<Ambient>,
    /// The question before a Jam link is joined, drawn over whichever shell is up so a link
    /// opened in fullscreen is answered there.
    jam_invite: Entity<JamInvite>,
    /// The question before a linked theme is installed, drawn over whichever shell is up.
    theme_invite: Entity<ThemeInvite>,
    /// The quick search, drawn over whichever shell is up so it opens in fullscreen too.
    powerbar: Entity<Powerbar>,
    dialogs: Dialogs,
    /// Which of the dialogs, prompts and menus over the shells are mounted.
    overlays: Overlays,
    /// The toasts, hung above the player bar or the fullscreen dock, whichever shell is up.
    toasts: Entity<ToastStack>,
    shells: Shells,
    view: RootView,
    page: Option<Destination>,
    source: Option<&'static str>,
    signing_in: bool,
    toolbar: Option<Entity<Toolbar>>,
    pending: Option<Focus>,
    navigation_transition: Option<Task<()>>,
    /// The entrance the shell plays as the window moves from one shell to another.
    shell_entrance: Option<Entrance>,
    /// How much of the fullscreen player its opening still hides, springing from 1 as it opens
    /// to 0, where it lets go. The player fades in as it zooms up from a little smaller.
    shell_zoom: Option<Sprung>,
    /// How much of the fullscreen player is still showing over the workspace it gave way to,
    /// springing from 1 as it closes to 0.
    shell_leave: Option<Sprung>,
    /// Whether the closing player has faded out and draws one last frame, in which the player
    /// bar takes its cover back under the one that just landed on it.
    shell_left: bool,
    /// The OS fullscreen move the next render owes the fullscreen view, true as it opens and
    /// false as it closes.
    os_follow: Option<bool>,
    /// Whether the window is in OS fullscreen because opening the fullscreen view put it there.
    os_entered: bool,
    /// The theme the shell wore when the window last moved off it. Fullscreen wears its own
    /// over the ambient field, so the shell fading out keeps this one while the shell coming in
    /// already wears the window's.
    parted: Option<Theme>,
    screens: Screens,
    adaptive: Entity<Adaptive>,
    background: Option<gpui::WindowBackgroundAppearance>,
    /// The image laid behind the window, when the settings name one.
    pub(crate) wallpaper: Wallpaper,
    /// The font the window is set in and the name it was built from, rebuilt only when the
    /// chosen font changes since the root renders every frame anything below it animates.
    font: Option<(String, Font)>,
    #[cfg(target_os = "windows")]
    rounded: Option<ui::Rounding>,
    /// The corners and traffic-light position last handed to AppKit, with the zoom gpui scaled
    /// that position by.
    #[cfg(target_os = "macos")]
    framed: Option<(ui::Rounding, gpui::Point<gpui::Pixels>, f32)>,
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    decorations: gpui::WindowDecorations,
}

impl Root {
    pub fn new(
        session: Entity<Session>,
        library: Entity<Library>,
        playback: Entity<Playback>,
        queue: Entity<Queue>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&session, |this, session, cx| {
            if matches!(session.read(cx).state(), SessionState::SignedOut) {
                this.navigation_transition = None;
                this.shell_entrance = None;
                this.shell_zoom = None;
                this.shell_leave = None;
                this.shell_left = false;
                this.shells
                    .workspace
                    .update(cx, |workspace, cx| workspace.finish_transition(cx));
                this.screens.artist = None;
                this.screens.artist_detail = None;
                this.screens.beside = None;
                this.screens.album = None;
                this.screens.album_detail = None;
                this.screens.playlist = None;
                this.screens.playlist_detail = None;
            }
            if matches!(session.read(cx).state(), SessionState::Offline(_)) {
                this.settle_page(cx);
            }
            cx.notify();
        })
        .detach();

        cx.subscribe(&session, |this, _, event, cx| match event {
            SessionEvent::SignedOut => this.page = None,
            SessionEvent::SignedIn => this.settle_page(cx),
            SessionEvent::Reconnected | SessionEvent::WentOffline | SessionEvent::LocalChanged => {}
        })
        .detach();

        let login = cx.new(|cx| LoginView::new(session.clone(), cx));

        let navigation = router::trail(cx);

        cx.subscribe(&navigation, |this, _, event, cx| {
            let NavigationEvent::Moved(destination) = event;
            this.transition_to(destination.clone(), cx);
        })
        .detach();

        cx.subscribe(&Network::global(cx), |this, _, _: &Reconnected, cx| {
            this.reload(cx)
        })
        .detach();

        let library_view =
            cx.new(|cx| LibraryView::new(library.clone(), playback.clone(), window, cx));

        let io = Io::global(cx);
        let newest = Sonora::global(cx).releases.clone();
        let settings = Sonora::global(cx).settings.clone();
        let plays = Sonora::global(cx).history.clone();
        let home_state = cx.new(|cx| {
            Home::new(
                library.clone(),
                session.clone(),
                settings,
                newest,
                plays,
                io.clone(),
                cx,
            )
        });
        let home = cx.new(|cx| HomeView::new(home_state, playback.clone(), cx));
        let history = Sonora::global(cx).history.clone();
        let history = cx.new(|cx| HistoryView::new(history, playback.clone(), window, cx));
        let releases = Sonora::global(cx).releases.clone();
        let releases = cx.new(|cx| ReleasesView::new(releases, playback.clone(), cx));
        let statistics = Sonora::global(cx).statistics.clone();
        let statistics = cx.new(|cx| StatisticsView::new(statistics, playback.clone(), cx));
        let radio = cx.new(|cx| RadioView::new(playback.clone(), window, cx));
        let customize = cx.new(CustomizeView::new);

        let stations = Sonora::global(cx).radio_stations.clone();
        let searcher = |cx: &mut Context<Search>| {
            Search::new(
                session.clone(),
                library.clone(),
                stations.clone(),
                io.clone(),
                cx,
            )
        };
        let queries = cx.new(|cx| searcher(cx).with_column_previews());
        let suggestions = cx.new(searcher);
        // The quick search asks on its own, so typing in it leaves the search screen as it was.
        let quick = cx.new(searcher);
        let powerbar = Powerbar::entity(quick, playback.clone(), cx);
        cx.subscribe(&powerbar, |this, _, event, cx| match event {
            PowerbarEvent::Search(query) => this.search_for(query, cx),
        })
        .detach();
        let genres = cx.new(|cx| Genres::new(session.clone(), io.clone(), cx));
        let search = cx.new(|cx| {
            SearchView::new(
                queries,
                suggestions,
                genres.clone(),
                playback.clone(),
                window,
                cx,
            )
        });

        let settings =
            cx.new(|cx| SettingsWindow::new(session.clone(), playback.clone(), window, cx));

        let song_detail = cx.new(|cx| SongDetail::new(session.clone(), io.clone(), cx));
        let song = cx.new(|cx| SongView::new(song_detail.clone(), playback.clone(), cx));

        let follows = Sonora::global(cx).follows.clone();
        let user_profile = cx.new(|cx| Profile::new(session.clone(), follows, io.clone(), cx));
        let user = cx.new(|cx| UserView::new(user_profile.clone(), playback.clone(), cx));

        let start = navigation.read(cx).current();
        let workspace = cx.new(|cx| {
            Workspace::new(
                playback.clone(),
                queue.clone(),
                library_view.clone().into(),
                cx,
            )
        });
        let fullscreen = cx.new(|cx| FullscreenView::new(playback.clone(), queue.clone(), cx));
        let ambient = cx.new(Ambient::new);

        let title_bar = cx.new(|cx| TitleBar::new(search.clone(), cx));
        cx.subscribe_in(
            &title_bar,
            window,
            |this, _, event, window, cx| match event {
                TitleBarEvent::ToggleSidebarRight => this
                    .shells
                    .workspace
                    .update(cx, |workspace, cx| workspace.toggle_sidebar_right(cx)),
                TitleBarEvent::ToggleFriends => this.show_side(SideTab::Friends, window, cx),
            },
        )
        .detach();

        // Re-read the system preference when the window becomes active instead of keeping a
        // long-lived portal listener alive. This picks up changes after the user returns from
        // the desktop accessibility settings.
        cx.observe_window_activation(window, |_, window, cx| {
            if !window.is_window_active() {
                return;
            }
            // Pick up plays made on other devices while Sonora was in the background, off the
            // window coming back to the foreground rather than a poll.
            Sonora::global(cx)
                .history
                .clone()
                .update(cx, |history, cx| history.refresh_if_old(cx));
            ui::refresh_primary_paste(cx);
            let settings = Sonora::global(cx).settings.clone();
            let (stillness, pace) = {
                let settings = settings.read(cx);
                (settings.stillness(), settings.pace())
            };
            if stillness != Stillness::System {
                return;
            }
            ui::motion::apply(stillness, pace, cx);
        })
        .detach();

        cx.observe_window_activation(window, |_, window, cx| update_focus_for_wake(window, cx))
            .detach();
        update_focus_for_wake(window, cx);

        // A focused element that leaves the page takes the focus with it, and the shell takes it
        // up again.
        cx.on_focus_lost(window, |_, window, cx| {
            if let Some(fallback) = ui::FocusFallback::get(cx) {
                window.focus(&fallback, cx);
            }
        })
        .detach();

        ui::WindowBlur::update(window, cx);
        window
            .observe_window_appearance(|window, cx| {
                ui::WindowBlur::update(window, cx);
                let settings = Sonora::global(cx).settings.clone();
                let reported = ThemeKind::reported(cx);
                let changed = ThemeKind::assumed() != Some(reported);
                if changed {
                    ThemeKind::assume(reported);
                    settings.update(cx, |settings, cx| settings.set_system_theme(reported, cx));
                }
                if ThemeKind::from_id(settings.read(cx).theme()) != ThemeKind::System
                    || !changed
                    || adaptive::staging(cx)
                {
                    return;
                }
                let settings = settings.read(cx);
                let look = Look {
                    tint: cx.theme().tint,
                    tint_secondary: cx.theme().tint_secondary,
                    ..settings.look()
                };
                let overrides = settings.theme_overrides();
                Theme::fade(look, &overrides, cx);
            })
            .detach();

        let adaptive = cx.new(|cx| Adaptive::new(playback.clone(), cx));

        let mut root = Self {
            source: source_of(session.read(cx)),
            session,
            playback,
            io,
            login,
            title_bar,
            shells: Shells {
                workspace,
                fullscreen,
            },
            view: RootView::Workspace,
            page: None,
            signing_in: false,
            toolbar: None,
            pending: None,
            navigation_transition: None,
            shell_entrance: None,
            shell_zoom: None,
            shell_leave: None,
            shell_left: false,
            os_follow: None,
            os_entered: false,
            parted: None,
            screens: Screens {
                home,
                history,
                releases,
                statistics,
                customize,
                library: library_view,
                radio,
                artist: None,
                artist_detail: None,
                album: None,
                album_detail: None,
                song,
                song_detail,
                user,
                user_profile,
                playlist: None,
                playlist_detail: None,
                search,
                genres,
                genre: None,
                folder: None,
                genre_detail: None,
                settings,
                beside: None,
            },
            adaptive,
            ambient,
            jam_invite: cx.new(JamInvite::new),
            theme_invite: cx.new(ThemeInvite::new),
            powerbar,
            dialogs: Dialogs::new(cx),
            overlays: Overlays::default(),
            toasts: cx.new(ToastStack::new),
            login_notice: cx.new(AppNotice::announcements_only),
            background: None,
            wallpaper: Wallpaper::default(),
            font: None,
            #[cfg(target_os = "windows")]
            rounded: None,
            #[cfg(target_os = "macos")]
            framed: None,
            #[cfg(any(target_os = "linux", target_os = "freebsd"))]
            decorations: Sonora::global(cx).settings.read(cx).window_decorations(),
        };
        root.show(start, cx);
        root
    }

    fn artist(&mut self, cx: &mut Context<Self>) -> (Entity<ArtistView>, Entity<ArtistDetail>) {
        if let (Some(view), Some(detail)) = (&self.screens.artist, &self.screens.artist_detail) {
            return (view.clone(), detail.clone());
        }

        let detail = cx.new(|cx| {
            ArtistDetail::new(
                self.session.clone(),
                Sonora::global(cx).library.clone(),
                self.io.clone(),
                cx,
            )
        });
        let view = cx.new(|cx| ArtistView::new(detail.clone(), self.playback.clone(), cx));
        self.screens.artist = Some(view.clone());
        self.screens.artist_detail = Some(detail.clone());
        (view, detail)
    }

    fn beside(&mut self, cx: &mut Context<Self>) -> (Entity<BesideView>, Entity<SidePages>) {
        if let Some(beside) = &self.screens.beside {
            return beside.clone();
        }
        let settings = Sonora::global(cx).settings.clone();
        let pages = cx.new(|cx| SidePages::new(self.session.clone(), settings, cx));
        let view = cx.new(|cx| BesideView::new(pages.clone(), self.playback.clone(), cx));
        self.screens.beside = Some((view.clone(), pages.clone()));
        (view, pages)
    }

    fn folder(&mut self, cx: &mut Context<Self>) -> Entity<FolderView> {
        if let Some(view) = &self.screens.folder {
            return view.clone();
        }
        let shuffle = cx.new(|cx| {
            FolderShuffle::new(
                self.session.clone(),
                self.playback.clone(),
                self.io.clone(),
                cx,
            )
        });
        let view = cx.new(|cx| {
            FolderView::new(
                Sonora::global(cx).library.clone(),
                self.playback.clone(),
                shuffle,
                cx,
            )
        });
        self.screens.folder = Some(view.clone());
        view
    }

    fn genre(&mut self, cx: &mut Context<Self>) -> (Entity<GenreView>, Entity<GenreDetails>) {
        if let (Some(view), Some(detail)) = (&self.screens.genre, &self.screens.genre_detail) {
            return (view.clone(), detail.clone());
        }

        let genres = self.screens.genres.clone();
        let detail =
            cx.new(|cx| GenreDetails::new(self.session.clone(), genres, self.io.clone(), cx));
        let view = cx.new(|cx| GenreView::new(detail.clone(), self.playback.clone(), cx));
        self.screens.genre = Some(view.clone());
        self.screens.genre_detail = Some(detail.clone());
        (view, detail)
    }

    fn album(&mut self, cx: &mut Context<Self>) -> (Entity<DetailView>, Entity<Detail>) {
        if let (Some(view), Some(detail)) = (&self.screens.album, &self.screens.album_detail) {
            return (view.clone(), detail.clone());
        }
        let playcounts = self
            .session
            .read(cx)
            .features_of(Shelf::Streaming)
            .has::<Playcounts>();
        let detail = cx.new(|cx| {
            Detail::new(
                self.session.clone(),
                Sonora::global(cx).library.clone(),
                self.io.clone(),
                cx,
            )
        });
        let view = cx.new(|cx| {
            DetailView::new(
                detail.clone(),
                self.playback.clone(),
                album_columns(playcounts),
                true,
                "album",
                cx,
            )
        });
        self.screens.album = Some(view.clone());
        self.screens.album_detail = Some(detail.clone());
        (view, detail)
    }

    fn playlist(&mut self, cx: &mut Context<Self>) -> (Entity<DetailView>, Entity<Detail>) {
        if let (Some(view), Some(detail)) = (&self.screens.playlist, &self.screens.playlist_detail)
        {
            return (view.clone(), detail.clone());
        }
        let detail = cx.new(|cx| {
            Detail::new(
                self.session.clone(),
                Sonora::global(cx).library.clone(),
                self.io.clone(),
                cx,
            )
        });
        let view = cx.new(|cx| {
            DetailView::new(
                detail.clone(),
                self.playback.clone(),
                LIBRARY_COLUMNS,
                true,
                "playlist",
                cx,
            )
        });
        self.screens.playlist = Some(view.clone());
        self.screens.playlist_detail = Some(detail.clone());
        (view, detail)
    }

    /// Opens the search page with the keyboard in its field. The shortcut and the sidebar's
    /// Search entry come here, and nothing else focuses the field on its own.
    fn open_search(&mut self, cx: &mut Context<Self>) {
        navigate(Destination::Search, cx);
        self.pending = Some(Focus::Search);
        cx.notify();
    }

    /// Opens the search page with the full results for `query`. An empty query opens the page as
    /// it was left.
    fn search_for(&mut self, query: &str, cx: &mut Context<Self>) {
        if !query.is_empty() {
            self.screens
                .search
                .update(cx, |search, cx| search.search_for(query, cx));
        }
        self.open_search(cx);
    }

    pub fn summon_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.signing_in {
            Powerbar::reveal(window, cx);
        }
    }

    fn open_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let current = router::trail(cx).read(cx).current();
        if current.in_settings() {
            let search = self.screens.settings.read(cx).search(cx);
            search.update(cx, |search, cx| search.focus(window, cx));
            return;
        }
        let page = matches!(self.view, RootView::Workspace);
        let toolbar = self.toolbar.clone().filter(|_| page);
        let Some(toolbar) = toolbar.filter(|toolbar| toolbar.read(cx).searches()) else {
            return self.open_search(cx);
        };
        toolbar.update(cx, |toolbar, cx| toolbar.focus(window, cx));
    }

    fn show_side(&self, tab: SideTab, window: &Window, cx: &mut Context<Self>) {
        self.shells
            .workspace
            .update(cx, |workspace, cx| workspace.show_side(tab, window, cx));
    }

    /// Shows or hides the left sidebar, from the shortcut or the title bar. Only the workspace
    /// has one, so fullscreen and the sign-in screen leave it as it is.
    fn toggle_sidebar(&self, cx: &mut Context<Self>) {
        if self.signing_in || !matches!(self.view, RootView::Workspace) {
            return;
        }
        self.shells
            .workspace
            .update(cx, |workspace, cx| workspace.toggle_sidebar(cx));
    }

    /// Opens the right sidebar on `tab`, leaving it be when it already shows there.
    fn reveal_side(&self, tab: SideTab, window: &Window, cx: &mut Context<Self>) {
        self.shells
            .workspace
            .update(cx, |workspace, cx| workspace.reveal_side(tab, window, cx));
    }

    /// Tells the adaptive theme and the wake lock whether fullscreen is up. The ambient
    /// background is painted out of the cover's hues, so fullscreen samples the cover even with
    /// the adaptive theme off, and leaving drops the tint again unless the field stays on behind
    /// the workspace.
    fn announce_fullscreen(&self, fullscreen: bool, cx: &mut Context<Self>) {
        self.adaptive
            .update(cx, |adaptive, cx| adaptive.set_fullscreen(fullscreen, cx));
        let wake = Sonora::global(cx).wake.clone();
        wake.update(cx, |wake, cx| wake.set_fullscreen(fullscreen, cx));
    }

    /// Carries the window into or out of OS fullscreen with the fullscreen view when the setting
    /// asks for it. Closing the view leaves OS fullscreen only if opening it went there, so a
    /// window put there with F11 stays.
    fn follow_os_fullscreen(&mut self, window: &mut Window, cx: &App) {
        let Some(opening) = self.os_follow.take() else {
            return;
        };
        match opening {
            true => {
                if Sonora::global(cx).settings.read(cx).os_fullscreen() && !window.is_fullscreen() {
                    window.toggle_fullscreen();
                    self.os_entered = true;
                }
            }
            false => {
                if std::mem::take(&mut self.os_entered) && window.is_fullscreen() {
                    window.toggle_fullscreen();
                }
            }
        }
    }

    /// Points the keyboard's fallback at the shell on show, or at nothing under the sign-in
    /// screen. Without focus, every shortcut and every action a button dispatches stops at the
    /// window's root and never reaches the handlers on this view.
    fn follow_focus_fallback(&self, cx: &mut App) {
        let fallback = match (self.signing_in, &self.view) {
            (true, _) => None,
            (false, RootView::Workspace) if self.settings_shown(cx) => {
                Some(self.screens.settings.read(cx).focus_handle())
            }
            (false, RootView::Workspace) => Some(self.shells.workspace.read(cx).focus_handle()),
            (false, RootView::Fullscreen) => Some(self.shells.fullscreen.read(cx).focus_handle()),
        };
        ui::FocusFallback::set(fallback, cx);
    }

    fn toggle_fullscreen(&mut self, cx: &mut Context<Self>) {
        match self.view {
            RootView::Workspace => navigate(Destination::Fullscreen, cx),
            RootView::Fullscreen => back(cx),
        }
    }

    fn settings_shown(&self, cx: &App) -> bool {
        matches!(self.view, RootView::Workspace) && self.screens.settings.read(cx).is_open()
    }

    /// Escape that nothing on the page took. A focused text field lets go of the keyboard first,
    /// on any screen. Otherwise it leaves fullscreen, and in settings it closes an open menu or
    /// dialog, then clears the search, then closes the window.
    fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typing = window
            .context_stack()
            .iter()
            .any(|context| context.contains(INPUT_CONTEXT));
        if typing {
            match self.view {
                RootView::Workspace if self.settings_shown(cx) => self
                    .screens
                    .settings
                    .update(cx, |settings, cx| settings.focus(window, cx)),
                RootView::Workspace => self
                    .shells
                    .workspace
                    .update(cx, |workspace, cx| workspace.focus(window, cx)),
                RootView::Fullscreen => self
                    .shells
                    .fullscreen
                    .update(cx, |fullscreen, cx| fullscreen.focus(window, cx)),
            }
            return;
        }
        if let RootView::Fullscreen = self.view {
            back(cx);
            return;
        }
        let current = router::trail(cx).read(cx).current();
        let sheet = !current.in_settings()
            && self
                .shells
                .workspace
                .update(cx, |workspace, cx| workspace.dismiss_sheet(cx));
        if sheet {
            return;
        }
        match current {
            Destination::Equalizer(_) | Destination::Settings(_) => {
                self.screens.settings.update(cx, |view, cx| view.escape(cx));
            }
            Destination::Artist(_) => {
                if let Some(artist) = self.screens.artist.clone() {
                    artist.update(cx, |view, cx| view.escape(cx));
                }
            }
            Destination::Customize => {
                let held = self
                    .screens
                    .customize
                    .update(cx, |view, cx| view.escape(window, cx));
                if !held {
                    customize::done(cx);
                }
            }
            Destination::Statistics => {
                self.screens
                    .statistics
                    .update(cx, |view, cx| view.escape(cx));
            }
            _ => {}
        }
    }

    fn tabbed(&self, cx: &App) -> bool {
        matches!(self.view, RootView::Workspace)
            && matches!(
                router::trail(cx).read(cx).current(),
                Destination::Statistics
                    | Destination::Customize
                    | Destination::Settings(
                        SettingsPage::Appearance | SettingsPage::Themes | SettingsPage::ThemeEditor
                    )
            )
    }

    fn arranges(&self, cx: &App) -> bool {
        matches!(self.view, RootView::Workspace)
            && router::trail(cx).read(cx).current() == Destination::Customize
    }

    fn options(&self, cx: &Context<Self>) -> TitleBarOptions {
        let content = self
            .toolbar
            .clone()
            .filter(|toolbar| !toolbar.read(cx).is_docked())
            .map(Into::into);

        match self.view {
            RootView::Workspace => self.shells.workspace.read(cx).title_bar(content, cx),
            RootView::Fullscreen => self.shells.fullscreen.read(cx).title_bar(content, cx),
        }
    }

    fn open_settings(&mut self, cx: &mut Context<Self>) {
        router::open_settings(cx);
    }

    /// Drops what the current page shows and fetches it again from its provider, so the page
    /// sits in its loading state until the new data lands. Ctrl/Cmd+R, the menu and the
    /// title-bar button all land here while a window is open, and pages with nothing to reload
    /// ignore it. A page still loading ignores it too, so a held key or repeated presses cannot
    /// keep restarting the load. The title-bar button turns until the page has its data.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let destination = router::trail(cx).read(cx).current();
        let Some(busy) = self.loading(&destination, cx) else {
            return;
        };
        if busy(cx) {
            return;
        }
        self.reload_page(destination, cx);
        self.title_bar
            .update(cx, |bar, cx| bar.refreshing(busy, cx));
    }

    /// How to tell whether `destination` is still loading, or `None` for a page with nothing
    /// to reload.
    fn loading(&self, destination: &Destination, cx: &App) -> Option<Busy> {
        let library = Sonora::global(cx).library.clone();
        let shelf = |shelf: Shelf| -> Busy {
            let library = library.clone();
            Box::new(move |cx| matches!(library.read(cx).state(shelf), LibraryState::Loading))
        };
        Some(match destination {
            Destination::Home => {
                let home = self.screens.home.clone();
                Box::new(move |cx| home.read(cx).is_loading(cx))
            }
            Destination::History => {
                let history = Sonora::global(cx).history.clone();
                Box::new(move |cx| matches!(history.read(cx).state(), HistoryState::Loading))
            }
            Destination::Statistics => {
                let statistics = Sonora::global(cx).statistics.clone();
                Box::new(move |cx| statistics.read(cx).is_loading())
            }
            Destination::Releases => {
                let releases = Sonora::global(cx).releases.clone();
                Box::new(move |cx| releases.read(cx).is_loading())
            }
            Destination::Radio => {
                let radio = self.screens.radio.clone();
                Box::new(move |cx| radio.read(cx).is_loading(cx))
            }
            Destination::Library(_) => {
                let session = Sonora::global(cx).session.clone();
                let streaming = shelf(Shelf::Streaming);
                let local = shelf(Shelf::Local);
                Box::new(move |cx| session.read(cx).scanning() || streaming(cx) || local(cx))
            }
            Destination::Album(_) => {
                let detail = self.screens.album_detail.clone()?;
                Box::new(move |cx| detail.read(cx).is_loading())
            }
            Destination::Playlist(_) => {
                let detail = self.screens.playlist_detail.clone()?;
                Box::new(move |cx| detail.read(cx).is_loading())
            }
            Destination::Artist(_) => {
                let detail = self.screens.artist_detail.clone()?;
                Box::new(move |cx| detail.read(cx).is_loading())
            }
            Destination::Beside(..) => {
                let (_, pages) = self.screens.beside.clone()?;
                Box::new(move |cx| pages.read(cx).is_filling())
            }
            Destination::Genre(_) | Destination::Picks | Destination::Shelf(_) => {
                let detail = self.screens.genre_detail.clone()?;
                Box::new(move |cx| detail.read(cx).is_loading())
            }
            Destination::Song(_) => {
                let detail = self.screens.song_detail.clone();
                Box::new(move |cx| detail.read(cx).is_loading())
            }
            Destination::User(_) => {
                let profile = self.screens.user_profile.clone();
                Box::new(move |cx| profile.read(cx).is_loading())
            }
            Destination::Folder(id) => {
                let shelf = Shelf::of(&routed(id));
                let library = library.clone();
                Box::new(move |cx| library.read(cx).outlining(shelf, cx))
            }
            Destination::Search
            | Destination::Settings(_)
            | Destination::Equalizer(_)
            | Destination::Fullscreen
            | Destination::Customize => return None,
        })
    }

    /// Drops what `destination` shows and asks its provider for it again, past the caches.
    fn reload_page(&mut self, destination: Destination, cx: &mut Context<Self>) {
        let library = Sonora::global(cx).library.clone();
        match destination {
            Destination::Home => self.screens.home.update(cx, |home, cx| home.refresh(cx)),
            Destination::History => {
                let history = Sonora::global(cx).history.clone();
                history.update(cx, |history, cx| history.reload(cx));
            }
            Destination::Statistics => {
                let statistics = Sonora::global(cx).statistics.clone();
                statistics.update(cx, |statistics, cx| statistics.load(cx));
            }
            Destination::Releases => {
                let releases = Sonora::global(cx).releases.clone();
                releases.update(cx, |releases, cx| releases.reload(cx));
            }
            Destination::Radio => self.screens.radio.update(cx, |radio, cx| radio.reload(cx)),
            Destination::Library(_) => {
                library.update(cx, |library, cx| {
                    library.reload(Shelf::Streaming, cx);
                    library.reload(Shelf::Local, cx);
                });
                self.screens
                    .library
                    .update(cx, |view, cx| view.reshuffle(cx));
                let part = self.screens.library.read(cx).part();
                let shelves = Sonora::global(cx).side_shelves.clone();
                if let Some(part) = part {
                    shelves.update(cx, |shelves, cx| shelves.refresh(part, cx));
                }
            }
            Destination::Album(id) => {
                if let Some(detail) = self.screens.album_detail.clone() {
                    detail.update(cx, |detail, cx| detail.refresh(cx));
                }
                library.update(cx, |library, cx| {
                    library.refresh(Shelf::of(&routed(&id)), cx)
                });
            }
            Destination::Playlist(id) => {
                if let Some(detail) = self.screens.playlist_detail.clone() {
                    detail.update(cx, |detail, cx| detail.refresh(cx));
                }
                library.update(cx, |library, cx| {
                    library.refresh(Shelf::of(&routed(&id)), cx)
                });
            }
            Destination::Artist(_) => {
                if let Some(detail) = self.screens.artist_detail.clone() {
                    detail.update(cx, |detail, cx| detail.refresh(cx));
                }
            }
            Destination::Beside(..) => {
                if let Some((_, pages)) = self.screens.beside.clone() {
                    pages.update(cx, |pages, cx| pages.refresh(cx));
                }
            }
            Destination::Genre(_) | Destination::Picks | Destination::Shelf(_) => {
                if let Some(detail) = self.screens.genre_detail.clone() {
                    detail.update(cx, |detail, cx| detail.refresh(cx));
                }
            }
            Destination::Song(_) => self
                .screens
                .song_detail
                .update(cx, |detail, cx| detail.refresh(cx)),
            Destination::User(_) => self
                .screens
                .user_profile
                .update(cx, |profile, cx| profile.refresh(cx)),
            Destination::Folder(id) => library.update(cx, |library, cx| {
                library.refresh(Shelf::of(&routed(&id)), cx)
            }),
            Destination::Search
            | Destination::Settings(_)
            | Destination::Equalizer(_)
            | Destination::Fullscreen
            | Destination::Customize => {}
        }
    }

    /// Moves to `destination`. Opening the fullscreen player zooms it in, a move back to the
    /// workspace plays the entrance over the whole window, a move within the workspace plays it
    /// over the page, and reduced motion skips them all. Settings opening and closing leave the
    /// page under them where it is, and their window brings an entrance of its own.
    fn transition_to(&mut self, destination: Destination, cx: &mut Context<Self>) {
        let kept = self.keeps_page(&destination, cx);
        if !kept && self.screens.song_detail.read(cx).lyrics_loading() {
            self.screens
                .song_detail
                .update(cx, SongDetail::cancel_lyrics);
        }
        self.navigation_transition = None;
        self.shell_entrance = None;
        self.shell_zoom = None;
        self.shell_leave = None;
        self.shell_left = false;

        let next = RootView::of(&destination);
        let moving = next != self.view;
        if moving || kept || next == RootView::Fullscreen || cx.reduce_motion() {
            self.shells
                .workspace
                .update(cx, |workspace, cx| workspace.finish_transition(cx));
            self.show(destination, cx);
            if moving && !cx.reduce_motion() {
                // Set here rather than in render, so the cached player bar hears of it before
                // the first frame of the move draws.
                cx.set_global(ShellSwap {
                    phase: match next {
                        RootView::Fullscreen => Phase::Opening,
                        RootView::Workspace => Phase::Closing,
                    },
                    ..ShellSwap::global(cx)
                });
                match next {
                    RootView::Fullscreen => self.shell_zoom = Some(Sprung::at(1.)),
                    RootView::Workspace => {
                        self.shell_leave = Some(Sprung::at(1.));
                        self.reveal_shell(cx);
                    }
                }
            }
            return;
        }

        self.show(destination, cx);
        let enter = self
            .shells
            .workspace
            .update(cx, |workspace, cx| workspace.reveal_content(cx));
        self.navigation_transition = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(enter).await;
            this.update(cx, |this, cx| {
                this.navigation_transition = None;
                this.shells
                    .workspace
                    .update(cx, |workspace, cx| workspace.finish_transition(cx));
            })
            .ok();
        }));
    }

    /// Plays the page entrance over the whole shell, for a move from one shell to another.
    fn reveal_shell(&mut self, cx: &mut Context<Self>) {
        let entrance = Entrance::start();
        self.shell_entrance = Some(entrance);
        self.navigation_transition = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(entrance.span()).await;
            this.update(cx, |this, cx| {
                this.navigation_transition = None;
                this.shell_entrance = None;
                cx.notify();
            })
            .ok();
        }));
    }

    /// The font the window is set in, built again only once a different font is chosen or Persian
    /// is turned on or off, since Persian swaps the bundled interface font.
    fn font(&mut self, cx: &App) -> Font {
        let chosen = Sonora::global(cx).settings.read(cx).font();
        let persian = i18n::language() == i18n::Language::Persian;
        let key = match persian {
            true => format!("{chosen}:fa"),
            false => chosen.to_owned(),
        };
        match &self.font {
            Some((name, font)) if *name == key => font.clone(),
            _ => {
                let font = ui_font(chosen, persian);
                self.font = Some((key, font.clone()));
                font
            }
        }
    }

    /// How much of the shell its entrance still hides, asking for the next frame while it runs.
    /// A see-through window fades the shell itself, so every frame of that fade is a full
    /// refresh, or the workspace's cached views would replay the opacity they were first
    /// painted with.
    fn shell_hidden(&mut self, window: &mut Window, cx: &Context<Self>) -> f32 {
        let Some(entrance) = self.shell_entrance else {
            return 0.;
        };
        if cx.reduce_motion() {
            self.shell_entrance = None;
            return 0.;
        }
        if entrance.running() {
            match cx.theme().transparent {
                true => window.on_next_frame(|window, _| window.refresh()),
                false => window.request_animation_frame(),
            }
        }
        entrance.hidden()
    }

    /// How much of the fullscreen player its opening zoom still hides, stepping the spring and
    /// asking for the next frame while it runs. The player holds cached views, which replay the
    /// opacity they were first painted with, so every frame of the fade repaints the window.
    fn fullscreen_hidden(&mut self, window: &mut Window, cx: &Context<Self>) -> f32 {
        let Some(zoom) = self.shell_zoom.as_mut() else {
            return 0.;
        };
        let hidden = match self.view {
            RootView::Fullscreen => zoom.follow(0., Springs::shell(), SHELL_ZOOM_REST, window, cx),
            RootView::Workspace => 0.,
        };
        match hidden > 0. {
            true => window.on_next_frame(|window, _| window.refresh()),
            false => self.shell_zoom = None,
        }
        hidden
    }

    /// How much of the fullscreen player still shows over the workspace as it closes, stepping
    /// the spring and repainting the window for every frame of the fade, as its opening does.
    /// It runs at the pace the cover flies back to the player bar, and answers 0 for one frame
    /// more once it is done, `None` when no player is closing.
    fn fullscreen_left(&mut self, window: &mut Window, cx: &Context<Self>) -> Option<f32> {
        let leave = self.shell_leave.as_mut()?;
        let left = match self.view {
            RootView::Workspace => {
                leave.follow(0., Springs::ARTWORK_FLIGHT, SHELL_ZOOM_REST, window, cx)
            }
            RootView::Fullscreen => 0.,
        };
        if left <= 0. && std::mem::replace(&mut self.shell_left, true) {
            self.shell_leave = None;
            self.shell_left = false;
            return None;
        }
        window.on_next_frame(|window, _| window.refresh());
        Some(left)
    }

    /// Loads the screen on show again, which is what a page that gave up while the network was
    /// gone needs once it is back. Focus stays where the user left it, since nothing moved.
    fn reload(&mut self, cx: &mut Context<Self>) {
        let destination = router::trail(cx).read(cx).current();
        let pending = self.pending.take();
        self.page = None;
        self.show(destination, cx);
        self.pending = pending;
    }

    fn settle_page(&mut self, cx: &mut Context<Self>) {
        let source = source_of(self.session.read(cx));
        let before = std::mem::replace(&mut self.source, source);
        let switched = before.is_some() && before != source;
        if switched && belongs_to_service(&router::trail(cx).read(cx).page()) {
            router::replace_page(startup_page(cx), cx);
        }
        if self.page.is_none() {
            self.reload(cx);
        }
    }

    fn keeps_page(&self, destination: &Destination, cx: &App) -> bool {
        let over = destination.in_settings() || self.screens.settings.read(cx).is_open();
        over && *destination != Destination::Fullscreen
            && self.page.as_ref() == Some(&router::trail(cx).read(cx).page())
    }

    fn show(&mut self, destination: Destination, cx: &mut Context<Self>) {
        let kept = self.keeps_page(&destination, cx);
        let opening = matches!(destination, Destination::Fullscreen);
        if opening != matches!(self.view, RootView::Fullscreen) {
            self.os_follow = Some(opening);
            self.parted = Some(*cx.theme());
            self.shells
                .fullscreen
                .update(cx, |fullscreen, cx| fullscreen.set_shown(opening, cx));
            self.ambient
                .update(cx, |ambient, cx| ambient.set_fullscreen(opening, cx));
        }
        // Leaving settings is what clears the note about the last scan, so every move tells it.
        let settings = destination.in_settings();
        Scan::global(cx).update(cx, |scan, cx| scan.viewing_settings(settings, cx));
        let page = router::trail(cx).read(cx).page();
        self.screens
            .settings
            .update(cx, |window, cx| window.follow(&destination, cx));
        let home = matches!(page, Destination::Home);
        self.screens
            .home
            .update(cx, |view, cx| view.set_visible(home, cx));
        if let Destination::Fullscreen = destination {
            clear_listing(cx);
            self.view = RootView::Fullscreen;
            self.announce_fullscreen(true, cx);
            self.pending = Some(Focus::Fullscreen);
            cx.notify();
            return;
        }
        self.announce_fullscreen(false, cx);
        self.view = RootView::Workspace;
        // Only `open_search` hands the search field the keyboard, so coming back to the page from
        // fullscreen or through history leaves the field alone.
        self.pending = Some(match (&destination, self.pending.take()) {
            (Destination::Search, Some(Focus::Search)) => Focus::Search,
            _ if settings => Focus::Settings,
            _ => Focus::Workspace,
        });
        if kept {
            cx.notify();
            return;
        }
        clear_listing(cx);
        self.page = Some(page.clone());
        if !matches!(page, Destination::Beside(..))
            && let Some((_, pages)) = &self.screens.beside
        {
            pages.update(cx, |pages, _| pages.leave());
        }
        if !matches!(page, Destination::Library(_)) {
            let shelves = Sonora::global(cx).side_shelves.clone();
            shelves.update(cx, |shelves, _| shelves.leave());
        }

        let mut toolbar = None;
        let content: AnyView = match page {
            Destination::Fullscreen | Destination::Equalizer(_) | Destination::Settings(_) => {
                return;
            }
            Destination::Home => self.screens.home.clone().into(),
            Destination::History => {
                let history = self.screens.history.clone();
                history.update(cx, |history, cx| history.refresh(cx));
                toolbar = Some(history.read(cx).toolbar());
                history.into()
            }
            Destination::Statistics => self.screens.statistics.clone().into(),
            Destination::Releases => {
                let releases = self.screens.releases.clone();
                releases.update(cx, |releases, cx| releases.refresh(cx));
                releases.into()
            }
            Destination::Radio => {
                let radio = self.screens.radio.clone();
                toolbar = Some(radio.read(cx).toolbar());
                radio.into()
            }
            Destination::Library(tab) => {
                self.screens
                    .library
                    .update(cx, |library, cx| library.select(tab.into(), cx));
                let library = self.screens.library.clone();
                toolbar = Some(library.read(cx).toolbar());
                library.into()
            }
            Destination::Album(id) => {
                let (album, detail) = self.album(cx);
                detail.update(cx, |detail, cx| detail.open_album(&routed(&id), cx));
                toolbar = Some(album.read(cx).toolbar());
                album.into()
            }
            Destination::Song(id) => {
                self.screens.song_detail.update(cx, |detail, cx| {
                    detail.open(&TrackId::from(id.as_ref()), cx)
                });
                self.screens.song.clone().into()
            }
            Destination::Playlist(id) => {
                let (playlist, detail) = self.playlist(cx);
                detail.update(cx, |detail, cx| detail.open_playlist(&routed(&id), cx));
                toolbar = Some(playlist.read(cx).toolbar());
                playlist.into()
            }
            Destination::Folder(id) => {
                let folder = self.folder(cx);
                folder.update(cx, |folder, cx| folder.open(&id, cx));
                folder.into()
            }
            Destination::User(id) => {
                self.screens
                    .user_profile
                    .update(cx, |profile, cx| profile.open(&id, cx));
                self.screens.user.clone().into()
            }
            Destination::Artist(id) => {
                let (artist, detail) = self.artist(cx);
                detail.update(cx, |artist, cx| artist.open(&routed(&id), cx));
                toolbar = Some(artist.read(cx).toolbar());
                artist.into()
            }
            Destination::Beside(kind, id) => {
                let (view, pages) = self.beside(cx);
                pages.update(cx, |pages, cx| pages.open(beside::place(kind, &id), cx));
                toolbar = Some(view.read(cx).toolbar());
                view.into()
            }
            Destination::Genre(id) => {
                let (genre, detail) = self.genre(cx);
                let page = BrowsePage::Genre(routed(&id));
                detail.update(cx, |detail, cx| detail.open(&page, cx));
                toolbar = Some(genre.read(cx).toolbar());
                genre.into()
            }
            Destination::Picks => {
                let (genre, detail) = self.genre(cx);
                detail.update(cx, |detail, cx| detail.open(&BrowsePage::Picks, cx));
                toolbar = Some(genre.read(cx).toolbar());
                genre.into()
            }
            Destination::Shelf(id) => {
                let (genre, detail) = self.genre(cx);
                let page = BrowsePage::Shelf(id.to_string());
                detail.update(cx, |detail, cx| detail.open(&page, cx));
                toolbar = Some(genre.read(cx).toolbar());
                genre.into()
            }
            Destination::Search => {
                self.screens.genres.update(cx, |genres, cx| genres.load(cx));
                self.screens.search.clone().into()
            }
            Destination::Customize => self.screens.customize.clone().into(),
        };

        if let Some(toolbar) = toolbar
            .as_ref()
            .filter(|toolbar| self.toolbar.as_ref() != Some(toolbar))
        {
            toolbar.update(cx, |toolbar, cx| toolbar.rest(cx));
        }
        self.toolbar = toolbar;

        self.shells
            .workspace
            .update(cx, |workspace, cx| workspace.set_content(content, cx));
        cx.notify();
    }
}

fn source_of(session: &Session) -> Option<&'static str> {
    match session.local_only() {
        true => Some(session.local_slug()),
        false => session.provider_slug(),
    }
}

fn belongs_to_service(page: &Destination) -> bool {
    match page {
        Destination::Album(id)
        | Destination::Playlist(id)
        | Destination::Folder(id)
        | Destination::Artist(id)
        | Destination::Genre(id) => !Shelf::of(&routed(id)).local(),
        Destination::Song(id) => !TrackId::from(id.as_ref()).is_local(),
        Destination::User(_) | Destination::Picks | Destination::Shelf(_) => true,
        Destination::Home
        | Destination::History
        | Destination::Statistics
        | Destination::Releases
        | Destination::Library(_)
        | Destination::Radio
        | Destination::Search
        | Destination::Settings(_)
        | Destination::Equalizer(_)
        | Destination::Fullscreen
        | Destination::Beside(..)
        | Destination::Customize => false,
    }
}

const UI_FONT: &str = "Inter";
/// The embedded Hangul-only font that draws Korean. It has no Latin, so it is never offered as
/// the interface font.
pub(crate) const HANGUL_FONT: &str = "Sonora Hangul";

/// The embedded font that takes over from Inter while Persian is active. Persian text that falls
/// back from Inter keeps Inter's line metrics and sits too low in buttons.
const VAZIRMATN: &str = "Vazirmatn";

const SCRIPTS: [&str; 20] = [
    HANGUL_FONT,
    "Source Han Sans",
    "Noto Sans CJK JP",
    "Noto Sans CJK SC",
    "Noto Sans CJK TC",
    "Noto Sans CJK KR",
    "Noto Sans Arabic",
    VAZIRMATN,
    "Noto Sans Hebrew",
    "Noto Sans Thai",
    "Noto Sans Devanagari",
    "Hiragino Sans",
    "PingFang SC",
    "Apple SD Gothic Neo",
    "Yu Gothic UI",
    "Microsoft YaHei UI",
    "Malgun Gothic",
    "Noto Color Emoji",
    "Apple Color Emoji",
    "Segoe UI Emoji",
];

pub(crate) fn ui_font(chosen: &str, persian: bool) -> Font {
    match chosen == SYSTEM_FONT {
        true => Font {
            fallbacks: Some(scripts(false).clone()),
            ..font(match persian {
                true => VAZIRMATN,
                false => UI_FONT,
            })
        },
        false => Font {
            fallbacks: Some(scripts(true).clone()),
            ..font(SharedString::from(chosen.to_owned()))
        },
    }
}

fn scripts(custom: bool) -> &'static FontFallbacks {
    static BUNDLED: std::sync::OnceLock<FontFallbacks> = std::sync::OnceLock::new();
    static CHOSEN: std::sync::OnceLock<FontFallbacks> = std::sync::OnceLock::new();
    let named = || SCRIPTS.iter().map(|name| (*name).to_owned());
    match custom {
        true => CHOSEN.get_or_init(|| {
            FontFallbacks::from_fonts(std::iter::once(UI_FONT.to_owned()).chain(named()).collect())
        }),
        false => BUNDLED.get_or_init(|| FontFallbacks::from_fonts(named().collect())),
    }
}

/// Tells the wake lock whether the window has focus, which the display lock needs.
fn update_focus_for_wake(window: &Window, cx: &mut App) {
    let focused = window.is_window_active();
    let wake = Sonora::global(cx).wake.clone();
    wake.update(cx, |wake, cx| wake.set_focused(focused, cx));
}

/// How much of the see-through shell underneath has to show while the one over it shows `over`
/// of itself, so the two let the desktop through exactly as much as one shell alone whose ground
/// keeps `ground` of the desktop out, and their colours blend in step with `over`. Fading both
/// linearly would leave the window clearer than either halfway through.
fn stacked(over: f32, ground: f32) -> f32 {
    ((1. - over) / (1. - ground * over).max(f32::EPSILON)).clamp(0., 1.)
}

/// The shell on its way out, in the `theme` it wore and on its `ground` when it had one, since
/// neither shell paints a background of its own. It fills its box and keeps the top `bar` free
/// for the title bar, so the caller places it to cover the bar's strip or to sit under it.
fn parting(
    theme: &Theme,
    bar: Pixels,
    radius: Option<Pixels>,
    ground: Option<Ground>,
    shell: impl IntoElement,
) -> impl IntoElement {
    let (page, strip, field) = match ground {
        Some(Ground::Page) => (true, false, None),
        Some(Ground::Bar) => (false, true, None),
        Some(Ground::Field(field)) => (false, false, Some(field)),
        None => (false, false, None),
    };
    Themed::new(
        *theme,
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .pt(bar)
            .when(page, |this| {
                this.bg(theme.background)
                    .when_some(radius, |this, radius| this.rounded(radius))
            })
            .when(strip, |this| {
                this.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .right_0()
                        .h(bar)
                        .bg(theme.sidebar)
                        .when_some(radius, |this, radius| this.rounded_t(radius)),
                )
            })
            .text_color(theme.foreground)
            .children(field)
            .child(shell),
    )
}

impl Render for Root {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // An account that could not be reached is still an account, so nothing about a lost
        // network puts the sign-in page up: the workspace stays, on what the library kept and
        // on the local files.
        let show_sign_in = match self.session.read(cx).state() {
            SessionState::SignedOut | SessionState::Failed(_) => true,
            SessionState::Restoring | SessionState::SignedIn(_) | SessionState::Offline(_) => false,
            SessionState::Authorizing(_) => {
                self.signing_in || self.session.read(cx).first_sign_in()
            }
        };
        self.signing_in = show_sign_in;
        self.follow_focus_fallback(cx);

        match self.pending.take() {
            Some(Focus::Search) => self
                .screens
                .search
                .update(cx, |search, cx| search.focus(window, cx)),
            Some(Focus::Settings) => self
                .screens
                .settings
                .update(cx, |settings, cx| settings.focus(window, cx)),
            Some(Focus::Workspace) => self
                .shells
                .workspace
                .update(cx, |workspace, cx| workspace.focus(window, cx)),
            Some(Focus::Fullscreen) => self
                .shells
                .fullscreen
                .update(cx, |fullscreen, cx| fullscreen.focus(window, cx)),
            None => {}
        }
        self.follow_os_fullscreen(window, cx);
        self.dialogs
            .news
            .update(cx, |news, cx| news.watch(window, cx));

        let options = match show_sign_in {
            // The sign-in screen runs under the bar, so the bar keeps only the window controls
            // and its drag area over it.
            true => TitleBarOptions {
                border: false,
                transparent: true,
                ..TitleBarOptions::default()
            },
            false => self.options(cx),
        };
        let floating = options.floating;
        let bar_height = options.height(window, cx);
        if matches!(self.view, RootView::Workspace) && !show_sign_in {
            let head = match floating {
                true => bar_height,
                false => Pixels::ZERO,
            };
            Chrome::set_frame(floating, head, foot_radius(window, cx), cx);
        }
        self.title_bar
            .update(cx, |bar, cx| bar.set_options(options, cx));

        let theme = *cx.theme();
        window.set_rem_size(theme.font_size);
        window.set_zoom(Sonora::global(cx).settings.read(cx).interface_scale(), cx);
        let live = Sonora::global(cx).settings.read(cx).live_field();
        let backed = self.wallpaper.follow(window, cx) || live;
        ui::Backed::set(backed, cx);
        let appearance = ui::backdrop(theme.blur_window, theme.transparent && !backed);
        if self.background != Some(appearance) {
            self.background = Some(appearance);
            window.set_background_appearance(appearance);
        }

        // Windows can only round a window's corners while it's opaque (DWM never rounds a
        // per-pixel-alpha window), so this only takes effect once `backdrop` above lands on
        // `Opaque`; Linux/FreeBSD round their own chrome directly instead, below.
        #[cfg(target_os = "windows")]
        {
            let rounding = match window.is_fullscreen() {
                true => ui::Rounding::Square,
                false => Sonora::global(cx).settings.read(cx).window_rounding(),
            };
            if self.rounded != Some(rounding) {
                self.rounded = Some(rounding);
                state::apply_window_rounding(window, rounding, cx);
            }
        }

        // AppKit lays the window out again while its toolbar changes and calls back into it, so
        // the change waits until this frame has drawn. Fullscreen has no corners to pick, and
        // AppKit keeps a fullscreen window's toolbar as a bar above the content, so the toolbar
        // goes on the way in and the frame is picked again on the way out.
        #[cfg(target_os = "macos")]
        match window.is_fullscreen() {
            true => {
                if self.framed.take().is_some() {
                    window.defer(cx, |window, cx| {
                        state::apply_window_rounding(window, ui::Rounding::Square, cx);
                    });
                }
            }
            false => {
                let settings = Sonora::global(cx).settings.read(cx);
                let framed = (
                    settings.window_rounding(),
                    crate::chrome::traffic_lights(
                        settings,
                        ui::snapped(crate::chrome::traffic_lights_bar(floating, cx), window),
                        window.zoom(),
                    ),
                    window.zoom(),
                );
                if self.framed != Some(framed) {
                    self.framed = Some(framed);
                    window.defer(cx, move |window, cx| {
                        state::apply_window_rounding(window, framed.0, cx);
                        window.set_traffic_light_position(framed.1);
                    });
                }
            }
        }

        #[cfg(any(target_os = "linux", target_os = "freebsd"))]
        {
            let decorations = Sonora::global(cx).settings.read(cx).window_decorations();
            if self.decorations != decorations {
                self.decorations = decorations;
                window.request_decorations(decorations);
            }
        }

        // GPUI can't clip a subtree to a rounded parent (its content mask is a plain
        // rectangle), so on Linux/FreeBSD each edge of the chrome that actually touches a
        // corner rounds itself to match — see `chrome::window_radius`, and `TitleBar` /
        // `PlayerBar` for the top and bottom edges. Rounding the root too keeps its own
        // background quad correct and costs nothing.
        #[cfg(any(target_os = "linux", target_os = "freebsd"))]
        let radius = crate::chrome::window_radius(Sonora::global(cx).settings.read(cx), cx, window);
        #[cfg(any(target_os = "linux", target_os = "freebsd"))]
        window.set_client_corner_radii(gpui::Corners::all(radius.unwrap_or_default()));
        #[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
        let radius: Option<gpui::Pixels> = None;

        // Behind fullscreen the ambient field covers the window whole and carries the window's own opacity, so
        // the page colour under it would only stack a second alpha beneath that and leave a
        // see-through fullscreen reading nearly solid.
        let ambient = matches!(self.view, RootView::Fullscreen) && ambient::shown(cx);

        // The shell enters the way a page enters the workspace. An opaque window fades it
        // under a scrim of the page colour, which leaves the workspace's cached views alone,
        // and a see-through one fades the shell itself in under the player leaving, at the pace
        // `stacked` gives so the window stays as see-through as it is. The scrim reaches the
        // bottom corners of the window, so it rounds them. No shell takes the veil. The renderer
        // drops a backdrop inside a filtered layer, so fullscreen's frosted controls would show
        // flat until the veil lifted.
        let hidden = self.shell_hidden(window, cx);
        let dissolving = theme.transparent;
        // A see-through workspace paints its chrome and its sheet itself, each once, and the
        // page colour under them would stack a second alpha beneath both.
        let grounded = dissolving && !show_sign_in && matches!(self.view, RootView::Workspace);
        // Opening fullscreen fades the player in while it zooms up from a little smaller. The zoom
        // lets go as soon as what is left of it is under half a pixel. The player fades as one
        // layer, so the visualizer's band blurs only the player and arrives with it at full
        // strength rather than frosting the workspace under the fade.
        let zooming = self.fullscreen_hidden(window, cx);
        let left = self.fullscreen_left(window, cx);
        let away = (zooming > 0. || left.is_some_and(|left| left > 0.))
            && self.shells.fullscreen.read(cx).cover_flies(window);
        // A player opening on its artwork tab below `Room::Wide` tucks the bar's cover away as
        // it fades in, and one closing from there brings it back as it fades out, so the player
        // bar under the fade moves along with the player's. The player is read only while it is
        // drawn, so a closed one redraws nothing when it changes.
        let drawn = matches!(self.view, RootView::Fullscreen) || left.is_some();
        let room = match drawn && self.shells.fullscreen.read(cx).tucks_cover(window) {
            false => 1.,
            true => match self.view {
                RootView::Fullscreen => zooming,
                RootView::Workspace => left.map_or(1., |left| 1. - left),
            },
        };
        let fade = 1. - zooming;
        // The fullscreen button swaps in place for the whole move, the workspace's entrance
        // included, since that scrim would otherwise dim the player bar's button once it is back.
        let swap = match self.view {
            RootView::Fullscreen if zooming > 0. => Phase::Opening,
            RootView::Workspace if left.is_some() || hidden > 0. => Phase::Closing,
            _ => Phase::Settled,
        };
        let viewport = window.viewport_size();
        let reach = f32::from(viewport.width.max(viewport.height));
        // Below `Room::Wide` the player keeps its controls where the player bar has them, so it
        // only fades in, since a zoom would slide them off the bar's under the fade. A see-through
        // window only fades it in too. The zoom is a layer, and a backdrop blurred into a layer
        // already holds the window's alpha, which the layer then lays over the window once more,
        // so the visualizer's band would stand darker until the zoom let go and then jump.
        let grows = ui::Room::of(viewport.width).fits(ui::Room::Wide) && !dissolving;
        // How many pixels the zoom still takes off the window's longer side. It lets go once
        // that is under one, half a pixel at each edge.
        let spread = zooming * SHELL_ZOOM * reach;
        let zoom = (grows && spread / 2. >= 0.5).then_some(1. - SHELL_ZOOM * zooming);
        let swap = ShellSwap {
            phase: swap,
            away,
            room,
            fade,
        };
        if cx.try_global::<ShellSwap>().is_none_or(|was| *was != swap) {
            cx.set_global(swap);
        }
        // A settled shell replays while something inside it redraws alone: the ambient field
        // under the player, or the page and the lyrics sheet in the workspace. Every move between
        // the shells renders it whole, since a cached view would replay the opacity and zoom it
        // was cached under.
        let settled = zooming == 0. && hidden == 0. && left.is_none();
        let shell = match self.view {
            RootView::Workspace if settled => self
                .shells
                .workspace
                .clone()
                .cached(StyleRefinement::default().flex_1().min_h_0().w_full())
                .into_any_element(),
            RootView::Workspace => self.shells.workspace.clone().into_any_element(),
            RootView::Fullscreen if settled => self
                .shells
                .fullscreen
                .clone()
                .cached(StyleRefinement::default().flex_1().min_h_0().w_full())
                .into_any_element(),
            RootView::Fullscreen => self.shells.fullscreen.clone().into_any_element(),
        };
        let footing = match self.view {
            _ if show_sign_in => Footing::open(Pixels::ZERO),
            RootView::Workspace => self.shells.workspace.read(cx).footing(window, cx),
            RootView::Fullscreen => self.shells.fullscreen.read(cx).footing(window, cx),
        };
        self.toasts
            .update(cx, |toasts, cx| toasts.stand(footing, cx));
        // The shell on its way out keeps the theme it wore, so a light workspace stays light
        // under the dark fullscreen coming in and the dark player stays dark over the workspace.
        let parted = self.parted.unwrap_or(theme);
        let bar = ui::snapped(theme.metrics.title_bar, window);
        let strip = match Chrome::flush(cx) {
            true => Pixels::ZERO,
            false => bar,
        };
        let ground = |theme: &Theme| match live {
            true => 0.,
            false => theme.background.a,
        };
        // While fullscreen opens, the workspace it leaves stays whole under the title bar and the
        // player's ground fades in over it. gpui fades each primitive on its own rather than a
        // subtree as one, so fading the workspace out instead would keep its stacked panels
        // opaque while the page between them is already gone. A see-through window has nothing
        // solid to cover, so there the workspace fades out under the ground coming in, at the
        // pace that keeps the two together exactly as see-through as either. Nothing in it
        // answers the pointer, since the player above it occludes the window.
        let opening = zooming > 0. && matches!(self.view, RootView::Fullscreen);
        let leaving = opening.then(|| {
            div()
                .absolute()
                .inset_0()
                .when(dissolving || live, |this| {
                    this.opacity(stacked(1. - zooming, ground(&theme)))
                })
                .child(parting(
                    &parted,
                    strip,
                    radius,
                    Some(match parted.transparent {
                        true => Ground::Bar,
                        false => Ground::Page,
                    }),
                    self.shells.workspace.clone(),
                ))
        });
        let arriving = (opening && !live).then(|| {
            div()
                .absolute()
                .inset_0()
                .opacity(1. - zooming)
                .map(|this| match ambient {
                    true => this.child(self.ambient.clone()),
                    false => this
                        .bg(theme.background)
                        .when_some(radius, |this, radius| this.rounded(radius)),
                })
        });
        let settings = (matches!(self.view, RootView::Workspace)
            && self.screens.settings.read(cx).is_shown())
        .then(|| self.screens.settings.clone());
        let toasts = deferred(self.toasts.clone()).with_priority(TOAST_LAYER);
        let toasts = match settings.is_some() {
            true => deferred(toasts),
            false => toasts,
        };
        let shell = div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .when(hidden > 0. && dissolving, |this| {
                        this.opacity(stacked(hidden, ground(&parted)))
                    })
                    .when(zooming > 0., |this| {
                        this.layer_opacity(1. - zooming).occlude()
                    })
                    .when_some(zoom, |this, zoom| this.layer_scale(zoom))
                    .child(shell),
            )
            // The scrim stops at the player bar, which the closing player hands its controls
            // back to in place, so the bar is whole the moment the player starts to fade.
            .when(hidden > 0. && !dissolving, |this| {
                this.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .right_0()
                        .bottom(PlayerBar::height(window, cx))
                        .bg(theme.background)
                        .opacity(hidden),
                )
            })
            // The fullscreen player fades out over the workspace it gives way to, as one layer
            // that keeps the visualizer's band blurring at full strength until it is gone. The
            // layer stays just short of whole from its first frame, so the band never blurs the
            // workspace under it.
            // Its cover draws above the fade and flies down onto the player bar's. Over a
            // see-through workspace it fades out with that workspace's entrance instead.
            .when_some(left, |this, left| {
                this.child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom_0()
                        .top(-strip)
                        .layer_opacity(
                            match grounded {
                                true => hidden,
                                false => left * left,
                            }
                            .min(NEARLY_WHOLE),
                        )
                        .child(parting(
                            &parted,
                            bar,
                            radius,
                            match (live, ambient::shown(cx)) {
                                (true, _) => None,
                                (false, true) => Some(Ground::Field(self.ambient.clone())),
                                // The root lays no page colour under a see-through workspace,
                                // so the player brings its own as it fades.
                                (false, false) => grounded.then_some(Ground::Page),
                            },
                            self.shells.fullscreen.clone(),
                        )),
                )
            })
            .children(settings.map(deferred))
            // Deferred above the dialogs, which are deferred too, so a toast raised while one is
            // open shows over it and its backdrop.
            .child(div().absolute().left_0().right_0().bottom_0().child(toasts))
            // Mounted over both shells, so a menu left open while they swap draws once.
            .children(self.overlays.mount(&CardMenu::entity(cx), window, cx))
            .children(self.dialogs.mount(&mut self.overlays, window, cx))
            .children(self.overlays.mount(&self.jam_invite, window, cx))
            .children(self.overlays.mount(&self.theme_invite, window, cx))
            .children(self.overlays.mount(&self.powerbar, window, cx));

        // Whether the page colour goes down under everything. The ambient field, the ground
        // fading in under an opening player and a see-through workspace each bring their own.
        let paged = !ambient && !opening && !grounded;
        let title_bar = div()
            .w_full()
            .flex_none()
            .when(hidden > 0. && grounded, |this| {
                this.opacity(stacked(hidden, ground(&parted)))
            })
            .child(
                self.title_bar.clone().cached(
                    StyleRefinement::default()
                        .w_full()
                        .h(bar_height)
                        .flex_none(),
                ),
            );
        let (strip_bar, floating_bar) = match floating {
            true => (None, Some(title_bar)),
            false => (Some(title_bar), None),
        };
        let root = div()
            .relative()
            .flex()
            .font(self.font(cx))
            .flex_col()
            // Under a fractional scale a whole number of logical pixels can end between two
            // device pixels. Laying the root out on the device grid keeps everything hung from
            // the window's foot on it too, so the player bar draws the same at every height.
            .w(ui::snapped(viewport.width, window))
            .h(ui::snapped(viewport.height, window))
            .when_some(radius, |this, radius| {
                this.rounded(radius).overflow_hidden()
            })
            .when(paged && !backed, |this| this.bg(theme.background))
            .text_color(theme.foreground)
            .capture_any_mouse_down(|_, window, cx| {
                if ui::MiddleScroll::cancel(cx) {
                    window.refresh();
                    cx.stop_propagation();
                }
            })
            .capture_any_mouse_up(|event, window, cx| {
                if event.button == MouseButton::Middle
                    && ui::MiddleScroll::release(event.position, cx)
                {
                    window.refresh();
                }
            })
            .on_mouse_up_out(MouseButton::Middle, |event, window, cx| {
                if ui::MiddleScroll::release(event.position, cx) {
                    window.refresh();
                }
            })
            .capture_key_down(|event, window, cx| {
                if event.keystroke.key == "escape" && ui::MiddleScroll::cancel(cx) {
                    window.refresh();
                    cx.stop_propagation();
                }
            })
            .on_mouse_move(|event, window, cx| {
                ui::MiddleScroll::follow(event.position, window, cx);
            })
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Back),
                |_, _, cx| back(cx),
            )
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Forward),
                |_, _, cx| forward(cx),
            )
            // A held toggle key would open and close its screen on every repeat.
            .throttle_toggles()
            .on_action(cx.listener(|_, _: &NavigateBack, _, cx| back(cx)))
            .on_action(cx.listener(|_, _: &NavigateForward, _, cx| forward(cx)))
            .on_action(cx.listener(|this, _: &OpenFilter, window, cx| this.open_filter(window, cx)))
            .on_action(cx.listener(|this, _: &OpenSearch, _, cx| this.open_search(cx)))
            .on_action(cx.listener(|this, _: &OpenSettings, _, cx| this.open_settings(cx)))
            .on_action(|_: &OpenHome, _, cx| navigate(Destination::Home, cx))
            .on_action(|_: &OpenHistory, _, cx| navigate(Destination::History, cx))
            .on_action(|_: &OpenSongs, _, cx| navigate(Destination::Library(LibraryTab::Songs), cx))
            .on_action(|_: &OpenAlbums, _, cx| {
                navigate(Destination::Library(LibraryTab::Albums), cx)
            })
            .on_action(|_: &OpenArtists, _, cx| {
                navigate(Destination::Library(LibraryTab::Artists), cx)
            })
            .on_action(|_: &OpenPlaylists, _, cx| {
                navigate(Destination::Library(LibraryTab::Playlists), cx)
            })
            .on_action(|_: &OpenRadio, _, cx| navigate(Destination::Radio, cx))
            .on_action(cx.listener(|this, _: &Refresh, _, cx| this.refresh(cx)))
            .on_action(cx.listener(|this, _: &ToggleFullscreen, _, cx| this.toggle_fullscreen(cx)))
            .on_action(|_: &CloseWindow, window, _| window.remove_window())
            .on_action(|_: &MinimizeWindow, window, _| window.minimize_window())
            .on_action(|_: &ZoomWindow, window, _| window.zoom_window())
            .on_action(|_: &ToggleWindowFullscreen, window, _| window.toggle_fullscreen())
            .on_action(cx.listener(|this, _: &Dismiss, window, cx| this.dismiss(window, cx)))
            .on_action(
                cx.listener(|this, _: &NextField, window, cx| match this.tabbed(cx) {
                    true => window.focus_next(cx),
                    false => cx.propagate(),
                }),
            )
            .on_action(cx.listener(
                |this, _: &PreviousField, window, cx| match this.tabbed(cx) {
                    true => window.focus_prev(cx),
                    false => cx.propagate(),
                },
            ))
            .on_action(cx.listener(|this, _: &ToggleQueue, window, cx| {
                this.show_side(SideTab::Queue, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ToggleLyrics, window, cx| {
                this.show_side(SideTab::Lyrics, window, cx)
            }))
            .on_action(
                cx.listener(|this, _: &Undo, _, cx| match this.arranges(cx) {
                    true => this.screens.customize.update(cx, |view, cx| view.undo(cx)),
                    false => cx.propagate(),
                }),
            )
            .on_action(
                cx.listener(|this, _: &Redo, _, cx| match this.arranges(cx) {
                    true => this.screens.customize.update(cx, |view, cx| view.redo(cx)),
                    false => cx.propagate(),
                }),
            )
            .on_action(cx.listener(|this, _: &ToggleSidebar, _, cx| this.toggle_sidebar(cx)))
            .on_action(cx.listener(|this, _: &TogglePowerbar, window, cx| {
                // The sign-in screen stands in for every shell, so there is nothing to search.
                if !this.signing_in {
                    Powerbar::toggle(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &ShowMembers, window, cx| {
                this.reveal_side(SideTab::Members, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ToggleMembers, window, cx| {
                this.show_side(SideTab::Members, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ToggleFriends, window, cx| {
                this.show_side(SideTab::Friends, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ToggleNowPlaying, window, cx| {
                this.show_side(SideTab::Playing, window, cx)
            }))
            .when(backed, |this| {
                this.child(self.wallpaper.layer(
                    radius,
                    (live && !show_sign_in).then(|| self.ambient.clone()),
                    paged.then_some(theme.background),
                    cx,
                ))
            })
            .on_action(cx.listener(|this, _: &ToggleComments, window, cx| {
                this.show_side(SideTab::Comments, window, cx)
            }))
            .when(ambient && !opening && !live, |this| {
                this.child(self.ambient.clone())
            })
            .children(leaving)
            .children(arriving)
            // The sign-in screen fills the whole window, under the bar.
            .when(show_sign_in, |this| {
                this.child(div().absolute().inset_0().child(self.login.clone()))
                    .child(
                        div()
                            .absolute()
                            .top(bar_height)
                            .left_0()
                            .child(self.login_notice.clone()),
                    )
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom_0()
                            .child(deferred(self.toasts.clone()).with_priority(TOAST_LAYER)),
                    )
            })
            .children(strip_bar)
            .when(!show_sign_in, |this| this.child(shell))
            .children(
                floating_bar.map(|bar| div().absolute().top_0().left_0().right_0().child(bar)),
            );
        // A closed menu or dialog fades out here, over everything else in the window.
        let root = root.child(ui::lingers());
        #[cfg(any(target_os = "linux", target_os = "freebsd"))]
        let root = root.child(WindowFrame::new());
        root
    }
}

#[cfg(test)]
mod tests {
    use music::{LOCAL_ALBUM_PREFIX, LOCAL_TRACK_PREFIX};

    use super::*;

    #[test]
    fn only_a_page_of_the_service_goes_with_its_account() {
        assert!(belongs_to_service(&Destination::Album("7".into())));
        assert!(belongs_to_service(&Destination::Song("7".into())));
        assert!(belongs_to_service(&Destination::User("7".into())));
        let album = format!("{LOCAL_ALBUM_PREFIX}7");
        let song = format!("{LOCAL_TRACK_PREFIX}7");
        assert!(!belongs_to_service(&Destination::Album(album.into())));
        assert!(!belongs_to_service(&Destination::Song(song.into())));
        assert!(!belongs_to_service(&Destination::Library(
            LibraryTab::Songs
        )));
    }
}
