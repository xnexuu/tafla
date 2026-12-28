//! YouTube Music, through ytmusic: the browser cookie sign-in, the library and catalog, radio,
//! lyrics, and streams fetched with the proof-of-origin token `music::potoken` hands over.

mod accounts;
mod ai;
mod auth;
mod cast;
mod client;
mod comments;
mod credits;
mod genres;
mod googlecast;
mod jar;
mod links;
mod lounge;
mod lyrics;
mod playback;
mod radio;
mod releases;
mod search;
mod segments;
mod sponsorblock;
mod subscriptions;
mod wire;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, SystemTime};

use anyhow::{Context as _, Result};
use async_trait::async_trait;
use music::features::{
    AiMarks, ArtistBios, CollectionRadio, Comments, Downloads, Keeps, MixedSearch, NewReleases,
    PlainLikes, PlainLists, PlainPages, PlainSearch, PlaylistArrival, PlaylistCovers,
    PlaylistOrder, PlaylistVisibility, PublicService, Qualities, Radio, ServiceIds, SingleCopies,
    SkipSegments, SongArrival, SongPages,
};
use music::{
    AccountChoices, AccountKind, Arrival, Features, Identity, InputSource, MusicProvider,
    PlaybackFactory, PromptSink, ProviderSession, RadioSeed, Shape, SignIn, SignInFailure,
    SignInProblem, SignInPrompt, Throttled, UserProfile, WebSignIn, credentials,
};
use serde::{Deserialize, Serialize};
use ytmusic::YtMusic;

use jar::Jar;

pub use client::YouTubeClient;
pub use lyrics::YouTubeLyrics;

const GUEST_ID: &str = "youtube-guest";
/// Every collection YouTube Music starts a radio from itself.
const RADIO_SEEDS: &[RadioSeed] = &[RadioSeed::Playlist, RadioSeed::Album, RadioSeed::Artist];
/// Google's sign-in page, told to come back to YouTube Music once the account is in: the same url
/// YouTube Music's own Sign in button opens, `www.youtube.com/signin` hop included, so that the
/// second load the sign-in window falls back on runs exactly what that button would.
const SIGN_IN_URL: &str = "https://accounts.google.com/ServiceLogin?ltmpl=music&service=youtube&passive=true&continue=https%3A%2F%2Fwww.youtube.com%2Fsignin%3Faction_handle_signin%3Dtrue%26next%3Dhttps%253A%252F%252Fmusic.youtube.com%252F";
const LANDING: &str = "music.youtube.com";
const COOKIE_DOMAIN: &str = "youtube.com";
/// How often a signed-in session asks Google for fresh cookies, the cadence of an open YouTube tab.
const ROTATION: Duration = Duration::from_secs(10 * 60);
/// How often the rotation loop looks at the wall clock. A machine that slept past a rotation
/// catches up within this, since a monotonic timer stops while the system is suspended.
const ROTATION_CHECK: Duration = Duration::from_secs(60);
const ROTATION_WAIT: Duration = Duration::from_secs(30);

static QUITTING: tokio::sync::Mutex<bool> = tokio::sync::Mutex::const_new(false);

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Saved {
    Cookies {
        cookies: String,
        authuser: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        page_id: Option<String>,
        /// Every account and channel the cookies reach, for the switch in settings. A sign-in
        /// kept before the switch existed learns only the channels of its own Google account,
        /// on its next restore.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        channels: Vec<accounts::Channel>,
    },
    Guest,
}

/// How long a track waits on a minting page that is already attested. Minting there takes
/// milliseconds and the rest is the app's polling, so a track usually starts on a real token.
const WARM_WAIT: Duration = Duration::from_secs(2);
/// How often a track waiting on a warm page looks for its token.
const WARM_POLL: Duration = Duration::from_millis(50);

/// Asks the app for the proof-of-origin token the client needs. Every answer comes out of
/// `music::potoken`. The client waits up to [`WARM_WAIT`] when the app has an attested page open,
/// and never on a page that still has to load.
struct Minter;

#[async_trait]
impl ytmusic::Minter for Minter {
    async fn mint(&self, binding: &str) -> Option<String> {
        if let Some(token) = music::potoken::token(binding) {
            return Some(token);
        }
        if !music::potoken::warm() {
            return None;
        }
        let deadline = std::time::Instant::now() + WARM_WAIT;
        while std::time::Instant::now() < deadline {
            tokio::time::sleep(WARM_POLL).await;
            if let Some(token) = music::potoken::minted(binding) {
                return Some(token);
            }
        }
        None
    }
}

