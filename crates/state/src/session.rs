use std::collections::HashMap;
use std::mem::DropGuard;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::Error;
use futures::FutureExt as _;
use futures::future::BoxFuture;
use gpui::{Context, Entity, EventEmitter, Subscription, Task};
use i18n::t;
use music::features::{AccountPages, Downloads, Qualities};
use music::kept::{Seat, Seats};
use music::link::Linked;
use music::{
    Catalog, Features, ItemId, Libraries, Library, MusicApi, MusicProvider, Offer, PlaybackFactory,
    PromptSink, ProviderSession, ScanDepth, ScanReport, Shape, SignIn, SignInFailure,
    SignInProblem, SignInPrompt, Track, TrackId, UserProfile,
};
use tokio::sync::mpsc::UnboundedSender;
use tokio::task::AbortHandle;

use crate::catalog::CatalogSource;
use crate::settings::AppSettings;
use crate::{Io, Network, Outcome, Scan, Shelf, Target, Toast, Toasts, join};
use clients::Clients;
use pace::Paces;
use sides::Side;

mod absent;
mod clients;
pub(crate) mod pace;
mod seats;
pub(crate) mod sides;

pub use absent::Absent;
pub use clients::Live;
pub use seats::Unkept;
pub(crate) use seats::{Claim, Reader};
pub use sides::{Owner, SideSeat, SideStatus, Together, quit_within};

const HEARTBEAT: Duration = Duration::from_secs(30);
/// How often the sign-in window is asked whether the user is through.
const WINDOW_POLL: Duration = Duration::from_millis(300);
const BACKOFF: [Duration; 5] = [
    Duration::ZERO,
    Duration::from_secs(5),
    Duration::from_secs(15),
    Duration::from_secs(60),
    Duration::from_secs(300),
];
const FOLDER_CHECKS: [Duration; 4] = [
    Duration::from_secs(10),
    Duration::from_secs(30),
    Duration::from_secs(60),
    Duration::from_secs(180),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    pub problem: Option<SignInProblem>,
    pub summary: String,
    pub detail: Option<String>,
}

impl Failure {
    fn new(error: &Error) -> Self {
        let reason = format!("{error:#}");
        let problem = error
            .downcast_ref::<SignInFailure>()
            .map(|failure| failure.0)
            .or_else(|| music::trouble::offline(&reason).then_some(SignInProblem::Network));
        let detail = error
            .chain()
            .skip(1)
            .map(ToString::to_string)
            .collect::<Vec<_>>();
        Self {
            problem,
            summary: error.to_string(),
            detail: (!detail.is_empty()).then(|| detail.join(": ")),
        }
    }

