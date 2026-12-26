mod store;
#[cfg(test)]
mod tests;

use std::mem::DropGuard;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anyhow::{Context as _, Result};
use futures::FutureExt as _;
use gpui::{App, Context, Entity, SharedString, Task};
use logic::transfer::{
    Draft, Halt, Ledger, Pace, Place, Plan, Problem, Rhythm, Summary, Tally, copy, look, seek,
};
use music::features::PublicService;
use music::{ItemId, MusicApi, Playlist, SignInFailure, SignInProblem, Track};
use storage::Database;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use tokio::task::{AbortHandle, JoinHandle};

use crate::session::{Live, Opening};
use crate::{Io, Library, Network, Outcome, Session, SessionEvent, Shelf, Target, Toast, Toasts};
use store::{Job, Store};

const REDRAW: usize = 64;
const NOT_OFFERED: [&str; 1] = ["deezer"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TransferSource {
    Playlist { id: ItemId, name: SharedString },
    Liked { shelf: Shelf, name: SharedString },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransferTarget {
    pub slug: SharedString,
    pub name: SharedString,
    pub label: Option<SharedString>,
    pub number: Option<usize>,
    pub local: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransferProblem {
    Busy,
    Offline,
    SignedOut,
    Refused,
    Empty,
    Stopped,
    Interrupted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TransferStage {
    Choosing,
    Opening,
    Looking,
    Review,
    Copying,
    Paused(TransferProblem),
    Done(Summary),
}

pub struct Transfer {
    session: Entity<Session>,
    library: Entity<Library>,
    io: Io,
    store: Store,
    rhythm: Rhythm,
    shown: bool,
    stage: Option<TransferStage>,
    source: Option<TransferSource>,
    from: Option<&'static str>,
    title: SharedString,
    source_marks: bool,
    targets: Vec<TransferTarget>,
    target: Option<TransferTarget>,
    place: Option<Arc<Place>>,
    lease: Option<Arc<Live>>,
    draft: Draft,
    loaded: bool,
    plan: Option<Arc<Plan>>,
    ledger: Arc<Mutex<Ledger>>,
    gate: Arc<tokio::sync::Mutex<()>>,
    slowed: bool,
    detail: Option<SharedString>,
    task: Option<Task<()>>,
    seeking: Option<(usize, Task<()>)>,
    sought_in_vain: bool,
    toast: Option<usize>,
    waits: Option<Task<()>>,
    picking_up: Option<Task<()>>,
}

impl TransferSource {
    pub fn playlist(playlist: &Playlist) -> Self {
        Self::Playlist {
            id: playlist.id.clone(),
            name: playlist.name.clone().into(),
        }
    }

    fn name(&self) -> &SharedString {
        match self {
            Self::Playlist { name, .. } | Self::Liked { name, .. } => name,
        }
    }

    fn shelf(&self) -> Shelf {
        match self {
            Self::Playlist { id, .. } => Shelf::of(id),
            Self::Liked { shelf, .. } => *shelf,
        }
    }

    async fn tracks(&self, api: Arc<dyn MusicApi>) -> Result<Vec<Track>> {
        match self {
            Self::Playlist { id, .. } => api.playlist_tracks(id.as_str()).await,
            Self::Liked { .. } => api.saved_tracks().await,
        }
    }
}

impl From<Problem> for TransferProblem {
    fn from(problem: Problem) -> Self {
        match problem {
            Problem::Busy => Self::Busy,
            Problem::Offline => Self::Offline,
            Problem::SignedOut => Self::SignedOut,
            Problem::Refused => Self::Refused,
        }
    }
}

impl Transfer {
    pub fn new(
        session: Entity<Session>,
        library: Entity<Library>,
        database: Database,
        io: Io,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::paced(session, library, database, io, Rhythm::GENTLE, cx)
    }

    fn paced(
        session: Entity<Session>,
        library: Entity<Library>,
        database: Database,
        io: Io,
        rhythm: Rhythm,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&session, |this, _, cx| this.follow_accounts(cx))
            .detach();
        cx.subscribe(&session, |this, _, event, cx| {
            if matches!(event, SessionEvent::WentOffline) && this.online() {
                this.pause(TransferProblem::Offline, None, cx);
            }
        })
        .detach();
        let mut transfer = Self {
            session,
            library,
            io,
            store: Store::new(database),
            rhythm,
            shown: false,
            stage: None,
            source: None,
            from: None,
            title: SharedString::default(),
            source_marks: false,
            targets: Vec::new(),
            target: None,
            place: None,
            lease: None,
            draft: Draft::default(),
            loaded: false,
            plan: None,
            ledger: Arc::default(),
            gate: Arc::default(),
            slowed: false,
            detail: None,
            task: None,
            seeking: None,
            sought_in_vain: false,
            toast: None,
            waits: None,
            picking_up: None,
        };
        transfer.pick_up(cx);
        transfer
    }

    pub fn shown(&self) -> bool {
        self.shown && self.stage.is_some()
    }

    pub fn stage(&self) -> Option<&TransferStage> {
        self.stage.as_ref()
    }

    pub fn title(&self) -> &SharedString {
        &self.title
    }

    pub fn playlist_name(&self) -> SharedString {
        match &self.plan {
            Some(plan) => plan.name().to_owned().into(),
            None => self.title.clone(),
        }
    }

    pub fn targets(&self) -> &[TransferTarget] {
        &self.targets
    }

    pub fn target(&self) -> Option<&TransferTarget> {
        self.target.as_ref()
    }

    pub fn troubled(&self, cx: &App) -> Option<TransferTarget> {
        if self.loaded || self.plan.is_some() {
            return self.target.clone();
        }
        let slug = self.from?;
        let session = self.session.read(cx);
        let local = slug == session.local_slug();
        let name = match local {
            true => session.local_provider().name(),
            false => session.account(slug)?.0,
        };
        Some(TransferTarget {
            slug: slug.into(),
            name: name.into(),
            label: None,
            number: None,
            local,
        })
    }

    pub fn draft(&self) -> &Draft {
        &self.draft
    }

    pub fn tally(&self) -> Tally {
        self.draft.tally()
    }

    pub fn slowed(&self) -> bool {
        self.slowed
    }

    pub fn detail(&self) -> Option<&SharedString> {
        self.detail.as_ref()
    }

    pub fn copying(&self) -> bool {
        self.plan.is_some()
    }

    pub fn hides_playlist(&self) -> bool {
        self.place
            .as_ref()
            .is_some_and(|place| place.hides_playlists())
    }

    pub fn playlist_limit(&self) -> Option<usize> {
        self.place.as_ref().and_then(|place| place.playlist_limit())
    }

    pub fn keeps_single_copies(&self) -> bool {
        self.place
            .as_ref()
            .is_some_and(|place| place.keeps_single_copies())
    }

    pub fn seeking(&self, row: usize) -> bool {
        self.seeking
            .as_ref()
            .is_some_and(|(asked, _)| *asked == row)
    }

    pub fn sought_in_vain(&self) -> bool {
        self.sought_in_vain
    }

    pub fn progress(&self) -> (usize, usize) {
        match &self.plan {
            Some(plan) => (self.noted().added, plan.len()),
            None => (self.draft.looked(), self.draft.rows().len()),
        }
    }

    pub fn start(&mut self, source: TransferSource, cx: &mut Context<Self>) {
        self.shown = true;
        let kept = !matches!(
            self.stage,
            None | Some(TransferStage::Choosing | TransferStage::Done(_))
        );
        if kept {
            self.quiet(cx);
            cx.notify();
            return;
        }
        self.reset(cx);
        self.shown = true;
        self.title = source.name().clone();
        self.from = self.owner_of(source.shelf(), cx);
        self.source = Some(source);
        self.stage = Some(TransferStage::Choosing);
        self.targets = self.offered(cx);
        cx.notify();
    }

    pub fn aim(&mut self, target: TransferTarget, cx: &mut Context<Self>) {
        if self.stage != Some(TransferStage::Choosing) {
            return;
        }
        self.target = Some(target);
        self.proceed(cx);
    }

    pub fn choose(&mut self, row: usize, pick: usize, cx: &mut Context<Self>) {
        self.review(cx, |draft| draft.choose(row, pick));
    }

    pub fn leave_out(&mut self, row: usize, cx: &mut Context<Self>) {
        self.review(cx, |draft| draft.leave_out(row));
    }

    pub fn take_back(&mut self, row: usize, cx: &mut Context<Self>) {
        self.review(cx, |draft| draft.take_back(row));
    }

    pub fn accept_unsure(&mut self, cx: &mut Context<Self>) {
        self.review(cx, Draft::accept_unsure);
    }

    pub fn seek(&mut self, row: usize, query: String, cx: &mut Context<Self>) {
        let query = query.trim().to_owned();
        let Some(place) = self
            .place
            .clone()
            .filter(|_| self.stage == Some(TransferStage::Review) && !query.is_empty())
        else {
            return;
        };
        let song = self
            .draft
            .rows()
            .get(row)
            .and_then(|row| row.song().cloned());
        let marks = self.source_marks;
        let work = async move { Ok(seek(song.as_ref(), &query, &place, marks).await?) };
        self.sought_in_vain = false;
        let task = self.io.load(
            work,
            move |this: &mut Self, found, cx| {
                this.seeking = None;
                match found {
                    Ok(found) => {
                        this.sought_in_vain = found.is_empty();
                        if !found.is_empty() {
                            this.draft.offer(row, found);
                        }
                    }
                    Err(error) => {
                        log::warn!("transfer: cannot search for another match: {error:#}");
                        Toasts::show(Outcome::Failed, "toast-playlist-copy-search-failed", cx);
                    }
                }
                cx.notify();
            },
            cx,
        );
        self.seeking = Some((row, task));
        cx.notify();
    }

    pub fn forget_seek(&mut self, cx: &mut Context<Self>) {
        self.seeking = None;
        self.sought_in_vain = false;
        cx.notify();
    }

    pub fn confirm(&mut self, name: &str, cx: &mut Context<Self>) {
        if self.stage != Some(TransferStage::Review) {
            return;
        }
        let limit = self.playlist_limit().unwrap_or(usize::MAX);
        let plan = self.draft.confirm(name).map(|plan| plan.within(limit));
        let (Some(plan), Some(target)) = (plan, self.target.clone()) else {
            return;
        };
        self.seeking = None;
        *self.ledger.lock().unwrap_or_else(PoisonError::into_inner) = Ledger::default();
        let job = Job {
            source: self.title.to_string(),
            target: target.slug.to_string(),
            plan: plan.clone(),
        };
        self.plan = Some(Arc::new(plan));
        self.stage = Some(TransferStage::Copying);
        let store = self.store.clone();
        let written = self.io.spawn_blocking(move || store.begin(&job));
        self.task = Some(cx.spawn(async move |this, cx| {
            if let Ok(Err(error)) = written.await {
                log::warn!("transfer: cannot keep the copy for a restart: {error:#}");
            }
            this.update(cx, |this, cx| this.proceed(cx)).ok();
        }));
        cx.notify();
    }

    pub fn resume(&mut self, cx: &mut Context<Self>) {
        if matches!(self.stage, Some(TransferStage::Paused(_))) {
            self.proceed(cx);
        }
    }

    pub fn stop(&mut self, cx: &mut Context<Self>) {
        match self.stage {
            Some(TransferStage::Opening | TransferStage::Copying) if self.plan.is_some() => {
                self.pause(TransferProblem::Stopped, None, cx)
            }
            Some(_) => self.finish(cx),
            None => {}
        }
    }

    pub fn finish(&mut self, cx: &mut Context<Self>) {
        let kept = self.plan.is_some();
        self.reset(cx);
        if kept {
            self.forget();
        }
        cx.notify();
    }

    pub fn show(&mut self, cx: &mut Context<Self>) {
        self.shown = true;
        self.quiet(cx);
        cx.notify();
    }

    pub fn hide(&mut self, cx: &mut Context<Self>) {
        match self.stage {
            Some(TransferStage::Choosing | TransferStage::Done(_)) => self.finish(cx),
            _ => {
                self.shown = false;
                self.announce(cx);
                cx.notify();
            }
        }
    }

    fn online(&self) -> bool {
        self.running() && self.target.as_ref().is_some_and(|target| !target.local)
    }

    fn running(&self) -> bool {
        matches!(
            self.stage,
            Some(TransferStage::Opening | TransferStage::Looking | TransferStage::Copying)
        )
    }

    fn noted(&self) -> Ledger {
        self.ledger
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn review(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Draft)) {
        if self.stage == Some(TransferStage::Review) {
            change(&mut self.draft);
            cx.notify();
        }
    }

    fn reset(&mut self, cx: &mut Context<Self>) {
        self.quiet(cx);
        self.task = None;
        self.seeking = None;
        self.sought_in_vain = false;
        self.shown = false;
        self.stage = None;
        self.source = None;
        self.target = None;
        self.targets.clear();
        self.place = None;
        self.lease = None;
        self.draft = Draft::default();
        self.loaded = false;
        self.plan = None;
        self.ledger = Arc::default();
        self.gate = Arc::default();
        self.slowed = false;
        self.detail = None;
    }

    fn forget(&self) {
        let store = self.store.clone();
        drop(self.io.spawn_blocking(move || {
            if let Err(error) = store.clear() {
                log::warn!("transfer: cannot forget a finished copy: {error:#}");
            }
        }));
    }

    fn owner_of(&self, shelf: Shelf, cx: &Context<Self>) -> Option<&'static str> {
        let session = self.session.read(cx);
        match shelf {
            Shelf::Local => Some(session.local_slug()),
            Shelf::Streaming => session.streaming_slug(),
        }
    }

    fn offered(&self, cx: &Context<Self>) -> Vec<TransferTarget> {
        let Some(source) = &self.source else {
            return Vec::new();
        };
        let session = self.session.read(cx);
        let from = self.from;
        let accounts = session
            .connected()
            .filter(|info| Some(info.slug) != from && !NOT_OFFERED.contains(&info.slug))
            .map(|info| TransferTarget {
                slug: info.slug.into(),
                name: info.name.into(),
                label: info.label.filter(|_| info.several).map(Into::into),
                number: info.number,
                local: false,
            });
        let home =
            (source.shelf() != Shelf::Local && session.local_client().is_some()).then(|| {
                TransferTarget {
                    slug: session.local_slug().into(),
                    name: session.local_provider().name().into(),
                    label: None,
                    number: None,
                    local: true,
                }
            });
        accounts.chain(home).collect()
    }

    fn follow_accounts(&mut self, cx: &mut Context<Self>) {
        if self.stage == Some(TransferStage::Choosing) {
            let offered = self.offered(cx);
            if offered != self.targets {
                self.targets = offered;
                cx.notify();
            }
            return;
        }
        if !self.online() && self.stage != Some(TransferStage::Review) {
            return;
        }
        let gone = self.target.as_ref().is_some_and(|target| {
            !target.local
                && !self
                    .session
                    .read(cx)
                    .account(&target.slug)
                    .is_some_and(|(_, stored)| stored)
        });
        if gone {
            self.pause(TransferProblem::SignedOut, None, cx);
        }
    }

    fn proceed(&mut self, cx: &mut Context<Self>) {
        let Some(target) = self.target.clone() else {
            return;
        };
        self.detail = None;
        self.slowed = false;
        if !target.local && Network::offline(cx) {
            return self.pause(TransferProblem::Offline, None, cx);
        }
        if self.plan.is_none() && !self.loaded {
            return self.load(cx);
        }
        if self.place.is_none() {
            return self.open_place(&target, cx);
        }
        if let Some(plan) = self.plan.clone() {
            return self.copy(plan, cx);
        }
        match self.draft.complete() {
            true => {
                self.task = None;
                self.stage = Some(TransferStage::Review);
                self.announce(cx);
                cx.notify();
            }
            false => self.look(cx),
        }
    }

    fn open_place(&mut self, target: &TransferTarget, cx: &mut Context<Self>) {
        self.stage = Some(TransferStage::Opening);
        cx.notify();
        let rhythm = match target.local {
            true => Rhythm::AT_HOME,
            false => self.rhythm,
        };
        let (told, waits) = unbounded_channel();
        let pace = move || {
            Pace::new(rhythm).on_wait(move |wait| {
                told.send(wait).ok();
            })
        };
        let opening = self.session.read(cx).opening(&target.slug);
        let work = async move {
            let (place, lease) = match opening.context("no account is stored for that service")? {
                Opening::Live(api, features, lease) => (Place::new(api, &features, pace()), lease),
                Opening::Shared(opening) => {
                    let Some(live) = opening.await?.filter(|live| live.authenticated) else {
                        return Err(SignInFailure(SignInProblem::Credentials).into());
                    };
                    let place = Place::new(live.api.clone(), &live.features, pace());
                    (place, Some(live))
                }
                Opening::Stored(provider) => {
                    let restored = provider.restore().await?;
                    let Some(session) = restored.filter(|session| session.authenticated) else {
                        return Err(SignInFailure(SignInProblem::Credentials).into());
                    };
                    let place = Place::new(session.api, &session.features, pace());
                    (place, None)
                }
            };
            Ok((Arc::new(place), lease))
        };
        self.waits = Some(self.hear_waits(waits, cx));
        self.task = Some(self.io.load(
            work,
            |this: &mut Self, place, cx| match place {
                Ok((place, lease)) => {
                    this.place = Some(place);
                    this.lease = lease;
                    this.proceed(cx);
                }
                Err(error) => this.fail(&error, cx),
            },
            cx,
        ));
    }

    fn hear_waits(
        &self,
        mut waits: UnboundedReceiver<Duration>,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        cx.spawn(async move |this, cx| {
            while let Some(wait) = waits.recv().await {
                let told = this.update(cx, |this, cx| {
                    if this.running() && !this.slowed {
                        log::info!("transfer: pausing for {} s", wait.as_secs());
                        this.slowed = true;
                        cx.notify();
                    }
                });
                if told.is_err() {
                    return;
                }
            }
        })
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        self.stage = Some(TransferStage::Opening);
        cx.notify();
        let Some(source) = self.source.clone() else {
            return;
        };
        let session = self.session.read(cx);
        if self.owner_of(source.shelf(), cx) != self.from {
            log::warn!("transfer: the account the songs come from was changed");
            return self.finish(cx);
        }
        self.source_marks = session.features_of(source.shelf()).has::<PublicService>();
        let api = session.client_of(source.shelf());
        let work = async move {
            let api = api.ok_or(SignInFailure(SignInProblem::Network))?;
            source.tracks(api).await
        };
        self.task = Some(self.io.load(
            work,
            |this: &mut Self, tracks, cx| match tracks {
                Ok(tracks) if tracks.is_empty() => this.pause(TransferProblem::Empty, None, cx),
                Ok(tracks) => {
                    this.draft = Draft::new(tracks);
                    this.loaded = true;
                    this.proceed(cx);
                }
                Err(error) => this.fail(&error, cx),
            },
            cx,
        ));
    }

    fn look(&mut self, cx: &mut Context<Self>) {
        let Some(place) = self.place.clone() else {
            return;
        };
        self.stage = Some(TransferStage::Looking);
        self.announce(cx);
        cx.notify();
        let songs = self.draft.waiting();
        let marks = self.source_marks;
        let (told, heard) = unbounded_channel();
        let request = self.io.spawn(async move {
            look(songs, &place, marks, |row, picks| {
                told.send((row, picks)).ok();
            })
            .await
        });
        self.task = Some(self.run(
            request,
            heard,
            |this, (row, picks)| this.draft.settle(row, picks),
            |this, ended, cx| match ended {
                Ok(()) => this.proceed(cx),
                Err(halt) => this.halt(halt, cx),
            },
            cx,
        ));
    }

    fn copy(&mut self, plan: Arc<Plan>, cx: &mut Context<Self>) {
        let Some(place) = self.place.clone() else {
            return;
        };
        self.stage = Some(TransferStage::Copying);
        self.announce(cx);
        cx.notify();
        let (told, heard) = unbounded_channel();
        let ledger = self.ledger.clone();
        let gate = self.gate.clone();
        let store = self.store.clone();
        let request = self.io.spawn(async move {
            let _alone = gate.lock().await;
            let start = ledger
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            let keep = move |noted: Ledger| {
                *ledger.lock().unwrap_or_else(PoisonError::into_inner) = noted.clone();
                told.send(()).ok();
                let store = store.clone();
                let written = tokio::task::spawn_blocking(move || store.note(&noted));
                async move {
                    if let Ok(Err(error)) = written.await {
                        log::warn!("transfer: cannot keep how far the copy got: {error:#}");
                    }
                }
                .boxed()
            };
            copy(&plan, start, &place, &keep).await
        });
        self.task = Some(self.run(
            request,
            heard,
            |_, ()| {},
            |this, ended, cx| match ended {
                Ok(summary) => this.done(summary, cx),
                Err(halt) => this.halt(halt, cx),
            },
            cx,
        ));
    }

    fn run<T: Send + 'static, N: Send + 'static>(
        &self,
        request: JoinHandle<Result<T, Halt>>,
        mut heard: UnboundedReceiver<N>,
        note: impl Fn(&mut Self, N) + 'static,
        end: impl FnOnce(&mut Self, Result<T, Halt>, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        let abort = DropGuard::new(request.abort_handle(), |handle: AbortHandle| handle.abort());
        cx.spawn(async move |this, cx| {
            let _abort = abort;
            let mut news = Vec::with_capacity(REDRAW);
            while heard.recv_many(&mut news, REDRAW).await > 0 {
                let told = this.update(cx, |this, cx| {
                    for one in news.drain(..) {
                        note(this, one);
                    }
                    this.slowed = false;
                    this.advance(cx);
                    cx.notify();
                });
                if told.is_err() {
                    return;
                }
            }
            let ended = match request.await {
                Ok(ended) => ended,
                Err(error) => Err(Halt {
                    problem: Problem::Refused,
                    detail: error.to_string(),
                }),
            };
            this.update(cx, |this, cx| end(this, ended, cx)).ok();
        })
    }

    fn done(&mut self, summary: Summary, cx: &mut Context<Self>) {
        self.task = None;
        self.place = None;
        self.lease = None;
        self.forget();
        if let Some(target) = &self.target {
            let session = self.session.read(cx);
            let shelf = match target.local {
                true => Some(Shelf::Local),
                false => (session.streaming_slug() == Some(target.slug.as_ref()))
                    .then_some(Shelf::Streaming),
            };
            if let Some(shelf) = shelf {
                self.library
                    .update(cx, |library, cx| library.refresh(shelf, cx));
            }
        }
        self.stage = Some(TransferStage::Done(summary));
        self.announce(cx);
        cx.notify();
    }

    fn fail(&mut self, error: &anyhow::Error, cx: &mut Context<Self>) {
        self.halt(Halt::of(error), cx);
    }

    fn halt(&mut self, halt: Halt, cx: &mut Context<Self>) {
        log::warn!("transfer: stopped, {halt}");
        let detail = music::redact(&halt.detail).into_owned();
        self.pause(halt.problem.into(), Some(detail.into()), cx);
    }

    fn pause(
        &mut self,
        problem: TransferProblem,
        detail: Option<SharedString>,
        cx: &mut Context<Self>,
    ) {
        self.task = None;
        self.seeking = None;
        self.place = None;
        self.lease = None;
        self.slowed = false;
        self.detail = detail;
        self.stage = Some(TransferStage::Paused(problem));
        self.announce(cx);
        cx.notify();
    }

    fn pick_up(&mut self, cx: &mut Context<Self>) {
        let store = self.store.clone();
        let read = self.io.spawn_blocking(move || store.read());
        self.picking_up = Some(cx.spawn(async move |this, cx| {
            let kept = match read.await {
                Ok(Ok(Some(kept))) => kept,
                Ok(Err(error)) => {
                    log::warn!("transfer: cannot read the copy left unfinished: {error:#}");
                    return;
                }
                _ => return,
            };
            this.update(cx, |this, cx| this.take_up(kept, cx)).ok();
        }));
    }

    fn take_up(&mut self, (job, ledger): (Job, Ledger), cx: &mut Context<Self>) {
        if self.stage.is_some() {
            return;
        }
        let session = self.session.read(cx);
        let local = job.target == session.local_slug();
        let name = match local {
            true => Some(session.local_provider().name()),
            false => session
                .account(&job.target)
                .filter(|(_, stored)| *stored)
                .map(|(name, _)| name),
        };
        let Some(name) = name else {
            return self.forget();
        };
        self.title = job.source.into();
        self.target = Some(TransferTarget {
            slug: job.target.into(),
            name: name.into(),
            label: None,
            number: None,
            local,
        });
        self.plan = Some(Arc::new(job.plan));
        self.ledger = Arc::new(Mutex::new(ledger));
        self.pause(TransferProblem::Interrupted, None, cx);
    }

    fn quiet(&mut self, cx: &mut Context<Self>) {
        if let Some(toast) = self.toast.take() {
            Toasts::close(toast, cx);
        }
    }

    fn advance(&mut self, cx: &mut Context<Self>) {
        if let Some(toast) = self.toast {
            Toasts::progress(toast, self.share(), cx);
        }
    }

    fn share(&self) -> f32 {
        let (done, all) = self.progress();
        done as f32 / all.max(1) as f32
    }

    fn announce(&mut self, cx: &mut Context<Self>) {
        if self.shown {
            return self.quiet(cx);
        }
        let said = match &self.stage {
            Some(TransferStage::Opening | TransferStage::Looking) => {
                Toast::new(Outcome::Loading, "toast-playlist-copy-looking").progress(self.share())
            }
            Some(TransferStage::Copying) => {
                Toast::new(Outcome::Loading, "toast-playlist-copy-copying").progress(self.share())
            }
            Some(TransferStage::Review) => {
                Toast::new(Outcome::Info, "toast-playlist-copy-review").lasting()
            }
            Some(TransferStage::Paused(_)) => {
                Toast::new(Outcome::Warning, "toast-playlist-copy-paused").lasting()
            }
            Some(TransferStage::Done(summary)) => match (summary.left_behind(), summary.exposed) {
                (0, false) => Toast::new(Outcome::Done, "toast-playlist-copy-done"),
                (count, _) => Toast::new(Outcome::Warning, "toast-playlist-copy-partly")
                    .count(count)
                    .lasting(),
            },
            Some(TransferStage::Choosing) | None => return self.quiet(cx),
        };
        let transfer = cx.weak_entity();
        let said = said
            .name(self.title.clone())
            .action("toast-playlist-copy-show", move |cx| {
                transfer.update(cx, |transfer, cx| transfer.show(cx)).ok();
            });
        let up = self.toast.filter(|toast| {
            Toasts::entity(cx)
                .read(cx)
                .shown()
                .iter()
                .any(|shown| shown.id == *toast)
        });
        match up {
            Some(toast) => Toasts::settle(toast, said, cx),
            None => self.toast = Some(Toasts::post(said, cx)),
        }
    }

    pub fn target_page(&self, cx: &App) -> Option<Target> {
        let target = self.target.as_ref()?;
        let playlist = self.noted().playlist?;
        let session = self.session.read(cx);
        let shelf = match target.local {
            true => Shelf::Local,
            false if session.streaming_slug() == Some(target.slug.as_ref()) => Shelf::Streaming,
            false => return None,
        };
        Some(Target::Playlist(shelf.id(playlist).text().into()))
    }
}
