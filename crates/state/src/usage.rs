use std::mem::DropGuard;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result};
use gpui::{App, Context, Entity, Task};
use rusqlite::{OptionalExtension as _, params};
use serde::{Deserialize, Serialize};
use storage::Database;
use tokio::task::AbortHandle;
use uuid::Uuid;

use crate::{
    AppSettings, Io, Network, Outputs, Playback, PlaybackState, Session, SessionEvent,
    SessionState, Soloist, SoloistState, join, taskbar, version,
};

pub(crate) const COUNTER: &str = "https://tafla.pages.dev";
const AGENT: &str = concat!("tafla/", env!("CARGO_PKG_VERSION"));
const RECORD: &str = "usage";
const PATIENCE: Duration = Duration::from_secs(10);
const FIRST: Duration = Duration::from_secs(15);
const EVERY: Duration = Duration::from_secs(5 * 60);
const SPREAD: Duration = Duration::from_secs(20);
const LULL: Duration = Duration::from_secs(10);
const ASKS: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Trouble {
    None,
    SignIn,
    Denied,
    Network,
    Player,
    Spotify,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Access {
    Open,
    Shut,
    Unreachable,
}

impl Access {
    fn of(session: &Session) -> Self {
        match session.state() {
            SessionState::SignedIn(_) | SessionState::Restoring => Self::Open,
            SessionState::Offline(_) => Self::Unreachable,
            SessionState::Failed(failure) if failure.offline() => Self::Unreachable,
            SessionState::Authorizing(_) if session.client().is_some() => Self::Open,
            SessionState::SignedOut | SessionState::Failed(_) | SessionState::Authorizing(_) => {
                Self::Shut
            }
        }
    }
}

fn trouble(
    playing: bool,
    access: Access,
    playback: Trouble,
    lost: bool,
    mute: bool,
    spotify: bool,
) -> Trouble {
    let found = match (playing && !mute, access, playback) {
        (true, ..) => Trouble::None,
        (_, Access::Shut, _) => Trouble::SignIn,
        (_, Access::Unreachable, _) => Trouble::Network,
        (_, _, Trouble::SignIn | Trouble::Denied) => playback,
        _ if lost => Trouble::Network,
        (_, _, Trouble::None) if mute => Trouble::Player,
        _ => playback,
    };
    match found {
        Trouble::None | Trouble::Player if spotify && !lost && (!playing || mute) => {
            Trouble::Spotify
        }
        _ => found,
    }
}

#[derive(Clone, Copy, Debug)]
struct Scene {
    playing: bool,
    style: &'static str,
    language: &'static str,
    trouble: Trouble,
}

#[derive(Serialize)]
struct Ping<'a> {
    id: &'a str,
    version: &'static str,
    os: &'static str,
    playing: bool,
    style: &'static str,
    language: &'static str,
    trouble: Trouble,
}

#[derive(Serialize)]
struct Farewell<'a> {
    id: &'a str,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Record {
    agreed: Option<bool>,
    id: Option<String>,
    forget: Vec<String>,
    asked: u8,
    asked_on: Option<String>,
    told_of_services: bool,
}

impl Record {
    fn reporting(&self) -> Option<&str> {
        self.id.as_deref().filter(|_| self.agreed == Some(true))
    }

    fn may_ask(&self, today: &str) -> bool {
        self.agreed.is_none()
            && self.asked < ASKS
            && self.asked_on.as_deref().is_none_or(|last| last < today)
    }

    fn note_asked(&mut self, today: String) {
        self.asked = self.asked.saturating_add(1);
        self.asked_on = Some(today);
    }

    fn agree(&mut self) {
        if self.reporting().is_none() {
            self.id = Some(Uuid::new_v4().to_string());
            self.told_of_services = true;
        }
        self.agreed = Some(true);
    }

    fn refuse(&mut self) {
        self.agreed = Some(false);
        self.told_of_services = false;
        self.forget.extend(self.id.take());
    }

    fn forgotten(&mut self, gone: &[String]) {
        self.forget.retain(|id| !gone.contains(id));
    }
}

