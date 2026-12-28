use std::net::{Ipv4Addr, SocketAddrV4};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures::{SinkExt as _, StreamExt as _};
use gpui::{AppContext as _, Entity, TestAppContext};
use logic::transfer::shop::{Fault, Shop, numbered};
use music::{Features, ItemId, Track, TrackId, UserProfile};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::client::IntoClientRequest as _;
use tokio_tungstenite::tungstenite::{Message, Utf8Bytes, http::HeaderValue};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

use super::server::{Event, Limits, Place, Server};
use super::token::{Token, TokenFile};
use super::wire::{Browse, Can, Command, Moment, Shown};
use super::{
    COVERS_KEPT, LOOK_AFTER_TROUBLE, LOOK_SELDOM, Phone, PhoneNetwork, PhoneStatus, Setup, Sources,
    covers::Picture, newest,
};
use crate::playback::sides::tests::Cloud;
use crate::playback::tests::{Deck, Maker};
use crate::side_audit::drawer::{Drawer, Silent};
use crate::side_audit::main_service::Main;
use crate::{
    Cover, Io, Library, Listening, Network, Origin, PlaybackState, QueuePosition, Reconnected,
    Session, Shelf, SideStatus, Toasts,
};

const PATIENCE: Duration = Duration::from_secs(10);

type Line = WebSocketStream<MaybeTlsStream<TcpStream>>;

struct Desk {
    server: Server,
    token: Token,
    asked: mpsc::UnboundedReceiver<Command>,
    joined: mpsc::UnboundedReceiver<mpsc::Sender<Utf8Bytes>>,
    lease: Arc<tokio::sync::Mutex<()>>,
}

