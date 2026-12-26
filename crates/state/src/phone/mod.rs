mod address;
mod covers;
mod http;
mod library;
mod server;
#[cfg(test)]
mod tests;
mod token;
mod wire;

use std::net::{SocketAddrV4, TcpListener};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;
use gpui::{App, Context, Entity, Task};
use music::{Track, TrackId};
use sha2::{Digest as _, Sha256};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

pub use address::PhoneNetwork;
pub(crate) use address::Pick;
use covers::Fit;
use library::{Books, Visitor};
use server::{Event, Limits, Place, Server};
use token::{Token, TokenFile};
use wire::{Can, Command, Item, Moment, Palette, Shown, Song};

use crate::playback::PlaybackEvent;
use crate::{
    AppSettings, Cover, Io, Library, Listening, Network, Outcome, Playback, Queue, QueuePosition,
    QueueView, Reconnected, Session, Toasts,
};

const PORT: u16 = 24870;
const PORTS: u16 = 10;
const LOOK_AGAIN: Duration = Duration::from_secs(10);
const LOOK_AFTER_TROUBLE: Duration = Duration::from_secs(30);
const LOOK_SELDOM: Duration = Duration::from_secs(60);
const COALESCE: Duration = Duration::from_millis(250);
const VOLUME_REST: Duration = Duration::from_millis(300);
const SLACK: Duration = Duration::from_millis(1500);
const COVERS_KEPT: Duration = Duration::from_secs(5 * 60);
const DRAW_AGAIN: [Duration; 3] = [
    Duration::from_secs(2),
    Duration::from_secs(10),
    Duration::from_secs(60),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhoneStatus {
    Off,
    Starting,
    NoNetwork,
    Blocked,
    On,
}

type Find = Arc<dyn Fn() -> Result<Vec<PhoneNetwork>> + Send + Sync>;

struct Setup {
    find: Find,
    ports: Vec<u16>,
    tokens: TokenFile,
    limits: Limits,
}

impl Setup {
    fn standard() -> Self {
        let bridges = address::Bridges::default();
        Self {
            find: Arc::new(move || address::find(&bridges)),
            ports: (PORT..PORT + PORTS).collect(),
            tokens: TokenFile::standard(),
            limits: Limits::default(),
        }
    }
}

pub(crate) struct Sources {
    pub(crate) playback: Entity<Playback>,
    pub(crate) queue: Entity<Queue>,
    pub(crate) cover: Entity<Cover>,
    pub(crate) listening: Entity<Listening>,
    pub(crate) settings: Entity<AppSettings>,
    pub(crate) session: Entity<Session>,
    pub(crate) library: Entity<Library>,
    pub(crate) network: Entity<Network>,
}

struct Art {
    song: (Option<TrackId>, String),
    source: String,
    key: Option<String>,
}

struct Work<T>(JoinHandle<Result<T>>);

impl<T> Work<T> {
    async fn finish(mut self) -> Result<T> {
        (&mut self.0).await?
    }
}

impl<T> Drop for Work<T> {
    fn drop(&mut self) {
        self.0.abort();
    }
}

type Open = (Server, mpsc::Receiver<Event>, Token);

pub struct Phone {
    sources: Sources,
    io: Io,
    setup: Setup,
    status: PhoneStatus,
    networks: Vec<PhoneNetwork>,
    token: Option<Token>,
    server: Option<Server>,
    lease: Arc<tokio::sync::Mutex<()>>,
    phones: usize,
    shown: bool,
    trouble: Option<String>,
    sent: Option<Moment>,
    listed: Option<(bool, u64)>,
    queue: String,
    palette: Option<Palette>,
    art: Option<Art>,
    books: Books,
    running: Option<Task<()>>,
    hearing: Option<Task<()>>,
    counting: Option<Task<()>>,
    drawing: Option<Task<()>>,
    due: Option<Task<()>>,
    resting: Option<Task<()>>,
    clearing: Option<Task<()>>,
}

impl Phone {
    pub(crate) fn new(sources: Sources, io: Io, cx: &mut Context<Self>) -> Self {
        Self::over(sources, Setup::standard(), io, cx)
    }

    fn over(sources: Sources, setup: Setup, io: Io, cx: &mut Context<Self>) -> Self {
        cx.observe(&sources.playback, |this, _, cx| {
            this.refresh(false, cx);
            this.list_soon(cx);
        })
        .detach();
        let ticks = sources.playback.read(cx).ticks().clone();
        cx.observe(&ticks, |this, _, cx| this.refresh(false, cx))
            .detach();
        cx.subscribe(&sources.playback, |this, _, event, cx| {
            if let PlaybackEvent::Seeked = event {
                this.refresh(true, cx);
            }
        })
        .detach();
        cx.observe(&sources.queue, |this, _, cx| {
            this.refresh(false, cx);
            this.list_soon(cx);
        })
        .detach();
        cx.observe(&sources.cover, |this, _, cx| this.refresh(false, cx))
            .detach();
        cx.observe(&sources.listening, |this, _, cx| this.refresh(false, cx))
            .detach();
        cx.subscribe(&sources.network, |this, _, _: &Reconnected, cx| {
            if this.on(cx) {
                this.look(cx);
            }
            if this.art.as_ref().is_some_and(|art| art.key.is_none()) {
                this.art = None;
                this.refresh(false, cx);
            }
        })
        .detach();
        cx.observe_global::<ui::Theme>(|this, cx| this.list_soon(cx))
            .detach();
        cx.on_app_quit(|this, _| {
            let closing = this.server.take().and_then(Server::close);
            async move {
                if let Some(closing) = closing {
                    closing.await.ok();
                }
            }
        })
        .detach();

        let mut this = Self {
            sources,
            io,
            setup,
            status: PhoneStatus::Off,
            networks: Vec::new(),
            token: None,
            server: None,
            lease: Arc::default(),
            phones: 0,
            shown: false,
            trouble: None,
            sent: None,
            listed: None,
            queue: String::new(),
            palette: None,
            art: None,
            books: Books::default(),
            running: None,
            hearing: None,
            counting: None,
            drawing: None,
            due: None,
            resting: None,
            clearing: None,
        };
        this.follow_library(cx);
        if this.on(cx) {
            this.start(cx);
        }
        this
    }

    pub fn on(&self, cx: &App) -> bool {
        self.sources.settings.read(cx).phone_remote()
    }

    pub fn status(&self) -> PhoneStatus {
        self.status
    }

    pub fn phones(&self) -> usize {
        self.phones
    }

    pub fn code_shown(&self) -> bool {
        self.shown
    }

    pub fn show_code(&mut self, shown: bool, cx: &mut Context<Self>) {
        self.shown = shown;
        if shown && self.on(cx) {
            self.look(cx);
        }
        cx.notify();
    }

    pub fn networks(&self) -> &[PhoneNetwork] {
        &self.networks
    }

    pub fn network(&self) -> Option<&PhoneNetwork> {
        let address = *self.server.as_ref()?.address().ip();
        self.networks
            .iter()
            .find(|network| network.address == address)
    }

    pub fn link(&self) -> Option<String> {
        let address = self.server.as_ref()?.address();
        let token = self.token.as_ref()?;
        Some(format!("http://{address}/#{}", token.text()))
    }

    pub fn set_on(&mut self, on: bool, cx: &mut Context<Self>) {
        if on == self.on(cx) {
            return;
        }
        self.sources
            .settings
            .update(cx, |settings, cx| settings.set_phone_remote(on, cx));
        match on {
            true => self.start(cx),
            false => {
                self.running = None;
                self.shut();
                self.networks.clear();
                self.status = PhoneStatus::Off;
            }
        }
        cx.notify();
    }

    pub fn use_network(&mut self, network: &PhoneNetwork, cx: &mut Context<Self>) {
        let pick = Pick::of(network);
        self.sources
            .settings
            .update(cx, |settings, cx| settings.set_phone_network(pick, cx));
        if self.on(cx) {
            self.start(cx);
        }
    }

    pub fn disconnect_all(&mut self, cx: &mut Context<Self>) {
        match Token::fresh() {
            Ok(token) => {
                if !self.setup.tokens.save(&token) {
                    Toasts::show(Outcome::Failed, "toast-phone-remote-unsaved", cx);
                }
                if let Some(server) = &self.server {
                    server.hub.revoke(token.clone());
                    let port = server.address().port();
                    self.sources
                        .settings
                        .update(cx, |settings, cx| settings.set_phone_port(port, cx));
                }
                self.token = Some(token);
                self.art = None;
                self.drawing = None;
                log::info!("phone: disconnected every phone");
            }
            Err(error) => {
                log::error!("phone: cannot make a new pairing: {error:#}");
                self.shut();
                self.status = PhoneStatus::Blocked;
            }
        }
        cx.notify();
    }

    fn start(&mut self, cx: &mut Context<Self>) {
        if self.server.is_none() {
            self.status = PhoneStatus::Starting;
        }
        self.look(cx);
        cx.notify();
    }

    fn pause(&self) -> Duration {
        match self.status {
            _ if self.shown || self.phones > 0 => LOOK_AGAIN,
            PhoneStatus::NoNetwork | PhoneStatus::Blocked => LOOK_AFTER_TROUBLE,
            _ => LOOK_SELDOM,
        }
    }

    fn complain(&mut self, trouble: String) {
        if self.trouble.as_ref() != Some(&trouble) {
            log::warn!("phone: {trouble}");
            self.trouble = Some(trouble);
        }
    }

    fn look(&mut self, cx: &mut Context<Self>) {
        let (io, find) = (self.io.clone(), self.setup.find.clone());
        self.running = Some(cx.spawn(async move |this, cx| {
            loop {
                let Ok(former) = this.update(cx, |this, cx| this.former_place(cx)) else {
                    return;
                };
                let find = find.clone();
                let looking = io.spawn_blocking(move || {
                    let free = former.is_some_and(|place| TcpListener::bind(place).is_ok());
                    find().map(|networks| (networks, free))
                });
                let looked = Work(looking).finish().await;
                let settled = this.update(cx, |this, cx| {
                    let (networks, free) = looked.unwrap_or_else(|error| {
                        this.complain(format!("{error:#}"));
                        Default::default()
                    });
                    let returning = free && this.former_place(cx) == former;
                    this.settle(networks, returning, cx)
                });
                let Ok(opening) = settled else {
                    return;
                };
                if let Some(opening) = opening {
                    let opened = opening.finish().await;
                    if this.update(cx, |this, cx| this.opened(opened, cx)).is_err() {
                        return;
                    }
                }
                let Ok(pause) = this.update(cx, |this, _| this.pause()) else {
                    return;
                };
                cx.background_executor().timer(pause).await;
            }
        }));
    }

    fn former_place(&self, cx: &App) -> Option<SocketAddrV4> {
        let server = self.server.as_ref().filter(|server| server.serving())?;
        let port = self.sources.settings.read(cx).phone_port()?;
        let idle = *server.hub.phones().borrow() == 0;
        let address = server.address();
        (idle && port != address.port()).then(|| SocketAddrV4::new(*address.ip(), port))
    }

    fn settle(
        &mut self,
        networks: Vec<PhoneNetwork>,
        returning: bool,
        cx: &mut Context<Self>,
    ) -> Option<Work<Open>> {
        if self.networks != networks {
            self.networks = networks;
            cx.notify();
        }
        let current = self
            .server
            .as_ref()
            .filter(|server| server.serving())
            .map(|server| *server.address().ip());
        let settings = self.sources.settings.read(cx);
        let picked = settings.phone_network();
        let Some(chosen) = address::choose(&self.networks, picked, current) else {
            self.shut();
            self.show(PhoneStatus::NoNetwork, cx);
            return None;
        };
        if current == Some(chosen.address) && !returning {
            return None;
        }

        let known = settings.phone_port();
        let place = Place {
            address: chosen.address,
            ports: known
                .into_iter()
                .chain(self.setup.ports.iter().copied())
                .collect(),
            limits: self.setup.limits,
        };
        self.shut();
        if self.status == PhoneStatus::On {
            self.show(PhoneStatus::Starting, cx);
        }
        let (lease, tokens, token) = (
            self.lease.clone(),
            self.setup.tokens.clone(),
            self.token.clone(),
        );
        Some(Work(self.io.spawn(async move {
            let token = match token {
                Some(token) => token,
                None => tokio::task::spawn_blocking(move || tokens.load()).await??,
            };
            let (server, heard) = Server::open(place, token.clone(), lease).await?;
            Ok((server, heard, token))
        })))
    }

    fn opened(&mut self, opened: Result<Open>, cx: &mut Context<Self>) {
        let (server, mut heard, token) = match opened {
            Ok(opened) => opened,
            Err(error) => {
                self.complain(format!("cannot open the remote: {error:#}"));
                return self.show(PhoneStatus::Blocked, cx);
            }
        };
        match &self.token {
            Some(newer) if !newer.matches(token.text()) => server.hub.revoke(newer.clone()),
            _ => self.token = Some(token),
        }
        let port = server.address().port();
        let settings = self.sources.settings.clone();
        if settings.read(cx).phone_port().is_none() {
            settings.update(cx, |settings, cx| settings.set_phone_port(port, cx));
        }
        let mut phones = server.hub.phones();
        self.server = Some(server);
        self.hearing = Some(cx.spawn(async move |this, cx| {
            while let Some(event) = heard.recv().await {
                let mut events = vec![event];
                while let Ok(event) = heard.try_recv() {
                    events.push(event);
                }
                let told = this.update(cx, |this, cx| {
                    for event in newest(events) {
                        this.hear(event, cx);
                    }
                });
                if told.is_err() {
                    break;
                }
            }
        }));
        self.counting = Some(cx.spawn(async move |this, cx| {
            while phones.changed().await.is_ok() {
                let count = *phones.borrow_and_update();
                if this.update(cx, |this, cx| this.count(count, cx)).is_err() {
                    break;
                }
            }
        }));
        self.trouble = None;
        log::info!("phone: the remote is on");
        self.show(PhoneStatus::On, cx);
    }

    fn show(&mut self, status: PhoneStatus, cx: &mut Context<Self>) {
        if self.status != status {
            self.status = status;
            cx.notify();
        }
    }

    fn shut(&mut self) {
        if self.server.take().is_some() {
            log::info!("phone: the remote is closed");
        }
        self.hearing = None;
        self.counting = None;
        self.clearing = None;
        self.phones = 0;
        self.forget();
    }

    fn forget(&mut self) {
        self.sent = None;
        self.listed = None;
        self.queue.clear();
        self.palette = None;
        self.art = None;
        self.books = Books::default();
        self.drawing = None;
        self.due = None;
    }

    fn count(&mut self, phones: usize, cx: &mut Context<Self>) {
        self.clearing = (phones == 0).then(|| self.clear_covers_later(cx));
        if phones == 0 {
            self.forget();
        }
        self.books.part();
        if self.phones != phones {
            self.phones = phones;
            cx.notify();
        }
    }

    fn clear_covers_later(&self, cx: &Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(COVERS_KEPT).await;
            this.update(cx, |this, _| {
                if let Some(server) = &this.server {
                    server.hub.covers().clear();
                }
            })
            .ok();
        })
    }

    fn hear(&mut self, event: Event, cx: &mut Context<Self>) {
        match event {
            Event::Joined { phone, news, reply } => {
                let phones = self
                    .server
                    .as_ref()
                    .map_or(0, |server| *server.hub.phones().borrow());
                self.count(phones, cx);
                if phones == 0 {
                    return;
                }
                self.books.welcome(phone, Visitor::new(news));
                let palette = palette(cx);
                let welcome = wire::welcome(&palette);
                self.palette = Some(palette);
                self.listed = None;
                self.refresh(true, cx);
                self.list(cx);
                reply.send(welcome.into()).ok();
            }
            Event::Asked {
                phone,
                command: Command::Browse(asked),
            } => self.browse(phone, asked, cx),
            Event::Asked { command, .. } => {
                self.act(command, cx);
                self.refresh(true, cx);
            }
        }
    }

    fn act(&mut self, command: Command, cx: &mut Context<Self>) {
        let slides = matches!(command, Command::Volume(_));
        let can = self.can(cx);
        let playing = self.playing(cx);
        let playback = self.sources.playback.clone();
        playback.update(cx, |playback, cx| match command {
            Command::Play if can.play && !playing => playback.resume(cx),
            Command::Pause if can.play && playing => playback.pause(cx),
            Command::Next if can.next => playback.next(cx),
            Command::Previous if can.previous => playback.previous(cx),
            Command::Seek(at) if can.seek => {
                let (_, total) = playback.shown_time(cx);
                playback.seek(at.min(total), cx);
            }
            Command::Volume(level) => playback.slide_volume(level, cx),
            Command::Jump(id) => jump(playback, &id, cx),
            _ => {}
        });
        if slides {
            self.rest_volume(cx);
        }
    }

    fn rest_volume(&mut self, cx: &mut Context<Self>) {
        self.resting = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(VOLUME_REST).await;
            this.update(cx, |this, cx| {
                this.sources
                    .playback
                    .update(cx, |playback, cx| playback.end_volume_slide(cx));
            })
            .ok();
        }));
    }

    fn playing(&self, cx: &App) -> bool {
        let playback = self.sources.playback.read(cx);
        match playback.steered(cx) {
            Some(steered) => steered.state.playing,
            None => playback.wants_playing(),
        }
    }

    fn can(&self, cx: &App) -> Can {
        let playback = self.sources.playback.read(cx);
        let listening = self.sources.listening.read(cx);
        let stays = listening.held_from_moving_on();
        let (_, total) = playback.shown_time(cx);
        let idle = !playback.has_shown_track(cx)
            && playback.steered(cx).is_none()
            && !playback.can_restart_queue(cx);
        Can {
            play: !idle && listening.held().is_none(),
            seek: playback.has_shown_track(cx)
                && !playback.shown_listen_mode(cx).live()
                && listening.held().is_none()
                && !total.is_zero(),
            volume: true,
            next: playback.can_next(cx) && !stays,
            previous: playback.can_previous(cx) && !stays,
        }
    }

    fn refresh(&mut self, force: bool, cx: &mut Context<Self>) {
        if self.phones == 0 {
            return;
        }
        let track = self.sources.playback.read(cx).shown_track(cx);
        let cover = track.as_ref().and_then(|track| self.cover(track, cx));
        let playback = self.sources.playback.read(cx);
        let steered = playback.steered(cx).is_some();
        let live = playback.shown_listen_mode(cx).live();
        let (at, total) = match (live, steered) {
            (true, _) => (Duration::ZERO, Duration::ZERO),
            (false, true) => playback.shown_time(cx),
            (false, false) => (playback.live_position(), playback.shown_time(cx).1),
        };
        let shown = Shown {
            playing: self.playing(cx),
            loading: !steered && playback.is_loading(),
            track: track.map(|track| Song {
                title: wire::clipped(&track.name),
                artists: wire::clipped(&track.artists),
                cover,
            }),
            duration_ms: wire::millis(total),
            rate: match steered {
                true => 1.,
                false => playback.pace(),
            },
            volume: playback.shown_volume(cx).clamp(0., 1.),
            can: self.can(cx),
            list: self.playing_list(cx),
        };
        let marks = self.marks(cx);
        let same = self.sent.as_ref().is_some_and(|sent| {
            *sent.shown == shown && *sent.marks == marks && sent.position().abs_diff(at) <= SLACK
        });
        if same && !force {
            return;
        }
        let Some(server) = &self.server else {
            return;
        };
        let moment = Moment {
            shown: Arc::new(shown),
            marks: Arc::new(marks),
            at,
            stamp: Instant::now(),
        };
        server.hub.state.send_replace(Some(moment.clone()));
        self.sent = Some(moment);
    }

    fn cover(&mut self, track: &Track, cx: &mut Context<Self>) -> Option<String> {
        let source = track
            .album_id
            .as_ref()
            .and_then(|album| self.sources.cover.read(cx).large_for(album))
            .or(track.cover.as_deref());
        let Some(source) = source else {
            self.art = None;
            self.drawing = None;
            return None;
        };
        if let Some(art) = &self.art
            && art.source == source
        {
            return art.key.clone();
        }

        let source = source.to_owned();
        let song = (track.id.clone(), track.name.clone());
        let server = self.server.as_ref()?;
        let ready = server.hub.covers().key_of(&source);
        self.drawing = ready.is_none().then(|| self.draw(source.clone(), cx));
        let before = self.art.take().filter(|art| art.song == song);
        let key = ready.or_else(|| before.and_then(|art| art.key));
        self.art = Some(Art {
            song,
            source,
            key: key.clone(),
        });
        key
    }

    fn draw(&self, source: String, cx: &Context<Self>) -> Task<()> {
        let io = self.io.clone();
        cx.spawn(async move |this, cx| {
            let mut pauses = DRAW_AGAIN.into_iter();
            let picture = loop {
                let loading = Work(io.spawn(covers::load(source.clone(), Fit::PLAYING)));
                match loading.finish().await {
                    Ok(picture) => break picture,
                    Err(error) => log::debug!("phone: cannot prepare the cover: {error:#}"),
                }
                let Some(pause) = pauses.next() else {
                    return;
                };
                cx.background_executor().timer(pause).await;
            };
            this.update(cx, |this, cx| {
                let (Some(server), Some(art)) = (&this.server, &mut this.art) else {
                    return;
                };
                if art.source != source {
                    return;
                }
                match server.hub.covers().keep(source, picture) {
                    Ok(key) => art.key = Some(key),
                    Err(error) => return log::warn!("phone: cannot keep the cover: {error:#}"),
                }
                this.refresh(false, cx);
            })
            .ok();
        })
    }

    fn list_soon(&mut self, cx: &mut Context<Self>) {
        if self.phones == 0 || self.due.is_some() {
            return;
        }
        self.due = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(COALESCE).await;
            this.update(cx, |this, cx| {
                this.due = None;
                this.list(cx);
                this.paint(cx);
            })
            .ok();
        }));
    }

    fn list(&mut self, cx: &mut Context<Self>) {
        let Some(server) = &self.server else {
            return;
        };
        let view = self.sources.playback.read(cx).shown_queue(cx);
        let edition = (view.editable(), view.revision(cx));
        if view.editable() && self.listed == Some(edition) {
            return;
        }
        let upcoming = view.sections.upcoming;
        let items: Vec<Item> = (0..upcoming.min(wire::QUEUE))
            .filter_map(|index| {
                let track = view.track(QueuePosition::Upcoming(index), cx)?;
                Some(Item {
                    id: item_id(&view, index, &track, cx),
                    title: wire::clipped(&track.name),
                    artists: wire::clipped(&track.artists),
                    duration_ms: wire::millis(track.duration),
                })
            })
            .collect();
        let text = wire::queue(&items, upcoming - items.len());
        let fresh = self.listed.is_none() || self.queue != text;
        self.listed = Some(edition);
        if fresh {
            server.hub.queue.send_replace(text.as_str().into());
            self.queue = text;
        }
    }

    fn paint(&mut self, cx: &mut Context<Self>) {
        let palette = palette(cx);
        if self.palette.as_ref() == Some(&palette) {
            return;
        }
        if let Some(server) = &self.server {
            server.hub.theme.send_replace(wire::theme(&palette).into());
        }
        self.palette = Some(palette);
    }
}

