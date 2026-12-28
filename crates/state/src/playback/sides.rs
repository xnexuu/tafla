use std::cell::RefCell;
use std::collections::HashSet;
use std::mem;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use gpui::{App, Context, Task};
use logic::queue::{Order, Waiting, collected};
use music::connect::{self, Command, QueuedTrack, Repeat, Snapshot};
use music::kept::Away;
use music::{
    PlaybackEvent as BackendEvent, PlaybackFactory, Player, Route, SideId, SideListing, Track,
    TrackId, Unplayable,
};

use super::{
    Intent, Origin, Playback, PlaybackEvent, PlaybackState, Refusal, Start, Station, Unreachable,
    retire, song_target,
};
use crate::queue::{CLOSED, Queue, QueueKind};
use crate::recovery::Verdict;
use crate::session::sides::SideStatus;
use crate::side_pages::SideReading;
use crate::side_shelves::with_side_likes;
use crate::side_songs::{self, Manner, SIDE_SONGS, Terms};
use crate::{
    Absent, Elsewhere, Outcome, QueuePlacement, QueuePosition, SessionState, SidePlace, SideSet,
    SideTrouble, Sounded, Target, Toast, Toasts,
};

pub(super) const WAKE_PATIENCE: Duration = Duration::from_secs(20);
pub(super) const BARRED: Duration = Duration::from_secs(60);
pub(super) const COMMAND_GRACE: Duration = Duration::from_secs(5);
pub(super) const QUIET_PATIENCE: Duration = Duration::from_millis(1500);
const QUIET_GLANCE: Duration = Duration::from_millis(20);
const LEAPS: usize = 2;
const BLOCKS: u8 = 2;
const DOUBT: Duration = Duration::from_secs(2);