impl Desk {
    async fn open(limits: Limits) -> Self {
        let token = Token::fresh().unwrap();
        let lease = Arc::default();
        let (server, mut heard) = Server::open(place(0, limits), token.clone(), Arc::clone(&lease))
            .await
            .unwrap();
        let (commands, asked) = mpsc::unbounded_channel();
        let (lines, joined) = mpsc::unbounded_channel();
        let hub = server.hub.clone();
        tokio::spawn(async move {
            while let Some(event) = heard.recv().await {
                match event {
                    Event::Joined { reply, news, .. } => {
                        lines.send(news).ok();
                        hub.state.send_replace(Some(moment()));
                        hub.queue.send_replace(r#"{"type":"queue"}"#.into());
                        reply.send(r#"{"type":"welcome"}"#.into()).ok();
                    }
                    Event::Asked { command, .. } => {
                        commands.send(command).ok();
                    }
                }
            }
        });
        Self {
            server,
            token,
            asked,
            joined,
            lease,
        }
    }

    async fn paired(&self) -> Line {
        let mut line = dial(self.server.address()).await;
        greet(&mut line, self.token.text()).await;
        assert_eq!(kind(&mut line).await, "welcome");
        line
    }
}

fn moment() -> Moment {
    let shown = Shown {
        playing: true,
        loading: false,
        track: None,
        duration_ms: 180_000,
        rate: 1.5,
        volume: 1.,
        can: Can {
            play: true,
            seek: true,
            volume: true,
            next: true,
            previous: true,
        },
        list: None,
    };
    Moment {
        shown: Arc::new(shown),
        marks: Arc::default(),
        at: Duration::from_secs(5),
        stamp: Instant::now().checked_sub(Duration::from_secs(60)).unwrap(),
    }
}

fn place(port: u16, limits: Limits) -> Place {
    Place {
        address: Ipv4Addr::LOCALHOST,
        ports: vec![port],
        limits,
    }
}

async fn dial(address: SocketAddrV4) -> Line {
    try_dial(address, &format!("http://{address}"))
        .await
        .unwrap()
}

async fn try_dial(
    address: SocketAddrV4,
    origin: &str,
) -> Result<Line, tokio_tungstenite::tungstenite::Error> {
    let mut request = format!("ws://{address}/ws").into_client_request().unwrap();
    request
        .headers_mut()
        .insert("Origin", HeaderValue::from_str(origin).unwrap());
    Ok(tokio_tungstenite::connect_async(request).await?.0)
}

async fn say(line: &mut Line, message: Value) {
    line.send(Message::Text(message.to_string().into()))
        .await
        .unwrap();
}

async fn greet(line: &mut Line, token: &str) {
    say(line, json!({"type": "hello", "version": 1, "token": token})).await;
}

async fn next(line: &mut Line) -> Message {
    timeout(PATIENCE, line.next())
        .await
        .expect("nothing came")
        .expect("the connection ended")
        .expect("the connection broke")
}

async fn read(line: &mut Line) -> Value {
    loop {
        match next(line).await {
            Message::Text(text) => return serde_json::from_str(&text).unwrap(),
            Message::Ping(_) => {}
            other => panic!("{other:?} came instead of a message"),
        }
    }
}

async fn kind(line: &mut Line) -> String {
    read(line).await["type"].as_str().unwrap().to_owned()
}

async fn closed(line: &mut Line) -> u16 {
    loop {
        match next(line).await {
            Message::Close(Some(frame)) => return frame.code.into(),
            Message::Close(None) => panic!("closed without a code"),
            _ => {}
        }
    }
}

async fn fetch(address: SocketAddrV4, target: &str) -> String {
    let mut stream = TcpStream::connect(address).await.unwrap();
    stream
        .write_all(format!("GET {target} HTTP/1.1\r\nHost: {address}\r\n\r\n").as_bytes())
        .await
        .unwrap();
    let mut answer = Vec::new();
    timeout(PATIENCE, stream.read_to_end(&mut answer))
        .await
        .unwrap()
        .unwrap();
    String::from_utf8_lossy(&answer).into_owned()
}

#[tokio::test]
async fn a_phone_gets_nothing_before_the_right_token() {
    let desk = Desk::open(Limits::default()).await;
    let address = desk.server.address();

    for (hello, code) in [
        (
            json!({"type": "hello", "version": 1, "token": "wrong"}),
            4401,
        ),
        (json!({"type": "hello", "version": 1}), 4401),
        (
            json!({"type": "hello", "version": 2, "token": desk.token.text()}),
            4426,
        ),
        (json!({"type": "play"}), 1008),
        (json!("hello"), 1008),
    ] {
        let mut line = dial(address).await;
        say(&mut line, hello.clone()).await;
        match next(&mut line).await {
            Message::Close(Some(frame)) => assert_eq!(u16::from(frame.code), code, "{hello}"),
            other => panic!("{hello} was answered with {other:?}"),
        }
    }
    assert!(try_dial(address, "http://evil.example").await.is_err());
    assert_eq!(*desk.server.hub.phones().borrow(), 0);
}

#[tokio::test]
async fn a_silent_phone_is_dropped() {
    let desk = Desk::open(Limits {
        hello: Duration::from_millis(50),
        request: Duration::from_millis(50),
        ..Limits::default()
    })
    .await;

    let mut line = dial(desk.server.address()).await;
    assert_eq!(closed(&mut line).await, 4408);

    let mut idle = TcpStream::connect(desk.server.address()).await.unwrap();
    let read = timeout(PATIENCE, idle.read(&mut [0; 8])).await.unwrap();
    assert!(matches!(read, Ok(0) | Err(_)));
}

#[tokio::test]
async fn a_paired_phone_hears_news_and_is_obeyed() {
    let mut desk = Desk::open(Limits::default()).await;
    let mut line = desk.paired().await;
    let state = read(&mut line).await;
    assert_eq!(state["type"], "state");
    let position = state["position_ms"].as_u64().unwrap();
    assert!((95_000..105_000).contains(&position), "{position}");
    assert_eq!(kind(&mut line).await, "queue");

    say(&mut line, json!({"type": "ping"})).await;
    assert_eq!(kind(&mut line).await, "pong");

    say(&mut line, json!({"type": "volume", "level": 0.5})).await;
    say(&mut line, json!({"type": "next"})).await;
    let asked = [desk.asked.recv().await, desk.asked.recv().await];
    assert_eq!(asked, [Some(Command::Volume(0.5)), Some(Command::Next)]);

    desk.server
        .hub
        .theme
        .send_replace(r#"{"type":"theme"}"#.into());
    assert_eq!(kind(&mut line).await, "theme");

    say(&mut line, json!({"type": "volume", "level": 7})).await;
    assert_eq!(closed(&mut line).await, 1008);
}

#[tokio::test]
async fn a_phone_that_falls_behind_on_its_own_news_is_let_go() {
    let mut desk = Desk::open(Limits::default()).await;
    let mut line = desk.paired().await;
    let mut other = desk.paired().await;
    let news = desk.joined.recv().await.unwrap();
    news.send(r#"{"type":"library"}"#.into()).await.unwrap();
    while kind(&mut line).await != "library" {}

    drop(news);
    assert_eq!(closed(&mut line).await, 4429);
    say(&mut other, json!({"type": "ping"})).await;
    while kind(&mut other).await != "pong" {}
}

#[tokio::test]
async fn too_much_from_a_phone_closes_its_connection() {
    let desk = Desk::open(Limits {
        burst: 5.,
        per_second: 0.,
        phones: 2,
        ..Limits::default()
    })
    .await;

    let mut flood = desk.paired().await;
    for _ in 0..6 {
        say(&mut flood, json!({"type": "play"})).await;
    }
    assert_eq!(closed(&mut flood).await, 4429);

    let mut large = desk.paired().await;
    say(&mut large, json!({"type": "jump", "id": "a".repeat(5000)})).await;
    assert_eq!(closed(&mut large).await, 1009);

    drop((flood, large));
    let mut phones = desk.server.hub.phones();
    timeout(PATIENCE, phones.wait_for(|phones| *phones == 0))
        .await
        .unwrap()
        .unwrap();
    let _seated = (desk.paired().await, desk.paired().await);
    let mut third = dial(desk.server.address()).await;
    greet(&mut third, desk.token.text()).await;
    assert_eq!(closed(&mut third).await, 4429);
}

#[tokio::test]
async fn strangers_cannot_take_every_seat() {
    let desk = Desk::open(Limits {
        guests: 2,
        ..Limits::default()
    })
    .await;
    let address = desk.server.address();
    let phone = desk.paired().await;
    let mut waiting = Vec::new();
    for _ in 0..2 {
        waiting.push(dial(address).await);
    }

    assert!(
        try_dial(address, &format!("http://{address}"))
            .await
            .is_err()
    );
    assert_eq!(*desk.server.hub.phones().borrow(), 1);

    drop(waiting);
    let mut phones = desk.server.hub.phones();
    drop(phone);
    timeout(PATIENCE, phones.wait_for(|phones| *phones == 0))
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn revoking_closes_every_phone_and_only_the_new_token_opens() {
    let desk = Desk::open(Limits::default()).await;
    let mut paired = desk.paired().await;
    let mut waiting = dial(desk.server.address()).await;
    let fresh = Token::fresh().unwrap();
    desk.server.hub.revoke(fresh.clone());

    assert_eq!(closed(&mut paired).await, 4401);
    assert_eq!(closed(&mut waiting).await, 4401);

    let mut old = dial(desk.server.address()).await;
    greet(&mut old, desk.token.text()).await;
    assert_eq!(closed(&mut old).await, 4401);
    let mut new = dial(desk.server.address()).await;
    greet(&mut new, fresh.text()).await;
    assert_eq!(kind(&mut new).await, "welcome");
}

#[tokio::test]
async fn closing_frees_the_port_and_tells_the_phones() {
    let desk = Desk::open(Limits::default()).await;
    let address = desk.server.address();
    let mut line = desk.paired().await;
    let Desk {
        server,
        token,
        lease,
        ..
    } = desk;
    let ending = server.close().unwrap();

    assert_eq!(closed(&mut line).await, 1001);
    ending.await.unwrap();
    assert!(TcpStream::connect(address).await.is_err());

    let (again, _) = Server::open(place(address.port(), Limits::default()), token, lease)
        .await
        .unwrap();
    assert_eq!(again.address(), address);
}

#[tokio::test]
async fn a_taken_port_gives_way_to_the_next() {
    let taken = Desk::open(Limits::default()).await;
    let port = taken.server.address().port();
    let mut place = place(port, Limits::default());
    place.ports.push(0);
    let (server, _) = Server::open(place, taken.token.clone(), Arc::default())
        .await
        .unwrap();
    assert_ne!(server.address().port(), port);
}

#[tokio::test]
async fn files_and_covers_carry_their_headers() {
    let desk = Desk::open(Limits::default()).await;
    let address = desk.server.address();

    let page = fetch(address, "/").await;
    assert!(page.starts_with("HTTP/1.1 200 OK\r\n"));
    for header in [
        &format!("connect-src 'self' ws://{address};"),
        "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self';",
        "X-Content-Type-Options: nosniff\r\n",
        "Referrer-Policy: no-referrer\r\n",
        "Cache-Control: no-store\r\n",
    ] {
        assert!(page.contains(header), "{header}");
    }
    assert!(!page.contains(desk.token.text()));

    let picture = Picture {
        kind: "image/png",
        bytes: b"picture"[..].into(),
    };
    let key = desk
        .server
        .hub
        .covers()
        .keep("source".into(), picture)
        .unwrap();
    let cover = fetch(address, &format!("/cover/{key}")).await;
    assert!(cover.contains("Content-Type: image/png\r\n"));
    assert!(cover.contains("Cache-Control: private, max-age=86400\r\n"));
    assert!(cover.ends_with("\r\n\r\npicture"));
    assert!(
        fetch(address, "/favicon.ico")
            .await
            .starts_with("HTTP/1.1 204 ")
    );
    let missing = fetch(address, "/cover/source").await;
    assert!(missing.starts_with("HTTP/1.1 404 "));
}

fn network(name: &str, home: bool) -> PhoneNetwork {
    PhoneNetwork {
        name: name.to_owned(),
        address: Ipv4Addr::LOCALHOST,
        home,
        rank: 0,
    }
}

#[tokio::test]
async fn a_promised_cover_is_fetched_once_it_is_asked_for() {
    let desk = Desk::open(Limits::default()).await;
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("cover.png");
    image::RgbImage::new(900, 900).save(&path).unwrap();
    let source = format!("file://{}", path.display());
    let key = desk.server.hub.covers().promise(&source).unwrap();

    for _ in 0..2 {
        let cover = fetch(desk.server.address(), &format!("/cover/{key}")).await;
        assert!(cover.starts_with("HTTP/1.1 200 OK\r\n"), "{cover:.80}");
        assert!(cover.contains("Content-Type: image/jpeg\r\n"));
        std::fs::remove_file(&path).ok();
    }
}

#[tokio::test]
async fn a_cover_nobody_waits_for_any_more_is_dropped() {
    let desk = Desk::open(Limits::default()).await;
    let address = desk.server.address();
    let silent = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let source = format!("http://{}/cover", silent.local_addr().unwrap());
    music::picture::trust(&source);
    let key = desk.server.hub.covers().promise(&source).unwrap();

    let mut phone = TcpStream::connect(address).await.unwrap();
    phone
        .write_all(format!("GET /cover/{key} HTTP/1.1\r\nHost: {address}\r\n\r\n").as_bytes())
        .await
        .unwrap();
    let (mut asked, _) = timeout(PATIENCE, silent.accept()).await.unwrap().unwrap();
    drop(phone);
    let mut rest = Vec::new();
    let ended = timeout(PATIENCE, asked.read_to_end(&mut rest)).await;
    assert!(ended.is_ok(), "the cover is still being fetched");
}

struct Room<'a> {
    deck: Deck<'a>,
    phone: Entity<Phone>,
    session: Entity<Session>,
    library: Entity<Library>,
    shop: Arc<Shop>,
    networks: Arc<Mutex<Vec<PhoneNetwork>>>,
    root: tempfile::TempDir,
    runtime: tokio::runtime::Runtime,
}

impl<'a> Room<'a> {
    fn new(songs: &[&str], cx: &'a mut TestAppContext) -> Self {
        cx.executor().allow_parking();
        let mut deck = Deck::new(false, songs, cx);
        let (session, settings) = deck.owners();
        let playback = deck.playback.clone();
        let queue = deck.queue();
        let shop = Arc::new(Shop {
            listed: numbered("s", 250),
            ..Shop::default()
        });
        shop.shelves.lock().unwrap().playlists = ["mix", "other"]
            .map(|id| (id.to_owned(), format!("The {id}"), Vec::new()))
            .into();
        session.update(deck.cx, |session, _| {
            session.serve("shop", shop.clone(), Features::default())
        });
        let root = tempfile::tempdir().unwrap();
        let cache = storage::Cache::at(root.path().join("cache.sqlite"));
        let library = {
            let (session, io) = (session.clone(), deck.cx.update(|cx| Io::global(cx)));
            deck.cx.new(|cx| Library::new(session, io, cache, cx))
        };
        let networks = Arc::new(Mutex::new(vec![network("test", true)]));
        let (held, shelves) = (session.clone(), library.clone());
        let seen = networks.clone();
        let phone = deck.cx.update(|cx| {
            let io = Io::global(cx);
            let cover = cx.new(|cx| Cover::new(session.clone(), playback.clone(), io.clone(), cx));
            let listening = cx.new(|cx| {
                Listening::new(
                    playback.clone(),
                    queue.clone(),
                    session.clone(),
                    settings.clone(),
                    io.clone(),
                    cx,
                )
            });
            let (held_session, held_settings) = (session.clone(), settings.clone());
            let sources = Sources {
                playback,
                queue,
                cover,
                listening,
                settings,
                session,
                library,
                network: cx.new(|cx| Network::new(held_session, held_settings, io.clone(), cx)),
            };
            let setup = Setup {
                find: {
                    let networks = networks.clone();
                    Arc::new(move || Ok(networks.lock().unwrap().clone()))
                },
                ports: vec![0],
                tokens: TokenFile::none(),
                limits: Limits::default(),
            };
            cx.new(|cx| Phone::over(sources, setup, io, cx))
        });
        Self {
            deck,
            phone,
            session: held,
            library: shelves,
            shop,
            networks: seen,
            root,
            runtime: tokio::runtime::Runtime::new().unwrap(),
        }
    }

    fn ask<T>(&mut self, ask: impl FnOnce(&mut Phone, &mut gpui::Context<Phone>) -> T) -> T {
        self.phone.update(self.deck.cx, ask)
    }

    fn until(&mut self, what: &str, met: impl Fn(&Phone) -> bool) {
        for _ in 0..1000 {
            self.deck.cx.run_until_parked();
            if self.deck.cx.read_entity(&self.phone, |phone, _| met(phone)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("it never happened: {what}");
    }

    fn run<T: Send + 'static>(&mut self, work: impl Future<Output = T> + Send + 'static) -> T {
        let work = self.runtime.spawn(work);
        for _ in 0..2000 {
            if work.is_finished() {
                return self.runtime.block_on(work).unwrap();
            }
            self.deck.wait(Duration::from_millis(10));
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("the phone never got its answer");
    }

    fn say(&mut self, mut line: Line, message: Value) -> Line {
        self.run(async move {
            say(&mut line, message).await;
            line
        })
    }

    fn state(&mut self, line: Line, met: fn(&Value) -> bool) -> (Line, Value) {
        self.message(line, "state", met)
    }

    fn message(
        &mut self,
        mut line: Line,
        kind: &'static str,
        met: fn(&Value) -> bool,
    ) -> (Line, Value) {
        self.run(async move {
            loop {
                let message = read(&mut line).await;
                if message["type"] == kind && met(&message) {
                    return (line, message);
                }
            }
        })
    }

    fn pair(&mut self) -> (Line, Vec<Value>) {
        self.ask(|phone, cx| phone.set_on(true, cx));
        self.until("the remote turns on", |phone| {
            phone.status() == PhoneStatus::On
        });
        let link = self.ask(|phone, _| phone.link()).unwrap();
        let (page, token) = link.split_once("/#").unwrap();
        let address: SocketAddrV4 = page.strip_prefix("http://").unwrap().parse().unwrap();
        let token = token.to_owned();
        self.run(async move {
            let mut line = dial(address).await;
            greet(&mut line, &token).await;
            let mut told = Vec::new();
            while told.len() < 3 {
                told.push(read(&mut line).await);
            }
            (line, told)
        })
    }
}

#[gpui::test]
fn a_phone_sees_and_steers_what_plays(cx: &mut TestAppContext) {
    let mut room = Room::new(&["one", "two", "three", "four"], cx);
    room.deck.plays(3);
    let (line, told) = room.pair();
    let [welcome, state, queue] = &told[..] else {
        panic!("{told:?}");
    };
    assert_eq!(welcome["type"], "welcome");
    assert_eq!(welcome["labels"].as_object().unwrap().len(), 34);
    assert_eq!(state["track"]["title"], "one");
    assert_eq!(state["playing"], true);
    assert_eq!(state["duration_ms"], 180_000);
    assert_eq!(state["rate"], 1.);
    assert_eq!(state["can"]["seek"], true);
    assert_eq!(state["can"]["play"], true);
    let titles: Vec<_> = queue["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, ["two", "three", "four"]);
    assert_eq!(queue["more"], 0);
    room.until("a phone is counted", |phone| phone.phones() == 1);

    room.deck.act(|playback, cx| {
        playback.keep_pace(1.25);
        playback.settle_pace(cx);
    });
    let (line, _) = room.state(line, |state| state["rate"] == 1.25);

    let line = room.say(line, json!({"type": "pause"}));
    let (line, _) = room.state(line, |state| state["playing"] == false);

    let line = room.say(line, json!({"type": "seek", "position_ms": 999_000}));
    let (line, _) = room.state(line, |state| state["position_ms"] == 180_000);

    let id = queue["items"][1]["id"].clone();
    let line = room.say(line, json!({"type": "jump", "id": id}));
    let (line, _) = room.state(line, |state| state["track"]["title"] == "three");
    let line = room.say(line, json!({"type": "jump", "id": id}));
    let (line, state) = room.state(line, |_| true);
    assert_eq!(
        (&state["track"]["title"], &state["playing"]),
        (&json!("three"), &json!(true))
    );

    let line = room.say(line, json!({"type": "volume", "level": 0.25}));
    let (_line, _) = room.state(line, |state| state["volume"] == 0.25);
    room.deck.wait(Duration::from_secs(1));
    let kept = room.deck.cx.read_entity(&room.phone, |phone, cx| {
        phone.sources.settings.read(cx).volume()
    });
    assert_eq!(kept, 0.25);
}

#[gpui::test]
fn nothing_is_worked_out_while_no_phone_is_connected(cx: &mut TestAppContext) {
    let mut room = Room::new(&["one", "two"], cx);
    let (line, _) = room.pair();
    drop(line);
    room.until("the phone is gone", |phone| phone.phones() == 0);
    room.deck
        .shows(TrackId::Provider("two".into()), PlaybackState::Playing);
    room.deck.wait(Duration::from_secs(1));
    room.ask(|phone, _| {
        assert!(phone.sent.is_none() && phone.listed.is_none() && phone.due.is_none());
        assert!(phone.books.idle());
    });
}

#[gpui::test]
fn disconnecting_makes_a_new_code_and_off_closes_the_port(cx: &mut TestAppContext) {
    let mut room = Room::new(&["one"], cx);
    assert_eq!(
        room.ask(|phone, _| (phone.status(), phone.link())),
        (PhoneStatus::Off, None)
    );

    let (mut line, _) = room.pair();
    let before = room.ask(|phone, _| phone.link()).unwrap();
    room.ask(|phone, cx| phone.disconnect_all(cx));
    assert_eq!(room.run(async move { closed(&mut line).await }), 4401);
    room.until("no phone is left", |phone| phone.phones() == 0);
    let after = room.ask(|phone, _| phone.link()).unwrap();
    assert_ne!(before, after);
    assert_eq!(
        before.split_once('#').unwrap().0,
        after.split_once('#').unwrap().0
    );

    let (mut line, _) = room.pair();
    let address = room.ask(|phone, _| phone.server.as_ref().unwrap().address());
    room.ask(|phone, cx| phone.set_on(false, cx));
    assert_eq!(room.run(async move { closed(&mut line).await }), 1001);
    assert!(room.run(async move { TcpStream::connect(address).await.is_err() }));
    assert_eq!(
        room.ask(|phone, _| (phone.status(), phone.link())),
        (PhoneStatus::Off, None)
    );
}

#[gpui::test]
fn a_phone_browses_playlists_and_plays_from_one(cx: &mut TestAppContext) {
    let mut room = Room::new(&["one", "two"], cx);
    let library = room.library.clone();
    library.update(room.deck.cx, |library, cx| {
        library.refresh(Shelf::Streaming, cx)
    });
    let (line, _) = room.pair();

    let line = room.say(line, json!({"type": "library"}));
    let (line, library) = room.message(line, "library", |library| {
        library["items"].as_array().unwrap().len() == 3
    });
    let items = library["items"].as_array().unwrap();
    assert_eq!(items[0]["kind"], "liked");
    assert_eq!(
        (&items[1]["kind"], &items[1]["title"]),
        (&json!("playlist"), &json!("The mix"))
    );
    assert!(!items[1]["id"].as_str().unwrap().contains("mix"));

    let mix = items[1]["id"].clone();
    let line = room.say(line, json!({"type": "open", "id": mix, "offset": 0}));
    let (line, loading) = room.message(line, "list", |_| true);
    assert_eq!((&loading["id"], &loading["loading"]), (&mix, &json!(true)));
    let (line, page) = room.message(line, "list", |_| true);
    assert_eq!(
        (&page["loading"], &page["total"], &page["more"]),
        (&json!(false), &json!(250), &json!(true))
    );
    assert_eq!(page["items"].as_array().unwrap().len(), 100);
    let read = room.shop.count("read mix");
    let line = room.say(line, json!({"type": "open", "id": mix, "offset": 200}));
    let (line, end) = room.message(line, "list", |_| true);
    assert_eq!((&end["offset"], &end["more"]), (&json!(200), &json!(false)));
    assert_eq!(end["items"].as_array().unwrap().len(), 50);
    assert_eq!(room.shop.count("read mix"), read);

    let item = page["items"][3]["id"].clone();
    let line = room.say(line, json!({"type": "play_from", "id": mix, "item": item}));
    let (line, state) = room.state(line, |state| state["track"]["title"] == "Song number3");
    assert_eq!(state["list"], mix);
    assert_eq!(state["item"], item);
    room.deck
        .cx
        .read_entity(&room.deck.playback, |playback, cx| {
            assert_eq!(playback.shown_queue(cx).sections.upcoming, 246);
            let origin = playback.shown_origin(cx).unwrap();
            assert_eq!(origin, Origin::playlist(ItemId::provider("mix")));
            assert_eq!(origin.name.unwrap().as_ref(), "The mix");
        });

    let line = room.say(
        line,
        json!({"type": "play_from", "id": mix, "item": "99-0"}),
    );
    let (line, _) = room.message(line, "list", |list| list["failed"] == true);
    let line = room.say(line, json!({"type": "open", "id": "mix"}));
    let (line, _) = room.message(line, "list", |list| list["failed"] == true);
    room.deck.act(|playback, cx| playback.set_shuffle(true, cx));
    let line = room.say(
        line,
        json!({"type": "play_list", "id": mix, "shuffle": false}),
    );
    let (line, _) = room.state(line, |state| state["track"]["title"] == "Song number0");
    room.deck
        .cx
        .read_entity(&room.deck.playback, |playback, cx| {
            assert!(!playback.shown_shuffle(cx));
            let next = playback
                .shown_queue(cx)
                .track(QueuePosition::Upcoming(0), cx);
            assert_eq!(next.unwrap().name, "Song number1");
        });

    let session = room.session.clone();
    session.update(room.deck.cx, |session, cx| session.sign_out(cx));
    let (line, closed) = room.message(line, "list", |list| list["failed"] == true);
    assert_eq!(closed["id"], mix);
    let (line, _) = room.message(line, "library", |library| {
        library["items"].as_array().unwrap().is_empty()
    });
    let line = room.say(line, json!({"type": "play_list", "id": mix}));
    room.message(line, "list", |list| list["failed"] == true);
}

#[gpui::test]
fn a_list_opens_again_once_the_only_phone_is_back(cx: &mut TestAppContext) {
    let mut room = Room::new(&["one"], cx);
    let library = room.library.clone();
    library.update(room.deck.cx, |library, cx| {
        library.refresh(Shelf::Streaming, cx)
    });
    let (line, _) = room.pair();
    let line = room.say(line, json!({"type": "library"}));
    let (line, library) = room.message(line, "library", |library| {
        library["items"].as_array().unwrap().len() == 3
    });
    let mix = library["items"][1]["id"].clone();
    drop(line);
    room.until("the phone is gone", |phone| phone.phones() == 0);

    let (line, _) = room.pair();
    let line = room.say(line, json!({"type": "library"}));
    let line = room.say(line, json!({"type": "open", "id": mix, "offset": 0}));
    let (_line, page) = room.message(line, "list", |list| list["loading"] == false);
    assert_eq!(
        (&page["failed"], &page["total"]),
        (&json!(false), &json!(250))
    );
}

#[gpui::test]
fn covers_outlast_a_short_absence_of_the_only_phone(cx: &mut TestAppContext) {
    let mut room = Room::new(&["one"], cx);
    let (line, _) = room.pair();
    let hub = room.ask(|phone, _| phone.server.as_ref().unwrap().hub.clone());
    let picture = Picture {
        kind: "image/png",
        bytes: b"picture"[..].into(),
    };
    let key = hub.covers().keep("source".into(), picture).unwrap();
    drop(line);
    room.until("the phone is gone", |phone| phone.phones() == 0);
    assert_eq!(hub.covers().key_of("source"), Some(key));

    room.deck.wait(COVERS_KEPT);
    assert_eq!(hub.covers().key_of("source"), None);
}

#[gpui::test]
fn a_change_one_phone_asks_about_reaches_the_other_too(cx: &mut TestAppContext) {
    let mut room = Room::new(&["one"], cx);
    let library = room.library.clone();
    library.update(room.deck.cx, |library, cx| {
        library.refresh(Shelf::Streaming, cx)
    });
    let (line, _) = room.pair();
    let line = room.say(line, json!({"type": "library"}));
    let (line, _) = room.message(line, "library", |library| {
        library["items"].as_array().unwrap().len() == 3
    });
    let (_other, _) = room.pair();

    let session = room.session.clone();
    session.update(room.deck.cx, |session, cx| session.sign_out(cx));
    room.ask(|phone, cx| phone.browse(2, Browse::Library, cx));
    room.message(line, "library", |library| {
        library["items"].as_array().unwrap().is_empty()
    });
}

#[gpui::test]
fn a_cover_that_could_not_be_fetched_is_tried_again(cx: &mut TestAppContext) {
    let mut room = Room::new(&["one"], cx);
    let shop = room.run(async { TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap() });
    let source = format!("http://{}/cover", shop.local_addr().unwrap());
    music::picture::trust(&source);
    let song = Track {
        id: Some(TrackId::Provider("two".into())),
        name: "two".into(),
        cover: Some(source.into()),
        duration: Duration::from_secs(180),
        playable: true,
        ..Track::default()
    };
    room.deck
        .act(|playback, cx| playback.start(vec![song], 0, None, cx));
    let (line, told) = room.pair();
    assert_eq!(told[1]["track"]["cover"], Value::Null);

    room.run(async move {
        let mut picture = std::io::Cursor::new(Vec::new());
        image::RgbImage::new(8, 8)
            .write_to(&mut picture, image::ImageFormat::Png)
            .unwrap();
        for (status, body) in [
            ("404 Not Found", Vec::new()),
            ("200 OK", picture.into_inner()),
        ] {
            let (mut asked, _) = shop.accept().await.unwrap();
            assert!(asked.read(&mut [0; 2048]).await.unwrap() > 0);
            let head = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            asked.write_all(head.as_bytes()).await.unwrap();
            asked.write_all(&body).await.unwrap();
        }
    });
    room.state(line, |state| state["track"]["cover"].is_string());
}

#[gpui::test]
fn a_phone_plays_a_playlist_kept_here_and_sees_what_cannot_play(cx: &mut TestAppContext) {
    let mut room = Room::new(&["one"], cx);
    let song = |id: &str, name: &str, playable| Track {
        id: Some(TrackId::from(id)),
        name: name.to_owned(),
        playable,
        ..Track::default()
    };
    let road = ItemId::local("local-playlist:road");
    let shop = Shop {
        listed: vec![
            song("side:soundcloud:7", "", false),
            song("7", "Seven", true),
            song("local:/a.mp3", "Mine", true),
        ],
        ..Shop::default()
    };
    shop.shelves.lock().unwrap().playlists =
        vec![(road.to_string(), "Road".to_owned(), Vec::new())];
    let mut files = Arc::<Drawer>::default().session(Arc::new(Silent));
    files.api = Arc::new(shop);
    let session = room.session.clone();
    session.update(room.deck.cx, |session, cx| session.serve_files(files, cx));
    let (line, _) = room.pair();

    let line = room.say(line, json!({"type": "library"}));
    let named = |library: &Value| {
        let items = library["items"].as_array().unwrap().iter();
        items.clone().find(|item| item["title"] == "Road").cloned()
    };
    let (line, library) = room.message(line, "library", |library| {
        let mut items = library["items"].as_array().unwrap().iter();
        items.any(|item| item["title"] == "Road")
    });
    let kept = named(&library).unwrap()["id"].clone();
    let line = room.say(line, json!({"type": "open", "id": kept, "offset": 0}));
    let (line, page) = room.message(line, "list", |list| list["loading"] == false);
    let rows: Vec<_> = page["items"].as_array().unwrap().iter().collect();
    let shown: Vec<_> = rows
        .iter()
        .map(|row| {
            (
                row["title"].as_str().unwrap(),
                row["playable"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        shown,
        [
            ("Song from another service", false),
            ("Seven", true),
            ("Mine", true)
        ]
    );
    let line = room.say(
        line,
        json!({"type": "play_from", "id": kept, "item": rows[1]["id"]}),
    );
    let (_line, state) = room.state(line, |state| state["track"]["title"] == "Seven");
    assert_eq!((&state["list"], &state["item"]), (&kept, &rows[1]["id"]));
}

#[gpui::test]
fn a_lost_network_never_moves_the_remote_to_a_virtual_one(cx: &mut TestAppContext) {
    let mut room = Room::new(&["one"], cx);
    let real = room.networks.lock().unwrap().clone();
    room.ask(|phone, cx| phone.set_on(true, cx));
    room.until("it turns on", |phone| phone.status() == PhoneStatus::On);
    let link = room.ask(|phone, _| phone.link());

    *room.networks.lock().unwrap() = vec![network("vEthernet (WSL)", false)];
    room.deck.wait(LOOK_SELDOM);
    room.until("the network goes", |phone| {
        phone.status() == PhoneStatus::NoNetwork && phone.link().is_none()
    });

    *room.networks.lock().unwrap() = real;
    room.deck.wait(LOOK_AFTER_TROUBLE);
    room.until("it comes back", |phone| phone.status() == PhoneStatus::On);
    assert_eq!(room.ask(|phone, _| phone.link()), link);
}

#[gpui::test]
fn a_busy_port_is_left_only_until_it_is_free_again(cx: &mut TestAppContext) {
    let mut room = Room::new(&["one"], cx);
    let blocker = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let busy = blocker.local_addr().unwrap().port();
    room.ask(|phone, cx| {
        let settings = phone.sources.settings.clone();
        settings.update(cx, |settings, cx| settings.set_phone_port(busy, cx));
    });
    let port = |phone: &Phone| phone.server.as_ref().map(|server| server.address().port());

    let (line, _) = room.pair();
    assert_ne!(room.ask(|phone, _| port(phone)), Some(busy));
    let kept = room.ask(|phone, cx| phone.sources.settings.read(cx).phone_port());
    assert_eq!(kept, Some(busy));

    drop(blocker);
    room.until("a phone is counted", |phone| phone.phones() == 1);
    room.deck.wait(LOOK_SELDOM);
    std::thread::sleep(Duration::from_millis(50));
    room.deck.wait(Duration::ZERO);
    assert_ne!(room.ask(|phone, _| port(phone)), Some(busy));

    drop(line);
    room.until("the phone leaves", |phone| phone.phones() == 0);
    room.deck.wait(LOOK_SELDOM);
    room.until("the port is taken back", |phone| port(phone) == Some(busy));
}

#[gpui::test]
fn the_network_is_read_seldom_until_a_phone_or_the_code_needs_it(cx: &mut TestAppContext) {
    let mut room = Room::new(&["one"], cx);
    room.ask(|phone, cx| phone.set_on(true, cx));
    room.until("it turns on", |phone| phone.status() == PhoneStatus::On);
    room.networks.lock().unwrap().clear();

    room.deck.wait(LOOK_SELDOM - Duration::from_secs(1));
    std::thread::sleep(Duration::from_millis(50));
    room.deck.wait(Duration::ZERO);
    assert_eq!(room.ask(|phone, _| phone.status()), PhoneStatus::On);

    room.ask(|phone, cx| phone.show_code(true, cx));
    room.until("opening the code looks at once", |phone| {
        phone.status() == PhoneStatus::NoNetwork
    });
    *room.networks.lock().unwrap() = vec![network("test", true)];
    let known = room.ask(|phone, _| phone.sources.network.clone());
    room.ask(|phone, cx| phone.show_code(false, cx));
    known.update(room.deck.cx, |_, cx| cx.emit(Reconnected));
    room.until("a network that is back is noticed", |phone| {
        phone.status() == PhoneStatus::On
    });
}

#[gpui::test]
fn a_song_of_another_service_plays_from_the_phone_and_tells_nothing_of_it(cx: &mut TestAppContext) {
    let mut room = Room::new(&["one"], cx);
    let main = Main::new();
    let session = room.session.clone();
    let (_, settings) = room.deck.owners();
    settings.update(room.deck.cx, |settings, cx| {
        settings.set_all_services(true, cx)
    });
    let maker = Maker {
        named: "side ",
        voice: None,
        joins: room.deck.joins.clone(),
        gains: Default::default(),
        calls: room.deck.log.clone(),
        gathers: false,
        jam: Default::default(),
    };
    session.update(room.deck.cx, |session, cx| {
        session.serve("main", main.clone(), main.features());
        let profile = UserProfile {
            id: "me".to_owned(),
            display_name: "Me".to_owned(),
            avatar: None,
        };
        session.sign_in_as(Some(profile), main.features());
        session.seat_side(Arc::new(Cloud), SideStatus::Live, Some(Arc::new(maker)), cx);
    });
    room.deck.cx.run_until_parked();

    let mut picture = std::io::Cursor::new(Vec::new());
    image::RgbImage::new(64, 64)
        .write_to(&mut picture, image::ImageFormat::Png)
        .unwrap();
    let picture = picture.into_inner();
    let host = room.runtime.block_on(async {
        let server = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .await
            .unwrap();
        let host = server.local_addr().unwrap();
        music::picture::trust(&format!("http://{host}"));
        tokio::spawn(async move {
            while let Ok((mut asked, _)) = server.accept().await {
                assert!(asked.read(&mut [0; 4096]).await.unwrap() > 0);
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n",
                    picture.len()
                );
                asked.write_all(head.as_bytes()).await.unwrap();
                asked.write_all(&picture).await.unwrap();
            }
        });
        host
    });
    let named = |id: &str, name: &str, cover: Option<String>| Track {
        id: Some(TrackId::Provider(id.to_owned())),
        name: name.to_owned(),
        artists: "Somebody".into(),
        cover: cover.map(Into::into),
        duration: Duration::from_secs(180),
        playable: true,
        ..Track::default()
    };
    let songs = vec![
        named("first-1", "First", None),
        named(
            "987654",
            "Aside",
            Some(format!("http://{host}/artwork-42.png")),
        )
        .into_side("soundcloud"),
        named("last-1", "Last", None),
    ];
    room.deck
        .act(|playback, cx| playback.start(songs, 0, None, cx));
    room.deck.wait(Duration::from_secs(2));

    let (line, mut told) = room.pair();
    assert_eq!(told[1]["track"]["title"], "First");
    let aside = told[2]["items"][0].clone();
    assert_eq!(aside["title"], "Aside");
    let mut line = room.say(line, json!({"type": "jump", "id": aside["id"]}));
    let heard = room.run(async move {
        let mut heard = Vec::new();
        loop {
            let message = read(&mut line).await;
            let covered = message["track"]["cover"].is_string();
            heard.push(message);
            if covered {
                return (line, heard);
            }
        }
    });
    line = heard.0;
    told.extend(heard.1);
    let state = told.last().unwrap().clone();
    assert_eq!(state["track"]["title"], "Aside");
    assert_eq!(state["can"]["play"], true);
    assert_eq!(state["can"]["next"], true);
    let address = room.ask(|phone, _| phone.server.as_ref().unwrap().address());
    let target = format!("/cover/{}", state["track"]["cover"].as_str().unwrap());
    let cover = room.run(async move { fetch(address, &target).await });
    assert!(cover.starts_with("HTTP/1.1 200 OK\r\n"), "{cover:.80}");
    assert!(cover.contains("Content-Type: image/png\r\n"));

    for (command, title) in [("next", "Last"), ("previous", "Aside")] {
        line = room.say(line, json!({"type": command}));
        let heard = room.run(async move {
            let mut heard = Vec::new();
            loop {
                let message = read(&mut line).await;
                let there = message["track"]["title"] == title;
                heard.push(message);
                if there {
                    return (line, heard);
                }
            }
        });
        line = heard.0;
        told.extend(heard.1);
    }
    let playing = room.ask(|phone, cx| {
        let playback = phone.sources.playback.read(cx);
        playback.track().and_then(|track| track.id.clone())
    });
    assert_eq!(playing, Some("side:soundcloud:987654".into()));

    let host = host.to_string();
    for message in &told {
        let text = message.to_string().to_lowercase();
        for secret in ["soundcloud", "side:", "987654", "artwork-42", &host] {
            assert!(!text.contains(secret), "{secret} was told in {text}");
        }
    }
    for call in main.calls() {
        for secret in ["Aside", "side:", "987654", "artwork-42"] {
            assert!(!call.about.contains(secret), "{call:?}");
        }
    }
}

#[test]
fn only_the_newest_of_waiting_starts_is_carried_out() {
    let asked = |command| Event::Asked { phone: 1, command };
    let from = |id: &str| {
        asked(Command::Browse(Browse::PlayList {
            id: id.to_owned(),
            shuffle: false,
        }))
    };
    let left: Vec<Command> = newest(vec![
        from("a"),
        asked(Command::Next),
        asked(Command::Jump("b".to_owned())),
        asked(Command::Next),
        from("c"),
        asked(Command::Volume(0.5)),
    ])
    .into_iter()
    .filter_map(|event| match event {
        Event::Asked { command, .. } => Some(command),
        Event::Joined { .. } => None,
    })
    .collect();
    assert_eq!(
        left,
        [
            Command::Next,
            Command::Next,
            Command::Browse(Browse::PlayList {
                id: "c".to_owned(),
                shuffle: false,
            }),
            Command::Volume(0.5),
        ]
    );
}

#[gpui::test]
fn a_new_token_that_cannot_be_kept_is_told(cx: &mut TestAppContext) {
    let mut room = Room::new(&["one"], cx);
    let blocked = room.root.path().join("blocked");
    std::fs::write(&blocked, "").unwrap();
    room.ask(|phone, cx| {
        phone.setup.tokens = TokenFile::at(blocked.join("token"));
        phone.disconnect_all(cx);
    });
    let toasts = room.deck.cx.update(Toasts::entity);
    room.deck.cx.read_entity(&toasts, |toasts, _| {
        assert!(
            toasts
                .shown()
                .iter()
                .any(|toast| toast.key == "toast-phone-remote-unsaved")
        );
    });
}

#[gpui::test]
fn a_library_that_failed_says_so_and_is_tried_again_when_asked(cx: &mut TestAppContext) {
    let mut room = Room::new(&["one"], cx);
    room.shop.fail("list", [Some(Fault::Refused)]);
    let library = room.library.clone();
    library.update(room.deck.cx, |library, cx| {
        library.refresh(Shelf::Streaming, cx)
    });
    let (line, _) = room.pair();

    let line = room.say(line, json!({"type": "library"}));
    let (line, _) = room.message(line, "library", |library| {
        library["failed"] == true && library["loading"] == false
    });
    let line = room.say(line, json!({"type": "library"}));
    let (_line, library) = room.message(line, "library", |library| {
        library["failed"] == false && library["loading"] == false
    });
    assert_eq!(library["items"].as_array().unwrap().len(), 3);
}