pub struct YouTubeProvider {
    credentials: PathBuf,
    /// The cookie store ytmusic writes back to as Google rotates the session. The pasted
    /// header in the credential file seeds it when it is missing.
    jar: Arc<Jar>,
    resolved: PathBuf,
    player: PathBuf,
    /// The id this install binds to a cast screen with, kept so a new launch takes over its old
    /// place on the screen rather than leaving it there beside the new one.
    remote: PathBuf,
    held: Mutex<Option<Held>>,
    write: fn(&Path, &[u8]) -> Result<()>,
}

#[derive(Clone, PartialEq)]
struct Account {
    cookies: String,
    authuser: usize,
    page_id: Option<String>,
    reign: u64,
}

struct Held {
    account: Account,
    api: Weak<YtMusic>,
    tended: bool,
}

impl YouTubeProvider {
    /// A smaller copy of a YouTube Music cover that still covers `edge` physical pixels, for the
    /// artwork cache. `None` for a url Google's image server did not hand out.
    pub fn thumbnail_at(cover: &str, edge: u32) -> Option<String> {
        wire::thumbnail_at(cover, edge)
    }

    pub fn sized_cover(cover: &str, edge: u32) -> Option<String> {
        wire::sized_cover(cover, edge)
    }

    pub fn new() -> Self {
        Self::at(
            credentials::dir("youtube"),
            credentials::root().join("youtube"),
            credentials::write,
        )
    }

    fn at(account: PathBuf, cache: PathBuf, write: fn(&Path, &[u8]) -> Result<()>) -> Self {
        Self {
            credentials: account.join(credentials::FILE),
            jar: Jar::new(account.join("cookies.json")),
            resolved: cache.join("resolved.json"),
            player: cache.join("player.json"),
            remote: cache.join("remote"),
            held: Mutex::new(None),
            write,
        }
    }

    fn save(&self, saved: &Saved) -> Result<()> {
        let body = serde_json::to_vec_pretty(saved).context("cannot encode youtube credentials")?;
        (self.write)(&self.credentials, &body)
    }

    fn saved(&self) -> Option<Saved> {
        let body = std::fs::read(&self.credentials).ok()?;
        match serde_json::from_slice(&body) {
            Ok(saved) => Some(saved),
            Err(error) => {
                log::warn!("youtube: cannot read the stored credentials: {error}");
                None
            }
        }
    }