    /// Whether the sign-in failed because there was no network, rather than because the account
    /// was refused. A provider that was only unreachable is still the user's.
    pub fn offline(&self) -> bool {
        self.problem == Some(SignInProblem::Network)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionState {
    SignedOut,
    Restoring,
    Authorizing(Option<SignInPrompt>),
    SignedIn(UserProfile),
    /// The stored account could not be reached. It is still the user's, so nothing is signed
    /// out: the app stays on whatever the library kept and on the local files, and tries the
    /// account again by itself once the network is back.
    Offline(Failure),
    Failed(Failure),
}

/// The session a sign-in started from, which a failed or cancelled sign-in goes back to.
struct Resume {
    index: usize,
    /// The signed-in or offline state the session was in.
    state: SessionState,
    /// Where the account's server was, so a sign-in that moves it to another server replaces
    /// the session rather than carrying the old server's queue and caches over.
    location: Option<String>,
}

pub enum SessionEvent {
    SignedIn,
    SignedOut,
    Reconnected,
    /// Offline mode let go of a live account. What was loaded stays, but nothing reaches the
    /// network until the account signs in again.
    WentOffline,
    LocalChanged,
}

#[derive(Clone, Copy)]
enum SecretInput {
    Browser,
    Manual,
}

pub struct ProviderInfo {
    pub slug: &'static str,
    /// The provider the account belongs to, the same for every account of one provider.
    pub kind: &'static str,
    pub name: &'static str,
    /// What tells the account apart from the provider's other accounts, for a provider that
    /// keeps one account per server: the server's own name or the username, never its address.
    pub label: Option<String>,
    /// The account's place among the provider's accounts that share its `label`, from 2 on, so
    /// a list can still tell them apart. The first of them has none.
    pub number: Option<usize>,
    /// Whether the provider has more than one account stored, so a list has to tell them apart
    /// by `label`.
    pub several: bool,
    /// Whether this is the empty slot that adds another account to a provider that already has
    /// one.
    pub spare: bool,
    pub options: Vec<SignIn>,
    pub web_sign_in: bool,
    pub protected: bool,
    pub stored: bool,
    /// Whether what is stored is an anonymous session rather than an account.
    pub guest: bool,
    /// The accounts or channels the stored sign-in can act as without signing in again, the
    /// one in use marked. A switch between them is offered once there are two.
    pub identities: Vec<music::Identity>,
    /// The stored sign-in to a server of the user's own, which settings offers to edit. `None`
    /// for a slot with nothing stored and for a provider whose sign-in cannot be edited.
    pub connection: Option<Box<music::Connection>>,
    pub active: bool,
    pub pending: bool,
    pub error: Option<Failure>,
}

/// A place music can be played from: an account slot of a streaming provider, or the music
/// folders played offline. Every list that offers where to listen walks these, so offline is
/// never left out of one.
pub enum Source {
    Account(ProviderInfo),
    /// The music folders, under the slug the settings remember a local-only run by.
    Offline {
        slug: &'static str,
        active: bool,
    },
}

impl Source {
    pub fn account(&self) -> Option<&ProviderInfo> {
        match self {
            Self::Account(info) => Some(info),
            Self::Offline { .. } => None,
        }
    }
}

pub(crate) enum Opening {
    Live(Arc<dyn MusicApi>, Features, Option<Arc<Live>>),
    Shared(BoxFuture<'static, anyhow::Result<Option<Arc<Live>>>>),
    Stored(Arc<dyn MusicProvider>),
}

pub struct Session {
    state: SessionState,
    providers: Vec<Arc<dyn MusicProvider>>,
    active: Option<usize>,
    awaiting: Option<usize>,
    resume: Option<Resume>,
    /// The providers a restore has already given up on, so falling back never comes round to
    /// one of them again. A sign-in that lands empties it.
    passed: Vec<usize>,
    forgotten: Vec<&'static str>,
    falling_back: bool,
    error: Option<(usize, Failure)>,
    settings: Entity<AppSettings>,
    client: Option<Arc<dyn MusicApi>>,
    catalog: Option<Arc<CatalogSource>>,
    playback: Option<Arc<dyn PlaybackFactory>>,
    shape: Shape,
    authenticated: bool,
    features: Features,
    io: Io,
    task: Option<Task<()>>,
    prompt_task: Option<Task<()>>,
    input: Option<UnboundedSender<String>>,
    /// The browser window a `SignInPrompt::Secret` opened, while it is up.
    window: Option<webview::Page>,
    window_task: Option<Task<()>>,
    /// Whether this run uses only local folders, independently of a stored streaming account.
    local_only: bool,
    local_provider: Arc<dyn MusicProvider>,
    local_folders: Vec<PathBuf>,
    /// Retains folder ordering across multiple outstanding removal Undo actions.
    local_order: Vec<PathBuf>,
    local_client: Option<Arc<dyn MusicApi>>,
    /// The songs a scan just read, held only until the queue has taken the fresh tags of the
    /// ones it holds from them, since the library keeps its own copy of every song.
    local_tracks: HashMap<TrackId, Track>,
    local_report: ScanReport,
    local_catalog: Option<Arc<CatalogSource>>,
    local_playback: Option<Arc<dyn PlaybackFactory>>,
    local_features: Features,
    local_task: Option<Task<()>>,
    local_watch: Option<Task<()>>,
    /// Protects a newer folder selection from a scan that was already finishing when cancelled.
    local_revision: u64,
    /// The scan warning for the current folder selection, withdrawn when that selection changes.
    local_warning: Option<usize>,
    /// Whether a local scan is under way, so the UI can show its progress.
    scanning: bool,
    /// The deepest scan asked for since the last one finished. One of at least `Changed` depth is
    /// one the user started, so its end is reported, and an automatic rescan that cancels it
    /// takes the depth and the report over.
    scan_depth: ScanDepth,
    watch: Option<Task<()>>,
    reconnect: Option<Task<()>>,
    reconnecting: bool,
    attempt: usize,
    /// The server libraries the library picker lists, or why they could not be read. `None`
    /// while a read is under way or when none was asked for.
    libraries: Option<Result<Libraries, String>>,
    libraries_task: Option<Task<()>>,
    clients: Clients,
    pub(crate) paces: Paces,
    lease: Option<Arc<Live>>,
    sides: Vec<Side>,
    all_services: bool,
    side_accounts: Vec<&'static str>,
    other_accounts: bool,
    accounts: Vec<Seat>,
    seats: Seats,
    bare_files: bool,
    files_opening: bool,
    quit: Option<Subscription>,
    #[cfg(test)]
    wakes: Vec<usize>,
}

impl EventEmitter<SessionEvent> for Session {}

impl Session {
    pub fn new(
        providers: Vec<Arc<dyn MusicProvider>>,
        local_provider: Arc<dyn MusicProvider>,
        settings: Entity<AppSettings>,
        io: Io,
        cx: &mut Context<Self>,
    ) -> Self {
        let remembered = settings.read(cx).provider().map(str::to_owned);
        let providers: Vec<Arc<dyn MusicProvider>> = providers
            .into_iter()
            .flat_map(|provider| {
                let siblings = provider.siblings();
                std::iter::once(provider).chain(siblings)
            })
            .collect();
        let local_folders = settings.read(cx).local_folders().to_vec();
        // a further account signed out since leaves its slug behind, and its provider's first
        // account takes over, handing on from there like any account that cannot be opened
        let active = remembered.as_deref().and_then(|remembered| {
            providers
                .iter()
                .position(|provider| provider.slug() == remembered)
                .or_else(|| {
                    let kind = music::credentials::kind(remembered);
                    (kind != remembered)
                        .then(|| {
                            providers
                                .iter()
                                .position(|provider| provider.slug() == kind)
                        })
                        .flatten()
                })
        });
        let local_playback = local_provider.playback_factory();
        let mut session = Self {
            state: SessionState::SignedOut,
            providers,
            active,
            awaiting: None,
            resume: None,
            passed: Vec::new(),
            forgotten: Vec::new(),
            falling_back: false,
            error: None,
            settings,
            client: None,
            catalog: None,
            playback: None,
            shape: Shape::Saved,
            authenticated: false,
            features: Features::default(),
            io,
            task: None,
            prompt_task: None,
            input: None,
            window: None,
            window_task: None,
            local_only: remembered.as_deref() == Some(local_provider.slug()),
            local_provider,
            local_order: local_folders.clone(),
            local_folders,
            local_client: None,
            local_tracks: HashMap::new(),
            local_report: ScanReport::default(),
            local_catalog: None,
            local_playback,
            local_features: Features::default(),
            local_task: None,
            local_watch: None,
            local_revision: 0,
            local_warning: None,
            scanning: false,
            scan_depth: ScanDepth::Quick,
            watch: None,
            reconnect: None,
            reconnecting: false,
            attempt: 0,
            libraries: None,
            libraries_task: None,
            clients: Clients::default(),
            paces: Paces::default(),
            lease: None,
            sides: Vec::new(),
            all_services: false,
            side_accounts: Vec::new(),
            other_accounts: false,
            accounts: Vec::new(),
            seats: Seats::default(),
            bare_files: false,
            files_opening: false,
            quit: None,
            #[cfg(test)]
            wakes: Vec::new(),
        };
        session.look_up_sides();
        session.follow_services(cx);
        let settings = session.settings.clone();
        cx.observe(&settings, |this, _, cx| {
            this.follow_services(cx);
            this.follow_files(cx);
            this.tell_seats(cx);
        })
        .detach();
        cx.observe_self(|this, cx| this.tell_seats(cx)).detach();
        session.keep_spares();
        session.restore_local(cx);
        session
    }

    #[cfg(test)]
    pub(crate) fn play_through(&mut self, playback: Arc<dyn PlaybackFactory>) {
        self.playback = Some(playback);
    }

    #[cfg(test)]
    pub(crate) fn serve(&mut self, slug: &str, api: Arc<dyn MusicApi>, features: Features) {
        self.active = self
            .providers
            .iter()
            .position(|provider| provider.slug() == slug);
        self.catalog = Some(Arc::new(CatalogSource::new(api.clone(), &features)));
        self.client = Some(api);
        self.features = features;
        self.authenticated = true;
    }

    #[cfg(test)]
    pub(crate) fn sign_in_as(&mut self, profile: Option<UserProfile>, features: Features) {
        self.authenticated = profile.is_some();
        self.features = features;
        self.state = profile.map_or(SessionState::SignedOut, SessionState::SignedIn);
    }

    #[cfg(test)]
    pub(crate) fn use_provider(&mut self, provider: Arc<dyn MusicProvider>) {
        self.providers.push(provider);
        self.active = Some(self.providers.len() - 1);
        self.look_up_sides();
    }

    pub fn state(&self) -> &SessionState {
        &self.state
    }

    pub(crate) fn signing_in(&self) -> bool {
        self.window.is_some()
    }

    pub(crate) fn has_account(&self, kind: &str) -> bool {
        self.providers
            .iter()
            .any(|provider| provider.kind() == kind && provider.stored())
    }

    /// The signed-in account that can use a matching Soloist pairing.
    pub(crate) fn soloist_account(&self) -> Option<&str> {
        match &self.state {
            SessionState::SignedIn(profile) if self.offers_soloist() => Some(&profile.id),
            _ => None,
        }
    }

    pub fn client(&self) -> Option<Arc<dyn MusicApi>> {
        self.client.clone()
    }

    /// Whether Offline was selected as the music source. Streaming accounts remain stored.
    pub fn local_only(&self) -> bool {
        self.local_only
    }

    /// The library shown by the main Library page and searched in this run.
    pub fn primary_shelf(&self) -> Shelf {
        match self.local_only {
            true => Shelf::Local,
            false => Shelf::Streaming,
        }
    }

    /// The source for browsing and searching, without exposing a concrete provider.
    pub fn browsing_client(&self) -> Option<Arc<dyn MusicApi>> {
        self.client_of(self.primary_shelf())
    }

    /// Starts a local-only run and remembers it without opening a streaming session.
    pub fn use_local(&mut self, cx: &mut Context<Self>) {
        self.release(cx);
        self.settings.update(cx, |settings, cx| {
            settings.set_provider(Some(self.local_slug()), cx);
        });
        self.go_local(cx);
    }

    pub fn play_files_signed_out(&mut self, cx: &mut Context<Self>) {
        let signed_out = matches!(
            self.state,
            SessionState::SignedOut | SessionState::Failed(_)
        );
        if signed_out && !self.providers.iter().any(|provider| provider.stored()) {
            self.go_local(cx);
        }
    }

    fn go_local(&mut self, cx: &mut Context<Self>) {
        self.active = None;
        self.local_only = true;
        self.state = SessionState::SignedIn(self.local_profile());
        cx.notify();
        cx.emit(SessionEvent::SignedIn);
    }

    /// The profile an offline run is signed in as.
    fn local_profile(&self) -> UserProfile {
        UserProfile {
            id: self.local_slug().to_owned(),
            display_name: t!("login-offline-title").to_string(),
            avatar: None,
        }
    }

    /// Takes a sign-in started offline back to the offline run it left. That run is still
    /// loaded, so nothing is released and the queue keeps playing.
    fn back_to_local(&mut self, cx: &mut Context<Self>) {
        self.state = SessionState::SignedIn(self.local_profile());
        cx.notify();
    }

    pub fn playback(&self) -> Option<Arc<dyn PlaybackFactory>> {
        self.playback.clone()
    }

    pub fn local_client(&self) -> Option<Arc<dyn MusicApi>> {
        self.local_client.clone()
    }

    /// Updated metadata for an indexed file, following an exact move when its old path is gone.
    pub(crate) fn refreshed_local_track(&self, id: &TrackId) -> Option<&Track> {
        self.local_tracks.get(id).or_else(|| {
            let moved = self
                .local_report
                .moved
                .iter()
                .find(|(from, _)| id == from.as_str())?;
            self.local_tracks.get(&TrackId::from(moved.1.as_str()))
        })
    }

    /// The client serving a shelf, if that shelf has a provider right now.
    pub fn client_of(&self, shelf: Shelf) -> Option<Arc<dyn MusicApi>> {
        match shelf {
            Shelf::Streaming => self.client.clone(),
            Shelf::Local => self.local_client.clone(),
        }
    }

    pub(crate) fn opening(&self, slug: &str) -> Option<Opening> {
        if slug == self.local_slug() {
            let api = self.local_client.clone()?;
            return Some(Opening::Live(api, self.local_features.clone(), None));
        }
        if self.provider_slug() == Some(slug)
            && self.authenticated
            && let Some(api) = &self.client
        {
            return Some(Opening::Live(
                api.clone(),
                self.features.clone(),
                self.lease.clone(),
            ));
        }
        if let Some(live) = self.live_side(slug) {
            return Some(Opening::Live(
                live.api.clone(),
                live.features.clone(),
                Some(live.clone()),
            ));
        }
        let index = self
            .providers
            .iter()
            .position(|provider| provider.slug() == slug && provider.stored())?;
        let provider = &self.providers[index];
        Some(match Clients::shares(&**provider) {
            true => Opening::Shared(self.open(index, self.patience()).boxed()),
            false => Opening::Stored(provider.clone()),
        })
    }

    /// What a shelf's library is made of. The local shelf is always a fixed catalog.
    pub fn shape_of(&self, shelf: Shelf) -> Shape {
        match shelf {
            Shelf::Streaming => self.shape,
            Shelf::Local => Shape::Catalog(Catalog::Fixed),
        }
    }

    pub(crate) fn catalog(&self, shelf: Shelf) -> Option<Arc<CatalogSource>> {
        match shelf {
            Shelf::Local => self.local_catalog.clone(),
            Shelf::Streaming => self.catalog.clone(),
        }
    }

    pub fn local_playback(&self) -> Option<Arc<dyn PlaybackFactory>> {
        self.local_playback.clone()
    }

    /// The local provider itself, so a file can be read as a track without waiting for
    /// a scan: an explorer open may point outside every configured folder.
    pub fn local_provider(&self) -> Arc<dyn MusicProvider> {
        self.local_provider.clone()
    }

    pub(crate) fn local_folders(&self) -> &[PathBuf] {
        &self.local_folders
    }

    pub fn local_paths(&self) -> Vec<String> {
        self.local_folders
            .iter()
            .map(|path| path.display().to_string())
            .collect()
    }

    /// Every account slot worth showing, the accounts of one provider together and in the order
    /// they were added. A provider that keeps several accounts shows each stored one and a single
    /// empty slot to add another, and an empty slot shows anyway while it signs in or failed to.
    pub fn providers(&self) -> impl Iterator<Item = ProviderInfo> + '_ {
        let stored: Vec<bool> = self
            .providers
            .iter()
            .map(|provider| provider.stored())
            .collect();
        let mut kinds: Vec<&'static str> = Vec::new();
        for provider in &self.providers {
            let kind = provider.kind();
            if !kinds.contains(&kind) {
                kinds.push(kind);
            }
        }
        let mut shown: Vec<(usize, bool)> = Vec::new();
        for kind in kinds {
            let slots: Vec<usize> = (0..self.providers.len())
                .filter(|&index| self.providers[index].kind() == kind)
                .collect();
            let accounts = slots.iter().filter(|&&index| stored[index]).count();
            let busy = |index: usize| {
                self.active == Some(index)
                    || self.awaiting == Some(index)
                    || self
                        .error
                        .as_ref()
                        .is_some_and(|(failed, _)| *failed == index)
            };
            let mut empty = false;
            for &index in &slots {
                let keep = stored[index] || busy(index);
                if keep {
                    empty |= !stored[index];
                    shown.push((index, accounts > 1));
                }
            }
            if !empty && let Some(&index) = slots.iter().find(|&&index| !stored[index]) {
                shown.push((index, accounts > 1));
            }
        }
        shown.sort_by_key(|&(index, _)| {
            let kind = self.providers[index].kind();
            let first = self
                .providers
                .iter()
                .position(|provider| provider.kind() == kind);
            (first, !stored[index], index)
        });
        let labels: Vec<Option<String>> = shown
            .iter()
            .map(|&(index, _)| {
                let provider = &self.providers[index];
                provider
                    .keeps_several()
                    .then(|| provider.account_name())
                    .flatten()
            })
            .collect();
        let numbers: Vec<Option<usize>> = (0..shown.len())
            .map(|place| {
                let label = labels[place].as_ref()?;
                let kind = self.providers[shown[place].0].kind();
                let before = (0..place)
                    .filter(|&earlier| {
                        labels[earlier].as_ref() == Some(label)
                            && self.providers[shown[earlier].0].kind() == kind
                    })
                    .count();
                (before > 0).then_some(before + 1)
            })
            .collect();
        shown.into_iter().zip(labels.into_iter().zip(numbers)).map(
            move |((index, several), (label, number))| {
                let provider = &self.providers[index];
                let kind = provider.kind();
                let spare = !stored[index]
                    && self
                        .providers
                        .iter()
                        .enumerate()
                        .any(|(other, sibling)| stored[other] && sibling.kind() == kind);
                ProviderInfo {
                    slug: provider.slug(),
                    kind,
                    name: provider.name(),
                    label,
                    number,
                    several,
                    spare,
                    options: provider.sign_in_options(),
                    // Asked in this order because answering `supported` starts a child process once
                    // on Linux, and only a provider that signs in with cookies is worth it.
                    web_sign_in: provider.web_sign_in().is_some() && webview::supported(),
                    protected: provider.protected(),
                    stored: stored[index],
                    guest: provider.stored_guest(),
                    identities: match stored[index] {
                        true => provider.identities(),
                        false => Vec::new(),
                    },
                    connection: match stored[index] {
                        true => provider.connection().map(Box::new),
                        false => None,
                    },
                    active: self.active == Some(index),
                    pending: self.awaiting == Some(index),
                    error: match &self.error {
                        Some((failed, failure)) if *failed == index => Some(failure.clone()),
                        _ => self.side_lapse(index),
                    },
                }
            },
        )
    }

    /// Every account slot `providers` lists, then offline.
    pub fn sources(&self) -> impl Iterator<Item = Source> + '_ {
        let offline = Source::Offline {
            slug: self.local_slug(),
            active: self.local_only,
        };
        self.providers()
            .map(Source::Account)
            .chain(std::iter::once(offline))
    }

    /// Adds an empty account slot to every provider that keeps several accounts and has none
    /// left, so there is always one to sign another server in to. A slot only joins the end of
    /// the list, which keeps every index the session holds pointing at the same account.
    fn keep_spares(&mut self) {
        let mut spares = Vec::new();
        for provider in &self.providers {
            let kind = provider.kind();
            if !provider.keeps_several() || provider.slug() != kind {
                continue;
            }
            let free = self
                .providers
                .iter()
                .any(|slot| slot.kind() == kind && !slot.stored());
            if !free {
                spares.extend(provider.spare());
            }
        }
        self.providers.extend(spares);
    }

    /// The providers with an account stored. A stored guest session is not an account, so it is
    /// left out even while it is the one in use.
    pub fn connected(&self) -> impl Iterator<Item = ProviderInfo> + '_ {
        self.providers().filter(|info| info.stored && !info.guest)
    }

