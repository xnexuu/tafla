use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use super::*;

const OPEN: usize = 1 << 10;
const CLIENT_ID: &str = "abcdefghijklmnopqrstuvwxyz012345";
const HOUR: i64 = 60 * 60;
const CLEARED: [&str; 2] = [
    "oauth_token=deleted; Expires=Thu, 01 Jan 1970 00:00:00 GMT; Path=/",
    "oauth_refresh_token=; Max-Age=0; Path=/",
];

struct Cloud {
    now: Mutex<Now>,
    renewing: Semaphore,
    answering: Semaphore,
}

struct Now {
    token: String,
    refresh: String,
    renewals: usize,
    asked: usize,
    answers: usize,
    broken: bool,
    refusing: bool,
    wall: Option<&'static str>,
    pages: Vec<(&'static str, u16, Value)>,
    calls: Vec<String>,
}

struct Bench {
    cloud: Arc<Cloud>,
    address: String,
    root: tempfile::TempDir,
    _served: JoinSet<()>,
}

fn token(left: i64, name: &str) -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let ends = i64::try_from(now.as_secs()).unwrap() + left;
    let claims = URL_SAFE_NO_PAD.encode(json!({ "exp": ends, "name": name }).to_string());
    format!("head.{claims}.signature")
}

fn sent<'a>(request: &'a str, name: &str) -> &'a str {
    request
        .lines()
        .filter_map(|line| line.split_once(": "))
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map_or("", |(_, value)| value)
}

impl Cloud {
    async fn answer(&self, request: &str) -> (u16, Vec<String>, String) {
        let path = request.split([' ', '?']).nth(1).unwrap_or_default();
        match path {
            "/" => {
                let host = sent(request, "host");
                let page = format!("<script src=\"http://{host}/assets/app.js\"></script>");
                (200, Vec::new(), page)
            }
            "/assets/app.js" => (200, Vec::new(), format!("client_id:\"{CLIENT_ID}\"")),
            "/renew" | "/renew-v2" => {
                let answer = self.renew(request);
                self.renewing.acquire().await.unwrap().forget();
                self.renewing.add_permits(1);
                answer
            }
            _ => {
                self.now.lock().unwrap().asked += 1;
                self.answering.acquire().await.unwrap().forget();
                self.answering.add_permits(1);
                self.account(request)
            }
        }
    }

    fn renew(&self, request: &str) -> (u16, Vec<String>, String) {
        let mut now = self.now.lock().unwrap();
        let held = format!("oauth_refresh_token={}", now.refresh);
        let known = sent(request, "cookie").split("; ").any(|it| it == held);
        if now.refusing || !known {
            return (401, CLEARED.map(str::to_owned).to_vec(), String::new());
        }
        now.renewals += 1;
        now.token = token(HOUR, &format!("renewed {}", now.renewals));
        now.refresh = format!("refresh-{}", now.renewals);
        let set = vec![
            format!("oauth_token={}; Max-Age=3600; Path=/", now.token),
            format!("oauth_refresh_token={}; Path=/; HttpOnly", now.refresh),
        ];
        (200, set, String::new())
    }

    fn account(&self, request: &str) -> (u16, Vec<String>, String) {
        let mut now = self.now.lock().unwrap();
        if let Some(wall) = now.wall {
            return (403, Vec::new(), json!({ "url": wall }).to_string());
        }
        if now.refusing {
            return (401, CLEARED.map(str::to_owned).to_vec(), String::new());
        }
        if sent(request, "authorization") != format!("OAuth {}", now.token) {
            return (401, Vec::new(), String::new());
        }
        if now.broken {
            return (400, Vec::new(), String::new());
        }
        let call = request.split(['?', ' ']).take(2).collect::<Vec<_>>();
        now.calls.push(call.join(" "));
        let page = now.pages.iter().find(|(path, ..)| *path == call[1]);
        if let Some((_, status, page)) = page {
            return (*status, Vec::new(), page.to_string());
        }
        now.answers += 1;
        let set = vec![format!("datadome=dome-{}; Path=/", now.answers)];
        (200, set, json!({ "id": 7, "username": "ada" }).to_string())
    }
}