pub(crate) struct SideLikesRead {
    pub slot: Arc<str>,
    pub reign: u64,
    pub songs: Vec<SideId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SideRefusal {
    Steered,
    Jam,
    Session,
}

impl SideRefusal {
    fn of(steered: Option<&Elsewhere>, jam: bool, company: bool) -> Option<Self> {
        match steered {
            Some(steered) if !steered.ours => Some(Self::Steered),
            Some(_) => Some(Self::Jam),
            None if jam => Some(Self::Jam),
            None => company.then_some(Self::Session),
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Steered => "side-refused-steered",
            Self::Jam => "side-refused-jam",
            Self::Session => "side-refused-session",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Service {
    Main,
    Local,
    Side(Arc<str>),
}

impl Service {
    pub(super) fn of(id: &TrackId) -> Self {
        match id.route() {
            Route::Main => Self::Main,
            Route::Local => Self::Local,
            Route::Side(slot) => Self::Side(slot.into()),
        }
    }

    fn of_track(track: &Track) -> Option<Self> {
        track.id.as_ref().map(Self::of)
    }

    fn is_side(&self) -> bool {
        matches!(self, Self::Side(_))
    }
}

pub(super) enum Reach {
    Ready,
    Waking,
    Unreached,
    Out,
}

#[derive(Clone, Copy)]
pub(super) struct Passes {
    main: bool,
    out: bool,
}

enum Bar {
    Asleep { _lift: Task<()> },
    Slow { _lift: Task<()> },
    Blocked { _lift: Task<()> },
    Refused,
}

struct SideEngine {
    slot: Arc<str>,
    player: Option<Box<dyn Player>>,
    factory: Option<Arc<dyn PlaybackFactory>>,
    task: Option<Task<()>>,
    bar: Option<Bar>,
    revived: Option<TrackId>,
    blocks: u8,
}

impl SideEngine {
    fn drop_player(&mut self) {
        self.task = None;
        self.factory = None;
        if let Some(player) = self.player.take() {
            player.stop();
            retire(Some(player));
        }
    }
}

#[derive(Default)]
pub(super) struct Sides {
    engines: Vec<SideEngine>,
    awaited: Option<TrackId>,
    last: Option<Service>,
    lingering: Option<Instant>,
    yielded: Option<Instant>,
    main_silent: bool,
    leaps: usize,
    allowed: bool,
    liking: Option<Task<()>>,
    company: Option<SideRefusal>,
    set: Option<(Arc<str>, String)>,
    liked: bool,
    seeking: Option<SidePlace>,
    listing: Option<(SidePlace, HashSet<TrackId>)>,
    filling: Option<Task<()>>,
    queueing: Option<Task<()>>,
    told_out: bool,
}

pub(crate) struct Left {
    order: Order<Origin>,
    at: Duration,
    repeat: Repeat,
}

impl Sides {
    pub(super) fn new(allowed: bool) -> Self {
        Self {
            allowed,
            ..Self::default()
        }
    }

    pub(super) fn player(&self, slot: &str) -> Option<&dyn Player> {
        self.find(slot)?.player.as_deref()
    }

    pub(super) fn players(&self) -> impl Iterator<Item = &dyn Player> {
        self.engines
            .iter()
            .filter_map(|side| side.player.as_deref())
    }

    pub(super) fn slots(&self) -> Vec<Arc<str>> {
        self.engines.iter().map(|side| side.slot.clone()).collect()
    }

    pub(super) fn unused(&self) -> bool {
        self.engines.is_empty()
    }

    pub(super) fn awaits(&self) -> bool {
        self.awaited.is_some()
    }

    pub(super) fn stop_awaiting(&mut self) {
        self.awaited = None;
    }

    pub(super) fn listen(&mut self, slot: &str, task: Option<Task<()>>) {
        self.entry(slot).task = task;
    }

    pub(super) fn leave_set(&mut self) {
        self.set = None;
        self.liked = false;
        self.seeking = None;
        self.listing = None;
        self.filling = None;
    }

    pub(super) fn stop_seeking(&mut self) {
        self.seeking = None;
    }

    pub(super) fn stop_filling(&mut self) {
        self.filling = None;
    }

    pub(super) fn settled(&mut self) {
        self.leaps = 0;
        self.told_out = false;
    }

    pub(super) fn main_replaced(&mut self) {
        self.lingering = None;
        self.main_silent = false;
    }

    pub(super) fn loads(&mut self, service: Service) -> bool {
        let last = self.last.replace(service.clone());
        last.as_ref() != Some(&service)
            && (service.is_side() || last.as_ref().is_some_and(Service::is_side))
    }

    pub(super) fn barred(&self, track: &Track) -> bool {
        track
            .id
            .as_ref()
            .and_then(TrackId::side)
            .and_then(|side| self.find(&side.slot))
            .is_some_and(|side| side.bar.is_some())
    }

    fn find(&self, slot: &str) -> Option<&SideEngine> {
        self.engines.iter().find(|side| &*side.slot == slot)
    }

    fn entry(&mut self, slot: &str) -> &mut SideEngine {
        let at = match self.engines.iter().position(|side| &*side.slot == slot) {
            Some(at) => at,
            None => {
                self.engines.push(SideEngine {
                    slot: slot.into(),
                    player: None,
                    factory: None,
                    task: None,
                    bar: None,
                    revived: None,
                    blocks: 0,
                });
                self.engines.len() - 1
            }
        };
        &mut self.engines[at]
    }
}

impl Playback {
    pub fn side_refusal(&self, cx: &App) -> Option<SideRefusal> {
        SideRefusal::of(self.steered(cx).as_ref(), self.in_jam(), self.in_company())
    }

    pub fn side_closed(&self, track: &Track, cx: &App) -> bool {
        let Some(side) = track.id.as_ref().and_then(TrackId::side) else {
            return false;
        };
        !self.sides.allowed || !self.session.read(cx).side_stored(&side.slot)
    }

    pub fn sides_refused(&self, tracks: &[Track], cx: &App) -> Option<&'static str> {
        if tracks.is_empty() || !tracks.iter().all(Track::is_side) {
            return None;
        }
        match tracks.iter().all(|track| self.side_closed(track, cx)) {
            true => Some(CLOSED),
            false => self.side_refusal(cx).map(SideRefusal::key),
        }
    }

    pub(super) fn joined_likes(
        &self,
        origin: Option<&Origin>,
        tracks: Vec<Track>,
        cx: &App,
    ) -> Vec<Track> {
        let liked = origin == Some(&Origin::saved());
        match liked && self.sides.allowed && self.side_refusal(cx).is_none() {
            true => with_side_likes(tracks, cx),
            false => tracks,
        }
    }

    pub(super) fn mark_likes(&mut self, tracks_from: Option<&Origin>, cx: &App) {
        self.sides.liked = tracks_from == Some(&Origin::saved()) && self.origin(cx).is_none();
    }

    pub(crate) fn liked_origin(&self, cx: &App) -> Option<Origin> {
        (self.sides.liked && self.origin(cx).is_none()).then(Origin::saved)
    }

    pub fn seeks_listing(&self) -> Option<&SidePlace> {
        let waits = self.fetch.is_some() && self.sought.is_none();
        self.sides.seeking.as_ref().filter(|_| waits)
    }

    fn plays_listing(&self, at: &SidePlace) -> Option<bool> {
        let (_, songs) = self.sides.listing.as_ref().filter(|(it, _)| it == at)?;
        let id = self.track.as_ref()?.id.as_ref()?;
        songs.contains(id).then(|| self.control()).flatten()
    }

    pub fn listing_engaged(&self, listing: &SideListing) -> bool {
        let at = SidePlace::from(listing);
        match self.seeks_listing() {
            Some(sought) => *sought == at,
            None => self.sought_origin().is_none() && self.plays_listing(&at) == Some(true),
        }
    }

    pub fn listing_playing(&self, listing: &SideListing) -> Option<bool> {
        self.plays_listing(&SidePlace::from(listing))
    }

    pub fn toggle_listing(&mut self, listing: &SideListing, cx: &mut Context<Self>) {
        let at = SidePlace::from(listing);
        if self.seeks_listing() == Some(&at) {
            return;
        }
        match self.plays_listing(&at) {
            Some(_) => self.toggle_play(cx),
            None => self.play_listing(listing, cx),
        }
    }

    fn opens_listing(&self, listing: &SideListing, cx: &mut Context<Self>) -> bool {
        if let Some(refusal) = self.side_refusal(cx) {
            Toasts::show(Outcome::Info, refusal.key(), cx);
            return false;
        }
        let open = self.sides.allowed && self.session.read(cx).side_eligible(&listing.at.slot);
        if !open {
            Toasts::show(Outcome::Info, CLOSED, cx);
        }
        open
    }

    pub fn play_listing(&mut self, listing: &SideListing, cx: &mut Context<Self>) {
        if !self.opens_listing(listing, cx) {
            return;
        }
        let at = SidePlace::from(listing);
        let session = self.session.clone();
        let reign = session.read(cx).side_reign(&at.at.slot);
        let whole = self.queue.read(cx).shuffle();
        let mut reading = SideReading::new(SidePlace::from(listing));
        self.sought = None;
        self.starts += 1;
        self.sides.seeking = Some(at.clone());
        self.fetch = Some(cx.spawn(async move |this, cx| {
            let mut tracks = Vec::new();
            let mut manner = Manner::Pressed;
            loop {
                let step = reading.step(&session, Terms::of(manner, reign), cx).await;
                manner = Manner::Quiet;
                match step {
                    Ok(songs) => tracks.extend(songs),
                    Err(trouble) if tracks.is_empty() => {
                        this.update(cx, |this, cx| this.listing_lost(&at, trouble, cx))
                            .ok();
                        return;
                    }
                    Err(_) => break,
                }
                let enough = !whole && tracks.iter().any(|track| track.playable);
                if reading.done() || enough || tracks.len() >= SIDE_SONGS {
                    break;
                }
            }
            let mut held = tracks.len().min(SIDE_SONGS);
            let mut cut = tracks.len() > held;
            tracks.truncate(held);
            let started = this.update(cx, |this, cx| this.listing_found(&at, tracks, cx));
            if !started.unwrap_or(false) {
                return;
            }
            while !reading.done() && held < SIDE_SONGS {
                let step = reading.step(&session, Terms::of(manner, reign), cx).await;
                let Ok(mut songs) = step else {
                    return;
                };
                cut |= held + songs.len() > SIDE_SONGS;
                songs.truncate(SIDE_SONGS - held);
                held += songs.len();
                let filled = this.update(cx, |this, cx| this.fill_listing(&at, songs, cx));
                if !filled.unwrap_or(false) {
                    return;
                }
            }
            if cut || !reading.done() {
                this.update(cx, |this, cx| this.tell_listing_cut(&at, cx))
                    .ok();
            }
        }));
        cx.notify();
    }

    fn listing_lost(&mut self, at: &SidePlace, trouble: SideTrouble, cx: &mut Context<Self>) {
        let name = self.session.read(cx).service_name(&at.at.slot);
        let name = name.unwrap_or_default();
        self.sides.seeking = None;
        Toasts::about(Outcome::Failed, trouble.key(), name, cx);
        cx.notify();
    }

    fn tell_listing_cut(&self, at: &SidePlace, cx: &mut Context<Self>) {
        let name = self.session.read(cx).service_name(&at.at.slot);
        side_songs::tell_cut(name.unwrap_or_default(), cx);
    }

    fn listing_found(
        &mut self,
        at: &SidePlace,
        tracks: Vec<Track>,
        cx: &mut Context<Self>,
    ) -> bool {
        let task = self.fetch.take();
        if !tracks.iter().any(|track| track.playable) {
            self.listing_lost(at, SideTrouble::Unplayable, cx);
            return false;
        }
        let songs: HashSet<TrackId> = tracks.iter().filter_map(|it| it.id.clone()).collect();
        self.start_any(tracks, None, cx);
        let current = self.track.as_ref().and_then(|track| track.id.as_ref());
        if !current.is_some_and(|id| songs.contains(id)) {
            return false;
        }
        self.sides.listing = Some((at.clone(), songs));
        self.sides.filling = task;
        cx.notify();
        true
    }

    fn fill_listing(&mut self, at: &SidePlace, tracks: Vec<Track>, cx: &mut Context<Self>) -> bool {
        if !self.sides.allowed || self.side_refusal(cx).is_some() {
            return false;
        }
        let Some((held, songs)) = &mut self.sides.listing else {
            return false;
        };
        if held != at {
            return false;
        }
        songs.extend(tracks.iter().filter_map(|track| track.id.clone()));
        self.queue
            .update(cx, |queue, cx| queue.extend_source(tracks, cx));
        true
    }

    pub fn enqueue_listing(
        &mut self,
        listing: &SideListing,
        placement: QueuePlacement,
        cx: &mut Context<Self>,
    ) {
        if self.sides.queueing.is_some() || !self.opens_listing(listing, cx) {
            return;
        }
        let at = SidePlace::from(listing);
        let session = self.session.clone();
        let reign = session.read(cx).side_reign(&at.at.slot);
        let mut reading = SideReading::new(SidePlace::from(listing));
        self.sides.queueing = Some(cx.spawn(async move |this, cx| {
            let mut tracks = Vec::new();
            let mut trouble = None;
            let mut manner = Manner::Pressed;
            while !reading.done() && tracks.len() < SIDE_SONGS {
                match reading.step(&session, Terms::of(manner, reign), cx).await {
                    Ok(songs) => tracks.extend(songs),
                    Err(met) => {
                        trouble = Some(met);
                        break;
                    }
                }
                manner = Manner::Quiet;
            }
            let cut = trouble.is_none() && (tracks.len() > SIDE_SONGS || !reading.done());
            tracks.truncate(SIDE_SONGS);
            this.update(cx, |this, cx| {
                this.sides.queueing = None;
                tracks.retain(|track| track.playable);
                match (tracks.is_empty(), trouble) {
                    (true, trouble) => {
                        let trouble = trouble.unwrap_or(SideTrouble::Unplayable);
                        this.listing_lost(&at, trouble, cx);
                    }
                    (false, _) => this.enqueue_tracks(tracks, None, placement, cx),
                }
                if cut {
                    this.tell_listing_cut(&at, cx);
                }
            })
            .ok();
        }));
    }

    pub fn start_set(&mut self, set: &SideSet, cx: &mut Context<Self>) {
        self.start_any(set.tracks.clone(), None, cx);
        let current = self.track.as_ref().and_then(|track| track.id.as_ref());
        if current.is_some_and(|id| set.holds(id)) {
            self.sides.set = Some((set.slot.clone(), set.id.clone()));
        }
    }

    pub fn started_set(&self, set: &SideSet) -> bool {
        let started = self.sides.set.as_ref();
        started.is_some_and(|(slot, id)| *slot == set.slot && *id == set.id)
    }

    pub fn first_to_start(&self, tracks: &[Track], cx: &App) -> usize {
        let starts = |track: &Track| {
            track.playable
                && self
                    .sides_refused(std::slice::from_ref(track), cx)
                    .is_none()
        };
        tracks.iter().position(starts).unwrap_or_default()
    }

    pub(super) fn turn_sides_away(
        &self,
        tracks: &mut Vec<Track>,
        origin: &mut Option<Origin>,
        picked: Option<&TrackId>,
        cx: &mut Context<Self>,
    ) {
        *origin = collected(&*tracks, origin.take());
        if !tracks.iter().any(Track::is_side) {
            return;
        }
        if let Some(refusal) = self.side_refusal(cx) {
            if picked.is_none_or(|picked| picked.side().is_some()) {
                Toasts::show(Outcome::Info, refusal.key(), cx);
            }
            tracks.retain(|track| !track.is_side());
            return;
        }
        let mut told = false;
        let mut kept = Vec::new();
        tracks.retain(|track| {
            let closed = self.side_closed(track, cx);
            told |= closed && picked.is_none_or(|picked| track.id.as_ref() == Some(picked));
            if closed && !track.playable {
                kept.push(track.clone());
            }
            !closed
        });
        let absences = self.session.read(cx).absences(&kept);
        match absences.is_empty() {
            true if told => Toasts::show(Outcome::Info, CLOSED, cx),
            false if picked.is_none() => self.tell_absences(absences, cx),
            _ => {}
        }
    }

    pub(super) fn tell_absences(&self, absences: Vec<Absent>, cx: &mut Context<Self>) {
        for absent in absences {
            let mut toast = Toast::new(Outcome::Info, absent.key()).count(absent.count);
            if let Some(name) = absent.name {
                toast = toast.name(name);
            }
            let toast = match absent.away {
                Away::SwitchOff => {
                    let settings = self.settings.clone();
                    toast.action("kept-turn-on", move |cx| {
                        settings.update(cx, |settings, cx| settings.set_all_services(true, cx));
                    })
                }
                Away::SignedOut => toast.open("toast-sign-in", Target::ProviderSettings),
                _ => toast,
            };
            Toasts::post(toast, cx);
        }
    }

    pub fn adding_side_likes(&self) -> bool {
        self.sides.liking.is_some()
    }

    pub fn enqueue_side_likes(&mut self, slot: &str, cx: &mut Context<Self>) {
        if self.adding_side_likes() {
            return;
        }
        if let Some(refusal) = self.side_refusal(cx) {
            return Toasts::show(Outcome::Info, refusal.key(), cx);
        }
        let session = self.session.clone();
        let named = session.read(cx).account(slot).map(|(name, _)| name);
        let name = named.unwrap_or("this provider");
        Toasts::about(Outcome::Info, "side-likes-reading", name, cx);
        let slot: Arc<str> = slot.into();
        let reign = session.read(cx).paces.reign(&slot);
        self.sides.liking = Some(cx.spawn(async move |this, cx| {
            let found = side_songs::likes(session, &slot, cx).await;
            this.update(cx, |this, cx| {
                if let Ok((tracks, _)) = &found {
                    let ids = tracks.iter().filter_map(|track| track.id.as_ref());
                    cx.emit(SideLikesRead {
                        slot,
                        reign,
                        songs: ids.filter_map(|id| id.side().cloned()).collect(),
                    });
                }
                this.sides.liking = None;
                cx.notify();
                let (mut tracks, cut) = match found {
                    Ok(found) => found,
                    Err(trouble) => {
                        return Toasts::about(Outcome::Failed, trouble.key(), name, cx);
                    }
                };
                if !this.sides.allowed {
                    return;
                }
                let queue = this.queue.read(cx);
                let held: HashSet<TrackId> = queue
                    .current()
                    .into_iter()
                    .chain(queue.upcoming())
                    .filter_map(|track| track.id.clone())
                    .collect();
                tracks.retain(|track| track.id.as_ref().is_some_and(|id| !held.contains(id)));
                match tracks.is_empty() {
                    true => Toasts::about(Outcome::Info, "side-likes-queued", name, cx),
                    false => this.enqueue_tracks(tracks, None, QueuePlacement::End, cx),
                }
                if cut {
                    side_songs::tell_cut(name, cx);
                }
            })
            .ok();
        }));
        cx.notify();
    }

    pub(super) fn service(&self) -> Option<Service> {
        self.track.as_ref().and_then(Service::of_track)
    }

    pub(super) fn on_side(&self) -> bool {
        self.service().is_some_and(|service| service.is_side())
    }

    pub(super) fn engine_of(&self, service: &Service) -> Option<&dyn Player> {
        match service {
            Service::Main => self.engine.as_deref(),
            Service::Local => self.local_engine.as_deref(),
            Service::Side(slot) => self.sides.player(slot),
        }
    }

    pub(super) fn service_name(&self, cx: &App) -> String {
        let session = self.session.read(cx);
        let id = self.track.as_ref().and_then(|track| track.id.as_ref());
        match id.filter(|id| id.side().is_some()) {
            Some(id) => session.owner_of(id).map(|owner| owner.provider.name()),
            None => session.provider_name(),
        }
        .unwrap_or("this provider")
        .to_owned()
    }

    pub(super) fn silence_other(&mut self, id: &TrackId, cx: &App) {
        let target = Service::of(id);
        let holds = self.listen_mode().holds_place();
        let hush = |engine: &dyn Player| match holds {
            true => engine.pause(),
            false => engine.stop(),
        };
        match (&target, self.engine.as_deref()) {
            (Service::Local, Some(engine)) => hush(engine),
            (Service::Side(_), Some(engine)) => engine.give_way(),
            _ => {}
        }
        if target != Service::Local
            && let Some(engine) = self.local_engine.as_deref()
        {
            hush(engine);
        }
        for side in &self.sides.engines {
            if let Some(player) = &side.player
                && target != Service::Side(side.slot.clone())
            {
                player.pause();
            }
        }
        let sounding = self.service() == Some(Service::Main)
            && matches!(self.state, PlaybackState::Playing | PlaybackState::Loading);
        if target != Service::Main && sounding {
            self.sides.main_silent = false;
        }
        if target.is_side() && self.sides.last == Some(Service::Main) {
            let now = cx.background_executor().now();
            self.sides.yielded = Some(now);
            self.sides.lingering = sounding.then_some(now + QUIET_PATIENCE);
        }
    }

    fn main_lingers(&mut self, cx: &App) -> bool {
        let lingers = self.engine.is_some()
            && self
                .sides
                .lingering
                .is_some_and(|until| cx.background_executor().now() < until);
        if !lingers {
            self.sides.lingering = None;
        }
        lingers
    }

    pub(super) async fn wait_for_quiet(this: &gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp) {
        while this
            .update(cx, |this, cx| this.main_lingers(cx))
            .unwrap_or(false)
        {
            cx.background_executor().timer(QUIET_GLANCE).await;
        }
    }

    pub(super) fn overhear(&mut self, event: &BackendEvent, from: &Service) {
        match event {
            BackendEvent::Paused { .. }
            | BackendEvent::Ended { .. }
            | BackendEvent::Unavailable { .. }
            | BackendEvent::Refused
            | BackendEvent::Gated
            | BackendEvent::Unsubscribed { .. }
            | BackendEvent::Blocked
                if *from == Service::Main =>
            {
                self.sides.lingering = None;
                self.sides.main_silent = true;
            }
            BackendEvent::Playing { .. } => {
                match from {
                    Service::Main => self.sides.main_silent = false,
                    Service::Side(slot) => self.sides.entry(slot).blocks = 0,
                    Service::Local => {}
                }
                let active = self.service().unwrap_or(Service::Main);
                if active != *from
                    && (from.is_side() || active.is_side())
                    && let Some(engine) = self.engine_of(from)
                {
                    log::info!("playback: silencing an engine whose song has been left");
                    engine.give_way();
                }
            }
            _ => {}
        }
    }

    pub(super) fn main_refused(
        &mut self,
        event: &BackendEvent,
        from: &Service,
        cx: &mut Context<Self>,
    ) -> bool {
        let refused =
            matches!(event, BackendEvent::Refused) && *from == Service::Main && self.on_side();
        if refused {
            log::warn!("playback: the main service refuses to play from now on");
            self.refused = Some(Refusal::Keys);
            self.tell_refused(cx);
            cx.notify();
        }
        refused
    }

    pub(super) fn called_back(
        &mut self,
        event: &BackendEvent,
        from: &Service,
        cx: &mut Context<Self>,
    ) -> bool {
        let BackendEvent::Playing { id: Some(id), at } = event else {
            return false;
        };
        let now = cx.background_executor().now();
        let settled = self
            .sides
            .yielded
            .is_some_and(|at| now.saturating_duration_since(at) >= COMMAND_GRACE);
        if *from != Service::Main || !self.on_side() || !settled || !self.sides.main_silent {
            return false;
        }
        let queue = self.queue.read(cx);
        let ours = |track: &Track| track.id.as_ref() == Some(id);
        let last = queue.past().len();
        let behind = queue
            .past()
            .enumerate()
            .filter(|(_, track)| ours(track))
            .last()
            .map(|(index, _)| (last - index, QueuePosition::Past(index)));
        let ahead = queue
            .upcoming()
            .position(ours)
            .map(|index| (index + 1, QueuePosition::Upcoming(index)));
        let place = behind
            .into_iter()
            .chain(ahead)
            .min_by_key(|(distance, _)| *distance);
        log::info!("playback: the main engine was asked to play, leaving the other service");
        let Some((_, place)) = place else {
            let state = Snapshot {
                track: Some(QueuedTrack::new(id.to_string(), false)),
                position: *at,
                playing: true,
                stamp: Some(SystemTime::now()),
                ..Snapshot::default()
            };
            let start = Command::Start(connect::Start {
                state: Arc::new(state),
                restart: true,
                ..connect::Start::default()
            });
            self.on_backend_event(BackendEvent::Commanded(start), from, cx);
            return true;
        };
        if let Some(engine) = self.active_engine() {
            engine.pause();
        }
        self.clear_track(cx);
        self.fetch = None;
        self.preloaded = None;
        self.joining = None;
        self.track = self.queue.update(cx, |queue, cx| queue.select(place, cx));
        self.sides.loads(Service::Main);
        self.sides.settled();
        self.take_over(cx);
        self.intent = Intent::Play;
        self.state = PlaybackState::Loading;
        false
    }

    pub(crate) fn leaves_sides(&self, cx: &App) -> Option<Left> {
        let queue = self.queue.read(cx);
        queue.holds_sides().then(|| Left {
            order: queue.order(),
            at: self.live_position(),
            repeat: self.repeat,
        })
    }

    pub(crate) fn offer_back(&self, left: Left, cx: &mut Context<Self>) {
        let playback = cx.entity().downgrade();
        let left = RefCell::new(Some(left));
        let toast = Toast::new(Outcome::Info, "side-queue-replaced").undo(move |cx| {
            let Some(left) = left.borrow_mut().take() else {
                return;
            };
            playback
                .update(cx, |playback, cx| playback.go_back(left, cx))
                .ok();
        });
        Toasts::post(toast.lasting(), cx);
    }

    fn go_back(&mut self, left: Left, cx: &mut Context<Self>) {
        let plays = self.wants_playing();
        let was = left.order.current_uid().map(str::to_owned);
        self.fetch = None;
        self.leave_station(cx);
        self.set_repeat(left.repeat, cx);
        let track = self
            .queue
            .update(cx, |queue, cx| queue.go_back(left.order, cx));
        let queue = self.queue.read(cx);
        self.station = queue.following().and_then(Station::lasting);
        let at = match was.as_deref() == queue.current_uid() {
            true => left.at,
            false => Duration::ZERO,
        };
        let Some(track) = track else {
            return;
        };
        match plays {
            true => self.load_from(&track, at, Start::Pick, cx),
            false => {
                self.clear_track(cx);
                self.track = Some(track);
                self.hold(at, cx);
                self.remember(true, cx);
            }
        }
    }

    pub(super) fn heeds(
        &mut self,
        command: &Command,
        from: &Service,
        cx: &mut Context<Self>,
    ) -> bool {
        if from.is_side() {
            return false;
        }
        if !self.on_side() {
            return true;
        }
        match command {
            Command::SetQueue { .. } => return false,
            Command::Play
            | Command::Next
            | Command::Previous
            | Command::SelectQueue(_)
            | Command::Start(_) => {}
            Command::Pause
            | Command::Seek(_)
            | Command::Volume(_)
            | Command::Shuffle(_)
            | Command::Repeat(_)
            | Command::Enqueue { .. }
            | Command::Released => return true,
        }
        let now = cx.background_executor().now();
        let late = self
            .sides
            .yielded
            .is_some_and(|at| now.saturating_duration_since(at) < COMMAND_GRACE);
        if late {
            log::info!("playback: the main engine moved on by itself, stopping it");
            if let Some(engine) = &self.engine {
                engine.stop();
            }
            return false;
        }
        if let Some(engine) = self.active_engine() {
            engine.pause();
        }
        if self.wants_playing() {
            let at = self.unsent.take().unwrap_or_else(|| self.live_position());
            self.load = None;
            self.hold(at, cx);
        }
        true
    }

    pub(super) fn reach_side(&mut self, slot: &str, asked: bool, cx: &mut Context<Self>) -> Reach {
        let side = self.sides.entry(slot);
        if asked {
            side.bar = None;
        }
        if side.bar.is_some() {
            return Reach::Out;
        }
        let status = self.session.update(cx, |session, cx| match asked {
            true => session.wake_side_now(slot, cx),
            false => session.wake_side(slot, cx),
        });
        match status {
            SideStatus::Live if self.raise_side(slot, cx) => Reach::Ready,
            SideStatus::Waking => {
                self.sides.entry(slot).drop_player();
                Reach::Waking
            }
            SideStatus::Failed if self.session.read(cx).side_unreached(slot) => Reach::Unreached,
            SideStatus::Live | SideStatus::Asleep | SideStatus::Failed => {
                self.bar_side(slot, cx);
                Reach::Out
            }
        }
    }

    pub(super) fn gone_to(&self, service: &Service, cx: &App) -> bool {
        let Some(network) = &self.network else {
            return false;
        };
        let network = network.read(cx);
        match service {
            Service::Side(slot) => network.gone_to(slot),
            Service::Main | Service::Local => network.gone(),
        }
    }

    pub(super) fn main_out(&self, cx: &App) -> bool {
        self.lost(cx)
            && !self.switched_off(cx)
            && self
                .queue
                .read(cx)
                .side_slots()
                .into_iter()
                .any(|slot| !self.gone_to(&Service::Side(slot), cx))
    }

    pub(super) fn side_waits(&self, slot: &str, cx: &App) -> bool {
        self.sides.player(slot).is_none()
            && (self.gone_to(&Service::Side(slot.into()), cx)
                || matches!(
                    self.session.read(cx).state(),
                    SessionState::Offline(_) | SessionState::Restoring
                ))
    }

    pub(super) fn awaited_network(&self, id: &TrackId) -> bool {
        self.network_wait.waited()
            && self.track.as_ref().and_then(|track| track.id.as_ref()) == Some(id)
    }

    pub(super) fn pick_side(&mut self, track: &Track) {
        if let Some(side) = track.id.as_ref().and_then(TrackId::side) {
            self.sides.entry(&side.slot).bar = None;
        }
    }

    pub(super) fn side_unreached(&mut self, id: TrackId, cx: &mut Context<Self>) {
        if self.wait_for_network(Unplayable::Unreachable, cx) {
            return;
        }
        if let Some(side) = id.side() {
            self.bar_side(&side.slot, cx);
        }
        self.postpone(Some(&id), cx);
        self.pass_side(Some(id), cx);
    }

    pub(super) fn wait_for_side(
        &mut self,
        slot: &str,
        at: Duration,
        lost: bool,
        verdict: Verdict,
        cx: &mut Context<Self>,
    ) -> bool {
        if verdict == Verdict::Pause || self.intent == Intent::Pause {
            self.hold(at, cx);
            return true;
        }
        self.await_network(at, cx);
        match (lost, self.network.clone()) {
            (false, Some(network)) => {
                let wait = DOUBT * u32::from(self.network_wait.misses().max(1));
                network.update(cx, |network, cx| network.doubt(slot, wait, cx));
            }
            _ => self.tell_out(cx),
        }
        true
    }

    fn tell_out(&mut self, cx: &mut Context<Self>) {
        if mem::replace(&mut self.sides.told_out, true) {
            return;
        }
        match self.lost(cx) && !self.main_out(cx) {
            true => Unreachable::Offline.toast(cx),
            false => {
                let name = self.service_name(cx);
                Toasts::about(Outcome::Info, "side-unreachable", name, cx);
            }
        }
    }

    pub(super) fn sounded(&mut self, sounded: &Sounded, cx: &mut Context<Self>) {
        if !self.awaits_network() {
            return;
        }
        match self.service() {
            Some(Service::Side(slot)) if *slot == *sounded.slot => match sounded.reached {
                true => self.ask_again(cx),
                false => {
                    self.tell_out(cx);
                    let id = self.track.as_ref().and_then(|track| track.id.clone());
                    let answers = !self.lost(cx) || self.main_out(cx);
                    if answers && self.other_ahead(Some(&Service::Side(slot)), cx) {
                        log::info!("playback: only this service is out of reach, moving on");
                        self.postpone(id.as_ref(), cx);
                        self.pass_side(id, cx);
                    }
                }
            },
            Some(Service::Main) if sounded.reached => self.look_aside(cx),
            _ => {}
        }
    }

    pub(super) fn watch_aside(&mut self, cx: &mut Context<Self>) {
        if self.service() != Some(Service::Main) || !self.queue.read(cx).holds_sides() {
            return;
        }
        let lasted = self.network_wait.lasted(cx.background_executor().now());
        let left = WAKE_PATIENCE.saturating_sub(lasted);
        self.load = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(left).await;
            this.update(cx, |this, cx| this.look_aside(cx)).ok();
        }));
    }