    /// Whether the current provider's tracks need the Widevine module and it has an account.
    /// A protected provider the user signed into but is not on right now does not count, so
    /// nothing about the module is looked for or shown until they switch to it.
    pub fn wants_drm(&self) -> bool {
        let Some(index) = self.active else {
            return false;
        };
        let provider = &self.providers[index];
        provider.protected() && provider.stored()
    }

    /// Whether the current provider can play through Soloist on this computer and has an
    /// account, which is when the app offers its setup.
    pub fn offers_soloist(&self) -> bool {
        let Some(index) = self.active else {
            return false;
        };
        let provider = &self.providers[index];
        provider.soloist() && provider.stored()
    }

    /// Whether a browser window matters right now: the current provider signs in through one,
    /// or no account is stored yet and the sign-in screen offers every provider.
    pub fn wants_browser(&self) -> bool {
        if self.local_only {
            return false;
        }
        match self.active {
            Some(index) => self.providers[index].web_sign_in().is_some(),
            None => !self.providers.iter().any(|provider| provider.stored()),
        }
    }

    pub fn forget(&mut self, slug: &str, cx: &mut Context<Self>) {
        if self.local_only && slug == self.local_slug() {
            return self.sign_out(cx);
        }
        let Some(index) = self
            .providers
            .iter()
            .position(|provider| provider.slug() == slug)
        else {
            return;
        };
        if self.active == Some(index) {
            return self.sign_out(cx);
        }
        if self.awaiting == Some(index) {
            self.cancel_sign_in(cx);
        }
        self.release_side(index);
        self.clients.forget(&*self.providers[index]);
        self.paces.forget(self.providers[index].slug());
        self.providers[index].sign_out();
        self.look_up_sides();
        self.forgotten.push(self.providers[index].slug());
        cx.notify();
    }

