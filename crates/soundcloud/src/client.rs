//! The api-v2 client: SoundCloud's own web player api, signed in with the session cookies the
//! sign-in window brought back.
//!
//! Every call carries the web player's public `client_id` as a query parameter and the access
//! token as `Authorization: OAuth …`, and is shaped like one of the web player's own fetches,
//! since DataDome reads a request's headers against the agent it claims: the session's cookies,
//! and the `datadome` cookie once more in the header DataDome's script adds. The access token
//! lasts a day; it is renewed ahead of time
//! through the site's own refresh endpoint, which reads the `oauth_refresh_token` cookie. A call
//! DataDome refuses puts its captcha in front of the listener in a browser window and is repeated,
//! with the cookie the captcha hands over, once they pass it. A refusal DataDome marks as a block
//! names a page that only says so, and no window is opened for it. [`Challenged`] is what a call
//! that could not get past the check fails with.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, anyhow};
use music::{Page, Pages, SignInFailure, SignInProblem, Throttled, Track};
use reqwest::{Method, StatusCode, header};
use serde_json::Value;
use tokio::runtime::Handle;
use tokio::sync::{Mutex, RwLock};

use crate::auth::{self, Account, Credentials};

/// Where api-v2 lives.
pub(crate) const API: &str = "https://api-v2.soundcloud.com";

/// The site's own token refresh, which reads the refresh cookie and answers with new cookies.
pub(crate) const REFRESH: &str = "https://soundcloud.com/n/api/refresh-token";

/// The same refresh behind api-v2, tried when the site's one fails.
pub(crate) const REFRESH_V2: &str = "https://api-v2.soundcloud.com/-/refresh-token";

/// The origin the web player calls from. api-v2 checks it on writes.
const ORIGIN: &str = "https://soundcloud.com";

/// The domain the session's cookies belong to, the only one a request carrying them may go to.
const SITE_HOST: &str = "soundcloud.com";

/// How long a call may take before it counts as failed.
pub(crate) const PATIENCE: Duration = Duration::from_secs(20);

/// How long a 429 is waited out at most before the call gives up with [`Throttled`].
const SLOW_DOWN_CEILING: Duration = Duration::from_secs(10);

const REST: Duration = Duration::from_secs(60);

/// The cookie the check window's script leaves DataDome's answer in.
const PASSED: &str = "sonora_datadome";

/// What turns the captcha page's answer into the `PASSED` cookie. The page hands a solved
/// captcha's cookie to `window.android.onCaptchaSuccess`, the bridge DataDome's own Android SDK
/// installs, when it runs top-level in an app's web view.
const BRIDGE: &str = r#"(() => {
  window.android = {
    onCaptchaSuccess: (cookie) => {
      document.cookie = "sonora_datadome=" + encodeURIComponent(String(cookie)) + "; path=/; secure; samesite=lax";
    },
  };
})();"#;

/// How many tracks a session keeps for playlists opened again.
const KNOWN: usize = 10_000;
/// How many waveform addresses a session keeps for song pages about to draw them.
const WAVEFORMS: usize = 64;

/// How many times a read is tried when SoundCloud answers with a server error.
const TRIES: u32 = 3;

/// The page size listings ask for; api-v2 caps most of them at 200.
pub(crate) const PAGE: &str = "200";

/// How many pages a listing is read to at most, so a runaway `next_href` chain ends.
pub(crate) const PAGES: usize = 100;

/// How many pages a paged listing keeps ready ahead of its reader.
const FAN: usize = 2;

/// DataDome refused a call and wants a captcha solved. The url is the captcha page, which a
/// browser window can show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Challenged(pub String);

impl std::fmt::Display for Challenged {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("soundcloud's anti-bot check wants a captcha solved")
    }
}

impl std::error::Error for Challenged {}

#[derive(Debug)]
pub(crate) struct NotThere;

impl std::fmt::Display for NotThere {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("soundcloud has nothing there")
    }
}

/// A signed-in api-v2 client. Clones share one session.
#[derive(Clone)]
pub struct SoundCloudClient {
    inner: Arc<Inner>,
}