    fn held(&self) -> MutexGuard<'_, Option<Held>> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn client(&self, account: Account) -> Arc<YtMusic> {
        let mut held = self.held();
        let living = held
            .as_ref()
            .filter(|held| held.account == account)
            .and_then(|held| held.api.upgrade());
        if let Some(living) = living {
            return living;
        }
        let api = YtMusic::with_cookies(account.cookies.as_str()).as_user(account.authuser);
        let api = match &account.page_id {
            Some(page) => api.as_page(page),
            None => api,
        };
        let api = Arc::new(
            api.keep_cookies(self.jar.holder(account.reign))
                .cache_resolutions(self.resolved.clone())
                .cache_player(self.player.clone())
                .mint_po_tokens(Arc::new(Minter)),
        );
        *held = Some(Held {
            account,
            api: Arc::downgrade(&api),
            tended: false,
        });
        api
    }

    fn untended(&self, api: &Arc<YtMusic>) -> bool {
        let mut held = self.held();
        match held.as_mut() {
            Some(held) if std::ptr::eq(held.api.as_ptr(), Arc::as_ptr(api)) => {
                !std::mem::replace(&mut held.tended, true)
            }
            _ => true,
        }
    }

    fn guest_client(&self) -> Arc<YtMusic> {
        Arc::new(
            YtMusic::anonymous()
                .cache_player(self.player.clone())
                .mint_po_tokens(Arc::new(Minter)),
        )
    }

    /// A signed-in session over `api`. It starts the loop that keeps the cookies rotated, so it
    /// must be called on the tokio runtime.
    fn authenticated_session(
        &self,
        api: Arc<YtMusic>,
        profile: UserProfile,
        cookies: &str,
    ) -> ProviderSession {
        if self.untended(&api) {
            let since = self.rotated_at().unwrap_or_else(SystemTime::now);
            keep_fresh(Arc::downgrade(&api), since);
        }
        let client = YouTubeClient::new(api.clone())
            .owned_by(profile.display_name.clone())
            .with_remote(cast::start(
                self.remote_id(),
                Some(lounge::Account {
                    cookies: self.jar.path().to_owned(),
                    signed_in: cookies.to_owned(),
                    authuser: api.authuser(),
                }),
            ));
        let client = Arc::new(client);
        ProviderSession {
            profile,
            playback: playback::factory(api),
            shape: Shape::Saved,
            authenticated: true,
            // Your own playlists carry no dates, and add a song at the bottom unless set
            // otherwise.
            features: features(&client)
                .with::<dyn PlaylistCovers>(client.clone())
                .with::<dyn PlaylistOrder>(client.clone())
                .with::<dyn NewReleases>(client.clone())
                .fact(PlaylistArrival(Arrival::OldestFirst)),
            api: client,
        }
    }

    fn guest_session(&self, api: Arc<YtMusic>) -> ProviderSession {
        let client = Arc::new(
            YouTubeClient::new(api.clone()).with_remote(cast::start(self.remote_id(), None)),
        );
        ProviderSession {
            profile: UserProfile {
                id: GUEST_ID.to_string(),
                display_name: "YouTube Music".to_string(),
                avatar: None,
            },
            features: features(&client),
            api: client,
            playback: playback::factory(api),
            shape: Shape::Saved,
            authenticated: false,
        }
    }

    async fn connect(
        &self,
        cookies: &str,
        prompt: &PromptSink,
        input: &mut InputSource,
    ) -> Result<ProviderSession> {
        let cookies = auth::header(cookies)?;

        let found = accounts::list(&cookies).await;
        let account = match found.len() {
            0 => anyhow::bail!("cookies were not accepted; sign in to the browser first"),
            1 => &found[0],
            _ => pick(&found, prompt, input).await?,
        };

        let page_id = account.identity.page_id.clone();
        let profile = wire::profile(account.identity.profile.clone());
        let channels = found.iter().map(accounts::Account::channel).collect();
        let reign = self
            .jar
            .change(|| self.store_cookies(&cookies, account.index, page_id.clone(), channels))?;
        let api = self.client(Account {
            cookies: cookies.clone(),
            authuser: account.index,
            page_id: page_id.clone(),
            reign,
        });
        log::debug!(
            "youtube: cookie sign-in succeeded for authuser {}, channel page {}",
            account.index,
            page_id.is_some()
        );
        Ok(self.authenticated_session(api, profile, &cookies))
    }

    fn store_cookies(
        &self,
        cookies: &str,
        authuser: usize,
        page_id: Option<String>,
        channels: Vec<accounts::Channel>,
    ) -> Result<()> {
        self.save(&Saved::Cookies {
            cookies: cookies.to_owned(),
            authuser,
            page_id,
            channels,
        })
        .context("cannot store youtube cookies")
    }

    /// The session the stored cookies still hold, or nothing when YouTube refused them. A
    /// failure that only says the host was unreachable is handed back instead, so a run without
    /// a network never reads as an account that went bad. The kept channels are brought up to
    /// date with what the account switcher lists now.
    async fn restore_cookies(
        &self,
        cookies: &str,
        authuser: usize,
        page_id: Option<&str>,
        channels: Vec<accounts::Channel>,
        reign: u64,
    ) -> Result<Option<ProviderSession>> {
        let api = self.client(Account {
            cookies: cookies.to_owned(),
            authuser,
            page_id: page_id.map(str::to_owned),
            reign,
        });
        let fresh = self
            .rotated_at()
            .is_some_and(|at| at.elapsed().is_ok_and(|elapsed| elapsed < ROTATION));
        if !fresh && let Err(error) = rotate(api.clone()).await {
            log::warn!("youtube: cannot rotate the stored cookies: {error:#}");
        }
        let (profile, listed) = tokio::join!(api.profile(), api.identities());
        match profile {
            Ok(profile) => {
                log::debug!(
                    "youtube: restored the session for authuser {authuser}, channel page {}",
                    page_id.is_some()
                );
                let listed: Vec<accounts::Channel> = listed
                    .unwrap_or_default()
                    .into_iter()
                    .map(|identity| {
                        accounts::Account {
                            index: authuser,
                            identity,
                        }
                        .channel()
                    })
                    .collect();
                let refreshed = accounts::refresh(channels.clone(), authuser, listed);
                // a sign-out or another channel picked while this restore ran stays as it is
                let unchanged = matches!(
                    self.saved(),
                    Some(Saved::Cookies { authuser: kept, page_id: ref page, .. })
                        if kept == authuser && page.as_deref() == page_id
                );
                if refreshed != channels
                    && unchanged
                    && let Err(error) =
                        self.store_cookies(cookies, authuser, page_id.map(str::to_owned), refreshed)
                {
                    log::warn!("youtube: cannot keep the listed channels: {error:#}");
                }
                Ok(Some(self.authenticated_session(
                    api,
                    wire::profile(profile),
                    cookies,
                )))
            }
            Err(error) if music::trouble::offline(&format!("{error:#}")) => Err(error),
            Err(error) if error.is::<ytmusic::NetworkBlocked>() => {
                Err(error.context(SignInFailure(SignInProblem::Blocked)))
            }
            Err(error) if music::trouble::busy(&format!("{error:#}")) => {
                Err(error.context(Throttled))
            }
            Err(error) => {
                log::warn!("youtube: the cached cookies are no longer usable: {error:#}");
                Ok(None)
            }
        }
    }

    /// The id this install's remote binds with, made and stored the first time. A screen keeps
    /// a remote listed for a while after it leaves, and a speaker that lists a guest beside the
    /// signed-in user plays nothing, so every launch has to come back as the same remote.
    fn remote_id(&self) -> String {
        if let Ok(id) = std::fs::read_to_string(&self.remote)
            && !id.trim().is_empty()
        {
            return id.trim().to_owned();
        }
        let id = format!("{:032x}", fastrand::u128(..));
        let stored = self
            .remote
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&self.remote, &id));
        if let Err(error) = stored {
            log::warn!("youtube: cannot keep the cast remote id: {error}");
        }
        id
    }

    /// When the cookie store was last written, which is when Google last rotated the session.
    /// Nothing when there is no store yet, as after a fresh sign-in or on an older install.
    fn rotated_at(&self) -> Option<SystemTime> {
        std::fs::metadata(self.jar.path())
            .and_then(|meta| meta.modified())
            .ok()
    }

    /// Records that the user chose to listen as a guest, so the next launch restores that
    /// instead of asking again. The rotating cookie store goes with it, since a guest client
    /// never reads one.
    fn store_guest(&self) {
        self.jar.empty();
        if let Err(error) = self.save(&Saved::Guest) {
            log::warn!("youtube: cannot remember the guest session: {error:#}");
        }
    }
}

