use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, bail};
use futures::{SinkExt as _, StreamExt as _};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{OwnedMutexGuard, Semaphore, mpsc, oneshot, watch};
use tokio::task::{JoinHandle, JoinSet};
use tokio::time::timeout;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::protocol::{CloseFrame, Role, WebSocketConfig};
use tokio_tungstenite::tungstenite::{Error, Message, Utf8Bytes};

use super::address::is_near;
use super::covers::{self, Covers, Fit, Found, Picture};
use super::http::{self, Request, Route};
use super::token::Token;
use super::wire::{self, Browse, Command, Heard, Hello, Moment, close};

const MAX_MESSAGE: usize = 4 * 1024;
const READ_BUFFER: usize = 4 * 1024;
const MAX_WRITE: usize = 2 * 1024 * 1024;
const EVENTS: usize = 64;
const NEWS: usize = 32;
const BUSY: Duration = Duration::from_secs(2);
const COVERS_AT_ONCE: usize = 4;
const ACCEPT_PAUSE: Duration = Duration::from_millis(100);
const ACCEPT_TRIES: u32 = 50;
const FAREWELL: Duration = Duration::from_millis(300);
const WIND_DOWN: Duration = Duration::from_secs(1);
const DRAIN: Duration = Duration::from_millis(500);
const DRAINED: u64 = 64 * 1024;

type Socket = WebSocketStream<TcpStream>;

#[derive(Clone, Copy)]
pub(super) struct Limits {
    pub(super) request: Duration,
    pub(super) answer: Duration,
    pub(super) hello: Duration,
    pub(super) send: Duration,
    pub(super) ping: Duration,
    pub(super) silence: Duration,
    pub(super) phones: usize,
    pub(super) guests: usize,
    pub(super) per_peer: usize,
    pub(super) burst: f32,
    pub(super) per_second: f32,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            request: Duration::from_secs(5),
            answer: Duration::from_secs(30),
            hello: Duration::from_secs(5),
            send: Duration::from_secs(10),
            ping: Duration::from_secs(20),
            silence: Duration::from_secs(50),
            phones: 8,
            guests: 48,
            per_peer: 12,
            burst: 60.,
            per_second: 30.,
        }
    }
}

pub(super) enum Event {
    Joined {
        phone: u64,
        news: mpsc::Sender<Utf8Bytes>,
        reply: oneshot::Sender<Utf8Bytes>,
    },
    Asked {
        phone: u64,
        command: Command,
    },
}

impl Event {
    pub(super) fn starts(&self) -> bool {
        matches!(
            self,
            Self::Asked {
                command: Command::Jump(_)
                    | Command::Browse(Browse::PlayList { .. } | Browse::PlayFrom { .. }),
                ..
            }
        )
    }
}

#[derive(Clone, Copy)]
struct Signal {
    pairing: u64,
    open: bool,
}

#[derive(Default)]
struct Seats {
    phones: usize,
    guests: usize,
    paired: u64,
    peers: HashMap<Ipv4Addr, usize>,
}

pub(super) struct Hub {
    address: SocketAddrV4,
    token: Mutex<Token>,
    signal: watch::Sender<Signal>,
    phones: watch::Sender<usize>,
    pub(super) state: watch::Sender<Option<Moment>>,
    pub(super) queue: watch::Sender<Utf8Bytes>,
    pub(super) theme: watch::Sender<Utf8Bytes>,
    pub(super) covers: Mutex<Covers>,
    drawing: Semaphore,
    events: mpsc::Sender<Event>,
    seats: Mutex<Seats>,
    limits: Limits,
}

impl Hub {
    pub(super) fn covers(&self) -> MutexGuard<'_, Covers> {
        locked(&self.covers)
    }

    pub(super) fn phones(&self) -> watch::Receiver<usize> {
        self.phones.subscribe()
    }

    async fn picture(&self, key: &str) -> Option<Picture> {
        let find = || self.covers().find(key);
        if let Found::Ready(picture) = find()? {
            return Some(picture);
        }
        let _turn = self.drawing.acquire().await.ok()?;
        let source = match find()? {
            Found::Ready(picture) => return Some(picture),
            Found::Promised(source) => source,
        };
        match covers::load(source, Fit::LISTED).await {
            Ok(picture) => {
                self.covers().fulfil(key, picture.clone());
                Some(picture)
            }
            Err(error) => {
                log::debug!("phone: cannot prepare a list's cover: {error:#}");
                None
            }
        }
    }

    pub(super) fn revoke(&self, token: Token) {
        *locked(&self.token) = token;
        self.covers().clear();
        self.signal.send_modify(|signal| signal.pairing += 1);
    }
}