struct Inner {
    /// Every request but the token refresh goes through this one: api-v2, media, licenses and the
    /// bundle scrape.
    http: reqwest::Client,
    account: Arc<Account>,
    credentials: RwLock<Credentials>,
    /// The sign-outs that came before this client connected, which its writes of the session
    /// carry so none lands after the listener signed out.
    since: u64,
    client_id: RwLock<String>,
    /// The signed-in user's numeric id, which write paths name.
    user: String,
    /// Set once SoundCloud refused the session for good, so `alive` reports it.
    revoked: AtomicBool,
    /// Held while a DataDome captcha is in front of the listener, so concurrent calls share one.
    challenging: Mutex<()>,
    runtime: Handle,
    /// The tracks this session read in full, by id, so a playlist opened again fills its rows
    /// from here instead of asking for them in batches once more.
    known: std::sync::Mutex<HashMap<String, Track>>,
    /// Where the waveforms of the tracks lately read one by one are kept, by track id, so the
    /// song page that read a track draws its waveform without reading the track again.
    waveforms: std::sync::Mutex<HashMap<String, String>>,
    refused: std::sync::Mutex<Option<Instant>>,
    reading: Mutex<()>,
}

impl SoundCloudClient {
    /// Signs in with the cookies the sign-in window or the user handed over, and answers the
    /// client with the account it belongs to. `since` is the [`Account::sign_outs`] taken before the
    /// cookies were read, so a sign-out meanwhile keeps them off the disk.
    pub(crate) async fn connect(
        account: Arc<Account>,
        credentials: Credentials,
        since: u64,
    ) -> Result<(Self, Value)> {
        let http = http()?;
        let client_id = account.client_id(&http, false, since).await?;
        let mut client = Self {
            inner: Arc::new(Inner {
                http,
                account,
                credentials: RwLock::new(credentials),
                since,
                client_id: RwLock::new(client_id),
                user: String::new(),
                revoked: AtomicBool::new(false),
                challenging: Mutex::new(()),
                runtime: Handle::current(),
                known: std::sync::Mutex::new(HashMap::new()),
                waveforms: std::sync::Mutex::new(HashMap::new()),
                refused: std::sync::Mutex::new(None),
                reading: Mutex::new(()),
            }),
        };
        let me = client.get("me", &[]).await?;
        let user = me
            .get("id")
            .and_then(Value::as_u64)
            .context("soundcloud answered without a user id")?
            .to_string();
        let inner = Arc::get_mut(&mut client.inner).context("the client is already shared")?;
        inner.user = user.clone();
        let credentials = inner.credentials.get_mut();
        credentials.user = Some(user);
        if credentials.saved.is_none() {
            inner.account.store(credentials, since)?;
        } else if let Err(error) = inner.account.settle(credentials, since) {
            log::warn!("soundcloud: {error:#}");
        }
        Ok((client, me))
    }

    /// The signed-in user's numeric id.
    pub fn user(&self) -> &str {
        &self.inner.user
    }

    /// Whether SoundCloud still takes the session.
    pub fn alive(&self) -> bool {
        !self.inner.revoked.load(Ordering::Relaxed)
    }

    /// The client media downloads go through.
    pub fn http(&self) -> &reqwest::Client {
        &self.inner.http
    }

    /// The tracks among `ids` this session already read in full.
    pub(crate) fn known(&self, ids: &[&String]) -> HashMap<String, Track> {
        let Ok(known) = self.inner.known.lock() else {
            return HashMap::new();
        };
        ids.iter()
            .filter_map(|id| Some(((*id).clone(), known.get(*id)?.clone())))
            .collect()
    }

    /// Keeps tracks read in full for [`known`](Self::known). The store starts over once it holds
    /// [`KNOWN`] of them, which is plenty for a session.
    pub(crate) fn remember(&self, tracks: &HashMap<String, Track>) {
        let Ok(mut known) = self.inner.known.lock() else {
            return;
        };
        if known.len() + tracks.len() > KNOWN {
            known.clear();
        }
        known.extend(tracks.iter().map(|(id, track)| (id.clone(), track.clone())));
    }

    /// Keeps `address`, where the waveform of `track` is, for [`waveform_of`](Self::waveform_of).
    /// The store starts over once it holds [`WAVEFORMS`] of them.
    pub(crate) fn note_waveform(&self, track: &str, address: &str) {
        let Ok(mut waveforms) = self.inner.waveforms.lock() else {
            return;
        };
        if waveforms.len() >= WAVEFORMS {
            waveforms.clear();
        }
        waveforms.insert(track.to_owned(), address.to_owned());
    }