/// What a YouTube session offers whether or not it is signed in. Liked music carries no dates,
/// but it lists the latest like first.
fn features(client: &Arc<YouTubeClient>) -> Features {
    Features::default()
        .fact(ArtistBios)
        .with::<dyn Radio>(client.clone())
        .with::<dyn CollectionRadio>(client.clone())
        .with::<dyn PlaylistVisibility>(client.clone())
        .with::<dyn SkipSegments>(client.clone())
        .with::<dyn AiMarks>(Arc::new(ai::Marks::default()))
        .with::<dyn Comments>(client.clone())
        .with::<dyn SongPages>(client.clone())
        .with::<dyn PlainLists>(client.clone())
        .with::<dyn PlainLikes>(client.clone())
        .with::<dyn PlainSearch>(client.clone())
        .with::<dyn PlainPages>(client.clone())
        .with::<dyn MixedSearch>(client.clone())
        .fact(Keeps)
        .fact(Downloads)
        .fact(Qualities(playback::QUALITIES))
        .fact(SongArrival(Arrival::NewestFirst))
        .fact(SingleCopies)
        .fact(PublicService {
            domain: "music.youtube.com",
            ids: ServiceIds::YouTube,
        })
}

pub async fn finish_renewals() {
    *QUITTING.lock().await = true;
}

async fn rotate(api: Arc<YtMusic>) -> Result<()> {
    let rotation = async move { api.rotate_cookies().await };
    unhindered(rotation, &QUITTING).await
}

async fn unhindered(
    rotation: impl Future<Output = Result<()>> + Send + 'static,
    quitting: &'static tokio::sync::Mutex<bool>,
) -> Result<()> {
    tokio::spawn(async move {
        let quitting = quitting.lock().await;
        anyhow::ensure!(!*quitting, "the app is quitting");
        tokio::time::timeout(ROTATION_WAIT, rotation)
            .await
            .context("the cookie rotation was not answered")?
    })
    .await
    .context("the cookie rotation stopped")?
}