    fn look_aside(&mut self, cx: &mut Context<Self>) {
        let waited = self.network_wait.lasted(cx.background_executor().now()) >= WAKE_PATIENCE;
        let leaves = waited
            && self.awaits_network()
            && self.service() == Some(Service::Main)
            && self.main_out(cx);
        if leaves {
            self.step_aside(cx);
        }
    }

    pub(super) fn step_aside(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.may_leave(&Service::Main, cx) {
            return false;
        }
        let name = self.service_name(cx);
        log::info!("playback: {name} stays out of reach, moving on to another service");
        Toasts::about(Outcome::Info, "side-unreachable", name, cx);
        let id = self.track.as_ref().and_then(|track| track.id.clone());
        self.postpone(id.as_ref(), cx);
        self.leave_service(cx)
    }

    pub(super) fn raise_side(&mut self, slot: &str, cx: &mut Context<Self>) -> bool {
        let Some(factory) = self.session.read(cx).side_playback(slot) else {
            return false;
        };
        let config = self.config();
        let side = self.sides.entry(slot);
        let current = side
            .factory
            .as_ref()
            .is_some_and(|known| Arc::ptr_eq(known, &factory));
        if current && side.player.is_some() {
            return true;
        }
        log::info!("playback: starting the engine of {slot}");
        side.drop_player();
        let started = factory.start(config);
        let (player, events) = music::side::beside(side.slot.clone(), started);
        player.repeat(self.repeat);
        side.player = Some(player);
        side.factory = Some(factory);
        self.listen(events, Service::Side(slot.into()), cx);
        true
    }

    pub(super) fn rebuild_side(&mut self, slot: &str, cx: &mut Context<Self>) {
        self.sides.entry(slot).drop_player();
        self.raise_side(slot, cx);
        if self.service() == Some(Service::Side(slot.into())) {
            self.prepare_resume(cx);
        }
    }

    fn bar_side(&mut self, slot: &str, cx: &mut Context<Self>) {
        let side = self.sides.entry(slot);
        if side.bar.is_some() {
            return;
        }
        log::warn!("playback: {slot} cannot play now, passing over its songs");
        let named = side.slot.clone();
        side.bar = Some(Bar::Asleep {
            _lift: Self::lift_later(named, cx),
        });
    }