    pub(crate) fn take_forgotten(&mut self) -> Vec<&'static str> {
        std::mem::take(&mut self.forgotten)
    }

    pub fn switch(&mut self, slug: &str, cx: &mut Context<Self>) {
        if self.is_pending() {
            return;
        }
        let Some(index) = self
            .providers
            .iter()
            .position(|provider| provider.slug() == slug)
        else {
            return;
        };
        if self.active == Some(index) && matches!(self.state, SessionState::SignedIn(_)) {
            return;
        }
        let _sides = std::mem::take(&mut self.sides);
        self.release(cx);
        self.local_only = false;
        self.active = Some(index);
        self.restore(cx);
    }

    /// Makes the stored sign-in of `slug` act as its identity `id`, and opens that account.
    /// One already in use is rebuilt around the new identity. Fails while another sign-in is
    /// under way or when the choice cannot be kept, and leaves the session as it was.
    pub fn switch_identity(
        &mut self,
        slug: &str,
        id: &str,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        if self.is_pending() {
            anyhow::bail!("another sign-in is under way");
        }
        let Some(provider) = self
            .providers
            .iter()
            .find(|provider| provider.slug() == slug)
            .cloned()
        else {
            anyhow::bail!("no provider goes by {slug}");
        };
        let current = provider
            .identities()
            .iter()
            .any(|identity| identity.active && identity.account.id == id);
        if !current {
            provider.choose_identity(id)?;
            self.clients.forget(&*provider);
            self.paces.forget(provider.slug());
            self.forgotten.push(provider.slug());
        }
        let in_use = self.provider_slug() == Some(slug) && !self.local_only;
        let signed_in = matches!(self.state, SessionState::SignedIn(_));
        match (in_use, current) {
            (true, true) if signed_in => {}
            (true, true) => self.reload(cx),
            (true, false) => self.reload(cx),
            (false, _) => self.switch(slug, cx),
        }
        Ok(())
    }

    pub fn provider_name(&self) -> Option<&'static str> {
        let provider = &self.providers[self.active?];
        Some(provider.name())
    }

    pub fn provider_slug(&self) -> Option<&'static str> {
        let provider = &self.providers[self.active?];
        Some(provider.slug())
    }

    /// The scope that owns the saved play queue, including a local-only run.
    pub(crate) fn playback_slug(&self) -> Option<&'static str> {
        match self.local_only {
            true => Some(self.local_slug()),
            false => self.provider_slug(),
        }
    }

    /// Builds the active provider's reachability check for execution on tokio.
    pub fn network_probe(&self) -> Option<BoxFuture<'static, bool>> {
        self.providers.get(self.active?)?.network_probe()
    }

    /// What `link` points at, with the slug of the provider whose link it is. Every provider is
    /// asked, not only the current one.
    pub fn read_link(&self, link: &str) -> Option<(&'static str, Linked)> {
        self.providers
            .iter()
            .find_map(|provider| Some((provider.slug(), provider.link(link)?)))
    }

    /// The name of the provider `slug` and whether it has an account stored.
    pub fn account(&self, slug: &str) -> Option<(&'static str, bool)> {
        self.providers
            .iter()
            .find(|provider| provider.slug() == slug)
            .map(|provider| (provider.name(), provider.stored()))
    }

    pub fn service_name(&self, slug: &str) -> Option<&'static str> {
        self.providers
            .iter()
            .find(|provider| provider.slug() == slug)
            .map(|provider| provider.name())
    }

    pub fn local_slug(&self) -> &'static str {
        self.local_provider.slug()
    }

    /// The providers whose shelves are in use, an account kept offline included.
    pub fn active_slugs(&self) -> Vec<&'static str> {
        let mut slugs = Vec::new();
        if self.shelf_in_use(Shelf::Streaming) {
            slugs.extend(self.provider_slug());
        }
        if self.shelf_in_use(Shelf::Local) {
            slugs.push(self.local_slug());
        }
        slugs
    }

    /// Whether `shelf` belongs to an account in use, reached live or kept offline. An offline
    /// account has no client, yet its pins and what its library kept are still the listener's.
    pub fn shelf_in_use(&self, shelf: Shelf) -> bool {
        match shelf {
            Shelf::Streaming => {
                self.client.is_some() || matches!(self.state, SessionState::Offline(_))
            }
            Shelf::Local => self.local_client.is_some(),
        }
    }

    /// The slug of the provider that owns the album, artist, playlist or genre `id`.
    pub fn slug_for(&self, id: &ItemId) -> Option<&'static str> {
        match Shelf::of(id) {
            Shelf::Local => Some(self.local_provider.slug()),
            Shelf::Streaming => self.streaming_slug(),
        }
    }

    /// The slug of the signed-in streaming provider, or `None` while there is none.
    pub fn streaming_slug(&self) -> Option<&'static str> {
        self.active.map(|index| self.providers[index].slug())
    }

    /// The slug of the provider that owns the track `id`, or `None` for a station.
    pub fn track_slug(&self, id: &TrackId) -> Option<&'static str> {
        self.provider_for(id).map(|provider| provider.slug())
    }

    /// Whether the current provider's artwork urls can be handed to someone else. A
    /// self-hosted server's cannot, since they carry the credentials that fetch them.
    pub fn public_art(&self) -> bool {
        self.active
            .is_some_and(|index| self.providers[index].public_art())
    }

    /// The provider an id belongs to, whichever shelf it sits on. A radio station belongs to
    /// none, so its address never reaches a service that asks the provider of a track.
    pub fn provider_for(&self, id: &TrackId) -> Option<&dyn MusicProvider> {
        match id {
            TrackId::Local(_) => Some(self.local_provider.as_ref()),
            TrackId::Provider(_) => self.active.map(|index| self.providers[index].as_ref()),
            TrackId::Side(side) => self
                .providers
                .iter()
                .find(|provider| provider.slug() == &*side.slot)
                .map(AsRef::as_ref),
            TrackId::Station(_) => None,
        }
    }

    pub fn authenticated(&self) -> bool {
        self.authenticated
    }

    /// Whether the active session is an anonymous guest session rather than an authenticated account.
    pub fn guest(&self) -> bool {
        self.client.is_some() && !self.authenticated
    }

    /// The id of the signed-in account, for telling what it wrote. A guest and an offline run
    /// have none.
    pub fn own_id(&self) -> Option<&str> {
        let SessionState::SignedIn(profile) = &self.state else {
            return None;
        };
        let signed = !self.local_only && !self.guest() && !profile.id.is_empty();
        signed.then_some(profile.id.as_str())
    }

    /// The id of the signed-in account's own page, on a provider that keeps a page for every
    /// account. A guest and an offline run have none.
    pub fn own_page(&self) -> Option<&str> {
        let SessionState::SignedIn(profile) = &self.state else {
            return None;
        };
        let kept = self.features.has::<AccountPages>();
        let shown = !self.local_only && !self.guest() && kept;
        (shown && !profile.id.is_empty()).then_some(profile.id.as_str())
    }

    /// What the provider of `shelf` can do beyond listing and playing. Nothing is offered while
    /// that shelf has no provider, which is what the empty set means.
    pub fn features_of(&self, shelf: Shelf) -> &Features {
        match shelf {
            Shelf::Streaming => &self.features,
            Shelf::Local => &self.local_features,
        }
    }

    /// The stream levels the signed-in provider serves. The playback factory's come first when it
    /// names any, since a provider with a second engine serves other levels through it.
    pub fn qualities(&self) -> &'static [Offer] {
        self.playback
            .as_ref()
            .and_then(|playback| playback.qualities())
            .or_else(|| {
                self.features
                    .get::<Qualities>()
                    .map(|qualities| qualities.0)
            })
            .unwrap_or(&[])
    }

    /// Whether the signed-in provider downloads tracks with the engine now in use.
    pub fn downloads(&self) -> bool {
        self.features.has::<Downloads>()
            && self
                .playback
                .as_ref()
                .is_none_or(|playback| playback.downloads())
    }

    pub fn is_pending(&self) -> bool {
        matches!(
            self.state,
            SessionState::Restoring | SessionState::Authorizing(_)
        )
    }

    pub fn first_sign_in(&self) -> bool {
        matches!(self.state, SessionState::Authorizing(_))
            && !self.falling_back
            && !self.local_only
            && self.resume.is_none()
            && self.client.is_none()
    }

    /// Tears the live session down and opens the stored sign-in again, after a change to what
    /// the stored account reads — the Subsonic library it is scoped to. The library, search,
    /// genres and home all reload on the sign-in that follows, and nothing the old client
    /// answered can arrive afterwards. A restore still under way is dropped and started over, so
    /// it cannot install a client built for the previous choice.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        if matches!(self.state, SessionState::Authorizing(_)) || self.active.is_none() {
            return;
        }
        if let Some(index) = self.active {
            self.clients.forget(&*self.providers[index]);
            self.paces.forget(self.providers[index].slug());
        }
        self.release(cx);
        self.restore(cx);
    }

    /// The provider whose stored account can be limited to some libraries of its server: the one
    /// in use when it can, otherwise the first such account. A guest session has no account to
    /// limit.
    fn library_provider(&self) -> Option<&Arc<dyn MusicProvider>> {
        let scoped = |provider: &&Arc<dyn MusicProvider>| {
            provider.has_libraries() && provider.stored() && !provider.stored_guest()
        };
        self.active
            .map(|index| &self.providers[index])
            .filter(scoped)
            .or_else(|| self.providers.iter().find(scoped))
    }

    /// The slug of the account the library choice applies to, `None` when no stored account
    /// can be limited.
    pub fn library_slug(&self) -> Option<&'static str> {
        self.library_provider().map(|provider| provider.slug())
    }

    /// Whether a stored account can be limited to some libraries of its server.
    pub fn offers_libraries(&self) -> bool {
        self.library_provider().is_some()
    }

    /// The libraries the stored account reads, empty for the whole server. It reads what is
    /// stored and asks the server nothing.
    pub fn chosen_libraries(&self) -> Vec<Library> {
        self.library_provider()
            .map_or_else(Vec::new, |provider| provider.chosen_libraries())
    }

    /// The libraries the last read found, or why it failed. `None` while the read is under way.
    pub fn libraries(&self) -> Option<&Result<Libraries, String>> {
        self.libraries.as_ref()
    }

    /// Asks the stored account's server for its libraries, dropping any answer already held.
    pub fn load_libraries(&mut self, cx: &mut Context<Self>) {
        self.libraries = None;
        self.libraries_task = None;
        let Some(provider) = self.library_provider().cloned() else {
            cx.notify();
            return;
        };
        let io = self.io.clone();
        self.libraries_task = Some(cx.spawn(async move |this, cx| {
            let read = join(io.spawn(async move { provider.libraries().await })).await;
            this.update(cx, |this, cx| {
                this.libraries = Some(read.map_err(|error| format!("{error:#}")));
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    /// Drops the libraries read for the picker and stops a read under way.
    pub fn forget_libraries(&mut self, cx: &mut Context<Self>) {
        self.libraries = None;
        self.libraries_task = None;
        cx.notify();
    }

    /// Keeps the stored account's library choice, the whole server when `libraries` is empty,
    /// and rebuilds the session around it when that account is the one in use. A stored account
    /// that is not in use picks the choice up when it next signs in. Fails when the choice
    /// cannot be kept.
    pub fn choose_libraries(
        &mut self,
        libraries: Vec<Library>,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        let Some(provider) = self.library_provider().cloned() else {
            anyhow::bail!("no stored account can be limited to a library");
        };
        provider.choose_libraries(libraries)?;
        self.forgotten.push(provider.slug());
        if self.provider_slug() == Some(provider.slug()) {
            self.reload(cx);
        }
        cx.notify();
        Ok(())
    }

    /// Opens the active provider's stored sign-in. With no provider remembered the first account
    /// stored opens, and without one the sign-in page comes up. An account that cannot be opened
    /// hands over to the next provider with an account stored and then to a guest session.
    pub fn restore(&mut self, cx: &mut Context<Self>) {
        if self.is_pending() {
            return;
        }
        if self.local_only {
            return self.use_local(cx);
        }
        self.passed.clear();
        let kept = self
            .active
            .or_else(|| self.providers.iter().position(|provider| provider.stored()));
        let Some(active) = kept else {
            self.state = SessionState::SignedOut;
            cx.notify();
            cx.emit(SessionEvent::SignedOut);
            return;
        };
        self.restore_at(active, cx);
    }

    fn restore_at(&mut self, index: usize, cx: &mut Context<Self>) {
        self.active = Some(index);
        // In offline mode the account is not reached at all. Going online tries it again.
        if self.settings.read(cx).offline_mode() && self.providers[index].stored() {
            log::info!("session: offline mode is on, carrying on offline");
            return self.carry_on_offline(offline_mode(), cx);
        }
        self.state = SessionState::Restoring;
        cx.notify();

        let opening = self.open(index, self.patience());
        let io = self.io.clone();
        self.task = Some(cx.spawn(async move |this, cx| {
            let restored = join(io.spawn(opening)).await;

            this.update(cx, |this, cx| match restored {
                Ok(Some(session)) => this.signed_in(session, index, cx),
                Ok(None) => this.fall_back(index, None, cx),
                // An account that is only out of reach is kept, and the app carries on offline.
                Err(error) if Failure::new(&error).offline() && this.stored_active() => {
                    this.failed(&error, cx)
                }
                Err(error) => this.fall_back(index, Some(&error), cx),
            })
            .ok();
        }));
    }

    /// Moves past a provider whose stored sign-in did not open, to the next provider with an
    /// account stored, or failing that to a guest session. A provider with nothing stored only
    /// hands over to another stored account, since there was no account to lose. The provider
    /// keeps its error for the settings page, and a toast says it could not sign back in, or that
    /// the provider invalidated the session when it refused the stored sign-in outright. With
    /// nowhere to go the session ends on the sign-in page.
    fn fall_back(&mut self, failed: usize, error: Option<&Error>, cx: &mut Context<Self>) {
        let provider = self.providers[failed].clone();
        self.look_up_sides();
        self.passed.push(failed);
        let next = self
            .providers
            .iter()
            .enumerate()
            .find(|(index, provider)| provider.stored() && !self.passed.contains(index))
            .map(|(index, _)| index);
        let lost_account = error.is_some() || provider.stored();
        if !provider.stored() {
            self.forgotten.push(provider.slug());
            cx.notify();
        }
        let guest = self
            .providers
            .iter()
            .enumerate()
            .find(|(index, provider)| {
                lost_account
                    && !self.passed.contains(index)
                    && provider
                        .sign_in_options()
                        .iter()
                        .any(|option| matches!(option, SignIn::Anonymous))
            })
            .map(|(_, provider)| provider.slug());

        if next.is_none() && guest.is_none() {
            match error {
                Some(error) => self.failed(error, cx),
                None => {
                    self.state = SessionState::SignedOut;
                    cx.notify();
                    cx.emit(SessionEvent::SignedOut);
                }
            }
            return;
        }

        match error {
            Some(error) => {
                log::warn!(
                    "session: cannot restore {}, falling back: {error:#}",
                    provider.name()
                );
                self.error = Some((failed, Failure::new(error)));
                Toasts::with_detail(
                    Outcome::Failed,
                    "toast-restore-failed",
                    Some(provider.name().into()),
                    format!("{error:#}"),
                    cx,
                );
            }
            None if provider.stored() => {
                log::warn!(
                    "session: {} refused its stored sign-in, falling back",
                    provider.name()
                );
                let toast = Toast::new(Outcome::Failed, "toast-session-invalidated")
                    .name(provider.name())
                    .open("toast-sign-in", Target::ProviderSettings)
                    .lasting();
                Toasts::post(toast, cx);
            }
            None => log::debug!(
                "session: {} has nothing stored, falling back",
                provider.name()
            ),
        }
        // The failed provider's library goes with it, as it would on the sign-in page.
        self.client = None;
        self.catalog = None;
        self.playback = None;
        self.features = Features::default();
        self.state = SessionState::SignedOut;
        self.tell_seats(cx);
        cx.emit(SessionEvent::SignedOut);

        if let Some(index) = next {
            return self.restore_at(index, cx);
        }
        if let Some(slug) = guest {
            // A sign-in only starts from a settled state, and nothing renders in between.
            self.state = SessionState::SignedOut;
            self.start_sign_in(slug, SignIn::Anonymous, SecretInput::Browser, cx);
            self.falling_back = true;
        }
    }

    pub fn sign_in(&mut self, slug: &str, method: SignIn, cx: &mut Context<Self>) {
        self.start_sign_in(slug, method, SecretInput::Browser, cx);
    }

    pub fn sign_in_with_cookies(&mut self, slug: &str, cx: &mut Context<Self>) {
        self.start_sign_in(slug, SignIn::Secret, SecretInput::Manual, cx);
    }

    fn start_sign_in(
        &mut self,
        slug: &str,
        method: SignIn,
        secret_input: SecretInput,
        cx: &mut Context<Self>,
    ) {
        if self.is_pending() {
            return;
        }
        let Some(index) = self
            .providers
            .iter()
            .position(|provider| provider.slug() == slug)
        else {
            return;
        };
        self.resume = match &self.state {
            SessionState::SignedIn(_) | SessionState::Offline(_) => {
                self.active.map(|active| Resume {
                    index: active,
                    state: self.state.clone(),
                    location: self.providers[active].location(),
                })
            }
            _ => None,
        };
        self.error = None;
        self.free_side(index);
        self.paces.forget(self.providers[index].slug());
        self.falling_back = false;
        self.awaiting = Some(index);
        self.state = SessionState::Authorizing(None);
        cx.notify();

        let (input_tx, input_rx) = tokio::sync::mpsc::unbounded_channel::<String>();
        self.input = Some(input_tx);
        let (prompt_tx, mut prompt_rx) = tokio::sync::mpsc::unbounded_channel::<SignInPrompt>();
        self.prompt_task = Some(cx.spawn(async move |this, cx| {
            while let Some(prompt) = prompt_rx.recv().await {
                this.update(cx, |this, cx| {
                    if matches!(this.state, SessionState::Authorizing(_)) {
                        let secret = matches!(prompt, SignInPrompt::Secret);
                        let page = match &prompt {
                            SignInPrompt::Window(url) => Some(url.clone()),
                            _ => None,
                        };
                        // A page the sign-in finished on has done its part once anything
                        // else is asked.
                        if page.is_none() {
                            this.window = None;
                            this.window_task = None;
                        }
                        this.state = SessionState::Authorizing(Some(prompt));
                        cx.notify();
                        if secret && matches!(secret_input, SecretInput::Browser) {
                            this.open_window(cx);
                        }
                        if let Some(url) = page {
                            this.open_page(url, cx);
                        }
                    }
                })
                .ok();
            }
        }));
        let prompt: PromptSink = Arc::new(move |prompt| {
            prompt_tx.send(prompt).ok();
        });

        let provider = self.providers[index].clone();
        let own_server = matches!(method, SignIn::Credentials { .. });
        let signing = self.clients.sign_in(&*self.providers[index], async move {
            provider.sign_in(method, prompt, input_rx).await
        });
        let request = self.io.spawn(signing);
        let abort = DropGuard::new(request.abort_handle(), |handle: AbortHandle| handle.abort());
        self.task = Some(cx.spawn(async move |this, cx| {
            let _abort = abort;
            let authorized = join(request).await;

            this.update(cx, |this, cx| {
                this.prompt_task = None;
                this.input = None;
                this.window = None;
                match authorized {
                    Ok(session) => this.signed_in(session, index, cx),
                    Err(error) if own_server => this.failed(&unanswered(error), cx),
                    Err(error) => this.failed(&error, cx),
                }
            })
            .ok();
        }));
    }

    pub fn cancel_sign_in(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.state, SessionState::Authorizing(_)) {
            return;
        }
        if let Some(index) = self.awaiting {
            self.providers[index].abandon();
        }
        self.task = None;
        self.prompt_task = None;
        self.input = None;
        self.window = None;
        self.window_task = None;
        self.awaiting = None;
        self.error = None;
        if let Some(resume) = self.resume.take() {
            self.active = Some(resume.index);
            self.state = resume.state;
            cx.notify();
            return;
        }
        if self.local_only {
            return self.back_to_local(cx);
        }
        self.state = SessionState::SignedOut;
        cx.notify();
        cx.emit(SessionEvent::SignedOut);
    }

    /// Opens the browser window for the secret prompt now showing. The window answers the prompt
    /// itself once the user is through; closing it cancels the sign-in.
    fn open_window(&mut self, cx: &mut Context<Self>) {
        if !matches!(
            self.state,
            SessionState::Authorizing(Some(SignInPrompt::Secret))
        ) || self.window.is_some()
        {
            return;
        }
        let Some(index) = self.awaiting else {
            return;
        };
        let provider = &self.providers[index];
        let Some(sign_in) = provider.web_sign_in() else {
            return;
        };
        let target = webview::Target {
            url: sign_in.url.to_string(),
            landing: sign_in.landing.to_string(),
            domain: sign_in.domain.to_string(),
            proof: sign_in.proof.iter().map(ToString::to_string).collect(),
            title: t!("login-choose-title", provider = provider.name()).to_string(),
            agent: sign_in.agent.map(str::to_owned),
            engine_agent: sign_in.engine_agent,
            script: None,
            style: sign_in.style.map(str::to_owned),
            shown: true,
            sign_in: true,
        };
        match webview::Page::open(target) {
            Ok(login) => self.window = Some(login),
            Err(error) => {
                log::warn!("session: cannot open the sign-in window: {error:#}");
                // Dropping the provider's task closes its prompt channel, which ends the prompt
                // task on its own; this runs inside that task, so it must not drop it here.
                self.task = None;
                self.input = None;
                return self.failed(&unopened(error), cx);
            }
        }
        self.window_task = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(WINDOW_POLL).await;
                let open = this.update(cx, |this, cx| {
                    let Some(login) = this.window.as_mut() else {
                        return false;
                    };
                    match login.poll() {
                        webview::Poll::Pending => true,
                        webview::Poll::Closed => {
                            let failure = login.failure();
                            this.window = None;
                            match failure {
                                Some(reason) => {
                                    this.task = None;
                                    this.input = None;
                                    this.failed(&unopened(Error::msg(reason)), cx);
                                }
                                None => this.cancel_sign_in(cx),
                            }
                            false
                        }
                        webview::Poll::Cookies(header) => {
                            this.window = None;
                            this.submit_input(header, cx);
                            false
                        }
                    }
                });
                if !open.unwrap_or(false) {
                    break;
                }
            }
        }));
    }

    /// Opens a page the provider's sign-in finishes on. The window has no cookies to wait for:
    /// the provider sees the sign-in end by itself and that closes it, and closing it first
    /// cancels the sign-in. Where there is no browser window to open, the page opens in the
    /// listener's browser and its address is offered to copy.
    fn open_page(&mut self, url: String, cx: &mut Context<Self>) {
        if self.window.is_some() {
            return;
        }
        let Some(index) = self.awaiting else {
            return;
        };
        let target = webview::Target {
            url: url.clone(),
            landing: url.clone(),
            domain: url
                .split_once("://")
                .map_or(url.as_str(), |(_, rest)| rest)
                .split(['/', '?', '#'])
                .next()
                .unwrap_or_default()
                .to_owned(),
            proof: Vec::new(),
            title: t!(
                "login-window-title",
                provider = self.providers[index].name()
            )
            .to_string(),
            agent: None,
            engine_agent: false,
            script: None,
            style: None,
            shown: true,
            sign_in: true,
        };
        let opened = match webview::supported() {
            true => webview::Page::open(target),
            false => Err(anyhow::anyhow!("this system has no browser window")),
        };
        match opened {
            Ok(page) => self.window = Some(page),
            Err(error) => {
                log::warn!("session: cannot open the sign-in window: {error:#}");
                return self.leave_for_browser(url, cx);
            }
        }
        self.window_task = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(WINDOW_POLL).await;
                let open = this.update(cx, |this, cx| {
                    let Some(page) = this.window.as_mut() else {
                        return false;
                    };
                    match page.poll() {
                        webview::Poll::Pending => true,
                        webview::Poll::Closed => {
                            let failed = page.failure().is_some();
                            this.window = None;
                            match failed {
                                true => this.leave_for_browser(url.clone(), cx),
                                false => this.cancel_sign_in(cx),
                            }
                            false
                        }
                        webview::Poll::Cookies(_) => {
                            this.window = None;
                            false
                        }
                    }
                });
                if !open.unwrap_or(false) {
                    break;
                }
            }
        }));
    }

    fn leave_for_browser(&mut self, url: String, cx: &mut Context<Self>) {
        cx.open_url(&url);
        self.state = SessionState::Authorizing(Some(SignInPrompt::Url(url)));
        cx.notify();
    }

    pub fn submit_input(&mut self, text: String, cx: &mut Context<Self>) {
        if let Some(input) = &self.input {
            self.window = None;
            input.send(text).ok();
            if let SessionState::Authorizing(Some(
                SignInPrompt::Secret | SignInPrompt::Accounts(..),
            )) = &self.state
            {
                self.state = SessionState::Authorizing(None);
                cx.notify();
            }
        }
    }

    pub fn sign_out(&mut self, cx: &mut Context<Self>) {
        if self.local_only {
            self.settings
                .update(cx, |settings, cx| settings.set_provider(None, cx));
            self.release(cx);
            return;
        }
        let target = self.active.or(self.awaiting);
        let pending = self.awaiting;
        if let Some(awaiting) = pending.filter(|index| Some(*index) != target) {
            self.providers[awaiting].abandon();
        }
        if let Some(index) = target {
            self.clients.forget(&*self.providers[index]);
            self.paces.forget(self.providers[index].slug());
            self.providers[index].sign_out();
            self.look_up_sides();
            self.forgotten.push(self.providers[index].slug());
        }
        let _sides = std::mem::take(&mut self.sides);
        self.release(cx);
        let remaining = self.providers.iter().enumerate().find(|(index, provider)| {
            Some(*index) != target && Some(*index) != pending && provider.stored()
        });
        match remaining {
            Some((index, _)) => {
                self.active = Some(index);
                self.restore(cx);
            }
            None => self
                .settings
                .update(cx, |settings, cx| settings.set_provider(None, cx)),
        }
    }

    /// Whether the active provider has an account stored, which is what tells a failed restore
    /// from a user who signed out.
    fn stored_active(&self) -> bool {
        self.active
            .is_some_and(|index| self.providers[index].stored())
    }

    /// Lets go of the live account when offline mode turns on, leaving the session where a launch
    /// in offline mode would put it. A sign-in in progress and an account with nothing stored
    /// are left alone.
    pub fn go_offline(&mut self, cx: &mut Context<Self>) {
        self.release_sides(cx);
        let live = matches!(
            self.state,
            SessionState::SignedIn(_) | SessionState::Restoring
        );
        if !live || !self.stored_active() {
            return;
        }
        log::info!("session: offline mode is on, letting go of the account");
        if matches!(self.state, SessionState::Restoring)
            && let Some(index) = self.active
        {
            self.clients.give_up(&*self.providers[index]);
        }
        self.task = None;
        self.watch = None;
        self.reconnect = None;
        self.reconnecting = false;
        self.attempt = 0;
        self.client = None;
        self.lease = None;
        self.catalog = None;
        self.shape = Shape::Saved;
        self.authenticated = false;
        self.features = Features::default();
        self.carry_on_offline(offline_mode(), cx);
        cx.emit(SessionEvent::WentOffline);
    }

    /// Tries the stored account again once the network is back, for a run that started without
    /// one. Anything but a run held up by the network is left alone.
    pub fn restore_if_offline(&mut self, cx: &mut Context<Self>) {
        if matches!(self.state, SessionState::Offline(_)) {
            self.restore(cx);
        }
    }

    fn release(&mut self, cx: &mut Context<Self>) {
        self.task = None;
        self.watch = None;
        self.reconnect = None;
        self.reconnecting = false;
        self.attempt = 0;
        self.prompt_task = None;
        self.input = None;
        self.window = None;
        self.window_task = None;
        self.awaiting = None;
        self.resume = None;
        self.sides.clear();
        self.client = None;
        self.lease = None;
        self.catalog = None;
        self.playback = None;
        self.shape = Shape::Saved;
        self.authenticated = false;
        self.features = Features::default();
        self.local_only = false;
        self.state = SessionState::SignedOut;
        cx.notify();
        cx.emit(SessionEvent::SignedOut);
    }

    fn signed_in(&mut self, session: Arc<Live>, index: usize, cx: &mut Context<Self>) {
        if self.joins_beside(&session, index, cx) {
            return self.seat_beside(session, index, cx);
        }
        let local = self.local_only;
        self.local_only = false;
        let location = self.providers[index].location();
        let unknown = self.awaiting.is_some() && self.resume.is_none();
        let replaced = self.resume.take().is_some_and(|resume| {
            resume.index != index
                || resume.location != location
                || match resume.state {
                    SessionState::SignedIn(profile) => profile.id != session.profile.id,
                    _ => false,
                }
        });
        if local || replaced {
            self.drop_previous_session(cx);
        }
        if unknown || replaced {
            self.forgotten.push(self.providers[index].slug());
        }
        self.active = Some(index);
        self.awaiting = None;
        // A provider passed over on the way here keeps its error until it signs in again.
        self.error = self.error.take().filter(|(failed, _)| *failed != index);
        self.passed.clear();
        let slug = self.providers[index].slug();
        self.look_up_sides();
        self.keep_spares();
        self.settings.update(cx, |settings, cx| {
            settings.set_provider(Some(slug), cx);
        });
        self.catalog = Some(self.streaming_catalog(session.api.clone(), &session.features));
        self.take_up(&session);
        self.state = SessionState::SignedIn(session.profile.clone());
        self.lease = Some(session);
        self.attempt = 0;
        self.start_heartbeat(cx);
        cx.notify();
        cx.emit(SessionEvent::SignedIn);
    }

    fn take_up(&mut self, session: &Live) {
        self.client = Some(session.api.clone());
        self.playback = Some(session.playback.clone());
        self.shape = session.shape;
        self.authenticated = session.authenticated;
        self.features = session.features.clone();
    }

    fn drop_previous_session(&mut self, cx: &mut Context<Self>) {
        self.sides.clear();
        self.client = None;
        self.lease = None;
        self.catalog = None;
        self.playback = None;
        self.shape = Shape::Saved;
        self.authenticated = false;
        self.features = Features::default();
        self.watch = None;
        self.reconnect = None;
        self.reconnecting = false;
        self.attempt = 0;
        self.tell_seats(cx);
        cx.emit(SessionEvent::SignedOut);
    }

    fn start_heartbeat(&mut self, cx: &mut Context<Self>) {
        self.watch = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(HEARTBEAT).await;
                if this
                    .update(cx, |this, cx| this.reconnect_if_stale(cx))
                    .is_err()
                {
                    return;
                }
            }
        }));
    }

    pub fn reconnect_if_stale(&mut self, cx: &mut Context<Self>) -> bool {
        if self.reconnecting {
            return true;
        }
        if !matches!(self.state, SessionState::SignedIn(_)) {
            return false;
        }
        let Some(client) = &self.client else {
            return false;
        };
        if client.alive() {
            self.attempt = 0;
            return false;
        }
        let Some(active) = self.active else {
            return false;
        };
        let wait = BACKOFF[self.attempt.min(BACKOFF.len() - 1)];
        self.attempt += 1;
        self.reconnecting = true;
        log::warn!(
            "session: the {} session went stale, reconnecting in {}s",
            self.providers[active].name(),
            wait.as_secs()
        );
        let io = self.io.clone();
        self.reconnect = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let Ok(opening) = this.update(cx, |this, _| this.open(active, Duration::ZERO)) else {
                return;
            };
            let restored = join(io.spawn(opening)).await;
            this.update(cx, |this, cx| {
                this.reconnecting = false;
                // A sign-in started meanwhile owns the session now, so a late answer about the
                // old account must not end it.
                let owned =
                    this.active == Some(active) && matches!(this.state, SessionState::SignedIn(_));
                match restored {
                    Ok(Some(session)) => this.reconnected(session, cx),
                    Ok(None) if owned && !this.stored_active() => {
                        log::warn!("session: nothing stored to reconnect with, ending the session");
                        this.forgotten.extend(this.provider_slug());
                        this.release(cx);
                    }
                    Ok(None) => log::warn!("session: cannot reconnect yet, will try again"),
                    Err(error) => {
                        let failure = Failure::new(&error);
                        match owned && failure.problem == Some(SignInProblem::Credentials) {
                            true => {
                                log::warn!("session: the account was refused, ending the session");
                                this.release(cx);
                                this.state = SessionState::Failed(failure);
                                cx.notify();
                            }
                            false => log::warn!("session: cannot reconnect: {error:#}"),
                        }
                    }
                }
            })
            .ok();
        }));
        true
    }

    /// The catalog of the active streaming provider, which keeps every playlist it reads whole.
    fn streaming_catalog(&self, api: Arc<dyn MusicApi>, features: &Features) -> Arc<CatalogSource> {
        let catalog = CatalogSource::new(api, features);
        Arc::new(match self.provider_slug() {
            Some(slug) => catalog.keeping_playlists(slug),
            None => catalog,
        })
    }

    fn reconnected(&mut self, session: Arc<Live>, cx: &mut Context<Self>) {
        self.attempt = 0;
        self.catalog = Some(self.streaming_catalog(session.api.clone(), &session.features));
        self.take_up(&session);
        self.lease = Some(session);
        log::debug!("session: reconnected");
        cx.notify();
        cx.emit(SessionEvent::Reconnected);
    }

    /// Keeps the stored account without reaching it, so the app runs on what the library kept
    /// and on the downloads, which still play through an engine built from the stored sign-in
    /// alone.
    fn carry_on_offline(&mut self, failure: Failure, cx: &mut Context<Self>) {
        // A provider may need the runtime to build its offline engine.
        let _runtime = self.io.handle().enter();
        self.playback = self
            .active
            .and_then(|active| self.providers[active].offline_playback());
        self.state = SessionState::Offline(failure);
        cx.notify();
    }

    fn failed(&mut self, error: &Error, cx: &mut Context<Self>) {
        let failure = Failure::new(error);
        self.look_up_sides();
        if let Some(failed) = self.awaiting.or(self.active) {
            self.error = Some((failed, failure.clone()));
        }
        // Only a restore may end up offline. A sign-in the user is watching says what went
        // wrong on the page they started it from, since a mistyped address reads the same as a
        // lost connection and must not stop the account still in use.
        let restoring = self.awaiting.is_none();
        if restoring {
            Network::failed(&format!("{error:#}"), cx);
        }
        self.awaiting = None;
        if let Some(resume) = self.resume.take() {
            self.active = Some(resume.index);
            self.state = resume.state;
            cx.notify();
            return;
        }
        if self.local_only {
            return self.back_to_local(cx);
        }
        if restoring && failure.offline() && self.stored_active() {
            log::warn!("session: the account could not be reached, carrying on offline");
            return self.carry_on_offline(failure, cx);
        }
        self.client = None;
        self.catalog = None;
        self.playback = None;
        self.features = Features::default();
        self.state = SessionState::Failed(failure);
        cx.notify();
        cx.emit(SessionEvent::SignedOut);
    }

    fn restore_local(&mut self, cx: &mut Context<Self>) {
        if self.local_folders.is_empty() && !self.keeps_files(cx) {
            return;
        }
        self.rescan_local(ScanDepth::Quick, cx);
    }

    /// Whether the local library scans `path`, because it is a configured music folder or sits
    /// inside one. Only a scanned file reaches the library, so anything else is beyond its
    /// reach until the folder is added.
    pub fn scans(&self, path: &Path) -> bool {
        let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        self.local_folders.iter().any(|folder| {
            let folder = std::fs::canonicalize(folder).unwrap_or_else(|_| folder.clone());
            path.starts_with(&folder)
        })
    }

    /// Adds a folder to the local library, then rescans every configured folder together so
    /// artists and albums that span more than one root merge into one, seamlessly.
    pub fn add_local_folder(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.add_local_folders(vec![path], cx);
    }

    /// Same as [`Session::add_local_folder`], for a batch picked in one native dialog.
    pub fn add_local_folders(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        let mut folders = self.local_folders.clone();
        let mut covered = None;
        for path in paths {
            if let Some(existing) = covering(&folders, &path) {
                log::warn!(
                    "session: {} overlaps an already-added local folder",
                    path.display()
                );
                covered.get_or_insert_with(|| folder_name(existing));
                continue;
            }
            self.local_order.retain(|existing| existing != &path);
            replace_inside(&mut self.local_order, &path);
            replace_inside(&mut folders, &path);
        }
        if let Some(name) = covered {
            Toasts::about(Outcome::Plain, "toast-folder-covered", name, cx);
        }
        if folders == self.local_folders {
            return;
        }
        self.set_local_folders(folders, ScanDepth::Changed, cx);
    }

    /// Drops a folder from the local library and offers to put it back.
    pub fn remove_local_folder(&mut self, path: &Path, cx: &mut Context<Self>) {
        let Some(at) = self
            .local_folders
            .iter()
            .position(|existing| existing == path)
        else {
            return;
        };
        let mut folders = self.local_folders.clone();
        let removed = folders.remove(at);
        self.set_local_folders(folders, ScanDepth::Changed, cx);

        let session = cx.entity().downgrade();
        let toast = Toast::new(Outcome::Plain, "toast-folder-removed")
            .name(folder_name(&removed))
            .undo(move |cx| {
                let removed = removed.clone();
                session
                    .update(cx, |session, cx| {
                        session.restore_local_folder(removed, at, cx)
                    })
                    .ok();
            });
        Toasts::post(toast, cx);
    }

    /// Puts a folder the user just removed back where it was in the list. A folder gone from
    /// disk is reported instead, and one that overlaps a folder added since is left alone.
    fn restore_local_folder(&mut self, path: PathBuf, at: usize, cx: &mut Context<Self>) {
        if !path.is_dir() {
            Toasts::about(
                Outcome::Warning,
                "toast-folder-missing",
                folder_name(&path),
                cx,
            );
            return;
        }
        if self
            .local_folders
            .iter()
            .any(|existing| overlaps(existing, &path))
        {
            return;
        }
        let mut folders = self.local_folders.clone();
        let position = self.local_order.iter().position(|known| known == &path);
        let at = position
            .and_then(|position| {
                folders.iter().position(|folder| {
                    self.local_order
                        .iter()
                        .position(|known| known == folder)
                        .is_some_and(|rank| rank > position)
                })
            })
            .unwrap_or_else(|| match position {
                Some(_) => folders.len(),
                None => at.min(folders.len()),
            });
        folders.insert(at, path);
        self.set_local_folders(folders, ScanDepth::Changed, cx);
    }

    /// Rescans every configured local folder without changing the list, e.g. after files
    /// changed on disk or a tag was edited. Only a scan of at least `Changed` depth notices an
    /// edit made behind Sonora's back, and only such a scan reports its end in a toast.
    pub fn rescan_local(&mut self, depth: ScanDepth, cx: &mut Context<Self>) {
        self.set_local_folders(self.local_folders.clone(), depth, cx);
    }

    /// Points the local library at `folders` and scans them. A scan already under way is
    /// cancelled first: its folders may be the ones just removed, and two scans would only
    /// fight over the same disk. The new scan goes as deep as the deepest one still pending.
    fn set_local_folders(
        &mut self,
        folders: Vec<PathBuf>,
        depth: ScanDepth,
        cx: &mut Context<Self>,
    ) {
        let ticket = music::progress::reserve();
        if let Some(warning) = self.local_warning.take() {
            Toasts::close(warning, cx);
        }
        self.local_revision = self.local_revision.wrapping_add(1);
        let revision = self.local_revision;
        self.local_task = None;
        self.local_watch = None;
        self.local_folders = folders.clone();
        self.settings.update(cx, |settings, cx| {
            settings.set_local_folders(folders.clone(), cx)
        });
        self.scan_depth = self.scan_depth.max(depth);
        let bare = folders.is_empty();
        self.bare_files = bare && self.keeps_files(cx);
        self.files_opening = !bare || self.bare_files;
        if bare && !self.bare_files {
            self.scanning = false;
            self.scan_depth = ScanDepth::Quick;
            self.local_provider.sign_out();
            self.local_folders = Vec::new();
            self.settings.update(cx, |settings, cx| {
                settings.set_local_folders(Vec::new(), cx)
            });
            self.local_client = None;
            self.local_tracks.clear();
            self.local_report = ScanReport::default();
            self.local_catalog = None;
            self.local_features = Features::default();
            self.local_task = None;
            cx.notify();
            cx.emit(SessionEvent::LocalChanged);
            return;
        }

        let provider = self.local_provider.clone();
        let io = self.io.clone();
        let depth = self.scan_depth;
        self.scanning = !bare;
        cx.notify();
        self.local_task = Some(cx.spawn(async move |this, cx| {
            let signed_in = join(io.spawn(async move {
                let session = provider.scan(folders, ticket, depth).await?;
                let tracks: HashMap<TrackId, Track> = session
                    .api
                    .all_tracks()
                    .await?
                    .into_iter()
                    .filter_map(|track| Some((track.id.clone()?, track)))
                    .collect();
                let report = session.api.scan_report();
                anyhow::Ok((session, tracks, report))
            }))
            .await;

            this.update(cx, |this, cx| {
                if this.local_revision != revision {
                    return;
                }
                this.scanning = false;
                this.files_opening = false;
                let asked = std::mem::take(&mut this.scan_depth) >= ScanDepth::Changed;
                match signed_in {
                    Ok((session, tracks, report)) => {
                        let songs = tracks.len();
                        this.local_tracks = tracks;
                        this.local_report = report;
                        if !this.local_report.issues.is_empty() {
                            for issue in &this.local_report.issues {
                                log::warn!("session: local scan: {issue}");
                            }
                            this.local_warning = Some(Toasts::post(
                                Toast::new(Outcome::Warning, "toast-scan-issues")
                                    .count(this.local_report.issues.len())
                                    .detail(this.local_report.issues.join("\n"))
                                    .open("settings-music-folders", Target::MusicFolders),
                                cx,
                            ));
                        }
                        this.local_signed_in(session, cx);
                        this.watch_local_folders(cx);
                        // the queue reads the fresh tags as it hears `LocalChanged`, which is
                        // handled before this, so the second copy of the library goes after it
                        let io = this.io.clone();
                        let session = cx.weak_entity();
                        cx.defer(move |cx| {
                            let tracks = session
                                .update(cx, |this, _| std::mem::take(&mut this.local_tracks))
                                .unwrap_or_default();
                            let trim = io.clone();
                            drop(io.spawn_blocking(move || {
                                drop(tracks);
                                trim.trim_heap_after_burst();
                            }));
                        });
                        if asked && !bare && this.local_report.issues.is_empty() {
                            Scan::global(cx).update(cx, |scan, cx| scan.finished(songs, cx));
                        }
                    }
                    Err(error) => {
                        log::warn!("session: cannot update local music folders: {error:#}");
                        this.local_warning = Some(Toasts::post(
                            Toast::new(Outcome::Failed, "toast-scan-failed")
                                .detail(format!("{error:#}")),
                            cx,
                        ));
                        cx.notify();
                    }
                }
            })
            .ok();
        }));
    }

    fn watch_local_folders(&mut self, cx: &mut Context<Self>) {
        let away = std::mem::take(&mut self.local_report.away);
        if away.is_empty() {
            return;
        }
        let io = self.io.clone();
        self.local_watch = Some(cx.spawn(async move |this, cx| {
            let last = FOLDER_CHECKS[FOLDER_CHECKS.len() - 1];
            for wait in FOLDER_CHECKS.into_iter().chain(std::iter::repeat(last)) {
                cx.background_executor().timer(wait).await;
                let folders = away.clone();
                let back = io.spawn_blocking(move || {
                    folders.iter().any(|folder| {
                        std::fs::metadata(folder).is_ok() && std::fs::read_dir(folder).is_ok()
                    })
                });
                if back.await.unwrap_or(false) {
                    log::info!("session: a music folder is back, scanning it");
                    this.update(cx, |this, cx| this.rescan_local(ScanDepth::Quick, cx))
                        .ok();
                    return;
                }
            }
        }));
    }

    /// Whether a local scan is under way right now.
    pub fn scanning(&self) -> bool {
        self.scanning
    }

    fn local_signed_in(&mut self, session: ProviderSession, cx: &mut Context<Self>) {
        self.local_catalog = Some(Arc::new(CatalogSource::new(
            session.api.clone(),
            &session.features,
        )));
        self.local_client = Some(session.api);
        if self.local_playback.is_none() {
            self.local_playback = Some(session.playback);
        }
        self.local_features = session.features;
        self.seat_files(cx);
        cx.notify();
        cx.emit(SessionEvent::LocalChanged);
    }
}