async fn serve(cloud: Arc<Cloud>, mut socket: TcpStream) {
    let mut received = Vec::new();
    let mut chunk = [0; 4096];
    while !received.windows(4).any(|it| it == b"\r\n\r\n") {
        match socket.read(&mut chunk).await {
            Ok(read) if read > 0 => received.extend_from_slice(&chunk[..read]),
            _ => return,
        }
    }
    let (status, set, body) = cloud.answer(&String::from_utf8_lossy(&received)).await;
    let set: String = set
        .iter()
        .map(|cookie| format!("Set-Cookie: {cookie}\r\n"))
        .collect();
    let length = body.len();
    let answer = format!(
        "HTTP/1.1 {status} Told\r\n{set}Content-Length: {length}\r\nConnection: close\r\n\r\n{body}"
    );
    socket.write_all(answer.as_bytes()).await.ok();
}

impl Bench {
    async fn new(left: i64) -> Self {
        rustls::crypto::ring::default_provider()
            .install_default()
            .ok();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let cloud = Arc::new(Cloud {
            now: Mutex::new(Now {
                token: token(left, "first"),
                refresh: "refresh-0".to_owned(),
                renewals: 0,
                asked: 0,
                answers: 0,
                broken: false,
                refusing: false,
                wall: None,
                pages: Vec::new(),
                calls: Vec::new(),
            }),
            renewing: Semaphore::new(OPEN),
            answering: Semaphore::new(OPEN),
        });
        let mut served = JoinSet::new();
        let serving = cloud.clone();
        served.spawn(async move {
            while let Ok((socket, _)) = listener.accept().await {
                tokio::spawn(serve(serving.clone(), socket));
            }
        });
        let bench = Self {
            cloud,
            address,
            root: tempfile::tempdir().unwrap(),
            _served: served,
        };
        let first = bench.cloud.now.lock().unwrap().token.clone();
        bench.write("7", &first, "refresh-0");
        bench
    }

    fn write(&self, user: &str, token: &str, refresh: &str) {
        let jar = json!({
            "cookies": { "oauth_token": token, "oauth_refresh_token": refresh },
            "user": user,
        });
        std::fs::write(self.file(), jar.to_string()).unwrap();
    }

    fn file(&self) -> PathBuf {
        self.root.path().join(music::credentials::FILE)
    }

    fn cookie(&self, name: &str) -> String {
        let jar: Value = serde_json::from_slice(&std::fs::read(self.file()).unwrap()).unwrap();
        let value = jar["cookies"][name].as_str();
        value.unwrap_or_default().to_owned()
    }

    fn provider(&self) -> SoundCloudProvider {
        SoundCloudProvider {
            account: Account::at(self.root.path(), &self.address),
        }
    }

    fn now<T>(&self, read: impl FnOnce(&mut Now) -> T) -> T {
        read(&mut self.cloud.now.lock().unwrap())
    }

    fn renewals(&self) -> usize {
        self.now(|now| now.renewals)
    }

    fn end_token(&self) {
        self.now(|now| now.token = token(HOUR, "ended"));
    }

    fn files(&self) -> usize {
        std::fs::read_dir(self.root.path()).unwrap().count()
    }
}

async fn live(provider: &SoundCloudProvider) -> ProviderSession {
    provider.restore().await.unwrap().unwrap()
}