    fn lift_later(slot: Arc<str>, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(BARRED).await;
            this.update(cx, |this, _| this.lift_bar(&slot, None)).ok();
        })
    }

    pub(super) fn leave_blocked(&mut self, cx: &mut Context<Self>) -> bool {
        let service = self.service();
        let blocks = match &service {
            Some(Service::Side(slot)) => {
                let side = self.sides.entry(slot);
                side.blocks = side.blocks.saturating_add(1);
                side.blocks
            }
            _ => 0,
        };
        let leaves = self.leave_service(cx);
        if let Some(Service::Side(slot)) = service
            && leaves
            && blocks >= BLOCKS
        {
            log::warn!("playback: {slot} is blocked, passing over its songs for a while");
            let _lift = Self::lift_later(slot.clone(), cx);
            self.sides.entry(&slot).bar = Some(Bar::Blocked { _lift });
        }
        leaves
    }

    fn lift_bar(&mut self, slot: &str, live: Option<Arc<dyn PlaybackFactory>>) {
        let side = self.sides.entry(slot);
        let lifted = match &side.bar {
            Some(Bar::Asleep { .. } | Bar::Slow { .. }) => true,
            Some(Bar::Blocked { .. }) if live.is_none() => true,
            Some(Bar::Blocked { .. } | Bar::Refused) => live.is_some_and(|live| {
                side.factory
                    .as_ref()
                    .is_none_or(|known| !Arc::ptr_eq(known, &live))
            }),
            None => false,
        };
        if lifted {
            side.bar = None;
        }
    }

    pub(super) fn await_side(&mut self, id: TrackId, cx: &mut Context<Self>) {
        self.sides.awaited = Some(id);
        self.load = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(WAKE_PATIENCE).await;
            this.update(cx, |this, cx| this.side_failed(cx)).ok();
        }));
    }

    fn side_failed(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.sides.awaited.take() else {
            return;
        };
        let Some(side) = id.side() else {
            return;
        };
        let service = Service::of(&id);
        let session = self.session.read(cx);
        let slow = session.side_status(&side.slot) == SideStatus::Waking;
        let unreached = session.side_unreached(&side.slot)
            || self.gone_to(&service, cx)
            || slow && !self.other_ahead(Some(&service), cx);
        if unreached {
            self.load = None;
            self.position = self.unsent.take().unwrap_or(self.position);
            return self.side_unreached(id, cx);
        }
        match slow {
            true => {
                log::warn!(
                    "playback: {} is slow to sign in, trying it later",
                    side.slot
                );
                let _lift = Self::lift_later(side.slot.clone(), cx);
                self.sides.entry(&side.slot).bar = Some(Bar::Slow { _lift });
            }
            false => self.bar_side(&side.slot, cx),
        }
        self.postpone(Some(&id), cx);
        self.pass_side(Some(id), cx);
    }

    pub(super) fn try_slow_sides(&mut self, cx: &mut Context<Self>) -> bool {
        if self.track.is_some() || self.intent == Intent::Pause {
            return false;
        }
        let mut lifted = false;
        for side in &mut self.sides.engines {
            lifted |= side
                .bar
                .take_if(|bar| matches!(bar, Bar::Slow { .. }))
                .is_some();
        }
        lifted && self.move_on(None, cx)
    }

    fn side_woke(&mut self, cx: &mut Context<Self>) {
        let id = self.sides.awaited.take();
        self.load = None;
        let Some(track) = self.track.clone().filter(|track| track.id == id) else {
            return;
        };
        let at = self.unsent.take().unwrap_or(self.position);
        if self.switched_off(cx) {
            return self.hold(at, cx);
        }
        if let (Some(Service::Side(slot)), Some(network)) = (self.service(), self.network.clone()) {
            network.update(cx, |network, cx| network.heard(&slot, cx));
        }
        self.internal = true;
        self.load_from(&track, at, Start::Retry, cx);
        self.internal = false;
    }

    pub(super) fn tend_sides(&mut self, cx: &mut Context<Self>) {
        for slot in self.sides.slots() {
            let status = self.session.read(cx).side_status(&slot);
            let awaited = self
                .sides
                .awaited
                .as_ref()
                .and_then(TrackId::side)
                .is_some_and(|side| side.slot == slot);
            let up = self.sides.player(&slot).is_some();
            match status {
                SideStatus::Waking => {}
                SideStatus::Live => {
                    let live = self.session.read(cx).side_playback(&slot);
                    self.lift_bar(&slot, live);
                    let held = self.service() == Some(Service::Side(slot.clone()))
                        && self.resume_at.is_some();
                    if awaited {
                        self.side_woke(cx);
                    } else if held && !up {
                        self.prepare_resume(cx);
                    }
                }
                SideStatus::Failed if awaited => self.side_failed(cx),
                SideStatus::Failed => {
                    if !up && !self.session.read(cx).side_unreached(&slot) {
                        self.bar_side(&slot, cx);
                    }
                }
                SideStatus::Asleep if up || awaited => self.release_side(&slot, cx),
                SideStatus::Asleep => {}
            }
        }
        for slot in self.queue.read(cx).side_slots() {
            if self.session.read(cx).side_gone(&slot) {
                self.drop_sides(|named| *named == *slot, false, cx);
            }
        }
    }

    fn release_side(&mut self, slot: &str, cx: &mut Context<Self>) {
        let service = Service::Side(slot.into());
        let side = self.sides.entry(slot);
        side.drop_player();
        side.bar = None;
        self.signals.retain(|(id, _)| Service::of(id) != service);
        self.preloaded
            .take_if(|held| Service::of(&held.id) == service);
        if self.session.read(cx).side_gone(slot) {
            return self.drop_sides(|named| named == slot, false, cx);
        }
        if self.service() != Some(service) {
            return;
        }
        let at = self.unsent.take().unwrap_or_else(|| self.live_position());
        let signed_in = matches!(self.session.read(cx).state(), SessionState::SignedIn(_));
        match self.wants_playing() && signed_in && !self.lost(cx) {
            true => {
                self.bar_side(slot, cx);
                let id = self.track.as_ref().and_then(|track| track.id.clone());
                self.pass_side(id, cx);
            }
            false => {
                self.load = None;
                self.hold(at, cx);
            }
        }
    }

    pub(super) fn drop_side_engines(&mut self) {
        for side in &mut self.sides.engines {
            side.drop_player();
        }
        self.sides = Sides {
            allowed: self.sides.allowed,
            company: self.sides.company,
            ..Sides::default()
        };
        self.signals.retain(|(id, _)| id.side().is_none());
    }

    pub(super) fn allow_sides(&mut self, allowed: bool, cx: &mut Context<Self>) {
        match (mem::replace(&mut self.sides.allowed, allowed), allowed) {
            (true, false) => self.drop_sides(|_| true, true, cx),
            (false, true) => {
                self.sides.company = self.company(cx);
                self.return_waiting(cx);
                self.hold_what_came_back(cx);
            }
            _ => {}
        }
    }

    fn hold_what_came_back(&mut self, cx: &mut Context<Self>) {
        let queue = self.queue.read(cx);
        let idle = self.track.is_none() && self.fetch.is_none() && queue.current().is_none();
        if idle && queue.holds_sides() && self.side_refusal(cx).is_none() {
            self.hold_next(cx);
        }
    }

    pub(crate) fn tend_company(&mut self, cx: &mut Context<Self>) {
        if !self.sides.allowed && self.sides.company.is_none() {
            return;
        }
        let company = self.company(cx);
        let before = mem::replace(&mut self.sides.company, company);
        match (before, company) {
            (_, Some(company)) if self.queue.read(cx).holds_sides() => self.set_aside(company, cx),
            (Some(before), None) => self.bring_back(before, cx),
            _ => {}
        }
    }

    fn company(&self, cx: &App) -> Option<SideRefusal> {
        let jam = || self.in_jam() || self.steered(cx).is_some_and(|steered| steered.ours);
        match self.in_company() {
            true => Some(SideRefusal::Session),
            false => jam().then_some(SideRefusal::Jam),
        }
    }

    pub(super) fn take_up_waiting(&mut self, waiting: Vec<Waiting>, cx: &mut Context<Self>) {
        if waiting.is_empty() {
            return;
        }
        self.queue
            .update(cx, |queue, cx| queue.wait_again(waiting, cx));
        self.sides.company = self.company(cx);
        self.return_waiting(cx);
    }

    fn return_waiting(&mut self, cx: &mut Context<Self>) {
        if self.sides.allowed && self.sides.company.is_none() {
            self.queue
                .update(cx, |queue, cx| queue.return_sides("side-back", cx));
        }
    }

    fn set_aside(&mut self, company: SideRefusal, cx: &mut Context<Self>) {
        let current = self.on_side();
        let plays = self.wants_playing();
        if current {
            if let Some(engine) = self.active_engine() {
                engine.pause();
            }
            self.clear_track(cx);
        }
        let ahead = self.queue.update(cx, |queue, cx| queue.set_aside(cx));
        let key = match company {
            SideRefusal::Session | SideRefusal::Steered => "side-waits-session",
            SideRefusal::Jam => "side-waits-jam",
        };
        if ahead > 0 {
            Toasts::post(Toast::new(Outcome::Info, key).count(ahead), cx);
        }
        match (current && company != SideRefusal::Jam, plays) {
            (true, true) => self.follow_queue(Start::Segue, cx),
            (true, false) => self.hold_next(cx),
            (false, _) => {}
        }
        cx.notify();
    }

    fn bring_back(&mut self, company: SideRefusal, cx: &mut Context<Self>) {
        if !self.sides.allowed || !self.queue.read(cx).waits() {
            return;
        }
        let key = match company {
            SideRefusal::Session | SideRefusal::Steered => "side-back-session",
            SideRefusal::Jam => "side-back-jam",
        };
        self.queue
            .update(cx, |queue, cx| queue.return_sides(key, cx));
        cx.notify();
    }

    fn drop_sides(
        &mut self,
        leaves: impl Fn(&str) -> bool,
        switched_off: bool,
        cx: &mut Context<Self>,
    ) {
        let current = match self.service() {
            Some(Service::Side(slot)) => leaves(&slot),
            _ => false,
        };
        let plays = self.wants_playing();
        for side in &mut self.sides.engines {
            if leaves(&side.slot) {
                side.drop_player();
            }
        }
        self.sides.engines.retain(|side| !leaves(&side.slot));
        self.queue.update(cx, |queue, cx| {
            queue.drop_waiting(&leaves, switched_off, cx)
        });
        if current {
            self.clear_track(cx);
        }
        self.queue
            .update(cx, |queue, cx| queue.drop_sides(&leaves, switched_off, cx));
        match (current, plays) {
            (true, true) => self.follow_queue(Start::Segue, cx),
            (true, false) => self.hold_next(cx),
            (false, _) => {}
        }
        cx.notify();
    }

    fn clear_track(&mut self, cx: &mut Context<Self>) {
        let left = self.track.take();
        self.sides.awaited = None;
        self.load = None;
        self.unsent = None;
        self.mend = None;
        self.awaiting_network = false;
        self.awaiting_reconnect = false;
        self.settling = None;
        self.resume_at = None;
        self.resume_ready = false;
        self.seek_in_flight = None;
        self.seek_next = None;
        self.seek_target = None;
        self.state = PlaybackState::Idle;
        self.position = Duration::ZERO;
        self.clock.reset(Duration::ZERO, false);
        if left.is_some() {
            cx.emit(PlaybackEvent::EndedPlayback);
        }
        cx.notify();
    }

    pub(super) fn pass_side(&mut self, id: Option<TrackId>, cx: &mut Context<Self>) {
        self.clear_track(cx);
        self.fails += 1;
        self.given_up = id;
        if !self.move_on(None, cx) && !self.try_slow_sides(cx) {
            self.finish_queue(cx);
        }
    }

    pub(super) fn side_refused(&mut self, event: &BackendEvent, cx: &mut Context<Self>) {
        let Some(track) = self.track.clone() else {
            return;
        };
        let Some(Service::Side(slot)) = Service::of_track(&track) else {
            return;
        };
        let name = self.service_name(cx);
        log::warn!("playback: {name} refuses to play, passing over its songs");
        let toast = match event {
            BackendEvent::Gated => Toast::new(Outcome::Failed, "toast-sign-in-to-play").name(name),
            BackendEvent::Unsubscribed { upgrade } => {
                Toast::new(Outcome::Failed, "toast-plan-refused")
                    .name(name)
                    .visit("toast-plan-upgrade", *upgrade)
            }
            _ => Toast::new(Outcome::Failed, "toast-track-unplayable").name(track.name.clone()),
        };
        Toasts::post(toast, cx);
        self.sides.entry(&slot).bar = Some(Bar::Refused);
        match self.intent {
            Intent::Play => {
                self.postpone(track.id.as_ref(), cx);
                self.pass_side(track.id, cx);
            }
            Intent::Pause => self.hold(self.position, cx),
        }
    }

    pub(super) fn revive_side(&mut self, slot: &str, cx: &mut Context<Self>) -> bool {
        let id = self.track.as_ref().and_then(|track| track.id.clone());
        let Some(id) = id.filter(|_| self.intent == Intent::Play) else {
            return false;
        };
        if self.sides.entry(slot).revived.as_ref() == Some(&id) {
            return false;
        }
        let status = self
            .session
            .update(cx, |session, cx| session.wake_side(slot, cx));
        if status != SideStatus::Waking {
            return false;
        }
        let side = self.sides.entry(slot);
        side.drop_player();
        side.revived = Some(id.clone());
        self.unsent = Some(self.position);
        self.await_side(id, cx);
        true
    }

    pub(super) fn wait_for_main(&mut self, cx: &mut Context<Self>) {
        if !self.other_ahead(Some(&Service::Main), cx) {
            return;
        }
        self.load = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(WAKE_PATIENCE).await;
            this.update(cx, |this, cx| {
                if this.awaiting_reconnect && this.service() == Some(Service::Main) {
                    this.awaiting_reconnect = !this.leave_service(cx);
                }
            })
            .ok();
        }));
    }

    pub(super) fn say_unplayable(&self, track: &Track, start: Start, cx: &mut App) {
        if start == Start::Pick {
            Toasts::linked(
                Outcome::Failed,
                "toast-track-unplayable",
                track.name.clone(),
                song_target(track),
                cx,
            );
        }
    }

    pub(super) fn rouse_next(&mut self, cx: &mut Context<Self>) {
        let slot = self
            .following(self.queue.read(cx))
            .and_then(|next| next.id.as_ref())
            .and_then(TrackId::side)
            .map(|side| side.slot.clone());
        let asleep =
            |slot: &Arc<str>| self.sides.player(slot).is_none() && !self.side_waits(slot, cx);
        if let Some(slot) = slot.filter(asleep) {
            self.reach_side(&slot, false, cx);
        }
    }

    pub(super) fn rouse_queue(&mut self, cx: &mut Context<Self>) {
        for slot in self.queue.read(cx).side_slots() {
            if self.session.read(cx).side_eligible(&slot) {
                self.sides.entry(&slot);
                self.session
                    .update(cx, |session, cx| session.wake_side(&slot, cx));
            }
        }
    }

    pub(super) fn reaches(&self, track: &Track, cx: &App) -> bool {
        self.open(track, None, self.passes(self.queue.read(cx), cx), cx)
    }

    pub(super) fn side_follows(&self, queue: &Queue, line: usize) -> bool {
        match queue.upcoming().nth(line) {
            Some(next) => next.is_side(),
            None => self.repeat == Repeat::All && queue.holds_sides(),
        }
    }

    pub(super) fn passes(&self, queue: &Queue, cx: &App) -> Passes {
        let holds = |sounds: &dyn Fn(&Track) -> bool| {
            queue.upcoming().any(sounds) || self.repeat == Repeat::All && queue.tracks().any(sounds)
        };
        let lost = self.lost(cx) && !self.switched_off(cx);
        let refused = self.refused.is_some();
        let beside = |track: &Track| {
            track.playable
                && track.is_side()
                && !self.sides.barred(track)
                && (refused || !self.out(track, cx))
        };
        let main = (refused || lost) && holds(&beside);
        let near = |track: &Track| {
            track.playable
                && !self.sides.barred(track)
                && !(refused && track.id.as_ref().is_some_and(TrackId::of_main))
                && !self.out(track, cx)
        };
        let reached = |track: &Track| track.is_side() && near(track);
        let out = match lost {
            true => holds(&reached),
            false => !self.sides.unused() && holds(&near),
        };
        Passes { main, out }
    }

    fn out(&self, track: &Track, cx: &App) -> bool {
        let id = track.id.as_ref();
        id.is_some_and(|id| id.side().is_some() && self.gone_to(&Service::of(id), cx))
    }

    fn closed(&self, track: &Track, passes: Passes, cx: &App) -> bool {
        let main = track.id.as_ref().is_some_and(TrackId::of_main);
        let shut = || self.refused.is_some() || self.unreachable_reason(track, cx).is_some();
        passes.main && main && shut() || passes.out && self.out(track, cx)
    }

    pub(super) fn postpone(&mut self, id: Option<&TrackId>, cx: &mut Context<Self>) {
        let current = self.queue.read(cx).current();
        if current.is_some_and(|track| track.id.as_ref() == id) && self.other_ahead(None, cx) {
            self.queue.update(cx, |queue, cx| queue.postpone(cx));
        }
    }

    pub(super) fn left_to_play(&self, cx: &App) -> usize {
        let queue = self.queue.read(cx);
        let barred = match self.sides.unused() {
            true => 0,
            false => queue
                .upcoming()
                .filter(|track| track.playable && self.sides.barred(track))
                .count(),
        };
        queue.ahead().saturating_sub(barred)
    }

    pub(super) fn fits(
        &self,
        track: &Track,
        leaving: Option<&Service>,
        passes: Passes,
        cx: &App,
    ) -> bool {
        track.playable
            && !self.sides.barred(track)
            && !self.closed(track, passes, cx)
            && leaving.is_none_or(|leaving| Service::of_track(track).as_ref() != Some(leaving))
    }

    fn open(&self, track: &Track, leaving: Option<&Service>, passes: Passes, cx: &App) -> bool {
        self.fits(track, leaving, passes, cx) && !self.passes_over(track, cx)
    }

    pub(super) fn dry(&self, cx: &App) -> bool {
        let queue = self.queue.read(cx);
        let passes = self.passes(queue, cx);
        !self.sides.unused()
            && !queue
                .upcoming()
                .any(|track| self.open(track, None, passes, cx))
    }

    pub(super) fn other_ahead(&self, leaving: Option<&Service>, cx: &App) -> bool {
        let queue = self.queue.read(cx);
        if leaving.is_some() && !queue.holds_sides() {
            return false;
        }
        let passes = self.passes(queue, cx);
        queue
            .upcoming()
            .any(|track| self.open(track, leaving, passes, cx))
            || self.repeat == Repeat::All
                && queue
                    .past()
                    .chain(queue.current())
                    .any(|track| self.open(track, leaving, self.passes_all(cx), cx))
    }

    fn passes_all(&self, cx: &App) -> Passes {
        let lost = self.lost(cx) && !self.switched_off(cx);
        Passes {
            main: self.refused.is_some() || lost && self.main_out(cx),
            out: !lost || self.main_out(cx),
        }
    }

    pub(super) fn next_that_fits(
        &mut self,
        leaving: Option<&Service>,
        cx: &mut Context<Self>,
    ) -> Option<Track> {
        let queue = self.queue.read(cx);
        let passes = self.passes(queue, cx);
        if leaving.is_some() || passes.main || !self.sides.unused() {
            let index = queue
                .upcoming()
                .position(|track| self.open(track, leaving, passes, cx))?;
            let suggested =
                queue.kind(QueuePosition::Upcoming(index)) == Some(QueueKind::Suggested);
            if suggested {
                self.leave_station(cx);
            }
            return self.queue.update(cx, |queue, cx| queue.pass_to(index, cx));
        }
        loop {
            let suggested = self.queue.read(cx).next_is_suggested();
            let track = self.queue.update(cx, |queue, cx| queue.next(cx))?;
            if suggested {
                self.leave_station(cx);
            }
            if track.playable && !self.passes_over(&track, cx) {
                return Some(track);
            }
        }
    }

    pub(super) fn move_on(&mut self, leaving: Option<&Service>, cx: &mut Context<Self>) -> bool {
        if !self.other_ahead(leaving, cx) {
            return false;
        }
        let track = match self.next_that_fits(leaving, cx) {
            Some(track) => Some(track),
            None => {
                let first = self.queue.update(cx, |queue, cx| queue.rewind(cx));
                match first {
                    Some(first) if self.open(&first, leaving, self.passes_all(cx), cx) => {
                        Some(first)
                    }
                    _ => self.next_that_fits(leaving, cx),
                }
            }
        };
        let Some(track) = track else {
            return false;
        };
        if leaving.is_some() {
            self.sides.leaps += 1;
            self.failures = 0;
            self.throttles = 0;
        }
        self.fetch = None;
        self.load_after(&track, Start::Segue, cx);
        true
    }

    pub(super) fn may_leave(&self, service: &Service, cx: &App) -> bool {
        self.intent == Intent::Play && self.leaps_left(cx) && self.other_ahead(Some(service), cx)
    }

    fn leaps_left(&self, cx: &App) -> bool {
        if self.sides.leaps < LEAPS {
            return true;
        }
        let queue = self.queue.read(cx);
        let mut services = Vec::new();
        for id in queue.tracks().filter_map(|track| track.id.as_ref()) {
            let route = id.route();
            if route != Route::Local && !services.contains(&route) {
                services.push(route);
            }
        }
        self.sides.leaps < services.len()
    }

    pub(super) fn carry_on(&mut self, service: &Service, cx: &mut Context<Self>) -> bool {
        if !self.may_leave(service, cx) {
            return false;
        }
        self.move_on(Some(service), cx)
    }

    pub(super) fn leave_service(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(service) = self.service() else {
            return false;
        };
        if !self.may_leave(&service, cx) {
            return false;
        }
        let id = self.track.as_ref().and_then(|track| track.id.clone());
        self.clear_track(cx);
        self.fails += 1;
        self.given_up = id;
        self.carry_on(&service, cx) || {
            self.finish_queue(cx);
            true
        }
    }

    pub(super) fn previous_that_fits(&mut self, cx: &mut Context<Self>) -> Option<Track> {
        loop {
            let track = self.queue.update(cx, |queue, cx| queue.previous(cx))?;
            let earlier = self
                .queue
                .read(cx)
                .past()
                .any(|track| track.playable && !self.sides.barred(track));
            if !self.sides.barred(&track) || !earlier {
                return Some(track);
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use gpui::{AppContext as _, TestAppContext};
    use music::link::Linked;
    use music::{
        InputSource, MusicProvider, PromptSink, ProviderSession, SignIn, Transition, Unplayable,
        UserProfile,
    };

    use super::*;
    use crate::SessionEvent;
    use crate::playback::Sleep;
    use crate::playback::tests::{Deck, Gains, Maker, Voice};
    use crate::transition::TransitionKind;

    mod listings;
    mod losses;

    pub(crate) const SLOT: &str = "soundcloud";
    const SECOND: Duration = Duration::from_secs(1);

    pub(crate) struct Cloud;

    #[async_trait::async_trait]
    impl MusicProvider for Cloud {
        fn name(&self) -> &'static str {
            "SoundCloud"
        }

        fn slug(&self) -> &'static str {
            SLOT
        }

        fn plays_beside(&self) -> bool {
            true
        }

        fn link(&self, link: &str) -> Option<Linked> {
            let (kind, id) = link.strip_prefix("cloud:")?.split_once(':')?;
            match kind {
                "track" => Some(Linked::Track(id.to_owned())),
                "playlist" => Some(Linked::Playlist(id.to_owned())),
                _ => Some(Linked::Artist(id.to_owned())),
            }
        }

        fn sign_in_options(&self) -> Vec<SignIn> {
            Vec::new()
        }

        fn stored(&self) -> bool {
            true
        }

        async fn restore(&self) -> anyhow::Result<Option<ProviderSession>> {
            std::future::pending().await
        }

        async fn sign_in(
            &self,
            _: SignIn,
            _: PromptSink,
            _: InputSource,
        ) -> anyhow::Result<ProviderSession> {
            anyhow::bail!("nothing to sign in to")
        }

        fn sign_out(&self) {}
    }

    pub(crate) const OTHER: &str = "youtube";

    pub(crate) struct Tube;

    #[async_trait::async_trait]
    impl MusicProvider for Tube {
        fn name(&self) -> &'static str {
            "YouTube Music"
        }

        fn slug(&self) -> &'static str {
            OTHER
        }

        fn plays_beside(&self) -> bool {
            true
        }

        fn sign_in_options(&self) -> Vec<SignIn> {
            Vec::new()
        }

        fn stored(&self) -> bool {
            true
        }

        async fn restore(&self) -> anyhow::Result<Option<ProviderSession>> {
            std::future::pending().await
        }

        async fn sign_in(
            &self,
            _: SignIn,
            _: PromptSink,
            _: InputSource,
        ) -> anyhow::Result<ProviderSession> {
            anyhow::bail!("nothing to sign in to")
        }

        fn sign_out(&self) {}
    }

    pub(crate) struct Rig<'a> {
        pub(crate) deck: Deck<'a>,
        voice: Voice,
        other: Voice,
        gains: Gains,
    }

    pub(crate) fn song(id: &str) -> Track {
        Track {
            id: Some(TrackId::from(id)),
            name: id.to_owned(),
            duration: Duration::from_secs(180),
            playable: true,
            ..Track::default()
        }
    }

    impl<'a> Rig<'a> {
        pub(crate) fn new(songs: &[&str], status: SideStatus, cx: &'a mut TestAppContext) -> Self {
            Self::over(true, songs, status, cx)
        }

        fn over(
            gathers: bool,
            songs: &[&str],
            status: SideStatus,
            cx: &'a mut TestAppContext,
        ) -> Self {
            let mut deck = Deck::new(gathers, &["first"], cx);
            let (session, settings) = deck.owners();
            settings.update(deck.cx, |settings, cx| settings.set_all_services(true, cx));
            session.update(deck.cx, |session, _| {
                session.sign_in_as(
                    Some(UserProfile {
                        id: "me".to_owned(),
                        display_name: "Me".to_owned(),
                        avatar: None,
                    }),
                    Default::default(),
                );
            });
            let mut rig = Self {
                deck,
                voice: Voice::default(),
                other: Voice::default(),
                gains: Gains::default(),
            };
            if songs.iter().any(|id| id.contains(OTHER)) {
                rig.seat_other(status);
            }
            rig.seat(status);
            let songs = songs.iter().map(|id| song(id)).collect();
            rig.deck
                .act(|playback, cx| playback.start(songs, 0, None, cx));
            rig.wait(Duration::from_secs(2));
            rig
        }

        pub(crate) fn seat(&mut self, status: SideStatus) {
            self.seat_as(Arc::new(Cloud), "side ", self.voice.clone(), status);
        }

        pub(crate) fn seat_other(&mut self, status: SideStatus) {
            self.seat_as(Arc::new(Tube), "tube ", self.other.clone(), status);
        }

        fn seat_as(
            &mut self,
            provider: Arc<dyn MusicProvider>,
            named: &'static str,
            voice: Voice,
            status: SideStatus,
        ) {
            let maker = Arc::new(Maker {
                named,
                voice: Some(voice),
                joins: self.deck.joins.clone(),
                gains: self.gains.clone(),
                calls: self.deck.log.clone(),
                gathers: false,
                jam: Default::default(),
            });
            let live = (status == SideStatus::Live).then_some(maker as Arc<dyn PlaybackFactory>);
            let (session, _) = self.deck.owners();
            session.update(self.deck.cx, |session, cx| {
                session.seat_side(provider, status, live, cx)
            });
            self.deck.cx.run_until_parked();
        }

        fn release(&mut self) {
            let (session, _) = self.deck.owners();
            session.update(self.deck.cx, |session, cx| session.unseat_side(SLOT, cx));
            self.deck.cx.run_until_parked();
        }

        pub(crate) fn wakes(&mut self) -> usize {
            let (session, _) = self.deck.owners();
            self.deck
                .cx
                .read_entity(&session, |session, _| session.side_wakes(SLOT))
        }

        pub(crate) fn wait(&mut self, time: Duration) {
            let step = Duration::from_millis(100);
            let mut left = time;
            while !left.is_zero() {
                self.deck.wait(step.min(left));
                left = left.saturating_sub(step);
            }
        }

        fn says(&mut self, event: impl FnOnce(Option<TrackId>) -> BackendEvent) {
            let side = self.now().and_then(|id| id.side().cloned());
            let voice = match side.as_ref().is_some_and(|side| &*side.slot == OTHER) {
                true => &self.other,
                false => &self.voice,
            };
            let id = side.map(|side| TrackId::Provider(side.id));
            let sent = voice
                .lock()
                .unwrap()
                .as_ref()
                .is_some_and(|voice| voice.unbounded_send(event(id)).is_ok());
            assert!(sent, "the side engine is gone");
            self.deck.cx.run_until_parked();
        }

        fn main_says(&mut self, event: BackendEvent) {
            self.deck
                .act(|playback, cx| playback.on_backend_event(event, &Service::Main, cx));
        }

        pub(crate) fn side_plays(&mut self, at: u64) {
            let at = Duration::from_secs(at);
            self.says(|id| BackendEvent::Playing { id, at });
        }

        pub(crate) fn now(&mut self) -> Option<TrackId> {
            self.deck
                .cx
                .read_entity(&self.deck.playback, |playback, _| {
                    playback.track.as_ref().and_then(|track| track.id.clone())
                })
        }

        fn shows(&mut self) -> (String, PlaybackState, u64) {
            let name = self.now().map_or_else(String::new, |id| id.to_string());
            let (state, at) = self.deck.state();
            (name, state, at)
        }

        pub(crate) fn queue(&mut self) -> Vec<String> {
            let queue = self.deck.queue();
            self.deck.cx.read_entity(&queue, |queue, _| {
                queue
                    .tracks()
                    .filter_map(|track| track.id.as_ref().map(ToString::to_string))
                    .collect()
            })
        }

        fn loads(&mut self) -> Vec<String> {
            self.deck
                .calls()
                .into_iter()
                .filter(|call| call.contains("load ") || call.contains("hold "))
                .collect()
        }

        pub(crate) fn toasts(&mut self) -> Vec<String> {
            let toasts = self.deck.cx.update(Toasts::entity);
            self.deck.cx.read_entity(&toasts, |toasts, _| {
                toasts
                    .shown()
                    .iter()
                    .map(|toast| toast.key.to_string())
                    .collect()
            })
        }
    }

    const S1: &str = "side:soundcloud:1";
    const S2: &str = "side:soundcloud:2";

    fn ended(id: Option<TrackId>) -> BackendEvent {
        BackendEvent::Ended { id }
    }

    fn broken(id: Option<TrackId>) -> BackendEvent {
        BackendEvent::Unavailable {
            id,
            cause: Unplayable::Failed,
        }
    }

    #[gpui::test]
    fn a_queue_goes_from_one_service_to_the_other_and_back(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&["a", S1, S2, "b"], SideStatus::Live, cx);
        rig.deck.plays(0);
        rig.deck.calls();
        rig.deck.joins.lock().unwrap().clear();

        rig.deck.hear(ended);
        rig.wait(SECOND);
        let calls = rig.deck.calls();
        let quiet = calls.iter().position(|call| call == "give way");
        let loud = calls.iter().position(|call| call == "side load 1 0");
        assert!(quiet.is_some() && quiet < loud, "{calls:?}");
        rig.side_plays(0);
        assert_eq!(rig.shows(), (S1.to_owned(), PlaybackState::Playing, 0));

        rig.says(ended);
        rig.wait(SECOND);
        assert_eq!(rig.loads(), ["side load 2 0"]);
        rig.side_plays(0);
        rig.says(ended);
        rig.wait(SECOND);
        let calls = rig.deck.calls();
        let quiet = calls.iter().position(|call| call == "side pause");
        let loud = calls.iter().position(|call| call == "load b 0");
        assert!(quiet.is_some() && quiet < loud, "{calls:?}");
        assert!(calls.iter().all(|call| !call.contains("soundcloud")));
        assert_eq!(*rig.deck.joins.lock().unwrap(), [false, true, false]);
    }

    #[gpui::test]
    fn the_transport_reaches_only_the_engine_that_plays(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&["a", S1, "b"], SideStatus::Live, cx);
        rig.deck.plays(0);
        rig.deck.calls();
        rig.deck.act(|playback, cx| playback.next(cx));
        rig.main_says(BackendEvent::Paused {
            id: Some("a".into()),
            at: SECOND,
        });
        rig.wait(SECOND);
        rig.side_plays(0);
        assert_eq!(rig.loads(), ["side load 1 0"]);
        rig.deck.act(|playback, cx| {
            playback.seek(Duration::from_secs(9), cx);
        });
        rig.says(|id| BackendEvent::Seeked {
            id,
            at: Duration::from_secs(9),
        });
        rig.deck.act(|playback, cx| playback.pause(cx));
        assert_eq!(rig.deck.calls(), ["side seek 9", "side pause"]);
        rig.says(|id| BackendEvent::Paused {
            id,
            at: Duration::from_secs(9),
        });
        rig.deck.act(|playback, cx| playback.resume(cx));
        let calls = rig.deck.calls();
        assert_eq!(calls, ["give way", "side play"]);

        rig.side_plays(9);
        rig.deck.act(|playback, cx| playback.previous(cx));
        assert_eq!(rig.deck.calls(), ["side seek 0"]);
        rig.says(|id| BackendEvent::Seeked {
            id,
            at: Duration::ZERO,
        });
        rig.deck.act(|playback, cx| playback.previous(cx));
        rig.wait(SECOND);
        assert_eq!(rig.loads(), ["load a 0"]);
        rig.deck.plays(0);
        rig.deck.act(|playback, cx| playback.next(cx));
        rig.wait(Duration::from_secs(2));
        rig.side_plays(0);
        rig.deck.act(|playback, cx| playback.next(cx));
        rig.wait(SECOND);
        assert_eq!(rig.loads(), ["side load 1 0", "load b 0"]);
    }

    #[gpui::test]
    fn a_side_song_waits_until_the_main_engine_is_quiet(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&["a", S1, S2], SideStatus::Live, cx);
        rig.deck.plays(0);
        rig.deck.calls();
        rig.deck.act(|playback, cx| playback.next(cx));
        rig.wait(Duration::from_millis(600));
        rig.deck.act(|playback, cx| playback.next(cx));
        rig.wait(Duration::from_millis(600));
        assert!(rig.loads().is_empty());
        rig.main_says(BackendEvent::Paused {
            id: Some("a".into()),
            at: SECOND,
        });
        rig.wait(Duration::from_millis(100));
        assert_eq!(rig.loads(), ["side load 2 0"]);

        rig.deck.act(|playback, cx| playback.play(&song("b"), cx));
        rig.wait(SECOND);
        rig.deck.plays(0);
        rig.deck.act(|playback, cx| playback.play(&song(S1), cx));
        rig.wait(QUIET_PATIENCE - Duration::from_millis(100));
        assert_eq!(rig.loads(), ["load b 0"]);
        rig.wait(Duration::from_millis(200));
        assert_eq!(rig.loads(), ["side load 1 0"]);
    }

    #[gpui::test]
    fn an_engine_that_sounds_out_of_turn_is_silenced(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&[S1, "b", "c"], SideStatus::Live, cx);
        rig.side_plays(0);
        rig.deck.calls();
        let at = Duration::from_secs(40);
        for event in [
            BackendEvent::Ended {
                id: Some("a".into()),
            },
            BackendEvent::Position {
                id: Some("a".into()),
                at,
            },
            BackendEvent::Stalled {
                id: Some("a".into()),
                at,
            },
        ] {
            rig.main_says(event);
        }
        assert!(rig.deck.calls().is_empty());
        rig.main_says(BackendEvent::Playing {
            id: Some("a".into()),
            at,
        });
        assert_eq!(rig.deck.calls(), ["give way"]);
        assert_eq!(rig.shows(), (S1.to_owned(), PlaybackState::Playing, 0));

        rig.deck.act(|playback, cx| playback.next(cx));
        rig.wait(SECOND);
        rig.deck.calls();
        rig.says(|_| BackendEvent::Playing {
            id: Some("1".into()),
            at,
        });
        assert_eq!(rig.deck.calls(), ["side give way"]);
        rig.says(|_| ended(Some("1".into())));
        assert_eq!(rig.now(), Some("b".into()));
    }

    #[gpui::test]
    fn the_main_engine_moving_on_by_itself_never_replaces_a_side_song(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&["a", S1, "b"], SideStatus::Live, cx);
        rig.deck.plays(0);
        rig.deck.hear(ended);
        rig.wait(SECOND);
        rig.side_plays(0);
        rig.deck.calls();
        let start = || Command::Start(connect::Start::default());
        let edit = || Command::SetQueue {
            upcoming: Vec::new(),
        };
        let heeds = |rig: &mut Rig, command: Command, from: Service| {
            let mut heard = None;
            rig.deck.act(|playback, cx| {
                heard = Some(playback.heeds(&command, &from, cx));
            });
            heard.unwrap()
        };
        for command in [start(), Command::Next, Command::SelectQueue("x".into())] {
            assert!(!heeds(&mut rig, command, Service::Main));
            assert_eq!(rig.deck.calls(), ["stop"]);
        }
        assert!(!heeds(&mut rig, edit(), Service::Main));
        assert!(heeds(&mut rig, Command::Repeat(Repeat::All), Service::Main));
        assert!(heeds(&mut rig, Command::Pause, Service::Main));
        assert!(rig.deck.calls().is_empty());
        assert_eq!(rig.shows().1, PlaybackState::Playing);

        rig.wait(COMMAND_GRACE);
        assert!(!heeds(&mut rig, edit(), Service::Main));
        assert!(!heeds(&mut rig, start(), Service::Side(SLOT.into())));
        assert!(rig.deck.calls().is_empty());
        assert!(heeds(&mut rig, start(), Service::Main));
        assert_eq!(rig.deck.calls(), ["side pause"]);
        assert_eq!(rig.shows().1, PlaybackState::Paused);
    }

    #[gpui::test]
    fn a_song_waits_for_its_service_where_it_was_asked_to_start(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&["a", S1, "b"], SideStatus::Asleep, cx);
        assert_eq!(rig.wakes(), 0);
        rig.deck.plays(0);
        rig.deck.hear(ended);
        rig.wait(Duration::from_secs(3));
        assert_eq!(rig.wakes(), 1);
        assert_eq!(rig.shows(), (S1.to_owned(), PlaybackState::Loading, 0));
        rig.deck
            .act(|playback, cx| playback.seek(Duration::from_secs(30), cx));
        rig.deck.calls();
        rig.seat(SideStatus::Live);
        rig.wait(SECOND);
        assert_eq!(rig.loads(), ["side load 1 30"]);
        assert_eq!(rig.wakes(), 1);
    }

    #[gpui::test]
    fn only_a_press_tries_a_failed_service_again_at_once(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&["a", S1, S2, "b"], SideStatus::Failed, cx);
        let wakes = rig.wakes();
        rig.deck.plays(0);
        rig.deck.hear(ended);
        rig.wait(SECOND);
        assert_eq!((rig.now(), rig.wakes()), (Some("b".into()), wakes));
        rig.deck.act(|playback, cx| {
            let first = playback.queue_uid(QueuePosition::Upcoming(0), cx).unwrap();
            playback.play_queue(&first, cx);
        });
        rig.wait(SECOND);
        assert_eq!((rig.now(), rig.wakes()), (Some(S1.into()), wakes + 1));
        rig.seat(SideStatus::Live);
        rig.wait(SECOND);
        assert!(rig.loads().contains(&"side load 1 0".to_owned()));
    }

    #[gpui::test]
    fn a_service_that_wakes_too_late_starts_nothing(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&["a", S1, "b"], SideStatus::Asleep, cx);
        rig.deck.act(|playback, cx| playback.next(cx));
        rig.wait(SECOND);
        rig.deck.act(|playback, cx| playback.next(cx));
        rig.wait(SECOND);
        assert_eq!(rig.now(), Some("b".into()));
        rig.deck.calls();
        rig.seat(SideStatus::Live);
        rig.wait(Duration::from_secs(30));
        assert!(rig.deck.calls().is_empty());
        assert_eq!(rig.now(), Some("b".into()));
    }

    #[gpui::test]
    fn a_service_that_is_not_allowed_is_never_waited_for(cx: &mut TestAppContext) {
        let queue = ["a", "side:tidal:1", "side:tidal:2", "b"];
        let mut rig = Rig::new(&queue, SideStatus::Live, cx);
        rig.deck.plays(0);
        rig.deck.calls();
        rig.deck.hear(ended);
        rig.wait(Duration::from_millis(100));
        assert_eq!(rig.now(), Some("b".into()));
        assert_eq!(rig.loads(), ["load b 0"]);
    }

    #[gpui::test]
    fn a_pause_while_a_service_wakes_holds_the_song(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&[S1, "b"], SideStatus::Asleep, cx);
        rig.deck.act(|playback, cx| playback.pause(cx));
        assert_eq!(rig.shows(), (S1.to_owned(), PlaybackState::Paused, 0));
        rig.wait(Duration::from_secs(30));
        assert_eq!(rig.shows(), (S1.to_owned(), PlaybackState::Paused, 0));
        rig.deck.calls();
        rig.seat(SideStatus::Live);
        rig.wait(SECOND);
        assert_eq!(rig.loads(), ["side hold 1 0"]);
        rig.deck.act(|playback, cx| playback.resume(cx));
        assert!(rig.deck.calls().contains(&"side play".to_owned()));
    }

    #[gpui::test]
    fn a_service_that_never_answers_is_passed_over(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&["a", S1, S2, "b", S2, "c"], SideStatus::Asleep, cx);
        rig.deck.plays(0);
        rig.deck.calls();
        rig.deck.hear(ended);
        rig.wait(WAKE_PATIENCE - SECOND);
        assert_eq!(rig.now(), Some(S1.into()));
        rig.wait(Duration::from_secs(2));
        assert_eq!(rig.loads(), ["load b 0"]);
        rig.deck.plays(0);
        rig.deck.hear(ended);
        rig.wait(SECOND);
        assert_eq!(rig.loads(), ["load c 0"]);
        assert_eq!(rig.wakes(), 1);
    }

    #[gpui::test]
    fn a_slow_service_is_asked_again_before_the_queue_ends(cx: &mut TestAppContext) {
        let refused: fn(Option<TrackId>) -> BackendEvent = |_| BackendEvent::Gated;
        for leaves in [ended, refused] {
            let mut rig = Rig::new(&["a", S1, T1], SideStatus::Asleep, cx);
            rig.seat_other(SideStatus::Live);
            rig.deck.plays(0);
            rig.deck.calls();
            rig.deck.hear(ended);
            rig.wait(WAKE_PATIENCE + SECOND);
            assert_eq!(rig.loads(), ["tube load 1 0"]);
            rig.side_plays(0);
            rig.says(leaves);
            rig.wait(SECOND);
            assert_eq!(rig.now(), Some(S1.into()));
            assert_eq!(rig.deck.state().0, PlaybackState::Loading);
            assert_eq!(rig.wakes(), 1);
        }
    }

    #[gpui::test]
    fn a_slow_service_holds_up_no_repeated_queue(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&["a", S1], SideStatus::Asleep, cx);
        rig.deck
            .act(|playback, cx| playback.set_repeat(Repeat::All, cx));
        rig.deck.plays(0);
        rig.deck.calls();
        rig.deck.hear(ended);
        rig.wait(WAKE_PATIENCE + SECOND);
        assert_eq!(rig.loads(), ["load a 0"]);
        rig.deck.plays(0);
        rig.deck.hear(ended);
        rig.wait(SECOND);
        assert_eq!(rig.loads(), ["load a 0"]);
    }

    #[gpui::test]
    fn a_failed_service_ends_the_queue_only_when_nothing_else_is_left(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&["a", S1, S2], SideStatus::Failed, cx);
        rig.deck.plays(0);
        rig.deck.calls();
        rig.deck.hear(ended);
        rig.wait(Duration::from_secs(3));
        assert!(rig.loads().is_empty());
        assert_eq!(rig.now(), None);
        rig.deck.act(|playback, cx| {
            assert!(playback.can_restart_queue(cx));
            playback.resume(cx);
        });
        rig.wait(SECOND);
        assert_eq!(rig.loads(), ["load a 0"]);

        rig.deck.plays(0);
        rig.deck
            .act(|playback, cx| playback.set_repeat(Repeat::All, cx));
        rig.deck.calls();
        rig.deck.hear(ended);
        rig.wait(SECOND);
        assert_eq!(rig.loads(), ["load a 0"]);
        assert_eq!(rig.queue(), ["a", S1, S2]);
    }

    #[gpui::test]
    fn a_repeated_song_whose_service_failed_is_left(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&["a", S1, "b"], SideStatus::Live, cx);
        rig.deck
            .act(|playback, cx| playback.set_repeat(Repeat::One, cx));
        rig.deck.act(|playback, cx| playback.next(cx));
        rig.wait(Duration::from_secs(2));
        rig.side_plays(0);
        rig.deck.calls();
        rig.says(ended);
        rig.wait(SECOND);
        assert_eq!(rig.loads(), ["side load 1 0"]);
        rig.says(broken);
        rig.wait(Duration::from_secs(2));
        assert_eq!(rig.loads(), ["load b 0"]);
    }

    #[gpui::test]
    fn only_songs_that_all_fail_end_the_queue(cx: &mut TestAppContext) {
        let queue = [S1, S2, S1, S2, "a", "b", "c", "d"];
        let mut rig = Rig::new(&queue, SideStatus::Live, cx);
        rig.deck.calls();
        for _ in 0..3 {
            rig.says(broken);
            rig.wait(Duration::from_secs(2));
        }
        assert_eq!(rig.loads(), ["side load 2 0", "side load 1 0", "load a 0"]);
        for _ in 0..3 {
            assert_ne!(rig.shows().1, PlaybackState::Paused);
            match rig.now().is_some_and(|id| id.side().is_some()) {
                true => rig.says(broken),
                false => rig.deck.hear(broken),
            }
            rig.wait(Duration::from_secs(2));
        }
        assert_eq!(rig.loads(), ["side load 2 0", "load b 0"]);
        assert_eq!(rig.shows().1, PlaybackState::Paused);

        let mut rig = Rig::new(&["a", S1], SideStatus::Live, cx);
        rig.deck
            .act(|playback, cx| playback.set_repeat(Repeat::All, cx));
        rig.deck.calls();
        for _ in 0..12 {
            match rig.now().is_some_and(|id| id.side().is_some()) {
                true => rig.says(broken),
                false => rig.deck.hear(broken),
            }
            rig.wait(Duration::from_secs(2));
            if rig.now().is_none() || rig.shows().1 == PlaybackState::Paused {
                break;
            }
        }
        assert_ne!(rig.shows().1, PlaybackState::Loading);
        assert_eq!(rig.loads().len(), 8);
    }

    #[gpui::test]
    fn a_refusal_of_the_main_service_leaves_the_other_playing(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&["a", "b", S1, "c", S2, "d"], SideStatus::Live, cx);
        rig.deck.calls();
        rig.main_says(BackendEvent::Gated);
        rig.wait(SECOND);
        assert_eq!(rig.loads(), ["side load 1 0"]);
        rig.side_plays(0);
        rig.says(ended);
        rig.wait(SECOND);
        assert_eq!(rig.loads(), ["side load 2 0"]);
        rig.side_plays(0);
        rig.says(ended);
        rig.wait(SECOND);
        assert!(rig.loads().is_empty());
        assert_eq!(rig.now(), None);
        rig.deck.act(|playback, _| {
            assert!(playback.refused == Some(Refusal::SignIn));
            assert!(matches!(playback.state, PlaybackState::Failed(_)));
        });
    }

    #[gpui::test]
    fn the_engine_is_told_where_another_service_takes_over(cx: &mut TestAppContext) {
        for (songs, repeat, cut) in [
            (&["a", S1, "b"][..], Repeat::Off, true),
            (&["a", "b", S1], Repeat::Off, true),
            (&["a", "local:/b.mp3", S1], Repeat::Off, false),
            (&["a", "b"], Repeat::All, false),
        ] {
            let mut rig = Rig::new(songs, SideStatus::Live, cx);
            rig.deck.act(|playback, cx| playback.set_repeat(repeat, cx));
            rig.deck.act(|playback, cx| {
                assert_eq!(playback.window(cx).cut, cut, "{songs:?}");
            });
        }

        let mut rig = Rig::new(&["a", S1, "b"], SideStatus::Live, cx);
        rig.deck.act(|playback, cx| {
            let last = playback.queue_uid(QueuePosition::Upcoming(1), cx).unwrap();
            playback.play_queue(&last, cx);
        });
        for (repeat, cut) in [(Repeat::Off, false), (Repeat::All, true)] {
            rig.deck.act(|playback, cx| playback.set_repeat(repeat, cx));
            rig.deck
                .act(|playback, cx| assert_eq!(playback.window(cx).cut, cut));
        }
    }

    #[gpui::test]
    fn a_main_service_refused_behind_a_side_song_says_so_once(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&[S1, "b", S2, "c"], SideStatus::Live, cx);
        rig.side_plays(0);
        rig.deck.calls();
        rig.main_says(BackendEvent::Refused);
        assert_eq!(rig.toasts(), ["toast-keys-error"]);
        assert_eq!(rig.shows(), (S1.to_owned(), PlaybackState::Playing, 0));
        assert!(rig.deck.calls().is_empty());
        rig.deck.cx.update(Toasts::clear);
        rig.says(ended);
        rig.wait(SECOND);
        assert_eq!(rig.loads(), ["side load 2 0"]);
        assert!(rig.toasts().is_empty());
        rig.side_plays(0);
        rig.says(ended);
        rig.wait(SECOND);
        assert_eq!(rig.toasts(), ["toast-keys-error"]);
        assert!(matches!(rig.shows().1, PlaybackState::Failed(_)));
    }

    #[gpui::test]
    fn a_side_song_leaves_the_last_suggestions_in_the_queue(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&["a", S1], SideStatus::Live, cx);
        let queue = rig.deck.queue();
        let suggested = ["x", "y"].map(song).to_vec();
        rig.deck.act(|playback, _| playback.radio = false);
        queue.update(rig.deck.cx, |queue, cx| {
            queue.suggest(suggested, Origin::radio(&"a".into()), cx)
        });
        rig.deck.act(|playback, cx| playback.next(cx));
        rig.wait(Duration::from_secs(2));
        rig.side_plays(0);
        rig.deck.act(|playback, _| playback.radio = true);
        queue.update(rig.deck.cx, |_, cx| cx.notify());
        rig.deck.cx.run_until_parked();
        assert_eq!(ahead(&mut rig), ["x", "y"]);
        rig.says(ended);
        rig.wait(SECOND);
        assert_eq!(rig.now(), Some("x".into()));
    }

    #[gpui::test]
    fn a_side_that_refuses_is_passed_over_until_it_is_chosen(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&[S1, "a", S2, "b"], SideStatus::Live, cx);
        rig.says(|_| BackendEvent::Gated);
        rig.wait(SECOND);
        assert_eq!(rig.now(), Some("a".into()));
        assert_eq!(rig.toasts(), ["toast-sign-in-to-play"]);
        rig.deck
            .act(|playback, _| assert!(playback.refused.is_none()));
        rig.deck.plays(0);
        rig.deck.calls();
        rig.deck.hear(ended);
        rig.wait(SECOND);
        assert_eq!(rig.loads(), ["load b 0"]);
        rig.deck.act(|playback, cx| playback.play(&song(S2), cx));
        rig.wait(Duration::from_secs(2));
        assert_eq!(rig.loads(), ["side load 2 0"]);
    }

    #[gpui::test]
    fn a_blocked_or_throttled_service_hands_on_to_the_other(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&[S1, S2, "a", "b", S1], SideStatus::Live, cx);
        rig.deck.calls();
        rig.says(|_| BackendEvent::Blocked);
        rig.wait(SECOND);
        assert_eq!(rig.loads(), ["load a 0"]);
        for _ in 0..=super::super::THROTTLE_LIMIT {
            rig.deck.hear(|id| BackendEvent::Throttled { id });
        }
        rig.deck.act(|playback, _| playback.blocked_until = None);
        rig.wait(SECOND);
        assert_eq!(rig.now(), Some(S2.into()));
        assert_eq!(rig.queue(), [S1, "a", S2, "b", S1]);
    }

    const T1: &str = "side:youtube:1";
    const T2: &str = "side:youtube:2";

    #[gpui::test]
    fn a_queue_goes_through_three_services_and_back(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&["a", S1, T1, S2, "b"], SideStatus::Live, cx);
        rig.deck.plays(0);
        rig.deck.calls();
        rig.deck.hear(ended);
        rig.wait(SECOND);
        assert_eq!(rig.loads(), ["side load 1 0"]);
        rig.side_plays(0);
        rig.says(ended);
        rig.wait(SECOND);
        let calls = rig.deck.calls();
        let quiet = calls.iter().position(|call| call == "side pause");
        let loud = calls.iter().position(|call| call == "tube load 1 0");
        assert!(quiet.is_some() && quiet < loud, "{calls:?}");
        rig.side_plays(0);
        assert_eq!(rig.shows(), (T1.to_owned(), PlaybackState::Playing, 0));

        rig.deck
            .act(|playback, cx| playback.seek(Duration::from_secs(9), cx));
        rig.says(|id| BackendEvent::Seeked {
            id,
            at: Duration::from_secs(9),
        });
        rig.deck.act(|playback, cx| playback.pause(cx));
        assert_eq!(rig.deck.calls(), ["tube seek 9", "tube pause"]);
        rig.deck.act(|playback, cx| playback.resume(cx));
        rig.side_plays(9);
        rig.says(ended);
        rig.wait(SECOND);
        assert_eq!(rig.loads(), ["side load 2 0"]);
        rig.side_plays(0);
        rig.says(ended);
        rig.wait(SECOND);
        assert_eq!(rig.loads(), ["load b 0"]);
        assert_eq!(rig.now(), Some("b".into()));
    }

    #[gpui::test]
    fn two_services_that_fail_still_leave_the_third(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&[T1, S1, T2, "a", S2], SideStatus::Live, cx);
        rig.deck.calls();
        rig.says(|_| BackendEvent::Blocked);
        rig.wait(SECOND);
        assert_eq!(rig.loads(), ["side load 1 0"]);
        for _ in 0..=super::super::THROTTLE_LIMIT {
            rig.says(|id| BackendEvent::Throttled { id });
        }
        rig.deck.act(|playback, _| playback.blocked_until = None);
        rig.wait(SECOND);
        assert_eq!(rig.now(), Some(T2.into()));
        rig.says(|_| BackendEvent::Blocked);
        rig.wait(SECOND);
        assert_eq!(rig.now(), Some("a".into()));
        assert_ne!(rig.shows().1, PlaybackState::Paused);
    }

    #[gpui::test]
    fn a_main_song_found_after_two_services_that_fail_plays_though_it_was_just_paused(
        cx: &mut TestAppContext,
    ) {
        let mut rig = Rig::new(&["a"], SideStatus::Failed, cx);
        rig.seat_other(SideStatus::Live);
        rig.deck.plays(20);
        let songs = [T1, S1, "a"].map(song).to_vec();
        rig.deck
            .act(|playback, cx| playback.start(songs, 0, None, cx));
        rig.wait(SECOND);
        rig.deck.calls();
        rig.deck.act(|playback, cx| {
            let tube = Service::Side(OTHER.into());
            playback.on_backend_event(BackendEvent::Gated, &tube, cx);
            let paused = BackendEvent::Paused {
                id: Some("a".into()),
                at: Duration::from_secs(20),
            };
            playback.on_backend_event(paused, &Service::Main, cx);
        });
        rig.wait(SECOND);
        assert_eq!(rig.now(), Some("a".into()));
        assert_eq!(rig.loads(), ["load a 0"]);
        rig.deck.plays(0);
        assert_eq!(rig.shows().1, PlaybackState::Playing);
    }

    #[gpui::test]
    fn barring_one_service_leaves_the_other_playing(cx: &mut TestAppContext) {
        let queue = [T1, S1, T2, "a", S2];
        let mut rig = Rig::new(&queue, SideStatus::Live, cx);
        rig.says(|_| BackendEvent::Gated);
        rig.wait(SECOND);
        rig.side_plays(0);
        rig.deck.calls();
        rig.says(ended);
        rig.wait(SECOND);
        assert_eq!(rig.loads(), ["load a 0"]);
        rig.deck.plays(0);
        rig.deck.hear(ended);
        rig.wait(Duration::from_secs(2));
        assert_eq!(rig.loads(), ["side load 2 0"]);
        assert_eq!(rig.queue(), [S1, "a", S2, T1, T2]);
    }

    #[gpui::test]
    fn a_service_blocked_twice_in_a_row_rests_for_a_while(cx: &mut TestAppContext) {
        let queue = ["a", T1, "b", T2, "c", T1, "d", T2, "e"];
        let mut rig = Rig::new(&queue, SideStatus::Live, cx);
        let over = |rig: &mut Rig| {
            rig.deck.plays(0);
            rig.deck.hear(ended);
            rig.wait(Duration::from_secs(2));
        };
        for left in ["b", "c"] {
            over(&mut rig);
            assert!(rig.now().is_some_and(|id| id.side().is_some()));
            rig.says(|_| BackendEvent::Blocked);
            rig.wait(SECOND);
            assert_eq!(rig.now(), Some(left.into()));
        }
        let (session, _) = rig.deck.owners();
        session.update(rig.deck.cx, |_, cx| cx.notify());
        over(&mut rig);
        assert_eq!(rig.now(), Some("d".into()));
        rig.wait(BARRED);
        over(&mut rig);
        assert_eq!(rig.now(), Some(T1.into()));
    }

    #[gpui::test]
    fn a_service_that_played_in_between_is_not_put_to_rest(cx: &mut TestAppContext) {
        let queue = ["a", T1, "b", T2, T1, "c", T2];
        let mut rig = Rig::new(&queue, SideStatus::Live, cx);
        rig.deck.plays(0);
        rig.deck.hear(ended);
        rig.wait(Duration::from_secs(2));
        rig.says(|_| BackendEvent::Blocked);
        rig.wait(SECOND);
        rig.deck.plays(0);
        rig.deck.hear(ended);
        rig.wait(Duration::from_secs(2));
        rig.side_plays(0);
        rig.says(ended);
        rig.wait(SECOND);
        rig.says(|_| BackendEvent::Blocked);
        rig.wait(SECOND);
        assert_eq!(rig.now(), Some("c".into()));
        rig.deck.plays(0);
        rig.deck.hear(ended);
        rig.wait(Duration::from_secs(2));
        assert_eq!(rig.now(), Some(T2.into()));
    }

    #[gpui::test]
    fn a_blocked_song_with_nothing_after_it_can_be_tried_again(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&[T1], SideStatus::Live, cx);
        rig.deck.calls();
        for _ in 0..3 {
            rig.says(|_| BackendEvent::Blocked);
            rig.wait(SECOND);
            assert_eq!(rig.shows(), (T1.to_owned(), PlaybackState::Paused, 0));
            rig.deck.act(|playback, cx| playback.resume(cx));
            rig.wait(SECOND);
            assert_eq!(rig.now(), Some(T1.into()));
            assert!(!rig.deck.calls().is_empty());
        }
    }

    #[gpui::test]
    fn an_engine_that_takes_no_song_hands_on_to_the_other(cx: &mut TestAppContext) {
        let dead = "side:soundcloud:dead";
        let mut rig = Rig::new(&["a", dead, S1, "dead", "b", S2], SideStatus::Live, cx);
        rig.deck.plays(0);
        rig.deck.hear(ended);
        rig.wait(SECOND);
        assert!(matches!(rig.shows().1, PlaybackState::Loading));
        assert_eq!(rig.now(), Some(S1.into()));
        assert_eq!(rig.queue(), ["a", dead, "dead", S1, "b", S2]);
    }

    fn ahead(rig: &mut Rig) -> Vec<String> {
        let queue = rig.deck.queue();
        rig.deck.cx.read_entity(&queue, |queue, _| {
            let names = queue.upcoming().map(|track| track.name.clone());
            names.collect()
        })
    }

    #[gpui::test]
    fn songs_of_a_service_that_fails_for_a_while_stay_ahead(cx: &mut TestAppContext) {
        let s3 = "side:soundcloud:3";
        let mut rig = Rig::new(&["a", S1, S2, s3, "b", "c", "d"], SideStatus::Failed, cx);
        rig.deck.plays(0);
        rig.deck.hear(ended);
        rig.wait(SECOND);
        assert_eq!(rig.now(), Some("b".into()));
        assert_eq!(ahead(&mut rig), [S1, S2, s3, "c", "d"]);
        rig.deck.plays(0);
        rig.wait(BARRED + SECOND);
        rig.deck.hear(ended);
        rig.wait(SECOND);
        assert_eq!(rig.now(), Some("c".into()));
        assert_eq!(ahead(&mut rig), [S1, S2, s3, "d"]);
        rig.deck.plays(0);
        rig.seat(SideStatus::Live);
        rig.deck.hear(ended);
        rig.wait(SECOND);
        assert_eq!(rig.now(), Some(S1.into()));
        assert_eq!(ahead(&mut rig), [S2, s3, "d"]);
    }

    #[gpui::test]
    fn songs_that_can_play_are_not_lost_with_the_ones_that_failed(cx: &mut TestAppContext) {
        let ids: Vec<String> = (1..8).map(|id| format!("side:soundcloud:{id}")).collect();
        let songs: Vec<&str> = ids.iter().map(String::as_str).chain(["a", "b"]).collect();
        let mut rig = Rig::new(&songs, SideStatus::Live, cx);
        for _ in 0..3 {
            rig.says(broken);
            rig.wait(Duration::from_secs(2));
        }
        assert_eq!(rig.now(), Some("a".into()));
        assert_eq!(ahead(&mut rig), [&songs[3..7], &["b"]].concat());
    }

    #[gpui::test]
    fn a_refused_main_service_is_passed_over_on_every_round(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&["a", S1, "b", "c"], SideStatus::Live, cx);
        rig.deck
            .act(|playback, cx| playback.set_repeat(Repeat::All, cx));
        rig.main_says(BackendEvent::Gated);
        rig.wait(SECOND);
        rig.side_plays(0);
        rig.deck.calls();
        rig.deck.cx.update(Toasts::clear);
        for _ in 0..2 {
            rig.says(ended);
            rig.wait(SECOND);
            assert_eq!(rig.loads(), ["side load 1 0"]);
            rig.side_plays(0);
        }
        assert!(rig.toasts().is_empty());
        assert_eq!(rig.queue().len(), 4);
    }

    #[gpui::test]
    fn a_refused_song_picked_over_a_side_song_leaves_silence(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&["a", S1], SideStatus::Live, cx);
        rig.main_says(BackendEvent::Gated);
        rig.wait(SECOND);
        rig.side_plays(0);
        rig.deck.calls();
        rig.deck.act(|playback, cx| playback.play(&song("b"), cx));
        rig.wait(Duration::from_secs(3));
        assert_eq!(rig.deck.calls(), ["side pause"]);
        assert_eq!(rig.now(), None);
    }

    #[gpui::test]
    fn a_reconnect_of_the_main_service_leaves_a_side_song_alone(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&[S1, "b"], SideStatus::Live, cx);
        rig.side_plays(5);
        rig.deck.calls();
        let (session, _) = rig.deck.owners();
        for event in [
            crate::SessionEvent::Reconnected,
            crate::SessionEvent::SignedIn,
        ] {
            session.update(rig.deck.cx, |_, cx| cx.emit(event));
            rig.wait(SECOND);
            assert_eq!(rig.deck.calls(), ["start"]);
            assert_eq!(rig.shows().0, S1);
            assert_eq!(rig.shows().1, PlaybackState::Playing);
        }
        rig.says(ended);
        rig.wait(SECOND);
        assert_eq!(rig.loads(), ["load b 0"]);

        session.update(rig.deck.cx, |_, cx| cx.emit(crate::SessionEvent::SignedOut));
        rig.wait(SECOND);
        assert_eq!(rig.now(), None);
    }

    #[gpui::test]
    fn a_stale_side_is_woken_once_for_a_song(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&[S1, "b"], SideStatus::Live, cx);
        rig.side_plays(40);
        rig.deck.calls();
        let (session, _) = rig.deck.owners();
        let stale = |rig: &mut Rig| {
            session.update(rig.deck.cx, |session, cx| {
                session.seat_side(Arc::new(Cloud), SideStatus::Waking, None, cx)
            });
            rig.deck.cx.run_until_parked();
        };
        stale(&mut rig);
        rig.says(broken);
        assert_eq!(rig.shows(), (S1.to_owned(), PlaybackState::Loading, 40));
        rig.deck
            .act(|playback, _| assert!(playback.sides.player(SLOT).is_none()));
        rig.seat(SideStatus::Live);
        rig.wait(SECOND);
        assert_eq!(rig.loads(), ["side load 1 40"]);
        stale(&mut rig);
        rig.says(broken);
        rig.wait(Duration::from_secs(2));
        assert_eq!(rig.loads(), ["load b 0"]);
    }

    #[gpui::test]
    fn every_engine_hears_the_volume_and_a_new_output(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&["a", S1, "b"], SideStatus::Live, cx);
        rig.deck.plays(0);
        rig.deck.act(|playback, cx| playback.set_volume(0.5, cx));
        rig.deck.act(|playback, cx| playback.next(cx));
        rig.wait(Duration::from_secs(2));
        assert_eq!(*rig.gains.lock().unwrap(), [0.125]);
        rig.side_plays(0);
        rig.deck.act(|playback, cx| playback.set_muted(true, cx));
        assert_eq!(rig.gains.lock().unwrap().last(), Some(&0.));
        assert_eq!(rig.deck.heard(), 0.);

        rig.deck.calls();
        rig.says(|id| BackendEvent::OutputChanged {
            heard: Some((id.unwrap(), Duration::from_secs(12))),
        });
        rig.wait(SECOND);
        let calls = rig.deck.calls();
        assert!(!calls.contains(&"start".to_owned()), "{calls:?}");
        assert!(calls.contains(&"side start".to_owned()));
        assert!(calls.contains(&"side load 1 12".to_owned()));

        rig.side_plays(12);
        rig.deck.act(|playback, cx| playback.restart_outputs(cx));
        rig.wait(SECOND);
        let calls = rig.deck.calls();
        for call in ["start", "side start", "side load 1 12"] {
            assert!(calls.contains(&call.to_owned()), "{calls:?}");
        }
    }

    #[gpui::test]
    fn nothing_is_blended_or_lined_up_across_services(cx: &mut TestAppContext) {
        let mut rig = Rig::over(false, &["a", S1, S2, "b"], SideStatus::Asleep, cx);
        rig.deck.act(|playback, cx| {
            playback.set_transition(TransitionKind::Crossfade, cx);
        });
        rig.deck.plays(0);
        rig.deck.calls();
        rig.deck.reaches(175);
        assert_eq!(rig.wakes(), 1);
        rig.seat(SideStatus::Live);
        rig.deck.reaches(176);
        rig.deck.reaches(177);
        let calls = rig.deck.calls();
        assert_eq!(calls, ["side start"]);

        rig.deck.hear(ended);
        rig.wait(SECOND);
        rig.side_plays(0);
        rig.deck.calls();
        rig.says(|id| BackendEvent::Position {
            id,
            at: Duration::from_secs(175),
        });
        assert_eq!(rig.deck.calls(), ["side blend true", "side line up 2"]);
        rig.says(ended);
        rig.wait(SECOND);
        rig.side_plays(0);
        rig.deck.calls();
        rig.says(|id| BackendEvent::Position {
            id,
            at: Duration::from_secs(175),
        });
        assert!(rig.deck.calls().is_empty());
        rig.deck.act(|playback, _| {
            assert_ne!(playback.tuning().transition, Transition::Off);
        });
    }

    #[gpui::test]
    fn stopping_after_a_song_holds_the_next_services_song(cx: &mut TestAppContext) {
        for status in [SideStatus::Live, SideStatus::Asleep] {
            let mut rig = Rig::new(&["a", S1], status, cx);
            rig.deck.plays(0);
            rig.deck
                .act(|playback, cx| playback.set_sleep(Some(Sleep::EndOfTrack), cx));
            rig.deck.calls();
            rig.deck.hear(ended);
            rig.wait(SECOND);
            rig.seat(SideStatus::Live);
            assert_eq!(rig.shows(), (S1.to_owned(), PlaybackState::Paused, 0));
            let calls = rig.deck.calls();
            assert!(calls.contains(&"give way".to_owned()), "{calls:?}");
            assert!(calls.contains(&"side hold 1 0".to_owned()), "{calls:?}");
            assert!(!calls.iter().any(|call| call.contains("load ")));
        }
    }

    #[gpui::test]
    fn a_stuck_song_of_the_main_service_gives_way_in_the_end(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&["a", "b", "c", "d", S1], SideStatus::Live, cx);
        rig.deck.plays(0);
        for _ in 0..12 {
            if rig.now().is_some_and(|id| id.side().is_some()) {
                break;
            }
            rig.deck.hear(|id| BackendEvent::Stalled { id, at: SECOND });
            rig.wait(Duration::from_secs(31));
        }
        assert_eq!(rig.now(), Some(S1.into()));
        rig.side_plays(0);
        rig.deck.calls();
        rig.wait(Duration::from_secs(120));
        assert!(rig.deck.calls().is_empty());
    }

    #[gpui::test]
    fn turning_the_switch_off_takes_the_side_songs_out(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&["a", S1, "b", S2], SideStatus::Live, cx);
        rig.deck.act(|playback, cx| playback.next(cx));
        rig.wait(Duration::from_secs(2));
        rig.side_plays(0);
        rig.deck.calls();
        let (_, settings) = rig.deck.owners();
        settings.update(rig.deck.cx, |settings, cx| {
            settings.set_all_services(false, cx);
            cx.notify();
        });
        rig.wait(SECOND);
        let calls = rig.deck.calls();
        assert!(calls.contains(&"side stop".to_owned()), "{calls:?}");
        assert!(calls.contains(&"load b 0".to_owned()), "{calls:?}");
        assert_eq!(rig.queue(), ["a", "b"]);
        assert_eq!(rig.toasts(), ["toast-queue-removed-tracks"]);
        rig.deck.act(|playback, _| assert!(playback.sides.unused()));
    }

    #[gpui::test]
    fn a_released_service_stops_and_the_queue_goes_on(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&[S1, "b", S2], SideStatus::Live, cx);
        rig.side_plays(0);
        rig.deck.calls();
        rig.release();
        rig.wait(SECOND);
        let calls = rig.deck.calls();
        assert!(calls.contains(&"side stop".to_owned()), "{calls:?}");
        assert!(calls.contains(&"load b 0".to_owned()), "{calls:?}");
        rig.seat(SideStatus::Live);
        rig.wait(BARRED + SECOND);
        rig.deck.act(|playback, cx| playback.next(cx));
        rig.wait(Duration::from_secs(2));
        rig.side_plays(7);
        rig.deck.act(|playback, cx| playback.pause(cx));
        rig.release();
        assert_eq!(rig.shows(), (S2.to_owned(), PlaybackState::Paused, 7));
        rig.seat(SideStatus::Live);
        rig.deck.calls();
        rig.deck.act(|playback, cx| playback.resume(cx));
        rig.wait(SECOND);
        assert!(!rig.deck.calls().is_empty());
        assert_eq!(rig.now(), Some(S2.into()));
    }

    #[gpui::test]
    fn going_back_passes_over_a_service_that_cannot_play(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&["a", S1, "b"], SideStatus::Failed, cx);
        rig.deck.plays(0);
        rig.deck.hear(ended);
        rig.wait(SECOND);
        assert_eq!(rig.now(), Some("b".into()));
        rig.deck.act(|playback, cx| playback.previous(cx));
        rig.wait(SECOND);
        assert_eq!(rig.now(), Some("a".into()));
    }

    fn launches(rig: &mut Rig, allowed: bool) {
        launches_at(rig, allowed, 0.);
    }

    fn launches_at(rig: &mut Rig, allowed: bool, position: f32) {
        let (session, settings) = rig.deck.owners();
        let kept = rig
            .deck
            .cx
            .read_entity(&settings, |settings, _| settings.resume().cloned());
        assert!(kept.is_some());
        rig.deck.act(|playback, cx| playback.teardown(cx));
        let queue = rig.deck.queue();
        queue.update(rig.deck.cx, |queue, cx| {
            queue.remove_tracks(&["a", S1, "b"].map(TrackId::from), cx)
        });
        settings.update(rig.deck.cx, |settings, cx| {
            settings.set_all_services(allowed, cx);
            settings.set_resume(kept, cx);
            settings.set_resume_position(position, cx);
        });
        rig.deck.cx.run_until_parked();
        rig.deck.calls();
        session.update(rig.deck.cx, |_, cx| cx.emit(crate::SessionEvent::SignedIn));
        rig.wait(SECOND);
    }

    fn kept(rig: &mut Rig) -> Option<crate::queue::Resume> {
        let (_, settings) = rig.deck.owners();
        rig.deck
            .cx
            .read_entity(&settings, |settings, _| settings.resume().cloned())
    }

    fn keeps(rig: &mut Rig, songs: &[&str], playing: usize) {
        let (session, _) = rig.deck.owners();
        session.update(rig.deck.cx, |session, _| {
            session.use_provider(Arc::new(Cloud));
        });
        let songs = songs.iter().map(|id| song(id)).collect();
        rig.deck.act(|playback, cx| {
            playback
                .queue
                .update(cx, |queue, cx| queue.start(songs, playing, None, cx));
        });
    }

    #[gpui::test]
    fn a_kept_queue_comes_back_without_its_side_songs_with_the_switch_off(cx: &mut TestAppContext) {
        for (allowed, playing, expected) in [
            (true, 1, "side hold 1 0"),
            (true, 0, "hold a 0"),
            (false, 1, "hold b 0"),
        ] {
            let mut rig = Rig::new(&["a", S1, "b"], SideStatus::Asleep, cx);
            let (session, settings) = rig.deck.owners();
            session.update(rig.deck.cx, |session, _| {
                session.use_provider(Arc::new(Cloud));
            });
            rig.deck.act(|playback, cx| {
                playback.queue.update(cx, |queue, cx| {
                    let songs = ["a", S1, "b"].map(song).to_vec();
                    queue.start(songs, playing, None, cx)
                });
            });
            let scope = rig.deck.cx.read_entity(&settings, |settings, _| {
                settings.resume().map(|resume| resume.provider.clone())
            });
            assert_eq!(scope.as_deref(), Some("soundcloud+sides"));

            let wakes = rig.wakes();
            launches(&mut rig, allowed);
            if !allowed {
                assert_eq!(rig.queue(), ["a", "b"]);
                assert_eq!((rig.now(), rig.wakes()), (Some("b".into()), wakes));
                assert_eq!(rig.loads(), [expected]);
                continue;
            }
            assert_eq!(rig.queue(), ["a", S1, "b"]);
            assert_eq!(rig.wakes(), 1);
            assert_eq!(rig.shows().1, PlaybackState::Paused);
            rig.seat(SideStatus::Live);
            rig.wait(SECOND);
            assert_eq!(rig.loads(), [expected]);
        }
    }

    #[gpui::test]
    fn a_queue_kept_without_its_side_songs_goes_on_where_it_can(cx: &mut TestAppContext) {
        for (songs, playing, at) in [
            (vec!["a", S1, "b"], 1, Some(("b", 0))),
            (vec!["a", S1, "b"], 0, Some(("a", 40))),
            (vec![S1, S2], 0, None),
        ] {
            let mut rig = Rig::new(&["a", S1], SideStatus::Asleep, cx);
            keeps(&mut rig, &songs, playing);
            rig.deck.calls();
            launches_at(&mut rig, false, 40.);
            assert_eq!(rig.wakes(), 0);
            let calls = rig.deck.calls();
            assert!(
                !calls.iter().any(|call| call.contains("load ")),
                "{calls:?}"
            );
            let saved = kept(&mut rig);
            match at {
                Some((id, at)) => {
                    assert_eq!(rig.shows(), (id.to_owned(), PlaybackState::Paused, at));
                    assert_eq!(rig.queue(), ["a", "b"]);
                    let saved = saved.unwrap();
                    assert_eq!(saved.read_scope(SLOT), Some(false));
                    assert!(!serde_json::to_string(&saved).unwrap().contains("side"));
                }
                None => {
                    assert_eq!((rig.now(), saved), (None, None));
                    assert!(rig.queue().is_empty());
                }
            }
        }
    }

    #[gpui::test]
    fn songs_waiting_for_a_session_to_end_outlive_a_restart(cx: &mut TestAppContext) {
        for (songs, allowed, playing) in [
            (["a", S1, "b"], true, "a"),
            (["a", S1, "b"], false, "a"),
            ([S1, S1, S1], true, S1),
        ] {
            let mut rig = Rig::new(&["a", S1], SideStatus::Asleep, cx);
            keeps(&mut rig, &songs, 0);
            rig.deck
                .act(|playback, cx| playback.keep_together(true, cx));
            assert!(rig.queue().iter().all(|id| !id.contains("side:")));
            let saved = kept(&mut rig).unwrap();
            assert_eq!(saved.read_scope(SLOT), Some(false));
            assert!(!saved.waiting.is_empty());

            let queue = rig.deck.queue();
            queue.update(rig.deck.cx, |queue, cx| queue.forget_waiting(|_| true, cx));
            rig.deck.act(|playback, _| {
                playback.in_company = false;
                playback.sides.company = None;
            });
            let (_, settings) = rig.deck.owners();
            settings.update(rig.deck.cx, |settings, cx| {
                settings.set_resume(Some(saved), cx)
            });
            launches(&mut rig, allowed);
            assert_eq!(rig.now(), Some(playing.into()));
            assert_eq!(rig.shows().1, PlaybackState::Paused);
            match allowed {
                true => {
                    assert_eq!(rig.queue(), songs);
                    assert!(rig.toasts().contains(&"side-back".to_owned()));
                }
                false => {
                    assert_eq!(rig.queue(), ["a", "b"]);
                    assert!(kept(&mut rig).unwrap().waiting.is_empty());
                }
            }
        }
    }

    #[gpui::test]
    fn a_settings_file_that_cannot_be_read_costs_no_side_songs(cx: &mut TestAppContext) {
        for (songs, together) in [
            (["a", S1, "b"], false),
            ([S1, "a", "b"], false),
            ([S1, S1, S1], false),
            (["a", S1, "b"], true),
        ] {
            let mut rig = Rig::new(&["a", S1], SideStatus::Asleep, cx);
            keeps(&mut rig, &songs, 0);
            rig.deck
                .act(|playback, cx| playback.keep_together(together, cx));
            let saved = kept(&mut rig).unwrap();
            let queue = rig.deck.queue();
            queue.update(rig.deck.cx, |queue, cx| {
                queue.forget_waiting(|_| true, cx);
            });
            rig.deck.act(|playback, _| {
                playback.in_company = false;
                playback.sides.company = None;
                playback.sides.allowed = false;
            });
            let (_, settings) = rig.deck.owners();
            settings.update(rig.deck.cx, |settings, cx| {
                settings.set_resume(Some(saved.clone()), cx);
                settings.lock();
            });
            launches(&mut rig, false);
            let read = |resume: &crate::queue::Resume| {
                let held = serde_json::to_string(resume).unwrap();
                held.matches("side:soundcloud").count()
            };
            let still = kept(&mut rig).unwrap();
            assert_eq!(read(&still), read(&saved), "{songs:?} {together}");
            assert_eq!(still.waiting.is_empty(), !together);

            switches(&mut rig, true);
            assert_eq!(rig.queue(), songs);
            assert_eq!(rig.now(), Some(songs[0].into()));
            assert!(kept(&mut rig).unwrap().waiting.is_empty());
        }
    }

    fn switches(rig: &mut Rig, on: bool) {
        let (_, settings) = rig.deck.owners();
        settings.update(rig.deck.cx, |settings, cx| {
            settings.set_all_services(on, cx);
        });
        rig.deck.cx.run_until_parked();
    }

    #[gpui::test]
    fn undo_never_leaves_side_songs_in_the_queue_with_the_switch_off(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&["a", S1, "b", S2], SideStatus::Live, cx);
        switches(&mut rig, false);
        assert_eq!(rig.queue(), ["a", "b"]);
        undo(&mut rig, "toast-queue-removed-tracks");
        assert_eq!(rig.queue(), ["a", S1, "b", S2]);
        let (_, settings) = rig.deck.owners();
        let on = rig
            .deck
            .cx
            .read_entity(&settings, |settings, _| settings.all_services());
        assert!(on, "the switch comes back with the songs it took");
        rig.deck.act(|playback, _| assert!(playback.sides.allowed));

        let queue = rig.deck.queue();
        queue.update(rig.deck.cx, |queue, cx| {
            queue.remove(QueuePosition::Upcoming(0), cx)
        });
        rig.deck.cx.run_until_parked();
        switches(&mut rig, false);
        let toasts = rig.deck.cx.update(Toasts::entity);
        let removed = rig.deck.cx.read_entity(&toasts, |toasts, _| {
            let mut shown = toasts.shown().iter();
            let toast = shown.find(|toast| toast.key == "toast-queue-removed-track");
            toast.and_then(|toast| toast.action.clone()).unwrap()
        });
        rig.deck.cx.update(|cx| removed.run(cx));
        rig.deck.cx.run_until_parked();
        assert_eq!(rig.queue(), ["a", "b"]);
        assert!(rig.toasts().contains(&CLOSED.to_owned()));
    }

    #[gpui::test]
    fn undoing_the_switch_leaves_a_song_that_play_starts(cx: &mut TestAppContext) {
        for (songs, played, held, left) in [
            (&[S1, S2][..], 0, S1, &[S2][..]),
            (&["a", S1, S2], 1, S1, &[S2]),
        ] {
            let mut rig = Rig::new(songs, SideStatus::Live, cx);
            for _ in 0..played {
                rig.deck.act(|playback, cx| playback.next(cx));
                rig.wait(Duration::from_secs(2));
            }
            rig.side_plays(9);
            switches(&mut rig, false);
            assert_eq!(rig.now(), None);
            undo(&mut rig, "toast-queue-removed-tracks");
            assert_eq!(rig.shows(), (held.to_owned(), PlaybackState::Paused, 0));
            assert_eq!(ahead(&mut rig), left);
            rig.deck.calls();
            rig.deck.act(|playback, cx| playback.resume(cx));
            assert_eq!(rig.shows().1, PlaybackState::Loading);
            rig.seat(SideStatus::Live);
            rig.wait(Duration::from_secs(2));
            assert_eq!(rig.loads(), ["side load 1 0"]);
        }
    }

    #[gpui::test]
    fn only_songs_still_to_come_are_counted(cx: &mut TestAppContext) {
        let counted = |rig: &mut Rig, key: &str| {
            let toasts = rig.deck.cx.update(Toasts::entity);
            rig.deck.cx.read_entity(&toasts, |toasts, _| {
                let shown = toasts.shown().iter().rev();
                shown
                    .filter(|toast| toast.key == key)
                    .map(|toast| toast.count)
                    .next()
            })
        };
        let mut rig = Rig::new(&[S1, S1, "a", S1, S2, "b"], SideStatus::Live, cx);
        for _ in 0..2 {
            rig.deck.act(|playback, cx| playback.next(cx));
            rig.wait(SECOND);
        }
        for on in [true, false] {
            rig.deck.act(|playback, cx| playback.keep_together(on, cx));
        }
        assert_eq!(counted(&mut rig, "side-waits-session"), Some(Some(2)));
        assert_eq!(counted(&mut rig, "side-back-session"), Some(Some(2)));
        assert_eq!(rig.queue(), [S1, S1, "a", S1, S2, "b"]);
        switches(&mut rig, false);
        assert_eq!(
            counted(&mut rig, "toast-queue-removed-tracks"),
            Some(Some(2))
        );
    }

    #[gpui::test]
    fn signing_a_service_out_releases_songs_it_never_played(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&["a", S1, "b", S2], SideStatus::Asleep, cx);
        assert_eq!(rig.wakes(), 0);
        let (session, _) = rig.deck.owners();
        session.update(rig.deck.cx, |session, cx| session.lose_side(SLOT, cx));
        rig.deck.cx.run_until_parked();
        assert_eq!(rig.queue(), ["a", "b"]);
        assert_eq!(rig.toasts(), ["toast-queue-removed-tracks"]);
    }

    #[gpui::test]
    fn a_late_play_from_the_main_engine_takes_over(cx: &mut TestAppContext) {
        let plays = |rig: &mut Rig, id: &str| {
            rig.main_says(BackendEvent::Playing {
                id: Some(id.into()),
                at: Duration::from_secs(40),
            });
            rig.wait(SECOND);
        };
        let mut rig = Rig::new(&["a", S1, "b"], SideStatus::Live, cx);
        rig.deck.plays(0);
        rig.deck.act(|playback, cx| playback.next(cx));
        rig.wait(Duration::from_secs(2));
        rig.side_plays(0);
        rig.deck.calls();
        plays(&mut rig, "a");
        assert_eq!(rig.deck.calls(), ["give way"]);
        assert_eq!(rig.shows().0, S1);

        rig.wait(COMMAND_GRACE);
        rig.main_says(BackendEvent::Paused {
            id: Some("a".into()),
            at: Duration::from_secs(40),
        });
        plays(&mut rig, "a");
        assert_eq!(rig.deck.calls(), ["side pause"]);
        assert_eq!(rig.shows(), ("a".to_owned(), PlaybackState::Playing, 40));
        assert_eq!(rig.queue(), ["a", S1, "b"]);
        rig.deck.hear(ended);
        rig.wait(SECOND);
        assert_eq!(rig.now(), Some(S1.into()));
        rig.side_plays(0);

        rig.wait(COMMAND_GRACE);
        rig.deck.calls();
        plays(&mut rig, "elsewhere");
        assert_eq!(rig.deck.calls(), ["side pause"]);
        assert_eq!(rig.shows().1, PlaybackState::Paused);
    }

    #[gpui::test]
    fn a_play_the_main_engine_never_paused_before_is_silenced(cx: &mut TestAppContext) {
        let at = Duration::from_secs(40);
        let plays = |rig: &mut Rig| {
            rig.main_says(BackendEvent::Playing {
                id: Some("a".into()),
                at,
            });
            rig.wait(SECOND);
        };
        let pauses = |rig: &mut Rig| {
            rig.main_says(BackendEvent::Paused {
                id: Some("a".into()),
                at,
            });
        };
        let mut rig = Rig::new(&["a", S1, "b"], SideStatus::Live, cx);
        rig.deck.plays(0);
        rig.deck.act(|playback, cx| playback.next(cx));
        rig.wait(Duration::from_secs(2));
        rig.side_plays(0);
        rig.wait(COMMAND_GRACE);
        for _ in 0..2 {
            rig.deck.calls();
            plays(&mut rig);
            assert_eq!(rig.deck.calls(), ["give way"]);
            assert_eq!(rig.shows(), (S1.to_owned(), PlaybackState::Playing, 0));
            assert_eq!(rig.queue(), ["a", S1, "b"]);
        }

        pauses(&mut rig);
        let (session, _) = rig.deck.owners();
        session.update(rig.deck.cx, |_, cx| cx.emit(SessionEvent::Reconnected));
        rig.deck.cx.run_until_parked();
        rig.deck.calls();
        plays(&mut rig);
        assert_eq!(rig.deck.calls(), ["give way"]);
        assert_eq!(rig.now(), Some(S1.into()));
        assert_eq!(rig.queue(), ["a", S1, "b"]);

        pauses(&mut rig);
        plays(&mut rig);
        assert_eq!(rig.now(), Some("a".into()));
    }

    #[test]
    fn another_device_a_jam_and_a_session_each_refuse_side_songs() {
        let steered = |ours| Elsewhere {
            device: connect::Device {
                id: String::new(),
                name: String::new(),
                kind: connect::DeviceKind::Computer,
                volume: 1.,
            },
            ours,
            state: Arc::default(),
        };
        let of = SideRefusal::of;
        let (other, own) = (steered(false), steered(true));
        assert_eq!(of(Some(&other), true, true), Some(SideRefusal::Steered));
        assert_eq!(of(Some(&own), false, true), Some(SideRefusal::Jam));
        assert_eq!(of(None, true, true), Some(SideRefusal::Jam));
        assert_eq!(of(None, false, true), Some(SideRefusal::Session));
        assert_eq!(of(None, false, false), None);
    }

    #[gpui::test]
    fn without_side_songs_only_the_usual_engines_start(cx: &mut TestAppContext) {
        let mut deck = Deck::new(true, &["a", "b"], cx);
        deck.plays(0);
        deck.hear(ended);
        deck.wait(SECOND);
        deck.act(|playback, cx| {
            playback.restart_outputs(cx);
            assert!(playback.sides.unused());
        });
        let calls = deck.calls();
        let started = calls.iter().filter(|call| call.ends_with("start")).count();
        assert_eq!(started, 2, "{calls:?}");
        assert!(!calls.iter().any(|call| call.contains("give way")));
    }

    fn undo(rig: &mut Rig, key: &str) {
        let toasts = rig.deck.cx.update(Toasts::entity);
        let action = rig.deck.cx.read_entity(&toasts, |toasts, _| {
            let toast = toasts.shown().iter().rev().find(|toast| toast.key == key);
            toast.and_then(|toast| toast.action.clone()).unwrap()
        });
        rig.deck.cx.update(|cx| action.run(cx));
        rig.deck.cx.run_until_parked();
    }

    #[gpui::test]
    fn side_songs_wait_until_a_session_is_over(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&["a", S1, "b", S2], SideStatus::Live, cx);
        rig.deck.plays(0);
        rig.deck
            .act(|playback, cx| playback.keep_together(true, cx));
        assert_eq!(rig.queue(), ["a", "b"]);
        assert_eq!(rig.now(), Some("a".into()));
        assert_eq!(rig.toasts(), ["side-waits-session"]);

        let queue = rig.deck.queue();
        queue.update(rig.deck.cx, |queue, cx| {
            queue.insert([song("side:soundcloud:3")], None, QueuePlacement::Last, cx)
        });
        rig.deck.cx.run_until_parked();
        assert_eq!(rig.queue(), ["a", "b"]);

        rig.deck
            .act(|playback, cx| playback.keep_together(false, cx));
        let whole = ["a", S1, "b", S2, "side:soundcloud:3"];
        assert_eq!(rig.queue(), whole);
        assert!(rig.toasts().contains(&"side-back-session".to_owned()));
        rig.deck
            .act(|playback, cx| playback.keep_together(false, cx));
        assert_eq!(rig.queue(), whole);
        undo(&mut rig, "side-back-session");
        assert_eq!(rig.queue(), ["a", "b"]);
    }

    #[gpui::test]
    fn songs_of_two_services_wait_and_come_back_in_their_places(cx: &mut TestAppContext) {
        let whole = ["a", T1, S1, "b", S2, T2];
        let mut rig = Rig::new(&whole, SideStatus::Live, cx);
        rig.deck.plays(0);
        rig.deck
            .act(|playback, cx| playback.keep_together(true, cx));
        assert_eq!(rig.queue(), ["a", "b"]);
        rig.deck
            .act(|playback, cx| playback.keep_together(false, cx));
        assert_eq!(rig.queue(), whole);

        rig.deck
            .act(|playback, cx| playback.keep_together(true, cx));
        let (session, _) = rig.deck.owners();
        session.update(rig.deck.cx, |session, cx| session.lose_side(OTHER, cx));
        rig.deck.cx.run_until_parked();
        assert!(rig.toasts().contains(&"side-left-out".to_owned()));
        rig.deck
            .act(|playback, cx| playback.keep_together(false, cx));
        assert_eq!(rig.queue(), ["a", S1, "b", S2]);
    }

    #[gpui::test]
    fn undo_brings_both_services_back_but_none_that_signed_out(cx: &mut TestAppContext) {
        let whole = ["a", T1, S1, "b", T2];
        let mut rig = Rig::new(&whole, SideStatus::Live, cx);
        switches(&mut rig, false);
        assert_eq!(rig.queue(), ["a", "b"]);
        undo(&mut rig, "toast-queue-removed-tracks");
        assert_eq!(rig.queue(), whole);
        rig.seat_other(SideStatus::Live);
        rig.seat(SideStatus::Live);

        let (session, _) = rig.deck.owners();
        session.update(rig.deck.cx, |session, cx| session.lose_side(OTHER, cx));
        rig.deck.cx.run_until_parked();
        assert_eq!(rig.queue(), ["a", S1, "b"]);
        undo(&mut rig, "toast-queue-removed-tracks");
        assert_eq!(rig.queue(), ["a", S1, "b"]);
    }

    #[gpui::test]
    fn a_session_that_starts_over_a_side_song_moves_on_to_a_main_one(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&[S1, "b", S2], SideStatus::Live, cx);
        rig.side_plays(0);
        rig.deck.calls();
        rig.deck
            .act(|playback, cx| playback.keep_together(true, cx));
        rig.wait(SECOND);
        assert_eq!(rig.now(), Some("b".into()));
        let calls = rig.deck.calls();
        assert!(calls.contains(&"side pause".to_owned()), "{calls:?}");
        assert!(calls.contains(&"load b 0".to_owned()), "{calls:?}");

        let (_, settings) = rig.deck.owners();
        settings.update(rig.deck.cx, |settings, cx| {
            settings.set_all_services(false, cx);
            cx.notify();
        });
        rig.deck.cx.run_until_parked();
        assert!(rig.toasts().contains(&"side-left-out".to_owned()));
        rig.deck
            .act(|playback, cx| playback.keep_together(false, cx));
        assert_eq!(rig.queue(), ["b"]);
    }

    #[gpui::test]
    fn waiting_songs_dropped_with_the_switch_can_be_undone(cx: &mut TestAppContext) {
        for ends_first in [false, true] {
            let mut rig = Rig::new(&["a", S1, "b", S2], SideStatus::Live, cx);
            rig.deck.plays(0);
            let gathers = |rig: &mut Rig, on: bool| {
                rig.deck.act(|playback, cx| playback.keep_together(on, cx));
            };
            gathers(&mut rig, true);
            switches(&mut rig, false);
            if ends_first {
                gathers(&mut rig, false);
            }
            assert_eq!(rig.queue(), ["a", "b"]);
            undo(&mut rig, "side-left-out");
            if !ends_first {
                assert_eq!(rig.queue(), ["a", "b"]);
                gathers(&mut rig, false);
            }
            assert_eq!(rig.queue(), ["a", S1, "b", S2]);
            assert_eq!(rig.now(), Some("a".into()));
        }
    }

    #[gpui::test]
    fn a_jam_silences_a_side_song_and_starts_nothing_of_its_own(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&[S1, "b"], SideStatus::Live, cx);
        rig.side_plays(0);
        rig.deck.calls();
        rig.deck
            .jam
            .store(true, std::sync::atomic::Ordering::Relaxed);
        rig.deck.act(|playback, cx| playback.tend_company(cx));
        rig.wait(SECOND);
        assert_eq!(rig.deck.calls(), ["side pause"]);
        assert_eq!((rig.now(), rig.queue()), (None, vec!["b".to_owned()]));
        assert_eq!(rig.toasts(), ["side-waits-jam"]);

        rig.deck
            .jam
            .store(false, std::sync::atomic::Ordering::Relaxed);
        rig.deck.act(|playback, cx| playback.tend_company(cx));
        assert_eq!(rig.queue(), [S1, "b"]);
        assert!(rig.toasts().contains(&"side-back-jam".to_owned()));
    }

    fn dragged(id: &str) -> ui::Pin {
        ui::Pin::new(ui::PinKind::Song, id, id)
    }

    #[gpui::test]
    fn a_side_song_dropped_on_the_queue_is_taken_from_what_is_known(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&["a", S1], SideStatus::Live, cx);
        rig.deck.cx.executor().allow_parking();
        rig.deck.act(|playback, cx| {
            let pins = [dragged(S2), dragged(S1), dragged("side:soundcloud:3")];
            playback.enqueue_dropped(&pins, &[song(S2)], Some(0), cx);
        });
        assert!(rig.toasts().contains(&"side-left-out".to_owned()));
        for _ in 0..500 {
            if rig.queue().len() > 2 {
                break;
            }
            rig.wait(Duration::from_millis(100));
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(rig.queue(), ["a", S2, S1, S1]);
    }

    #[gpui::test]
    fn a_set_counts_as_playing_only_once_it_was_started(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&[S1, "b"], SideStatus::Live, cx);
        let set = |id: &str, songs: &[&str]| SideSet {
            id: id.to_owned(),
            slot: SLOT.into(),
            service: "SoundCloud".to_owned(),
            name: String::new(),
            cover: None,
            tracks: songs.iter().map(|id| song(id)).collect(),
            cut: false,
        };
        let (list, other) = (set("7", &[S2, S1]), set("8", &[S1, S2]));
        let plays = |rig: &mut Rig| {
            let id = rig.now().unwrap();
            let playback = rig.deck.playback.clone();
            rig.deck.cx.read_entity(&playback, |playback, _| {
                [&list, &other].map(|set| playback.started_set(set) && set.holds(&id))
            })
        };
        assert_eq!(plays(&mut rig), [false, false]);
        rig.deck.act(|playback, cx| playback.start_set(&list, cx));
        assert_eq!(rig.queue(), [S2, S1]);
        assert_eq!(plays(&mut rig), [true, false]);
        rig.deck.act(|playback, cx| playback.next(cx));
        assert_eq!(rig.now(), Some(S1.into()));
        assert_eq!(plays(&mut rig), [true, false]);
        rig.deck
            .act(|playback, cx| playback.play_radio(&song(S1), cx));
        assert_eq!(plays(&mut rig), [false, false]);
    }

    #[gpui::test]
    fn a_list_led_by_a_side_song_starts_during_a_session(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&["a"], SideStatus::Live, cx);
        let top = || {
            let mut songs = [S1, "gone", "b", "c"].map(song).to_vec();
            songs[1].playable = false;
            songs
        };
        for (company, first, queue) in [(false, 0, S1), (true, 2, "b")] {
            rig.deck
                .act(|playback, cx| playback.keep_together(company, cx));
            rig.deck.act(|playback, cx| {
                assert_eq!(playback.first_to_start(&top(), cx), first);
                playback.start(top(), first, None, cx);
            });
            assert_eq!(rig.now(), Some(queue.into()));
        }
        let told = |rig: &mut Rig| rig.toasts().contains(&"side-refused-session".to_owned());
        assert!(!told(&mut rig));
        rig.deck
            .act(|playback, cx| playback.start(top(), 0, None, cx));
        assert!(told(&mut rig));
        rig.deck.cx.update(Toasts::clear);
        rig.deck
            .act(|playback, cx| playback.enqueue_tracks(top(), None, QueuePlacement::End, cx));
        assert!(told(&mut rig));
    }

    #[gpui::test]
    fn a_side_song_says_why_it_cannot_play_with_the_switch_off(cx: &mut TestAppContext) {
        let mut rig = Rig::new(&["a", S1], SideStatus::Live, cx);
        let refused = |rig: &mut Rig| {
            let playback = rig.deck.playback.clone();
            rig.deck.cx.read_entity(&playback, |playback, cx| {
                assert!(!playback.side_closed(&song("a"), cx));
                assert_eq!(playback.sides_refused(&[song("a"), song(S1)], cx), None);
                playback.sides_refused(&[song(S1)], cx)
            })
        };
        assert_eq!(refused(&mut rig), None);
        let (_, settings) = rig.deck.owners();
        settings.update(rig.deck.cx, |settings, cx| {
            settings.set_all_services(false, cx);
            cx.notify();
        });
        rig.deck.cx.run_until_parked();
        assert_eq!(refused(&mut rig), Some(CLOSED));

        let told = |rig: &mut Rig| rig.toasts().iter().filter(|key| *key == CLOSED).count();
        let mixed = || vec![song("b"), song(S1), song("c")];
        rig.deck
            .act(|playback, cx| playback.start(mixed(), 0, None, cx));
        assert_eq!((rig.queue().concat(), told(&mut rig)), ("bc".to_owned(), 0));
        rig.deck
            .act(|playback, cx| playback.start(mixed(), 1, None, cx));
        assert_eq!(told(&mut rig), 1);
        rig.deck.act(|playback, cx| playback.enqueue(song(S1), cx));
        assert_eq!((rig.queue().concat(), told(&mut rig)), ("bc".to_owned(), 2));
        assert_eq!(rig.wakes(), 0);
    }
}