#[derive(Clone)]
struct Store {
    database: Database,
}

impl Store {
    fn read(&self) -> Result<Record> {
        let kept: Option<String> = self
            .database
            .open()?
            .query_row(
                "SELECT value FROM app_state WHERE key = ?",
                params![RECORD],
                |row| row.get(0),
            )
            .optional()
            .context("cannot read the usage choice")?;
        match kept {
            Some(kept) => serde_json::from_str(&kept).context("cannot decode the usage choice"),
            None => Ok(Record::default()),
        }
    }

    fn write(&self, record: &Record) -> Result<()> {
        let encoded = serde_json::to_string(record).context("cannot encode the usage choice")?;
        self.database
            .open()?
            .execute(
                "INSERT INTO app_state (key, value) VALUES (?, ?)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![RECORD, encoded],
            )
            .context("cannot save the usage choice")?;
        Ok(())
    }
}

#[derive(Clone)]
struct Counter {
    http: reqwest::Client,
    address: String,
    open: bool,
}

impl Counter {
    fn new() -> Self {
        Self {
            http: music::tls::client(),
            address: COUNTER.to_owned(),
            open: !cfg!(debug_assertions),
        }
    }

    async fn ping(&self, record: &Record, offline: bool, scene: Scene) -> Result<()> {
        let Some(id) = record.reporting().filter(|_| self.open && !offline) else {
            return Ok(());
        };
        let ping = Ping {
            id,
            version: version(),
            os: taskbar::system(),
            playing: scene.playing,
            style: scene.style,
            language: scene.language,
            trouble: scene.trouble,
        };
        self.post("ping", &ping).await
    }

    async fn forget(&self, ids: Vec<String>, offline: bool) -> Vec<String> {
        let mut gone = Vec::new();
        if !self.open || offline {
            return gone;
        }
        for id in ids {
            match self.post("forget", &Farewell { id: &id }).await {
                Ok(()) => gone.push(id),
                Err(error) => log::debug!("usage: cannot withdraw yet: {error:#}"),
            }
        }
        gone
    }