    /// Where the waveform of `track` is, when a read of the track noted it, which it hands over
    /// only once.
    pub(crate) fn waveform_of(&self, track: &str) -> Option<String> {
        self.inner.waveforms.lock().ok()?.remove(track)
    }

    pub(crate) async fn reading(&self) -> tokio::sync::MutexGuard<'_, ()> {
        self.inner.reading.lock().await
    }

    pub(crate) fn resting(&self) -> bool {
        self.refused_within(REST)
    }

    fn refused_within(&self, span: Duration) -> bool {
        self.inner
            .refused
            .lock()
            .is_ok_and(|refused| refused.is_some_and(|at| at.elapsed() < span))
    }

    fn rest(&self) {
        if let Ok(mut refused) = self.inner.refused.lock() {
            *refused = Some(Instant::now());
        }
    }

    /// The web player's `client_id` in use, which stream urls carry too.
    pub async fn client_id(&self) -> String {
        self.inner.client_id.read().await.clone()
    }

    /// The current access token, renewed first when it is about to lapse.
    async fn token(&self) -> Result<String> {
        self.renew_if_due().await;
        let credentials = self.inner.credentials.read().await;
        let token = credentials
            .token()
            .context("the session has no access token")?;
        Ok(token.to_owned())
    }

    /// A GET of an api-v2 path (without the leading slash) or of a whole url such as a
    /// listing's `next_href`.
    pub async fn get(&self, path: &str, query: &[(&str, &str)]) -> Result<Value> {
        self.call(Method::GET, path, query, Payload::None).await
    }

    /// A call with a JSON body. Answers `Value::Null` for an empty answer.
    pub async fn send(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, &str)],
        body: Option<&Value>,
    ) -> Result<Value> {
        let body = body.map_or(Payload::None, Payload::Json);
        self.call(method, path, query, body).await
    }

    /// A call that sends `form` as form fields, the way the web player saves what names no JSON
    /// format, such as a comment.
    pub async fn send_form(
        &self,
        method: Method,
        path: &str,
        form: &[(&str, &str)],
    ) -> Result<Value> {
        self.call(method, path, &[], Payload::Form(form)).await
    }

    /// Every row of a listing, read `PAGE` rows at a time by following `next_href`.
    pub async fn all<T>(
        &self,
        path: &str,
        query: &[(&str, &str)],
        read: impl Fn(&Value) -> Vec<T>,
    ) -> Result<Vec<T>> {
        let mut rows = Vec::new();
        let mut answer = self.get(path, &listing(query)).await?;
        for _ in 0..PAGES {
            rows.extend(read(&answer));
            let Some(next) = next_href(&answer) else {
                break;
            };
            answer = self.get(&next, &[]).await?;
        }
        Ok(rows)
    }

    pub async fn first_pages<T>(
        &self,
        path: &str,
        query: &[(&str, &str)],
        most: usize,
        read: impl Fn(&Value) -> Vec<T>,
    ) -> Result<(Vec<T>, bool)> {
        let mut answer = self.get(path, &listing(query)).await?;
        let mut rows = read(&answer);
        for _ in 1..most {
            let Some(next) = next_href(&answer) else {
                return Ok((rows, true));
            };
            answer = self.get(&next, &[]).await?;
            rows.extend(read(&answer));
        }
        Ok((rows, next_href(&answer).is_none()))
    }

    /// A listing handed out a page at a time on a channel that stays open until the last page.
    pub fn paged<T: Send + 'static>(
        &self,
        path: String,
        query: Vec<(&'static str, String)>,
        read: fn(&Value) -> Vec<T>,
    ) -> Pages<T> {
        let (sink, pages) = tokio::sync::mpsc::channel(FAN);
        let client = self.clone();
        tokio::spawn(async move {
            let asked: Vec<(&str, &str)> = query.iter().map(|(k, v)| (*k, v.as_str())).collect();
            let mut answer = client.get(&path, &listing(&asked)).await;
            for _ in 0..PAGES {
                let page = match answer {
                    Ok(page) => page,
                    Err(error) => {
                        sink.send(Err(error)).await.ok();
                        return;
                    }
                };
                let next = next_href(&page);
                let total = page
                    .get("total_results")
                    .and_then(Value::as_u64)
                    .and_then(|it| usize::try_from(it).ok());
                let sent = sink
                    .send(Ok(Page {
                        total,
                        items: read(&page),
                    }))
                    .await;
                let Some(next) = next.filter(|_| sent.is_ok()) else {
                    return;
                };
                answer = client.get(&next, &[]).await;
            }
        });
        pages
    }

    async fn call(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, &str)],
        body: Payload<'_>,
    ) -> Result<Value> {
        let mut renewed = false;
        let mut taken = false;
        let mut reread_id = false;
        let mut slowed = false;
        let mut challenged = false;
        let mut tries = 0;
        loop {
            tries += 1;
            let url = self.url(path, query).await?;
            let token = self.token().await?;
            let (jar, datadome) = {
                let credentials = self.inner.credentials.read().await;
                (credentials.header(), credentials.datadome())
            };
            let mut request = self
                .inner
                .http
                .request(method.clone(), url.as_str())
                .header(
                    header::ACCEPT,
                    "application/json, text/javascript, */*; q=0.1",
                )
                .header(header::ACCEPT_LANGUAGE, auth::LANGUAGE.as_str())
                .header(header::ACCEPT_ENCODING, "gzip, deflate, br")
                .header(header::AUTHORIZATION, format!("OAuth {token}"))
                .header(header::ORIGIN, ORIGIN)
                .header(header::REFERER, "https://soundcloud.com/")
                .header(header::USER_AGENT, auth::AGENT)
                // the fetch metadata the web player's page sends with
                .header("sec-fetch-dest", "empty")
                .header("sec-fetch-mode", "cors")
                .header("sec-fetch-site", "same-site")
                .timeout(PATIENCE);
            if let Some(value) = &datadome {
                request = request.header(auth::DATADOME_CLIENT, value);
            }
            if !jar.is_empty() {
                request = request.header(header::COOKIE, &jar);
            }
            request = match body {
                Payload::None => request,
                Payload::Json(body) => request.json(body),
                Payload::Form(form) => request.form(form),
            };
            let response = request
                .send()
                .await
                .with_context(|| format!("cannot reach soundcloud for {}", shown(path)))?;
            let status = response.status();
            // A challenge's cookie belongs to the check it starts. Taken in, a stale challenge
            // that lands after another call passed the check would put back a refused cookie.
            let challenge =
                status == StatusCode::FORBIDDEN && response.headers().contains_key("x-datadome");
            if !challenge {
                self.absorb(response.headers()).await;
            }
            if status.is_success() {
                if method != Method::GET {
                    log::debug!("soundcloud: {} {} went through", method, shown(path));
                }
                let text = response.text().await.with_context(|| {
                    format!("cannot read soundcloud's answer for {}", shown(path))
                })?;
                if text.trim().is_empty() {
                    return Ok(Value::Null);
                }
                return serde_json::from_str(&text)
                    .with_context(|| format!("soundcloud answered {} with no json", shown(path)));
            }
            let protected = response.headers().contains_key("x-datadome");
            let dd_b = response
                .headers()
                .get("x-dd-b")
                .and_then(|it| it.to_str().ok())
                .map(str::to_owned);
            let wait = response
                .headers()
                .get(header::RETRY_AFTER)
                .and_then(|after| after.to_str().ok()?.parse().ok())
                .map_or(Duration::from_secs(2), Duration::from_secs)
                .min(SLOW_DOWN_CEILING);
            let text = response.text().await.unwrap_or_default();
            if status == StatusCode::FORBIDDEN && (protected || text.contains("captcha-delivery")) {
                let url = serde_json::from_str::<Value>(&text)
                    .ok()
                    .and_then(|it| it.get("url")?.as_str().map(str::to_owned))
                    .unwrap_or_default();
                // the low byte of `x-dd-b` is the answer DataDome chose: 1 a captcha, 2 a block,
                // 3 a device check. A block names a `t=bv` page that only says so and has nothing
                // to solve; the other two pass in the window.
                let blocked = dd_b
                    .as_deref()
                    .and_then(|kind| kind.trim().parse::<u32>().ok())
                    .is_some_and(|kind| kind & 0xff == 2)
                    || blocks(&url);
                log::warn!(
                    "soundcloud: datadome {} {} {} (datadome cookie {}, x-dd-b {})",
                    match blocked {
                        true => "blocked",
                        false => "challenged",
                    },
                    method,
                    shown(path),
                    match datadome {
                        Some(_) => "sent",
                        None => "missing",
                    },
                    dd_b.as_deref().unwrap_or("-")
                );
                if blocked {
                    self.rest();
                    return Err(anyhow!(
                        "soundcloud's anti-bot check refused {} outright",
                        shown(path)
                    ));
                }
                if !challenged && !url.is_empty() {
                    challenged = true;
                    // the cookie this call went out with is the one refused, so a check another
                    // call passed meanwhile counts as passed for this one too
                    if self.pass(&url, datadome.clone()).await {
                        continue;
                    }
                }
                self.rest();
                return Err(Challenged(url).into());
            }
            if status == StatusCode::UNAUTHORIZED {
                if !renewed {
                    let renewal = self.renew(token).await;
                    renewed = taken || !matches!(renewal, Ok(Renewal::Taken));
                    taken = true;
                    if renewal.is_ok() {
                        continue;
                    }
                }
                if !reread_id {
                    reread_id = true;
                    let account = &self.inner.account;
                    let http = &self.inner.http;
                    let id = account.client_id(http, true, self.inner.since).await?;
                    *self.inner.client_id.write().await = id;
                    continue;
                }
                self.inner.revoked.store(true, Ordering::Relaxed);
                return Err(SignInFailure(SignInProblem::Credentials)).with_context(|| {
                    format!("soundcloud refused the session for {}", shown(path))
                });
            }
            if status == StatusCode::TOO_MANY_REQUESTS {
                if !slowed {
                    slowed = true;
                    log::debug!("soundcloud: slowed down for {}ms", wait.as_millis());
                    tokio::time::sleep(wait).await;
                    continue;
                }
                self.rest();
                return Err(Throttled)
                    .with_context(|| format!("soundcloud is slowing down {}", shown(path)));
            }
            if status.is_server_error() && method == Method::GET && tries < TRIES {
                tokio::time::sleep(Duration::from_millis(400 * u64::from(tries))).await;
                continue;
            }
            let refusal = anyhow!("soundcloud answered {status} for {}", shown(path));
            return Err(match status {
                StatusCode::NOT_FOUND => refusal.context(NotThere),
                _ => refusal,
            });
        }
    }

    /// The url of a path with the `client_id` and the query added. A whole url, such as a
    /// `next_href`, keeps its own query, and is refused unless it points into SoundCloud's own
    /// domain, since the session's cookies go along with it.
    async fn url(&self, path: &str, query: &[(&str, &str)]) -> Result<String> {
        let client_id = self.inner.client_id.read().await.clone();
        let api = &self.inner.account.sites.api;
        let mut url = match path.starts_with("https://") {
            true => reqwest::Url::parse(path),
            false => reqwest::Url::parse(&format!("{api}/{}", path.trim_start_matches('/'))),
        }
        .with_context(|| format!("cannot build a soundcloud url for {}", shown(path)))?;
        let own = reqwest::Url::parse(api).is_ok_and(|api| api.origin() == url.origin());
        if !own && !on_site(&url) {
            return Err(anyhow!(
                "soundcloud pointed off its own domain, at {}",
                url.host_str().unwrap_or_default()
            ));
        }
        {
            let kept: Vec<(String, String)> = url
                .query_pairs()
                .filter(|(name, _)| name != "client_id")
                .map(|(name, value)| (name.into_owned(), value.into_owned()))
                .collect();
            let mut pairs = url.query_pairs_mut();
            pairs.clear();
            for (name, value) in &kept {
                pairs.append_pair(name, value);
            }
            for (name, value) in query {
                pairs.append_pair(name, value);
            }
            pairs.append_pair("client_id", &client_id);
        }
        Ok(url.into())
    }

    /// Keeps whatever cookies an answer set, DataDome's above all, and stores the session when
    /// one changed. DataDome renews its cookie on nearly every answer, a refusal included, and a
    /// session that goes on sending the old one is asked for captchas over and over, so it is
    /// taken from `x-set-cookie` just as DataDome's own script takes it.
    async fn absorb(&self, headers: &header::HeaderMap) {
        if !headers.contains_key(header::SET_COOKIE)
            && !headers.contains_key(auth::DATADOME_RENEWED)
        {
            return;
        }
        let mut credentials = self.inner.credentials.write().await;
        let before = credentials.datadome();
        if !credentials.absorb(headers) {
            return;
        }
        if credentials.datadome() != before {
            log::debug!("soundcloud: datadome renewed its cookie");
        }
        self.persist(&mut credentials);
    }

    /// Keeps the `datadome` cookie a check handed over, in the session and on disk.
    async fn keep(&self, cookie: &str) {
        let mut credentials = self.inner.credentials.write().await;
        credentials
            .cookies
            .insert(auth::DATADOME.to_owned(), cookie.to_owned());
        self.persist(&mut credentials);
    }

    /// Writes the session to disk, once SoundCloud has accepted it. Cookies that turn out not to
    /// sign in never reach the disk.
    fn persist(&self, credentials: &mut Credentials) {
        if let Err(error) = self.inner.account.settle(credentials, self.inner.since) {
            log::warn!("soundcloud: {error:#}");
        }
    }

    /// Puts DataDome's captcha in front of the listener and keeps the cookie it hands over.
    /// `refused` is the cookie the challenged call went out with: when another call has replaced
    /// it with a passed one meanwhile, this one only has to try again. Answers whether the call is
    /// worth repeating.
    async fn pass(&self, captcha: &str, refused: Option<String>) -> bool {
        let asked = Instant::now();
        let _turn = self.inner.challenging.lock().await;
        if self.inner.credentials.read().await.datadome() != refused {
            return true;
        }
        if self.refused_within(asked.elapsed()) {
            return false;
        }
        let challenge = music::challenge::Challenge {
            url: captcha.to_owned(),
            landing: "geo.captcha-delivery.com".to_owned(),
            domain: "captcha-delivery.com".to_owned(),
            proof: PASSED.to_owned(),
            script: Some(BRIDGE.to_owned()),
            agent: (!cfg!(windows)).then(|| auth::AGENT.to_owned()),
            provider: "SoundCloud",
        };
        let Some(header) = music::challenge::pass(challenge).await else {
            log::warn!("soundcloud: the datadome captcha went unanswered");
            self.rest();
            return false;
        };
        let Some(cookie) = passed(&header) else {
            log::warn!("soundcloud: the datadome captcha answered with no cookie");
            return false;
        };
        self.keep(&cookie).await;
        log::info!("soundcloud: passed the datadome captcha");
        true
    }

    /// Renews the access token when it is about to lapse. A renewal that fails leaves the current
    /// token in use: it may well still be good, and once it is not, the 401 it meets renews
    /// again and then gives the session up.
    async fn renew_if_due(&self) {
        let due = {
            let credentials = self.inner.credentials.read().await;
            let token = credentials.token().map(str::to_owned);
            token.filter(|_| credentials.renewable() && credentials.lapsing())
        };
        if let Some(token) = due {
            // `renew` says why it failed in the log
            let _ = self.renew(token).await;
        }
    }

    /// Renews the access token through the site's refresh endpoint, which reads the refresh
    /// cookie and answers with a new pair of cookies.
    async fn renew(&self, spent: String) -> Result<Renewal> {
        let client = self.clone();
        self.inner
            .runtime
            .spawn(async move { client.renew_after(&spent).await })
            .await
            .context("the session renewal stopped")?
    }

    async fn renew_after(&self, spent: &str) -> Result<Renewal> {
        let _held = self.inner.account.begin_renewal().await?;
        let (before, jar, datadome) = {
            let mut credentials = self.inner.credentials.write().await;
            self.persist(&mut credentials);
            let token = credentials.token().map(str::to_owned);
            if token.as_deref() != Some(spent) && !credentials.lapsing() {
                // another call renewed it while this one waited
                return Ok(Renewal::Taken);
            }
            if !credentials.renewable() {
                return Err(anyhow!("the session holds no refresh cookie"));
            }
            (token, credentials.header(), credentials.datadome())
        };
        let http = http()?;
        let mut last = anyhow!("soundcloud renewed nothing");
        for url in &self.inner.account.sites.refresh {
            let mut request = http
                .post(url)
                .header(header::COOKIE, &jar)
                .header(header::ORIGIN, ORIGIN)
                .header(header::REFERER, "https://soundcloud.com/");
            if let Some(value) = &datadome {
                request = request.header(auth::DATADOME_CLIENT, value);
            }
            let response = request.timeout(PATIENCE).send().await;
            let response = match response {
                Ok(response) => response,
                Err(error) => {
                    last = anyhow!(error).context("cannot reach soundcloud to renew the session");
                    continue;
                }
            };
            let status = response.status();
            self.absorb(response.headers()).await;
            let after = self
                .inner
                .credentials
                .read()
                .await
                .token()
                .map(str::to_owned);
            if status.is_success() && after != before {
                log::debug!("soundcloud: renewed the access token");
                return Ok(Renewal::Fresh);
            }
            last = anyhow!("soundcloud answered {status} to a session renewal at {url}");
        }
        log::warn!("soundcloud: {last:#}");
        Err(last)
    }
}