fn newest(events: Vec<Event>) -> Vec<Event> {
    let last = events.iter().rposition(Event::starts);
    events
        .into_iter()
        .enumerate()
        .filter(|(at, event)| Some(*at) == last || !event.starts())
        .map(|(_, event)| event)
        .collect()
}

fn palette(cx: &App) -> Palette {
    match cx.try_global::<ui::Theme>() {
        Some(theme) => Palette::of(theme),
        None => Palette::of(&ui::Theme::dark()),
    }
}

fn item_id(view: &QueueView, index: usize, track: &Track, cx: &App) -> String {
    let uid = view.uid(QueuePosition::Upcoming(index), cx);
    uid.filter(|uid| !uid.is_empty() && uid.len() <= wire::MAX_ID)
        .unwrap_or_else(|| {
            let digest = Sha256::digest(format!("{index} {} {}", track.name, track.artists));
            format!("row-{}", token::hex(&digest))
        })
}

fn jump(playback: &mut Playback, id: &str, cx: &mut Context<Playback>) {
    let view = playback.shown_queue(cx);
    let position = (0..view.sections.upcoming.min(wire::QUEUE))
        .find(|index| {
            view.track(QueuePosition::Upcoming(*index), cx)
                .is_some_and(|track| item_id(&view, *index, &track, cx) == id)
        })
        .map(QueuePosition::Upcoming);
    let Some(position) = position else {
        return;
    };
    match view.remote_pick(position, cx) {
        Some(pick) => playback.jump_remote_queue(&pick, cx),
        None if view.editable() => {
            if let Some(uid) = view.uid(position, cx) {
                playback.play_queue(&uid, cx);
            }
        }
        None => {}
    }
}