    async fn post(&self, call: &str, body: &impl Serialize) -> Result<()> {
        let answer = self
            .http
            .post(format!("{}/v1/{call}", self.address))
            .header(reqwest::header::USER_AGENT, AGENT)
            .timeout(PATIENCE)
            .json(body)
            .send()
            .await
            .context("cannot reach the counter")?;
        let status = answer.status();
        anyhow::ensure!(
            status == reqwest::StatusCode::NO_CONTENT,
            "the counter answered {status}"
        );
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct Moment {
    clear: bool,
    signed_in: bool,
    setting_up: bool,
    starting: bool,
}

impl Moment {
    fn calm(self) -> bool {
        self.clear && self.signed_in && !self.setting_up && !self.starting
    }
}

#[derive(Default)]
struct Lull {
    since: Option<Instant>,
}

impl Lull {
    fn lasted(&mut self, calm: bool, now: Instant) -> bool {
        if !calm {
            self.since = None;
            return false;
        }
        let since = *self.since.get_or_insert(now);
        now.duration_since(since) >= LULL
    }
}

pub(crate) struct Watched {
    pub(crate) session: Entity<Session>,
    pub(crate) playback: Entity<Playback>,
    pub(crate) outputs: Entity<Outputs>,
    pub(crate) soloist: Entity<Soloist>,
    pub(crate) settings: Entity<AppSettings>,
}

pub struct Usage {
    loaded: bool,
    record: Record,
    asking: bool,
    lull: Lull,
    store: Store,
    counter: Counter,
    io: Io,
    watched: Watched,
    load: Option<Task<()>>,
    saving: Option<Task<()>>,
    unsaved: bool,
    reports: Option<Task<()>>,
    farewell: Option<Task<()>>,
}

impl Usage {
    pub(crate) fn new(
        watched: Watched,
        database: Database,
        io: Io,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.subscribe(&watched.session, |this, _, event, cx| {
            if let SessionEvent::SignedOut = event {
                this.dismiss(cx);
            }
        })
        .detach();

        let mut usage = Self {
            loaded: false,
            record: Record::default(),
            asking: false,
            lull: Lull::default(),
            store: Store { database },
            counter: Counter::new(),
            io,
            watched,
            load: None,
            saving: None,
            unsaved: false,
            reports: None,
            farewell: None,
        };
        usage.recall(cx);
        usage
    }

    fn may_name_spotify(&self, cx: &App) -> bool {
        self.record.told_of_services && self.watched.playback.read(cx).spotify_trouble(cx)
    }

    pub fn agreed(&self) -> bool {
        self.record.agreed == Some(true)
    }

    pub fn asking(&self) -> bool {
        self.asking
    }

    pub fn may_ask(&self) -> bool {
        !self.loaded || (!self.asking && self.record.may_ask(&today()))
    }

    pub fn ask_once_calm(&mut self, clear: bool, cx: &mut Context<Self>) {
        let moment = self.moment(clear, cx);
        if !self.lull.lasted(moment.calm(), Instant::now()) || !self.loaded || !self.may_ask() {
            return;
        }
        self.asking = true;
        self.record.note_asked(today());
        self.save(cx);
        cx.notify();
    }

    pub fn dismiss(&mut self, cx: &mut Context<Self>) {
        self.lull = Lull::default();
        if std::mem::take(&mut self.asking) {
            cx.notify();
        }
    }

    pub fn choose(&mut self, agreed: bool, cx: &mut Context<Self>) {
        if !self.loaded {
            return;
        }
        self.asking = false;
        if self.record.agreed != Some(agreed) {
            match agreed {
                true => self.record.agree(),
                false => self.record.refuse(),
            }
            self.save(cx);
            self.follow(cx);
            if !agreed {
                self.withdraw(cx);
            }
        }
        cx.notify();
    }

    fn moment(&self, clear: bool, cx: &App) -> Moment {
        let playback = self.watched.playback.read(cx);
        let playing = *playback.state() == PlaybackState::Playing;
        Moment {
            clear,
            signed_in: matches!(
                self.watched.session.read(cx).state(),
                SessionState::SignedIn(_)
            ),
            setting_up: matches!(
                self.watched.soloist.read(cx).state(),
                SoloistState::Looking | SoloistState::Setup(_)
            ),
            starting: playback.is_loading() || (playback.wants_playing() && !playing),
        }
    }

    fn scene(&self, cx: &App) -> Scene {
        let playback = self.watched.playback.read(cx);
        let playing = *playback.state() == PlaybackState::Playing;
        Scene {
            playing,
            style: self.watched.settings.read(cx).style().id(),
            language: i18n::language().code(),
            trouble: trouble(
                playing,
                Access::of(self.watched.session.read(cx)),
                playback.trouble(),
                Network::lost(cx) && !self.watched.session.read(cx).local_only(),
                self.watched.outputs.read(cx).failing(),
                self.may_name_spotify(cx),
            ),
        }
    }

    fn follow(&mut self, cx: &mut Context<Self>) {
        self.reports = None;
        if !self.counter.open || self.record.reporting().is_none() {
            return;
        }
        self.reports = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(FIRST).await;
            loop {
                let Ok(sent) = this.update(cx, |this, cx| {
                    let counter = this.counter.clone();
                    let record = this.record.clone();
                    let offline = Network::offline(cx);
                    let scene = this.scene(cx);
                    this.io
                        .spawn(async move { counter.ping(&record, offline, scene).await })
                }) else {
                    return;
                };
                let _stop =
                    DropGuard::new(sent.abort_handle(), |handle: AbortHandle| handle.abort());
                if let Err(error) = join(sent).await {
                    log::debug!("usage: cannot report: {error:#}");
                }
                cx.background_executor().timer(pause()).await;
            }
        }));
    }

    fn withdraw(&mut self, cx: &mut Context<Self>) {
        let ids = self.record.forget.clone();
        if ids.is_empty() {
            return;
        }
        let counter = self.counter.clone();
        let offline = Network::offline(cx);
        let gone = self
            .io
            .spawn(async move { counter.forget(ids, offline).await });
        self.farewell = Some(cx.spawn(async move |this, cx| {
            let gone = gone.await.unwrap_or_default();
            this.update(cx, |this, cx| {
                this.farewell = None;
                if !gone.is_empty() {
                    this.record.forgotten(&gone);
                    this.save(cx);
                }
            })
            .ok();
        }));
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        self.unsaved = true;
        if self.saving.is_some() {
            return;
        }
        self.saving = Some(cx.spawn(async move |this, cx| {
            loop {
                let Ok(Some(saved)) = this.update(cx, |this, _| {
                    if !std::mem::take(&mut this.unsaved) {
                        this.saving = None;
                        return None;
                    }
                    let (store, record) = (this.store.clone(), this.record.clone());
                    Some(this.io.spawn_blocking(move || store.write(&record)))
                }) else {
                    return;
                };
                if let Err(error) = join(saved).await {
                    log::warn!("usage: {error:#}");
                }
            }
        }));
    }

    fn recall(&mut self, cx: &mut Context<Self>) {
        let store = self.store.clone();
        let read = self.io.spawn_blocking(move || store.read());
        self.load = Some(cx.spawn(async move |this, cx| {
            let read = join(read).await;
            this.update(cx, |this, cx| {
                this.load = None;
                this.loaded = true;
                match read {
                    Ok(record) => this.record = record,
                    Err(error) => {
                        log::warn!("usage: {error:#}");
                        this.record.asked = ASKS;
                    }
                }
                this.follow(cx);
                this.withdraw(cx);
                cx.notify();
            })
            .ok();
        }));
    }
}