async fn until(met: impl Fn() -> bool) {
    let waited = async {
        while !met() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(20), waited)
        .await
        .expect("it never came to that");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restore_keeps_a_renewal_the_account_call_never_followed() {
    let bench = Bench::new(-HOUR).await;
    bench.now(|now| now.broken = true);
    assert!(bench.provider().restore().await.unwrap().is_none());
    assert_eq!(bench.renewals(), 1);
    assert_eq!(bench.cookie("oauth_refresh_token"), "refresh-1");
    bench.now(|now| now.broken = false);
    live(&bench.provider()).await;
    assert_eq!(bench.renewals(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restore_cut_off_after_the_renewal_loses_nothing() {
    let bench = Bench::new(-HOUR).await;
    bench.cloud.answering.forget_permits(OPEN);
    let provider = bench.provider();
    let restore = tokio::spawn(async move { provider.restore().await.map(drop) });
    until(|| bench.now(|now| now.asked) == 1).await;
    restore.abort();
    assert!(restore.await.is_err());
    assert_eq!(bench.cookie("oauth_refresh_token"), "refresh-1");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_call_dropped_during_a_renewal_still_keeps_its_cookie() {
    let bench = Bench::new(-HOUR).await;
    bench.cloud.renewing.forget_permits(OPEN);
    let provider = bench.provider();
    let restore = tokio::spawn(async move { provider.restore().await.map(drop) });
    until(|| bench.renewals() == 1).await;
    restore.abort();
    assert!(restore.await.is_err());
    assert_eq!(bench.cookie("oauth_refresh_token"), "refresh-0");
    bench.cloud.renewing.add_permits(OPEN);
    until(|| bench.cookie("oauth_refresh_token") == "refresh-1").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_renewal_outlives_the_runtime_of_the_call_that_needed_it() {
    let bench = Bench::new(HOUR).await;
    let provider = bench.provider();
    let api = live(&provider).await.api;
    bench.end_token();
    bench.cloud.renewing.forget_permits(OPEN);
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let engine = std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            tokio::select! {
                _ = api.profile() => panic!("the call never waited for the renewal"),
                _ = stopped => {}
            }
        });
    });
    until(|| bench.renewals() == 1).await;
    stop.send(()).unwrap();
    let ended = tokio::task::spawn_blocking(move || engine.join());
    ended.await.unwrap().unwrap();
    assert_eq!(bench.cookie("oauth_refresh_token"), "refresh-0");

    bench.cloud.renewing.add_permits(OPEN);
    provider.account.finish_renewals().await;
    assert_eq!(bench.cookie("oauth_refresh_token"), "refresh-1");
}

#[tokio::test(flavor = "multi_thread")]
async fn quitting_waits_for_the_renewal_under_way_and_allows_no_other() {
    let bench = Bench::new(-HOUR).await;
    bench.cloud.renewing.forget_permits(OPEN);
    let provider = bench.provider();
    let account = provider.account.clone();
    let restore = tokio::spawn(async move { provider.restore().await.map(drop) });
    until(|| bench.renewals() == 1).await;

    let mut closing = tokio::spawn(async move { account.finish_renewals().await });
    let early = tokio::time::timeout(Duration::from_millis(50), &mut closing).await;
    assert!(early.is_err());
    bench.cloud.renewing.add_permits(OPEN);
    closing.await.unwrap();
    assert_eq!(bench.cookie("oauth_refresh_token"), "refresh-1");
    restore.await.unwrap().unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_renewed_once_the_app_is_quitting() {
    let bench = Bench::new(HOUR).await;
    let provider = bench.provider();
    let session = live(&provider).await;
    let before = bench.cookie("oauth_token");
    let idle = provider.account.finish_renewals();
    tokio::time::timeout(Duration::from_secs(1), idle)
        .await
        .unwrap();

    bench.end_token();
    assert!(session.api.profile().await.is_err());
    assert_eq!(bench.renewals(), 0);
    assert_eq!(bench.cookie("oauth_token"), before);
    assert_eq!(bench.cookie("oauth_refresh_token"), "refresh-0");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_restore_asks_for_a_sign_in_and_wipes_nothing() {
    let bench = Bench::new(-HOUR).await;
    let before = std::fs::read(bench.file()).unwrap();
    bench.now(|now| now.refusing = true);
    let provider = bench.provider();
    let refusal = provider.restore().await.err().unwrap();
    assert!(refused(&refusal));
    assert_eq!(std::fs::read(bench.file()).unwrap(), before);
    assert!(provider.stored());

    bench.now(|now| {
        now.refusing = false;
        now.token = token(HOUR, "signed in again");
        now.refresh = "refresh-new".to_owned();
    });
    let fresh = bench.now(|now| now.token.clone());
    let cookies = format!("oauth_token={fresh}; oauth_refresh_token=refresh-new");
    provider.connect(&cookies).await.unwrap();
    assert_eq!(bench.cookie("oauth_token"), fresh);
    assert_eq!(bench.cookie("oauth_refresh_token"), "refresh-new");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_live_client_that_is_refused_ends_without_wiping_the_account() {
    let bench = Bench::new(HOUR).await;
    let session = live(&bench.provider()).await;
    let kept = bench.cookie("oauth_token");
    bench.now(|now| now.refusing = true);
    let refusal = session.api.profile().await.unwrap_err();
    assert!(refused(&refusal));
    assert!(!session.api.alive());
    assert_eq!(bench.cookie("oauth_token"), kept);
    assert_eq!(bench.cookie("oauth_refresh_token"), "refresh-0");
}

#[tokio::test(flavor = "multi_thread")]
async fn two_restores_at_once_renew_once() {
    let bench = Bench::new(-HOUR).await;
    let provider = bench.provider();
    let (one, other) = tokio::join!(provider.restore(), provider.restore());
    assert!(one.unwrap().is_some());
    assert!(other.unwrap().is_some());
    assert_eq!(bench.renewals(), 1);
    assert_eq!(bench.cookie("oauth_refresh_token"), "refresh-1");
}

#[tokio::test(flavor = "multi_thread")]
async fn two_calls_refused_at_once_renew_once() {
    let bench = Bench::new(HOUR).await;
    let session = live(&bench.provider()).await;
    bench.cloud.answering.forget_permits(OPEN);
    let asked = bench.now(|now| now.asked);
    let release = async {
        until(|| bench.now(|now| now.asked) == asked + 2).await;
        bench.end_token();
        bench.cloud.answering.add_permits(OPEN);
    };
    let (one, other, ()) = tokio::join!(session.api.profile(), session.api.profile(), release);
    one.unwrap();
    other.unwrap();
    assert_eq!(bench.renewals(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_older_client_takes_the_newer_cookie_over() {
    let bench = Bench::new(HOUR).await;
    let provider = bench.provider();
    let older = live(&provider).await;
    let newer = live(&provider).await;
    bench.cloud.answering.forget_permits(OPEN);
    let asked = bench.now(|now| now.asked);
    let late = tokio::spawn(async move {
        older.api.profile().await.unwrap();
        older
    });
    until(|| bench.now(|now| now.asked) == asked + 1).await;
    bench.write("7", "a-token-from-a-later-renewal", "refresh-later");
    bench.cloud.answering.add_permits(OPEN);
    let older = late.await.unwrap();
    assert_eq!(bench.cookie("oauth_refresh_token"), "refresh-later");
    assert!(bench.cookie("datadome").starts_with("dome-"));

    bench.now(|now| now.refresh = "refresh-later".to_owned());
    bench.end_token();
    let (one, other) = tokio::join!(older.api.profile(), newer.api.profile());
    one.unwrap();
    other.unwrap();
    assert_eq!(bench.renewals(), 1);
    assert_eq!(bench.cookie("oauth_refresh_token"), "refresh-1");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_renewal_made_elsewhere_is_read_before_renewing() {
    let bench = Bench::new(HOUR).await;
    let session = live(&bench.provider()).await;
    let elsewhere = token(HOUR, "elsewhere");
    bench.now(|now| {
        now.token = elsewhere.clone();
        now.refresh = "refresh-elsewhere".to_owned();
    });
    bench.write("7", &elsewhere, "refresh-elsewhere");
    session.api.profile().await.unwrap();
    assert_eq!(bench.renewals(), 0);
    assert_eq!(bench.cookie("oauth_refresh_token"), "refresh-elsewhere");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_older_client_leaves_another_account_alone() {
    let bench = Bench::new(HOUR).await;
    let session = live(&bench.provider()).await;
    bench.write("8", "a-token-of-another-account", "refresh-other");
    let before = std::fs::read(bench.file()).unwrap();
    session.api.profile().await.unwrap();
    bench.end_token();
    session.api.profile().await.unwrap();
    assert_eq!(bench.renewals(), 1);
    assert_eq!(std::fs::read(bench.file()).unwrap(), before);
}

#[tokio::test(flavor = "multi_thread")]
async fn signing_out_during_a_renewal_leaves_nothing_behind() {
    let bench = Bench::new(HOUR).await;
    let provider = bench.provider();
    let session = live(&provider).await;
    assert!(bench.files() > 0);
    bench.end_token();
    bench.cloud.renewing.forget_permits(OPEN);
    let call = tokio::spawn(async move { session.api.profile().await });
    until(|| bench.renewals() == 1).await;
    provider.sign_out();
    assert_eq!(bench.files(), 0);
    bench.cloud.renewing.add_permits(OPEN);
    call.await.unwrap().unwrap();
    assert_eq!(bench.files(), 0);
    assert!(!provider.stored());
}

#[tokio::test(flavor = "multi_thread")]
async fn signing_out_during_a_restore_leaves_nothing_behind() {
    let bench = Bench::new(-HOUR).await;
    let provider = Arc::new(bench.provider());
    bench.cloud.answering.forget_permits(OPEN);
    let restoring = provider.clone();
    let restore = tokio::spawn(async move { restoring.restore().await.map(drop) });
    until(|| bench.now(|now| now.asked) == 1).await;
    provider.sign_out();
    bench.cloud.answering.add_permits(OPEN);
    restore.await.unwrap().ok();
    assert_eq!(bench.files(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_id_read_before_a_sign_out_is_not_kept_after_it() {
    let bench = Bench::new(HOUR).await;
    let account = Account::at(bench.root.path(), &bench.address);
    let since = account.sign_outs();
    account.forget();
    let http = reqwest::Client::new();
    let id = account.client_id(&http, true, since).await.unwrap();
    assert_eq!(id, CLIENT_ID);
    assert_eq!(bench.files(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_sign_out_in_another_process_is_not_undone() {
    let bench = Bench::new(HOUR).await;
    let session = live(&bench.provider()).await;
    std::fs::remove_file(bench.file()).unwrap();
    session.api.profile().await.unwrap();
    bench.end_token();
    session.api.profile().await.unwrap();
    assert!(!bench.file().exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn cookies_that_never_signed_in_reach_no_file() {
    let bench = Bench::new(HOUR).await;
    std::fs::remove_file(bench.file()).unwrap();
    bench.now(|now| now.broken = true);
    let lapsed = token(-HOUR, "pasted");
    let cookies = format!("oauth_token={lapsed}; oauth_refresh_token=refresh-0");
    assert!(bench.provider().connect(&cookies).await.is_err());
    assert_eq!(bench.renewals(), 1);
    assert!(!bench.file().exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_quiet_call_meets_a_check_and_opens_no_window() {
    use music::{challenge, trouble};

    challenge::serve();
    let bench = Bench::new(HOUR).await;
    let session = live(&bench.provider()).await;
    let search = || async {
        let (found, met) = challenge::quietly(session.api.search("night")).await;
        (format!("{:#}", found.unwrap_err()), met)
    };

    bench.now(|now| now.wall = Some("https://geo.captcha-delivery.com/captcha/?cid=1"));
    let (reason, met) = search().await;
    assert!(met && trouble::challenged(&reason), "{reason}");
    let provider = bench.provider();
    let (restored, met) = challenge::quietly(provider.restore()).await;
    assert!(met && restored.unwrap().is_none());

    bench.now(|now| now.wall = Some("https://geo.captcha-delivery.com/captcha/?t=bv"));
    let (reason, met) = search().await;
    assert!(!met && trouble::turned_away(&reason), "{reason}");
    assert!(!trouble::challenged(&reason));
    assert!(challenge::wanted().is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_likes_are_read_in_a_few_requests_and_set_on_the_own_account() {
    use music::features::{LikesRead, PlainLikes};

    const IDS: &str = "/me/track_likes/ids";
    const LISTED: &str = "/users/7/track_likes";
    let bench = Bench::new(HOUR).await;
    let session = live(&bench.provider()).await;
    let likes = session.features.get::<dyn PlainLikes>().unwrap();
    let calls = || bench.now(|now| std::mem::take(&mut now.calls));
    let ids = |ids: &[&str]| ids.iter().map(|id| (*id).to_owned()).collect::<Vec<_>>();
    calls();

    bench.now(|now| {
        now.pages = vec![
            (
                IDS,
                200,
                json!({ "collection": [3, 2], "next_href": "more" }),
            ),
            (
                "/more",
                200,
                json!({ "collection": [1], "next_href": null }),
            ),
        ]
    });
    let read = likes.read_likes("2").await.unwrap();
    assert_eq!(read, LikesRead::All(ids(&["3", "2", "1"])));
    assert_eq!(calls(), [format!("GET {IDS}"), "GET /more".to_owned()]);

    bench.now(|now| now.pages = vec![(IDS, 200, json!({ "collection": [3], "next_href": IDS }))]);
    let read = likes.read_likes("2").await.unwrap();
    assert_eq!(read, LikesRead::Newest(ids(&["3"; 5])));
    assert_eq!(calls().len(), 5);

    let liked = json!({ "track": { "id": 4, "title": "Night", "user": { "id": 1 } } });
    bench.now(|now| {
        now.pages = vec![
            (IDS, 404, json!({})),
            (
                LISTED,
                200,
                json!({ "collection": [liked], "next_href": null }),
            ),
        ]
    });
    let read = likes.read_likes("4").await.unwrap();
    assert_eq!(read, LikesRead::All(ids(&["4"])));
    assert_eq!(calls(), [format!("GET {IDS}"), format!("GET {LISTED}")]);

    likes.set_liked("4", true).await.unwrap();
    likes.set_liked("4", false).await.unwrap();
    assert_eq!(
        calls(),
        [
            "PUT /users/7/track_likes/4",
            "DELETE /users/7/track_likes/4"
        ]
    );
    assert!(likes.set_liked("side:soundcloud:4", true).await.is_err());
    assert!(calls().is_empty());
}