/// The shared http client: a browser's agent, since DataDome scores the request against the
/// agent the sign-in window presented.
fn http() -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent(auth::AGENT)
        .connect_timeout(Duration::from_secs(10))
        .build()
        .context("cannot build the soundcloud http client")
}

enum Renewal {
    Fresh,
    Taken,
}

/// What a call sends along: nothing, a JSON body, or form fields.
#[derive(Clone, Copy)]
enum Payload<'a> {
    None,
    Json(&'a Value),
    Form(&'a [(&'a str, &'a str)]),
}

/// A listing's query with paging asked for.
pub(crate) fn listing<'a>(query: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
    let mut asked = query.to_vec();
    if !asked.iter().any(|(name, _)| *name == "limit") {
        asked.push(("limit", PAGE));
    }
    asked.push(("linked_partitioning", "1"));
    asked
}

/// The `datadome` value out of the check window's cookies. The bridge stored the cookie line
/// DataDome hands a solved captcha, `datadome=…; Max-Age=…; Domain=…`, escaped.
fn passed(header: &str) -> Option<String> {
    let escaped = cookie(header, PASSED)?;
    let line = percent_encoding::percent_decode_str(escaped)
        .decode_utf8()
        .ok()?;
    let (name, value) = line.split(';').next()?.trim().split_once('=')?;
    (name.trim() == auth::DATADOME && !value.trim().is_empty()).then(|| value.trim().to_owned())
}