fn pause() -> Duration {
    EVERY - SPREAD + (SPREAD * 2).mul_f32(fastrand::f32())
}

fn today() -> String {
    jiff::ZonedDateTime::now().date().to_string()
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use serde_json::{Value, json};
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    use tokio::net::TcpListener;

    use super::*;

    const SCENE: Scene = Scene {
        playing: true,
        style: "capsule",
        language: "pl",
        trouble: Trouble::None,
    };

    type Heard = Arc<Mutex<Vec<(String, Value)>>>;

    async fn fake(status: &'static str) -> (Counter, Heard) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let heard = Heard::default();
        let noted = heard.clone();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let mut request = Vec::new();
                let (line, body) = loop {
                    let mut chunk = [0; 1024];
                    let read = stream.read(&mut chunk).await.unwrap();
                    request.extend_from_slice(&chunk[..read]);
                    let text = String::from_utf8_lossy(&request).into_owned();
                    if let Some((head, body)) = text.split_once("\r\n\r\n")
                        && let Ok(body) = serde_json::from_str(body)
                    {
                        break (head.lines().next().unwrap().to_owned(), body);
                    }
                    assert_ne!(read, 0, "the request ended early");
                };
                noted.lock().unwrap().push((line, body));
                let answer =
                    format!("HTTP/1.1 {status}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
                stream.write_all(answer.as_bytes()).await.unwrap();
            }
        });
        let counter = Counter {
            http: music::tls::client(),
            address,
            open: true,
        };
        (counter, heard)
    }

    fn agreed() -> Record {
        let mut record = Record::default();
        record.agree();
        record
    }

    #[tokio::test]
    async fn nothing_leaves_without_a_yes() {
        let (counter, heard) = fake("204 No Content").await;
        let mut refused = agreed();
        refused.refuse();
        let stray = Record {
            id: Some("stray".to_owned()),
            ..Record::default()
        };
        for record in [Record::default(), refused, stray] {
            counter.ping(&record, false, SCENE).await.unwrap();
        }
        assert!(heard.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn nothing_leaves_offline_or_from_a_development_build() {
        let (counter, heard) = fake("204 No Content").await;
        counter.ping(&agreed(), true, SCENE).await.unwrap();
        assert!(counter.forget(vec!["a".into()], true).await.is_empty());

        assert_eq!(Counter::new().open, !cfg!(debug_assertions));
        let shut = Counter {
            open: false,
            ..counter
        };
        shut.ping(&agreed(), false, SCENE).await.unwrap();
        assert!(shut.forget(vec!["a".into()], false).await.is_empty());
        assert!(heard.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_report_carries_the_agreed_fields_and_no_more() {
        let (counter, heard) = fake("204 No Content").await;
        let record = agreed();
        let scene = Scene {
            playing: false,
            trouble: Trouble::SignIn,
            ..SCENE
        };
        counter.ping(&record, false, scene).await.unwrap();
        let heard = heard.lock().unwrap();
        let [(line, body)] = heard.as_slice() else {
            panic!("expected one report");
        };
        assert_eq!(line, "POST /v1/ping HTTP/1.1");
        assert_eq!(
            *body,
            json!({
                "id": record.id,
                "version": version(),
                "os": taskbar::system(),
                "playing": false,
                "style": "capsule",
                "language": "pl",
                "trouble": "sign_in",
            })
        );
    }

    #[test]
    fn trouble_reads_as_the_counter_expects() {
        let spelled = [
            Trouble::None,
            Trouble::SignIn,
            Trouble::Denied,
            Trouble::Network,
            Trouble::Player,
            Trouble::Spotify,
        ]
        .map(|trouble| json!(trouble));
        assert_eq!(
            spelled,
            ["none", "sign_in", "denied", "network", "player", "spotify"].map(Value::from)
        );
    }

    #[test]
    fn trouble_is_only_what_keeps_music_from_playing() {
        let open = Access::Open;
        assert_eq!(
            trouble(
                true,
                Access::Unreachable,
                Trouble::Denied,
                true,
                false,
                false
            ),
            Trouble::None
        );
        assert_eq!(
            trouble(false, open, Trouble::None, false, false, false),
            Trouble::None
        );
        assert_eq!(
            trouble(false, Access::Shut, Trouble::None, false, false, false),
            Trouble::SignIn
        );
        assert_eq!(
            trouble(false, open, Trouble::Denied, true, false, false),
            Trouble::Denied
        );
        assert_eq!(
            trouble(false, open, Trouble::Player, true, false, false),
            Trouble::Network
        );
        assert_eq!(
            trouble(true, open, Trouble::None, false, true, false),
            Trouble::Player
        );
    }

    #[test]
    fn spotify_takes_the_place_of_player_and_none_alone() {
        let open = Access::Open;
        let found = |playing, access, playback, lost, mute| {
            trouble(playing, access, playback, lost, mute, true)
        };
        for playback in [Trouble::None, Trouble::Player] {
            assert_eq!(found(false, open, playback, false, false), Trouble::Spotify);
        }
        assert_eq!(
            found(true, open, Trouble::None, false, true),
            Trouble::Spotify
        );
        assert_eq!(
            found(true, open, Trouble::None, false, false),
            Trouble::None
        );
        assert_eq!(
            found(false, Access::Shut, Trouble::None, false, false),
            Trouble::SignIn
        );
        assert_eq!(
            found(false, open, Trouble::Denied, false, false),
            Trouble::Denied
        );
        assert_eq!(
            found(false, Access::Unreachable, Trouble::None, false, false),
            Trouble::Network
        );
        assert_eq!(
            found(false, open, Trouble::Player, true, false),
            Trouble::Network
        );
        assert_eq!(
            found(false, open, Trouble::None, true, false),
            Trouble::Network
        );
    }

    #[test]
    fn a_yes_from_before_spotify_was_named_does_not_cover_it() {
        let old: Record = serde_json::from_str(r#"{"agreed":true,"id":"kept"}"#).unwrap();
        assert!(!old.told_of_services);
        let mut record = old;
        record.agree();
        assert!(!record.told_of_services);
        record.refuse();
        record.agree();
        assert!(record.told_of_services);
    }

    #[test]
    fn an_id_exists_only_after_a_yes() {
        let mut record = Record::default();
        record.note_asked("2026-12-23".to_owned());
        assert_eq!(record.id, None);
        record.refuse();
        assert_eq!((&record.id, record.forget.len()), (&None, 0));

        record.agree();
        let first = record.id.clone().unwrap();
        assert_eq!(Uuid::parse_str(&first).unwrap().get_version_num(), 4);
        record.agree();
        assert_eq!(record.id.as_ref(), Some(&first));

        record.refuse();
        assert_eq!(record.id, None);
        record.agree();
        assert_ne!(record.id.as_ref(), Some(&first));
    }

    #[tokio::test]
    async fn withdrawing_asks_to_be_forgotten_once() {
        let (counter, heard) = fake("204 No Content").await;
        let mut record = agreed();
        let id = record.id.clone().unwrap();
        record.refuse();
        assert_eq!(record.reporting(), None);

        let gone = counter.forget(record.forget.clone(), false).await;
        record.forgotten(&gone);
        assert_eq!(
            record,
            Record {
                agreed: Some(false),
                ..Record::default()
            }
        );
        assert_eq!(
            *heard.lock().unwrap(),
            [("POST /v1/forget HTTP/1.1".to_owned(), json!({ "id": id }))]
        );
    }

    #[tokio::test]
    async fn a_failed_farewell_waits_for_a_later_start() {
        let folder = tempfile::tempdir().unwrap();
        let store = Store {
            database: Database::at(folder.path().join("state.sqlite")),
        };
        let (failing, heard) = fake("500 Internal Server Error").await;
        let mut record = agreed();
        let id = record.id.clone().unwrap();
        record.refuse();
        let gone = failing.forget(record.forget.clone(), false).await;
        record.forgotten(&gone);
        store.write(&record).unwrap();
        assert_eq!(heard.lock().unwrap().len(), 1);

        let mut later = store.read().unwrap();
        assert_eq!(later.forget, [id]);
        assert_eq!(later.reporting(), None);
        let (working, _) = fake("204 No Content").await;
        let gone = working.forget(later.forget.clone(), false).await;
        later.forgotten(&gone);
        store.write(&later).unwrap();
        assert!(store.read().unwrap().forget.is_empty());
    }

    #[tokio::test]
    async fn only_an_empty_yes_counts_as_forgotten() {
        for status in ["200 OK", "202 Accepted", "404 Not Found"] {
            let (counter, _) = fake(status).await;
            assert!(counter.forget(vec!["a".into()], false).await.is_empty());
        }
    }

    #[test]
    fn an_unanswered_question_comes_back_once_on_a_later_day() {
        let mut record = Record::default();
        assert!(record.may_ask("2026-12-23"));
        record.note_asked("2026-12-23".to_owned());
        assert!(!record.may_ask("2026-12-23"));
        assert!(record.may_ask("2027-01-02"));
        record.note_asked("2027-01-02".to_owned());
        assert!(!record.may_ask("2027-02-01"));
    }

    #[test]
    fn an_answer_ends_the_question() {
        for answer in [Record::agree, Record::refuse] {
            let mut record = Record::default();
            answer(&mut record);
            assert!(!record.may_ask("2026-12-23"));
        }
    }

    #[test]
    fn the_question_waits_for_a_calm_moment() {
        let calm = Moment {
            clear: true,
            signed_in: true,
            setting_up: false,
            starting: false,
        };
        assert!(calm.calm());
        for busy in [
            Moment {
                clear: false,
                ..calm
            },
            Moment {
                signed_in: false,
                ..calm
            },
            Moment {
                setting_up: true,
                ..calm
            },
            Moment {
                starting: true,
                ..calm
            },
        ] {
            assert!(!busy.calm());
        }
    }

    #[test]
    fn a_calm_moment_has_to_last() {
        let mut lull = Lull::default();
        let start = Instant::now();
        assert!(!lull.lasted(true, start));
        assert!(!lull.lasted(false, start + LULL));
        assert!(!lull.lasted(true, start + LULL));
        assert!(!lull.lasted(true, start + LULL + LULL / 2));
        assert!(lull.lasted(true, start + LULL * 2));
    }

    #[test]
    fn reports_keep_to_about_five_minutes() {
        for _ in 0..100 {
            let pause = pause();
            assert!(pause >= EVERY - SPREAD && pause <= EVERY + SPREAD);
        }
    }
}