pub(super) struct Place {
    pub(super) address: Ipv4Addr,
    pub(super) ports: Vec<u16>,
    pub(super) limits: Limits,
}

pub(super) struct Server {
    pub(super) hub: Arc<Hub>,
    task: Option<JoinHandle<()>>,
}

impl Server {
    pub(super) async fn open(
        place: Place,
        token: Token,
        lease: Arc<tokio::sync::Mutex<()>>,
    ) -> Result<(Self, mpsc::Receiver<Event>)> {
        let lease = lease.lock_owned().await;
        let listener = bind(place.address, &place.ports).await?;
        let SocketAddr::V4(address) = listener.local_addr().context("cannot read the port")? else {
            bail!("the listener has no IPv4 address");
        };
        let (events, heard) = mpsc::channel(EVENTS);
        let hub = Arc::new(Hub {
            address,
            token: Mutex::new(token),
            signal: watch::Sender::new(Signal {
                pairing: 0,
                open: true,
            }),
            phones: watch::Sender::new(0),
            state: watch::Sender::default(),
            queue: watch::Sender::default(),
            theme: watch::Sender::default(),
            covers: Mutex::default(),
            drawing: Semaphore::new(COVERS_AT_ONCE),
            events,
            seats: Mutex::default(),
            limits: place.limits,
        });
        let task = tokio::spawn(serve(listener, hub.clone(), lease));
        let server = Self {
            hub,
            task: Some(task),
        };
        Ok((server, heard))
    }

    pub(super) fn address(&self) -> SocketAddrV4 {
        self.hub.address
    }

    pub(super) fn serving(&self) -> bool {
        self.task.as_ref().is_some_and(|task| !task.is_finished())
    }

    pub(super) fn close(mut self) -> Option<JoinHandle<()>> {
        self.task.take()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.hub.signal.send_modify(|signal| signal.open = false);
    }
}

async fn bind(address: Ipv4Addr, ports: &[u16]) -> Result<TcpListener> {
    let mut refused = None;
    for port in ports {
        match TcpListener::bind((address, *port)).await {
            Ok(listener) => return Ok(listener),
            Err(error) => refused = Some(error),
        }
    }
    match refused {
        Some(error) => Err(error).context("cannot open a port"),
        None => bail!("there is no port to open"),
    }
}

async fn serve(listener: TcpListener, hub: Arc<Hub>, lease: OwnedMutexGuard<()>) {
    let mut signal = hub.signal.subscribe();
    let mut visits = JoinSet::new();
    let mut refused = 0;
    while refused < ACCEPT_TRIES {
        tokio::select! {
            biased;
            () = shut(&mut signal) => break,
            Some(_) = visits.join_next(), if !visits.is_empty() => {}
            accepted = listener.accept() => match accepted {
                Ok((stream, SocketAddr::V4(peer))) => {
                    refused = 0;
                    if let Some(seat) = Seat::take(&hub, *peer.ip()) {
                        visits.spawn(visit(stream, seat));
                    }
                }
                Ok(_) => {}
                Err(error) => {
                    refused += 1;
                    if refused == ACCEPT_TRIES {
                        log::warn!("phone: the port takes no connections: {error}");
                    }
                    tokio::time::sleep(ACCEPT_PAUSE).await;
                }
            },
        }
    }
    drop(listener);
    drop(lease);
    timeout(WIND_DOWN, async {
        while visits.join_next().await.is_some() {}
    })
    .await
    .ok();
}

async fn shut(signal: &mut watch::Receiver<Signal>) {
    signal.wait_for(|signal| !signal.open).await.ok();
}

struct Seat {
    hub: Arc<Hub>,
    peer: Ipv4Addr,
    phone: bool,
}

impl Seat {
    fn take(hub: &Arc<Hub>, peer: Ipv4Addr) -> Option<Self> {
        if !is_near(peer) {
            return None;
        }
        let mut seats = locked(&hub.seats);
        let taken = seats.peers.get(&peer).copied().unwrap_or(0);
        if seats.guests >= hub.limits.guests || taken >= hub.limits.per_peer {
            return None;
        }
        seats.guests += 1;
        seats.peers.insert(peer, taken + 1);
        Some(Self {
            hub: hub.clone(),
            peer,
            phone: false,
        })
    }

    fn pair(&mut self) -> Option<u64> {
        let mut seats = locked(&self.hub.seats);
        if seats.phones >= self.hub.limits.phones {
            return None;
        }
        seats.guests -= 1;
        seats.phones += 1;
        seats.paired += 1;
        self.phone = true;
        self.hub.phones.send_replace(seats.phones);
        Some(seats.paired)
    }
}