/// Whether a DataDome page url is its block page, whose `t` is `bv`, rather than a captcha.
fn blocks(url: &str) -> bool {
    reqwest::Url::parse(url).is_ok_and(|url| {
        url.query_pairs()
            .any(|(name, value)| name == "t" && value == "bv")
    })
}

/// The value of the cookie called `name` in a `Cookie` header, when it has one.
fn cookie<'a>(header: &'a str, name: &str) -> Option<&'a str> {
    header
        .split(';')
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| value.trim())
        .filter(|value| !value.is_empty())
}

/// The next page of a listing, when SoundCloud says there is one.
pub(crate) fn next_href(page: &Value) -> Option<String> {
    page.get("next_href")
        .and_then(Value::as_str)
        .filter(|it| !it.is_empty())
        .map(str::to_owned)
}

/// A path as it may appear in a log or an error: without its query, which can carry ids.
fn shown(path: &str) -> &str {
    let path = path.strip_prefix(API).unwrap_or(path);
    path.split('?').next().unwrap_or(path)
}

/// Whether `url` goes to SoundCloud's own domain over https, where the session's cookies belong.
fn on_site(url: &reqwest::Url) -> bool {
    url.scheme() == "https"
        && url.host_str().is_some_and(|host| {
            host == SITE_HOST
                || host
                    .strip_suffix(SITE_HOST)
                    .is_some_and(|sub| sub.ends_with('.'))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_session_only_goes_to_soundclouds_own_domain() {
        let on = |url: &str| on_site(&reqwest::Url::parse(url).unwrap());
        assert!(on(
            "https://api-v2.soundcloud.com/me/play-history/tracks?offset=2"
        ));
        assert!(on("https://graph.soundcloud.com/graphql"));
        assert!(on("https://soundcloud.com/n/api/refresh-token"));
        assert!(!on("https://evilsoundcloud.com/next"));
        assert!(!on("https://api-v2.soundcloud.com.example.net/next"));
        assert!(!on("http://api-v2.soundcloud.com/next"));
        assert!(!on("https://example.net/?u=https://api-v2.soundcloud.com"));
    }
}