fn unopened(error: Error) -> Error {
    match cfg!(windows) {
        true => error.context(SignInFailure(SignInProblem::Window)),
        false => error,
    }
}

fn unanswered(error: Error) -> Error {
    match Failure::new(&error).offline() {
        true => error.context(SignInFailure(SignInProblem::Server)),
        false => error,
    }
}

/// The failure a session kept offline on purpose reports, which reads as a lost network.
fn offline_mode() -> Failure {
    Failure {
        problem: Some(SignInProblem::Network),
        summary: "offline mode is on".to_owned(),
        detail: None,
    }
}

/// The folder's own name for a toast, or the whole path when it has none, such as `/`.
/// What a folder is called in a message about it: its own name, or its whole path when it has
/// none, as a filesystem root does.
pub(crate) fn folder_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

/// Whether `a` and `b` are the same directory, or one contains the other — either way, scanning
/// both would double-count the tracks they share.
fn overlaps(a: &Path, b: &Path) -> bool {
    let a = std::fs::canonicalize(a).unwrap_or_else(|_| a.to_path_buf());
    let b = std::fs::canonicalize(b).unwrap_or_else(|_| b.to_path_buf());
    a == b || a.starts_with(&b) || b.starts_with(&a)
}

fn covering<'a>(folders: &'a [PathBuf], path: &Path) -> Option<&'a PathBuf> {
    folders.iter().find(|existing| {
        overlaps(existing, path) && (*existing == path || !existing.starts_with(path))
    })
}