impl Drop for Seat {
    fn drop(&mut self) {
        let mut seats = locked(&self.hub.seats);
        match self.phone {
            true => {
                seats.phones -= 1;
                self.hub.phones.send_replace(seats.phones);
            }
            false => seats.guests -= 1,
        }
        if let Some(count) = seats.peers.get_mut(&self.peer) {
            *count -= 1;
            if *count == 0 {
                seats.peers.remove(&self.peer);
            }
        }
    }
}

async fn visit(mut stream: TcpStream, seat: Seat) {
    let hub = seat.hub.clone();
    let mut signal = hub.signal.subscribe();
    stream.set_nodelay(true).ok();
    let accept = tokio::select! {
        biased;
        () = shut(&mut signal) => return,
        accept = answer(&mut stream, &hub) => accept,
    };
    if let Some(accept) = accept {
        converse(stream, accept, seat, signal).await;
    }
}

async fn answer(stream: &mut TcpStream, hub: &Hub) -> Option<String> {
    let request = timeout(hub.limits.request, Request::read(stream))
        .await
        .ok()?;
    let route = request.and_then(|request| request.route(hub.address));
    let (head, body): (Vec<u8>, Option<Picture>) = match route {
        Ok(Route::Socket { accept }) => return Some(accept),
        Ok(Route::File(file)) => (http::file(file, hub.address), None),
        Ok(Route::Icon) => (http::nothing(), None),
        Ok(Route::Cover(key)) => match waited(stream, hub.picture(&key)).await? {
            Some(picture) => (
                http::picture(picture.kind, picture.bytes.len()),
                Some(picture),
            ),
            None => (http::refused(http::Refusal::Missing), None),
        },
        Err(refusal) => (http::refused(refusal), None),
    };
    timeout(hub.limits.answer, async {
        stream.write_all(&head).await?;
        if let Some(picture) = body {
            stream.write_all(&picture.bytes).await?;
        }
        stream.shutdown().await
    })
    .await
    .ok()?
    .ok()?;
    timeout(DRAIN, drain(stream)).await.ok();
    None
}

async fn waited<T>(stream: &mut TcpStream, work: impl Future<Output = T>) -> Option<T> {
    let mut more = [0; 1];
    tokio::select! {
        biased;
        done = work => Some(done),
        _ = stream.read(&mut more) => None,
    }
}

async fn drain(stream: &mut TcpStream) {
    let mut rest = stream.take(DRAINED);
    tokio::io::copy(&mut rest, &mut tokio::io::sink())
        .await
        .ok();
}

async fn converse(
    mut stream: TcpStream,
    accept: String,
    mut seat: Seat,
    mut signal: watch::Receiver<Signal>,
) {
    let limits = seat.hub.limits;
    let pairing = signal.borrow_and_update().pairing;
    let opened = timeout(limits.send, stream.write_all(&http::switching(&accept))).await;
    if !matches!(opened, Ok(Ok(()))) {
        return;
    }
    let config = WebSocketConfig::default()
        .read_buffer_size(READ_BUFFER)
        .write_buffer_size(0)
        .max_write_buffer_size(MAX_WRITE)
        .max_message_size(Some(MAX_MESSAGE))
        .max_frame_size(Some(MAX_MESSAGE));
    let mut socket = WebSocketStream::from_raw_socket(stream, Role::Server, Some(config)).await;

    let code = tokio::select! {
        biased;
        code = dismissed(&mut signal, pairing) => Some(code),
        code = talk(&mut socket, &mut seat) => code,
    };
    if let Some(code) = code {
        timeout(FAREWELL, async {
            let frame = CloseFrame {
                code: code.into(),
                reason: Utf8Bytes::default(),
            };
            socket.close(Some(frame)).await.ok();
            while let Some(Ok(_)) = socket.next().await {}
            let stream = socket.get_mut();
            stream.shutdown().await.ok();
            drain(stream).await;
        })
        .await
        .ok();
    }
}

async fn dismissed(signal: &mut watch::Receiver<Signal>, pairing: u64) -> u16 {
    let revoked = signal
        .wait_for(|signal| !signal.open || signal.pairing != pairing)
        .await
        .is_ok_and(|signal| signal.open);
    match revoked {
        true => close::UNPAIRED,
        false => close::AWAY,
    }
}