/// Rotates the session cookies every `ROTATION` of wall-clock time, counted from `since`, for as
/// long as the client lives, the way an open YouTube tab does. The loop ends once the session
/// drops the client.
fn keep_fresh(api: Weak<YtMusic>, since: SystemTime) {
    tokio::spawn(async move {
        let mut rotated = since;
        loop {
            tokio::time::sleep(ROTATION_CHECK).await;
            let Some(api) = api.upgrade() else {
                return;
            };
            if rotated.elapsed().is_ok_and(|elapsed| elapsed < ROTATION) {
                continue;
            }
            match rotate(api).await {
                Ok(()) => log::debug!("youtube: rotated the session cookies"),
                Err(error) => log::warn!("youtube: cannot rotate the session cookies: {error:#}"),
            }
            rotated = SystemTime::now();
        }
    });
}

async fn pick<'a>(
    found: &'a [accounts::Account],
    prompt: &PromptSink,
    input: &mut InputSource,
) -> Result<&'a accounts::Account> {
    prompt(SignInPrompt::Accounts(AccountChoices {
        kind: AccountKind::Session,
        accounts: found
            .iter()
            .map(|account| account.channel().choice())
            .collect(),
    }));
    let picked = input.recv().await.context("sign-in was cancelled")?;
    found
        .iter()
        .find(|account| account.channel().id() == picked.trim())
        .context("that account is no longer signed in")
}