fn replace_inside(folders: &mut Vec<PathBuf>, path: &Path) {
    let at = folders
        .iter()
        .position(|existing| existing.starts_with(path))
        .unwrap_or(folders.len());
    folders.retain(|existing| !existing.starts_with(path));
    folders.insert(at, path.to_path_buf());
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use anyhow::anyhow;
    use gpui::{AppContext as _, Entity, TestAppContext};
    use music::{
        InputSource, MusicProvider, PromptSink, ProviderSession, SignIn, SignInFailure,
        SignInProblem,
    };

    use super::clients::held_up;
    use super::{
        FOLDER_CHECKS, Failure, Session, SessionState, covering, replace_inside, unanswered,
    };
    use crate::playback::tests::Spotify;
    use crate::{AppSettings, Io};

    #[test]
    fn a_wider_folder_takes_the_place_of_the_ones_inside_it() {
        let root = tempfile::tempdir().unwrap();
        let at = |name: &str| root.path().join(name);
        for name in ["music/rock/live", "music/jazz", "other", "musical"] {
            std::fs::create_dir_all(at(name)).unwrap();
        }
        let mut folders: Vec<PathBuf> = ["other", "music/rock", "musical", "music/jazz"]
            .map(at)
            .into();

        for covered in ["music/rock", "music/rock/live"] {
            assert_eq!(covering(&folders, &at(covered)), Some(&at("music/rock")));
        }
        assert_eq!(covering(&folders, &at("music")), None);

        replace_inside(&mut folders, &at("music"));
        assert_eq!(folders, ["other", "music", "musical"].map(at));
        replace_inside(&mut folders, Path::new("elsewhere"));
        assert_eq!(folders.last(), Some(&PathBuf::from("elsewhere")));
    }

    #[gpui::test]
    fn a_music_folder_that_comes_back_is_scanned_once(cx: &mut TestAppContext) {
        cx.executor().allow_parking();
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("music");
        let io = Io::new().unwrap();
        cx.update(|cx| cx.set_global(io.clone()));
        let settings = cx.new(|_| AppSettings::scratch(root.path()));
        let session = cx.new(|cx| Session::new(Vec::new(), Arc::new(Spotify), settings, io, cx));
        session.update(cx, |session, cx| {
            session.local_folders = vec![folder.clone()];
            session.local_report.away = vec![folder.clone()];
            session.watch_local_folders(cx);
        });
        let check = |cx: &mut TestAppContext| {
            cx.executor().advance_clock(FOLDER_CHECKS[3]);
            for _ in 0..10 {
                cx.run_until_parked();
                std::thread::sleep(Duration::from_millis(2));
            }
            session.read_with(cx, |session, _| session.local_revision)
        };
        assert_eq!(check(cx), 0);

        std::fs::create_dir(&folder).unwrap();
        let start = Instant::now();
        while check(cx) == 0 {
            assert!(start.elapsed() < Duration::from_secs(60));
        }
        assert_eq!(check(cx), 1);
    }

    struct Service {
        slug: &'static str,
        stored: bool,
    }

    #[async_trait::async_trait]
    impl MusicProvider for Service {
        fn name(&self) -> &'static str {
            self.slug
        }

        fn slug(&self) -> &'static str {
            self.slug
        }

        fn sign_in_options(&self) -> Vec<SignIn> {
            vec![SignIn::Default, SignIn::Anonymous]
        }

        fn stored(&self) -> bool {
            self.stored
        }

        async fn restore(&self) -> anyhow::Result<Option<ProviderSession>> {
            Ok(None)
        }

        async fn sign_in(
            &self,
            _: SignIn,
            _: PromptSink,
            _: InputSource,
        ) -> anyhow::Result<ProviderSession> {
            std::future::pending().await
        }

        fn sign_out(&self) {}
    }

    struct Run {
        session: Entity<Session>,
        settings: Entity<AppSettings>,
        _root: tempfile::TempDir,
    }

    fn run(stored: bool, cx: &mut TestAppContext) -> Run {
        rustls::crypto::ring::default_provider()
            .install_default()
            .ok();
        cx.executor().allow_parking();
        let root = tempfile::tempdir().unwrap();
        let io = Io::new().unwrap();
        cx.update(|cx| cx.set_global(io.clone()));
        let settings = cx.new(|_| AppSettings::scratch(root.path()));
        let service =
            |slug, stored| -> Arc<dyn MusicProvider> { Arc::new(Service { slug, stored }) };
        let providers = vec![service("first", stored), service("second", false)];
        let files = service("files", false);
        let session = cx.new(|cx| Session::new(providers, files, settings.clone(), io, cx));
        Run {
            session,
            settings,
            _root: root,
        }
    }

    #[gpui::test]
    fn a_file_opened_with_no_account_brings_the_player_for_this_run_only(cx: &mut TestAppContext) {
        let fresh = run(false, cx);
        fresh
            .session
            .update(cx, |session, cx| session.play_files_signed_out(cx));
        fresh.session.read_with(cx, |session, _| {
            assert!(session.local_only());
            assert!(matches!(session.state(), SessionState::SignedIn(_)));
        });
        fresh
            .settings
            .read_with(cx, |settings, _| assert_eq!(settings.provider(), None));

        let kept = run(true, cx);
        kept.session.update(cx, |session, cx| {
            session.play_files_signed_out(cx);
            assert!(!session.local_only());
        });
    }

    #[gpui::test]
    fn only_a_sign_in_with_nothing_behind_it_is_the_first(cx: &mut TestAppContext) {
        let fresh = run(false, cx);
        fresh.session.update(cx, |session, cx| {
            assert!(!session.first_sign_in());
            session.sign_in("first", SignIn::Default, cx);
            assert!(session.first_sign_in());
            session.cancel_sign_in(cx);
            assert!(!session.first_sign_in());

            session.use_local(cx);
            session.sign_in("first", SignIn::Default, cx);
            assert!(!session.first_sign_in());
        });

        let lost = run(true, cx);
        lost.session.update(cx, |session, cx| {
            session.fall_back(0, None, cx);
            assert!(session.is_pending());
            assert!(!session.first_sign_in());
        });
    }

    #[test]
    fn a_service_that_is_down_keeps_the_account_and_is_tried_again() {
        let down = held_up(anyhow!(
            "Spotify token exchange returned 503 Service Unavailable"
        ));
        assert!(Failure::new(&down).offline());
        assert!(music::trouble::offline(&format!("{down:#}")));

        let refused =
            held_up(anyhow!("502 Bad Gateway").context(SignInFailure(SignInProblem::Credentials)));
        assert_eq!(
            Failure::new(&refused).problem,
            Some(SignInProblem::Credentials)
        );

        let unknown = held_up(anyhow!("the answer names no account"));
        assert_eq!(Failure::new(&unknown).problem, None);
    }

    #[test]
    fn a_server_that_never_answers_is_told_from_a_lost_network() {
        let problem = |error| Failure::new(&unanswered(error)).problem;
        assert_eq!(
            problem(anyhow!("could not reach the jellyfin server")),
            Some(SignInProblem::Server)
        );
        assert_eq!(
            problem(anyhow!("no answer").context(SignInFailure(SignInProblem::Password))),
            Some(SignInProblem::Password)
        );
        assert_eq!(problem(anyhow!("the username is empty")), None);
    }
}