async fn talk(socket: &mut Socket, seat: &mut Seat) -> Option<u16> {
    let hub = seat.hub.clone();
    let limits = hub.limits;
    let hello = match timeout(limits.hello, first(socket)).await {
        Ok(Ok(hello)) => hello,
        Ok(Err(code)) => return code,
        Err(_) => return Some(close::SILENT),
    };
    if hello.version != wire::VERSION {
        return Some(close::VERSION);
    }
    if !locked(&hub.token).matches(&hello.token) {
        return Some(close::UNPAIRED);
    }
    let Some(phone) = seat.pair() else {
        return Some(close::TOO_MANY);
    };

    let mut state = hub.state.subscribe();
    let mut queue = hub.queue.subscribe();
    let mut theme = hub.theme.subscribe();
    let (reply, welcome) = oneshot::channel();
    let (news, mut mine) = mpsc::channel(NEWS);
    let welcome = timeout(limits.hello, async {
        let joined = Event::Joined { phone, news, reply };
        hub.events.send(joined).await.ok()?;
        welcome.await.ok()
    })
    .await;
    let Ok(Some(welcome)) = welcome else {
        return Some(close::FAILED);
    };
    let first = [
        Message::Text(welcome),
        moment(&mut state, phone),
        latest(&mut queue),
    ];
    for message in first {
        if !send(socket, message, limits).await {
            return None;
        }
    }

    let mut pace = Pace::new(limits);
    let mut heard = Instant::now();
    let mut ping = tokio::time::interval(limits.ping);
    ping.reset();
    loop {
        let news = tokio::select! {
                    incoming = socket.next() => {
                        heard = Instant::now();
                        match incoming {
                            None | Some(Err(Error::Io(_))) => return None,
                            Some(Err(error)) => return Some(fault(&error)),
                            Some(Ok(Message::Close(_))) => {
                                timeout(FAREWELL, socket.close(None)).await.ok();
                                return None;
                            }
                            Some(Ok(_)) if !pace.allows() => return Some(close::TOO_MANY),
                            Some(Ok(Message::Text(text))) => {
        match Heard::read(&text) {
                                    Some(Heard::Ping) => Message::Text(wire::pong().into()),
                                    Some(Heard::Command(command)) => {
                                        let asked = hub.events.send(Event::Asked { phone, command });
                                        if timeout(BUSY, asked).await.is_err() {
                                            log::debug!("phone: a command was dropped, the app is busy");
                                        }
                                        continue;
                                    }
                                    None => return Some(close::MALFORMED),
                                }
                            }
                            Some(Ok(Message::Binary(_))) => return Some(close::MALFORMED),
                            Some(Ok(_)) => continue,
                        }
                    }
                    Ok(()) = state.changed() => moment(&mut state, phone),
                    Ok(()) = queue.changed() => latest(&mut queue),
                    Ok(()) = theme.changed() => latest(&mut theme),
                    own = mine.recv() => match own {
                Some(text) => Message::Text(text),
                None => return Some(close::TOO_MANY),
            },
            _ = ping.tick() => {
                        if heard.elapsed() > limits.silence {
                            return None;
                        }
                        Message::Ping(Default::default())
                    }
                };
        if !send(socket, news, limits).await {
            return None;
        }
    }
}

async fn first(socket: &mut Socket) -> std::result::Result<Hello, Option<u16>> {
    match socket.next().await {
        Some(Ok(Message::Text(text))) => Hello::read(&text).ok_or(Some(close::MALFORMED)),
        Some(Ok(Message::Close(_))) | Some(Err(Error::Io(_))) | None => Err(None),
        Some(Ok(_)) => Err(Some(close::MALFORMED)),
        Some(Err(error)) => Err(Some(fault(&error))),
    }
}

async fn send(socket: &mut Socket, message: Message, limits: Limits) -> bool {
    matches!(timeout(limits.send, socket.send(message)).await, Ok(Ok(())))
}

fn moment(news: &mut watch::Receiver<Option<Moment>>, phone: u64) -> Message {
    let moment = news.borrow_and_update().clone();
    Message::Text(
        moment
            .map(|moment| moment.text(phone))
            .unwrap_or_default()
            .into(),
    )
}

fn latest(news: &mut watch::Receiver<Utf8Bytes>) -> Message {
    Message::Text(news.borrow_and_update().clone())
}

fn fault(error: &Error) -> u16 {
    match error {
        Error::Capacity(_) => close::TOO_BIG,
        _ => close::PROTOCOL,
    }
}

struct Pace {
    left: f32,
    burst: f32,
    per_second: f32,
    since: Instant,
}

impl Pace {
    fn new(limits: Limits) -> Self {
        Self {
            left: limits.burst,
            burst: limits.burst,
            per_second: limits.per_second,
            since: Instant::now(),
        }
    }

    fn allows(&mut self) -> bool {
        let earned = self.since.elapsed().as_secs_f32() * self.per_second;
        self.since = Instant::now();
        self.left = (self.left + earned).min(self.burst);
        if self.left < 1. {
            return false;
        }
        self.left -= 1.;
        true
    }
}

fn locked<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}