impl Default for YouTubeProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl MusicProvider for YouTubeProvider {
    fn name(&self) -> &'static str {
        "YouTube Music"
    }

    fn slug(&self) -> &'static str {
        "youtube"
    }

    fn link(&self, link: &str) -> Option<music::link::Linked> {
        links::read(link)
    }

    fn reach(&self) -> Option<String> {
        Some("music.youtube.com".to_owned())
    }

    fn plays_beside(&self) -> bool {
        true
    }

    fn public_art(&self) -> bool {
        true
    }

    fn sign_in_options(&self) -> Vec<SignIn> {
        vec![SignIn::Anonymous, SignIn::Secret]
    }

    fn stored(&self) -> bool {
        self.credentials.exists()
    }

    fn stored_guest(&self) -> bool {
        matches!(self.saved(), Some(Saved::Guest))
    }

    fn identities(&self) -> Vec<Identity> {
        let Some(Saved::Cookies {
            authuser,
            page_id,
            channels,
            ..
        }) = self.saved()
        else {
            return Vec::new();
        };
        channels
            .iter()
            .map(|channel| Identity {
                account: channel.choice(),
                active: channel.is(authuser, page_id.as_deref()),
            })
            .collect()
    }

    /// Points the stored cookies at another of their channels. The rotating cookie store stays,
    /// since every channel shares the one Google session.
    fn choose_identity(&self, id: &str) -> Result<()> {
        let Some(Saved::Cookies {
            cookies, channels, ..
        }) = self.saved()
        else {
            anyhow::bail!("no youtube account is stored");
        };
        let channel = channels
            .iter()
            .find(|channel| channel.id() == id)
            .context("that channel is no longer listed")?;
        let (authuser, page_id) = (channel.authuser, channel.page_id.clone());
        self.store_cookies(&cookies, authuser, page_id, channels)
    }

    fn offline_playback(&self) -> Option<Arc<dyn PlaybackFactory>> {
        let reign = self.jar.reign();
        let api = match self.saved()? {
            Saved::Cookies {
                cookies,
                authuser,
                page_id,
                ..
            } => self.client(Account {
                cookies,
                authuser,
                page_id,
                reign,
            }),
            Saved::Guest => self.guest_client(),
        };
        Some(playback::factory(api))
    }

    async fn restore(&self) -> Result<Option<ProviderSession>> {
        let reign = self.jar.reign();
        match self.saved() {
            Some(Saved::Cookies {
                cookies,
                authuser,
                page_id,
                channels,
            }) => {
                self.restore_cookies(&cookies, authuser, page_id.as_deref(), channels, reign)
                    .await
            }
            Some(Saved::Guest) => {
                log::debug!("youtube: restoring guest session");
                Ok(Some(self.guest_session(self.guest_client())))
            }
            None => Ok(None),
        }
    }

    async fn sign_in(
        &self,
        method: SignIn,
        prompt: music::PromptSink,
        mut input: InputSource,
    ) -> Result<ProviderSession> {
        match method {
            SignIn::Anonymous | SignIn::Default => {
                self.store_guest();
                Ok(self.guest_session(self.guest_client()))
            }
            SignIn::Secret => {
                prompt(SignInPrompt::Secret);
                let cookies = input.recv().await.context("sign-in was cancelled")?;
                self.connect(&cookies, &prompt, &mut input).await
            }
            SignIn::Path(_) => Err(anyhow::anyhow!(
                "youtube does not sign in with a folder path"
            )),
            SignIn::Credentials { .. } => Err(anyhow::anyhow!(
                "youtube does not sign in with a server address"
            )),
        }
    }

    fn sign_out(&self) {
        credentials::remove(&self.credentials);
        self.jar.empty();
    }

    fn web_sign_in(&self) -> Option<WebSignIn> {
        Some(WebSignIn {
            url: SIGN_IN_URL,
            landing: LANDING,
            domain: COOKIE_DOMAIN,
            proof: auth::PROOF,
            agent: None,
            engine_agent: false,
            style: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn provider(root: &Path) -> YouTubeProvider {
        YouTubeProvider::at(root.join("account"), root.join("cache"), |path, body| {
            std::fs::create_dir_all(path.parent().unwrap())?;
            Ok(std::fs::write(path, body)?)
        })
    }

    fn account(provider: &YouTubeProvider, page: Option<&str>) -> Account {
        Account {
            cookies: "SAPISID=one".to_owned(),
            authuser: 0,
            page_id: page.map(str::to_owned),
            reign: provider.jar.reign(),
        }
    }

    #[test]
    fn one_sign_in_has_one_client() {
        let root = tempfile::tempdir().unwrap();
        let provider = provider(root.path());
        let first = provider.client(account(&provider, None));
        assert!(provider.untended(&first));
        let again = provider.client(account(&provider, None));
        assert!(Arc::ptr_eq(&first, &again));
        assert!(!provider.untended(&again));

        let page = provider.client(account(&provider, Some("page")));
        assert!(!Arc::ptr_eq(&first, &page));
        assert!(provider.untended(&page));

        let gone = Arc::downgrade(&page);
        drop(page);
        let after = provider.client(account(&provider, Some("page")));
        assert!(gone.upgrade().is_none());
        assert!(provider.untended(&after));
    }

    #[test]
    fn a_client_opened_offline_is_kept_fresh_once_it_signs_in() {
        let root = tempfile::tempdir().unwrap();
        let provider = provider(root.path());
        provider
            .store_cookies("SAPISID=one", 0, None, Vec::new())
            .unwrap();
        let _offline = provider.offline_playback().unwrap();
        let restored = provider.client(account(&provider, None));
        assert!(Arc::strong_count(&restored) > 1);
        assert!(provider.untended(&restored));
        assert!(!provider.untended(&restored));
    }

    #[tokio::test]
    async fn a_rotation_is_finished_even_when_nobody_waits_for_it() {
        static QUITTING: tokio::sync::Mutex<bool> = tokio::sync::Mutex::const_new(false);
        let (begun, started) = tokio::sync::oneshot::channel();
        let (answer, answered) = tokio::sync::oneshot::channel::<()>();
        let saved = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let kept = saved.clone();
        let rotation = async move {
            begun.send(()).ok();
            answered.await?;
            kept.store(true, std::sync::atomic::Ordering::SeqCst);
            Ok(())
        };
        let asked = tokio::spawn(unhindered(rotation, &QUITTING));
        started.await.unwrap();
        asked.abort();
        assert!(asked.await.is_err());
        let early = tokio::time::timeout(Duration::from_millis(30), QUITTING.lock()).await;
        assert!(early.is_err());
        answer.send(()).unwrap();
        *QUITTING.lock().await = true;
        assert!(saved.load(std::sync::atomic::Ordering::SeqCst));
        let late = async { panic!("a rotation began while quitting") };
        assert!(unhindered(late, &QUITTING).await.is_err());
    }

    #[test]
    fn signing_out_and_in_again_gives_a_new_client() {
        let root = tempfile::tempdir().unwrap();
        let provider = provider(root.path());
        provider
            .store_cookies("SAPISID=one", 0, None, Vec::new())
            .unwrap();
        let old = provider.client(account(&provider, None));
        let kept = provider.jar.holder(provider.jar.reign());
        kept.save(b"[]").unwrap();
        assert!(provider.jar.path().exists());
        provider.sign_out();
        kept.save(b"[]").unwrap();
        assert!(!provider.stored() && !provider.jar.path().exists());
        let new = provider.client(account(&provider, None));
        assert!(!Arc::ptr_eq(&old, &new));
    }
}
