use std::future::Future;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow};
use futures::future::BoxFuture;
use gpui::{App, Context, Task};
use music::{MusicProvider, PlaybackFactory, SignInProblem, TrackId, challenge, credentials};

use super::clients::Live;
use super::{BACKOFF, Failure, Session, SessionState};
use crate::{Outcome, SideTrouble, Target, Toast, Toasts, side_songs};

const LET_GO: Duration = Duration::from_secs(5);
const QUIT_WAIT: Duration = Duration::from_secs(3);

pub(crate) struct Side {
    index: usize,
    state: SideState,
    attempt: usize,
    retry_at: Instant,
    quiet: bool,
    trouble: Option<SideTrouble>,
    _task: Task<()>,
}

enum SideState {
    Waking,
    Live(Arc<Live>),
    Failed(Failure),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rouse {
    Quiet,
    Due,
    Asked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SideStatus {
    Asleep,
    Waking,
    Live,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Together {
    Ready,
    SignIn,
    SwitchFirst,
    Alone,
}

impl Together {
    fn read(main: Option<&str>, sides: &[&str], others: bool) -> Self {
        if sides.is_empty() {
            Self::SignIn
        } else if main.is_some_and(|main| sides.iter().any(|slot| *slot != main)) {
            Self::Ready
        } else if others {
            Self::SwitchFirst
        } else {
            Self::Alone
        }
    }

    pub fn operable(self, on: bool) -> bool {
        on || self == Self::Ready
    }

    pub fn in_menu(self, on: bool) -> bool {
        self.operable(on) || self == Self::SwitchFirst
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SideSeat {
    pub slot: &'static str,
    pub name: &'static str,
}

pub struct Owner<'a> {
    pub provider: &'a dyn MusicProvider,
    pub id: String,
}

pub fn quit_within(wait: Duration) -> Instant {
    static LEAVE_BY: OnceLock<Instant> = OnceLock::new();
    *LEAVE_BY.get_or_init(|| Instant::now() + wait)
}

impl Side {
    fn status(&self) -> SideStatus {
        match &self.state {
            SideState::Waking => SideStatus::Waking,
            SideState::Live(_) => SideStatus::Live,
            SideState::Failed(_) => SideStatus::Failed,
        }
    }

    fn wakes_quietly(&self) -> bool {
        self.quiet && matches!(self.state, SideState::Waking)
    }

    fn refused(&self) -> bool {
        match &self.state {
            SideState::Waking => false,
            SideState::Live(live) => !live.api.alive(),
            SideState::Failed(failure) => failure.problem == Some(SignInProblem::Credentials),
        }
    }

    fn may_retry(&self, now: Instant) -> bool {
        match &self.state {
            SideState::Waking => false,
            SideState::Live(live) => !live.api.alive(),
            SideState::Failed(_) => now >= self.retry_at,
        }
    }
}

impl Session {
    pub fn wake_side(&mut self, slot: &str, cx: &mut Context<Self>) -> SideStatus {
        self.rouse_side(slot, Rouse::Due, cx)
    }

    pub fn wake_side_now(&mut self, slot: &str, cx: &mut Context<Self>) -> SideStatus {
        self.rouse_side(slot, Rouse::Asked, cx)
    }

    pub(crate) fn wake_side_quietly(&mut self, slot: &str, cx: &mut Context<Self>) -> SideStatus {
        self.rouse_side(slot, Rouse::Quiet, cx)
    }

    pub(crate) fn excuse_side(&mut self, slot: &str, cx: &App) {
        let now = cx.background_executor().now();
        let index = self.position(slot);
        if let Some(side) = self.sides.iter_mut().find(|side| Some(side.index) == index) {
            side.retry_at = now;
        }
    }

    fn rouse_side(&mut self, slot: &str, how: Rouse, cx: &mut Context<Self>) -> SideStatus {
        self.follow_services(cx);
        let now = cx.background_executor().now();
        let known = self.side_at(slot);
        let quiet = how == Rouse::Quiet;
        let settled = |side: &&Side| match &side.state {
            SideState::Failed(_) if how == Rouse::Asked => false,
            _ => !side.may_retry(now) && (quiet || !side.wakes_quietly()),
        };
        if let Some(side) = known.filter(settled) {
            return side.status();
        }
        let attempt = known.map_or(0, |side| side.attempt);
        self.look_up_sides();
        let index = self.position(slot);
        let Some(index) = index.filter(|_| self.side_eligible(slot)) else {
            return SideStatus::Asleep;
        };
        if self.quit.is_none() {
            self.quit = Some(cx.on_app_quit(|this, _| {
                this.finish_restores();
                std::future::ready(())
            }));
        }
        self.release_side(index);
        #[cfg(test)]
        self.wakes.push(index);
        let opening = self.open(index, self.patience());
        let io = self.io.clone();
        let task = cx.spawn(async move |this, cx| {
            let opening = io.spawn(async move {
                match quiet {
                    true => challenge::quietly(opening).await,
                    false => (opening.await, false),
                }
            });
            let (opened, checked) = opening
                .await
                .unwrap_or_else(|error| (Err(error.into()), false));
            this.update(cx, |this, cx| match opened {
                Ok(None) | Err(_) if checked => this.side_checked(index, cx),
                opened => this.side_opened(index, opened, cx),
            })
            .ok();
        });
        self.sides.push(Side {
            index,
            state: SideState::Waking,
            attempt,
            retry_at: now,
            quiet,
            trouble: None,
            _task: task,
        });
        cx.notify();
        SideStatus::Waking
    }

    pub fn side(&self, slot: &str) -> Option<&Live> {
        match &self.side_at(slot)?.state {
            SideState::Live(live) => Some(live),
            SideState::Waking | SideState::Failed(_) => None,
        }
    }

    pub(crate) fn side_named(&self, slot: &str) -> Option<&'static str> {
        self.side_at(slot)
            .map(|side| self.providers[side.index].slug())
    }

    pub fn side_playback(&self, slot: &str) -> Option<Arc<dyn PlaybackFactory>> {
        self.side(slot).map(|live| live.playback.clone())
    }

    pub fn side_status(&self, slot: &str) -> SideStatus {
        self.side_at(slot)
            .map_or(SideStatus::Asleep, |side| side.status())
    }

    pub(crate) fn side_trouble(&self, slot: &str) -> SideTrouble {
        if self.side_refused(slot) {
            return SideTrouble::Lapsed;
        }
        let known = self.side_at(slot).and_then(|side| side.trouble);
        known
            .filter(|trouble| *trouble != SideTrouble::Unplayable)
            .unwrap_or(SideTrouble::Unreachable)
    }

    pub fn side_refused(&self, slot: &str) -> bool {
        self.side_at(slot).is_some_and(Side::refused)
    }

    pub(super) fn side_lapse(&self, index: usize) -> Option<Failure> {
        let mut sides = self.sides.iter();
        let side = sides
            .find(|side| side.index == index && side.refused())
            .filter(|_| self.awaiting != Some(index))?;
        Some(match &side.state {
            SideState::Failed(failure) => failure.clone(),
            SideState::Waking | SideState::Live(_) => Failure {
                problem: Some(SignInProblem::Credentials),
                summary: "the stored sign-in was refused".to_owned(),
                detail: None,
            },
        })
    }

    pub fn side_eligible(&self, slot: &str) -> bool {
        self.all_services
            && !self.local_only
            && matches!(self.state, SessionState::SignedIn(_))
            && self
                .position(slot)
                .is_some_and(|index| self.active != Some(index))
            && self.side_stored(slot)
    }

    pub fn search_sides(&self) -> Vec<SideSeat> {
        self.eligible_sides()
            .into_iter()
            .filter_map(|slot| {
                let name = self.service_name(slot)?;
                Some(SideSeat { slot, name })
            })
            .collect()
    }

    pub fn side_held(&self, slot: &str) -> bool {
        self.all_services
            && !self.local_only
            && self
                .position(slot)
                .is_some_and(|index| self.active != Some(index))
            && self.side_stored(slot)
    }

    pub(crate) fn side_slots(&self) -> impl Iterator<Item = &'static str> {
        let sides = self.providers.iter().filter(|it| it.plays_beside());
        sides.map(|provider| provider.slug())
    }

    pub(crate) fn eligible_sides(&self) -> Vec<&'static str> {
        let accounts = self.side_accounts.iter().copied();
        accounts.filter(|slot| self.side_eligible(slot)).collect()
    }

    pub(crate) fn side_reign(&self, slot: &str) -> u64 {
        self.paces.reign(slot)
    }

    pub(crate) fn side_probe(&self, slot: &str) -> Option<BoxFuture<'static, bool>> {
        let index = self.position(slot).filter(|_| self.side_eligible(slot))?;
        self.providers[index].network_probe()
    }

    pub(crate) fn side_unreached(&self, slot: &str) -> bool {
        self.side_at(slot)
            .is_some_and(|side| matches!(&side.state, SideState::Failed(why) if why.offline()))
    }

    pub(super) fn look_up_sides(&mut self) {
        self.side_accounts = self
            .providers
            .iter()
            .filter(|provider| provider.plays_beside())
            .filter(|provider| provider.stored() && !provider.stored_guest())
            .map(|provider| provider.slug())
            .collect();
        self.other_accounts = self
            .providers
            .iter()
            .filter(|provider| !provider.plays_beside())
            .any(|provider| provider.stored() && !provider.stored_guest());
        self.accounts = self.stored_accounts();
    }

    pub fn side_stored(&self, slot: &str) -> bool {
        self.side_accounts.contains(&slot)
    }

    pub(crate) fn side_gone(&self, slot: &str) -> bool {
        self.position(slot)
            .is_some_and(|index| self.providers[index].plays_beside())
            && !self.side_stored(slot)
    }

    pub fn together(&self) -> Together {
        let main = self.provider_slug().filter(|_| !self.local_only);
        Together::read(main, &self.side_accounts, self.other_accounts)
    }

    pub fn playable_together(&self) -> Vec<&'static str> {
        let mut slots: Vec<&'static str> = Vec::new();
        for slot in self
            .provider_slug()
            .into_iter()
            .chain(self.side_accounts.iter().copied())
        {
            let kind = credentials::kind(slot);
            if !slots.iter().any(|known| credentials::kind(known) == kind) {
                slots.push(slot);
            }
        }
        slots
    }

    pub fn could_play_together(&self) -> Vec<&'static str> {
        let mut slots = self.playable_together();
        for provider in &self.providers {
            let kind = credentials::kind(provider.slug());
            let known = slots.iter().any(|known| credentials::kind(known) == kind);
            if provider.plays_beside() && !known {
                slots.push(provider.slug());
            }
        }
        slots
    }

    pub fn offers_sides(&self) -> bool {
        self.together() == Together::Ready
    }

    pub fn side_services(&self) -> String {
        let mut names: Vec<&'static str> = Vec::new();
        for provider in &self.providers {
            if provider.plays_beside() && !names.contains(&provider.name()) {
                names.push(provider.name());
            }
        }
        names.join(", ")
    }

    pub fn plays_beside(&self, link: &str) -> bool {
        self.read_link(link)
            .is_some_and(|(slot, linked)| side_songs::takes(&linked) && self.side_eligible(slot))
    }

    pub fn owner_of(&self, id: &TrackId) -> Option<Owner<'_>> {
        let provider = self.provider_for(id)?;
        let id = match id.side() {
            Some(side) => side.id.clone(),
            None => id.to_string(),
        };
        Some(Owner { provider, id })
    }

    pub(super) fn live_side(&self, slot: &str) -> Option<&Arc<Live>> {
        match &self.side_at(slot)?.state {
            SideState::Live(live) if live.api.alive() => Some(live),
            _ => None,
        }
    }

    pub(super) fn open(
        &self,
        index: usize,
        patience: Duration,
    ) -> impl Future<Output = Result<Option<Arc<Live>>>> + Send + use<> {
        self.clients.open(self.providers[index].clone(), patience)
    }

    pub(super) fn patience(&self) -> Duration {
        match self.all_services {
            true => LET_GO,
            false => Duration::ZERO,
        }
    }

    pub(super) fn follow_services(&mut self, cx: &mut Context<Self>) {
        let settings = self.settings.read(cx);
        let allowed = settings.all_services() && !settings.offline_mode();
        if std::mem::replace(&mut self.all_services, allowed) != allowed {
            cx.notify();
        }
        if !self.all_services {
            self.paces.drop_answers();
            self.release_sides(cx);
        }
    }

    pub(super) fn release_side(&mut self, index: usize) {
        self.sides.retain(|side| side.index != index);
    }

    pub(super) fn free_side(&mut self, index: usize) {
        self.sides
            .retain(|side| side.index != index || side.status() == SideStatus::Failed);
    }

    pub(super) fn release_sides(&mut self, cx: &mut Context<Self>) {
        if !self.sides.is_empty() {
            self.sides.clear();
            cx.notify();
        }
    }

    pub(super) fn joins_beside(&self, live: &Live, index: usize, cx: &App) -> bool {
        self.settings.read(cx).all_services()
            && !self.local_only
            && live.authenticated
            && self.providers[index].plays_beside()
            && self
                .resume
                .as_ref()
                .is_some_and(|resume| resume.index != index)
    }

    pub(super) fn seat_beside(&mut self, live: Arc<Live>, index: usize, cx: &mut Context<Self>) {
        let Some(resume) = self.resume.take() else {
            return;
        };
        self.active = Some(resume.index);
        self.state = resume.state;
        self.awaiting = None;
        self.look_up_sides();
        self.keep_spares();
        self.release_side(index);
        self.paces.forget(self.providers[index].slug());
        if self.all_services && matches!(self.state, SessionState::SignedIn(_)) {
            self.sides.push(Side {
                index,
                state: SideState::Live(live),
                attempt: 0,
                retry_at: cx.background_executor().now(),
                quiet: false,
                trouble: None,
                _task: Task::ready(()),
            });
        }
        let slot = self.providers[index].slug();
        let session = cx.entity().downgrade();
        let toast = Toast::new(Outcome::Done, "side-signed-in")
            .name(self.providers[index].name())
            .note("side-signed-in-note")
            .action("side-link-switch", move |cx| {
                session
                    .update(cx, |session, cx| {
                        if session.side_stored(slot) {
                            session.switch(slot, cx);
                        }
                    })
                    .ok();
            })
            .lasting();
        Toasts::post(toast, cx);
        cx.notify();
    }

    fn position(&self, slot: &str) -> Option<usize> {
        self.providers
            .iter()
            .position(|provider| provider.slug() == slot)
    }

    fn side_at(&self, slot: &str) -> Option<&Side> {
        self.sides
            .iter()
            .find(|side| self.providers[side.index].slug() == slot)
    }

    fn side_opened(
        &mut self,
        index: usize,
        opened: Result<Option<Arc<Live>>>,
        cx: &mut Context<Self>,
    ) {
        let name = self.providers[index].name();
        self.look_up_sides();
        let Some(side) = self.sides.iter_mut().find(|side| side.index == index) else {
            return;
        };
        let refused = || Err(anyhow!("{name} did not take the stored sign-in"));
        let opened = opened.and_then(|live| {
            live.filter(|live| live.authenticated)
                .map_or_else(refused, Ok)
        });
        match opened {
            Ok(live) => {
                side.state = SideState::Live(live);
                side.attempt = 0;
            }
            Err(error) => {
                log::warn!("session: cannot open {name} beside the main service: {error:#}");
                let first = side.attempt == 0;
                side.attempt += 1;
                let failure = Failure::new(&error);
                let lapsed = failure.problem == Some(SignInProblem::Credentials);
                let longest = BACKOFF.len() - 1;
                let wait = match lapsed {
                    true => BACKOFF[longest],
                    false => BACKOFF[side.attempt.min(longest)],
                };
                side.retry_at = cx.background_executor().now() + wait;
                side.state = SideState::Failed(failure);
                side.trouble = Some(SideTrouble::of(&error));
                if first && lapsed {
                    let toast = Toast::new(Outcome::Failed, "side-lapsed")
                        .name(name)
                        .open("toast-sign-in", Target::ProviderSettings)
                        .lasting();
                    Toasts::post(toast, cx);
                } else if first {
                    Toasts::with_detail(
                        Outcome::Failed,
                        "toast-restore-failed",
                        Some(name.into()),
                        format!("{error:#}"),
                        cx,
                    );
                }
            }
        }
        cx.notify();
    }

    fn side_checked(&mut self, index: usize, cx: &mut Context<Self>) {
        let provider = &self.providers[index];
        log::warn!(
            "session: {} wants a check before it opens beside the main service",
            provider.name()
        );
        let now = cx.background_executor().now();
        self.paces
            .refused(provider.slug(), SideTrouble::Checked, now);
        self.release_side(index);
        cx.notify();
    }

    fn finish_restores(&self) {
        let closed = self.clients.close();
        let by = quit_within(QUIT_WAIT).into();
        let finished = self
            .io
            .handle()
            .block_on(async { tokio::time::timeout_at(by, closed).await });
        if finished.is_err() {
            log::warn!("session: quitting before a service answered the sign-in");
        }
    }
}

#[cfg(test)]
impl Session {
    pub(crate) fn seat_side(
        &mut self,
        provider: Arc<dyn MusicProvider>,
        status: SideStatus,
        playback: Option<Arc<dyn PlaybackFactory>>,
        cx: &mut Context<Self>,
    ) {
        let slot = provider.slug();
        let known = self.active.map(|index| self.providers[index].slug()) != Some(slot);
        let index = match self.position(slot).filter(|_| known) {
            Some(index) => index,
            None => {
                let providers = &self.providers;
                self.sides
                    .retain(|side| providers[side.index].slug() != slot);
                self.providers.insert(0, provider);
                self.active = self.active.map(|index| index + 1);
                self.sides.iter_mut().for_each(|side| side.index += 1);
                0
            }
        };
        self.release_side(index);
        self.look_up_sides();
        let state = match status {
            SideStatus::Asleep => None,
            SideStatus::Waking => Some(SideState::Waking),
            SideStatus::Failed => Some(SideState::Failed(Failure::new(&anyhow!("refused")))),
            SideStatus::Live => playback.map(|playback| {
                let shop = logic::transfer::shop::Shop::new(Vec::new());
                SideState::Live(Arc::new(Live::seated(shop, playback)))
            }),
        };
        if let Some(state) = state {
            self.sides.push(Side {
                index,
                state,
                attempt: 1,
                retry_at: cx.background_executor().now() + Duration::from_secs(3600),
                quiet: false,
                trouble: None,
                _task: Task::ready(()),
            });
        }
        cx.notify();
    }

    pub(crate) fn refuse_side(&mut self, slot: &str, cx: &mut Context<Self>) {
        let index = self.position(slot);
        let refusal = anyhow::Error::new(music::SignInFailure(SignInProblem::Credentials));
        if let Some(side) = self.sides.iter_mut().find(|side| Some(side.index) == index) {
            side.state = SideState::Failed(Failure::new(&refusal));
            cx.notify();
        }
    }

    pub(crate) fn serve_side(&mut self, slot: &str, api: Arc<dyn music::MusicApi>) {
        let index = self.position(slot);
        let side = self.sides.iter_mut().find(|side| Some(side.index) == index);
        if let Some(side) = side
            && let SideState::Live(live) = &side.state
        {
            side.state = SideState::Live(Arc::new(Live::seated(api, live.playback.clone())));
        }
    }

    pub(crate) fn serve_side_with(
        &mut self,
        slot: &str,
        api: Arc<dyn music::MusicApi>,
        features: music::Features,
    ) {
        self.serve_side(slot, api);
        let index = self.position(slot);
        let side = self.sides.iter_mut().find(|side| Some(side.index) == index);
        if let Some(SideState::Live(live)) = side.map(|side| &mut side.state)
            && let Some(live) = Arc::get_mut(live)
        {
            live.features = features;
        }
    }

    pub(crate) fn hand_side_over(
        &mut self,
        slot: &str,
        owner: &str,
        api: Arc<dyn music::MusicApi>,
        features: music::Features,
        cx: &mut Context<Self>,
    ) {
        self.serve_side_with(slot, api, features);
        let index = self.position(slot);
        let side = self.sides.iter_mut().find(|side| Some(side.index) == index);
        if let Some(SideState::Live(live)) = side.map(|side| &mut side.state)
            && let Some(live) = Arc::get_mut(live)
        {
            live.profile.id = owner.to_owned();
        }
        cx.notify();
    }

    pub(crate) fn lose_side(&mut self, slot: &str, cx: &mut Context<Self>) {
        self.side_accounts.retain(|stored| *stored != slot);
        self.unseat_side(slot, cx);
    }

    pub(crate) fn unseat_side(&mut self, slot: &str, cx: &mut Context<Self>) {
        if let Some(index) = self.position(slot) {
            self.release_side(index);
            cx.notify();
        }
    }

    pub(crate) fn side_wakes(&self, slot: &str) -> usize {
        let index = self.position(slot);
        self.wakes
            .iter()
            .filter(|woken| Some(**woken) == index)
            .count()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Mutex, Weak};

    use gpui::{AppContext as _, Entity, TestAppContext};
    use logic::transfer::shop::{Fault, Shop, numbered};
    use music::{
        AccountChoice, Features, Identity, InputSource, ItemId, PlaybackConfig, PlaybackEvents,
        Player, PromptSink, ProviderSession, Shape, SideId, SignIn, UserProfile,
    };
    use storage::{Cache, Database};
    use tokio::sync::Semaphore;

    use super::*;
    use crate::session::{Opening, SessionEvent};

    #[test]
    fn all_services_works_only_with_a_second_service_beside_the_main_one() {
        let sides: &[&str] = &["soundcloud"];
        let cases = [
            (Some("spotify"), sides, true, Together::Ready),
            (None, &[][..], false, Together::SignIn),
            (Some("spotify"), &[][..], true, Together::SignIn),
            (Some("soundcloud"), sides, true, Together::SwitchFirst),
            (None, sides, true, Together::SwitchFirst),
            (Some("soundcloud"), sides, false, Together::Alone),
        ];
        for (main, sides, others, expected) in cases {
            assert_eq!(Together::read(main, sides, others), expected, "{main:?}");
        }
    }

    #[test]
    fn a_switch_that_cannot_work_is_disabled_unless_it_is_on() {
        let cases = [
            (Together::Ready, false, true, true),
            (Together::SwitchFirst, false, false, true),
            (Together::SwitchFirst, true, true, true),
            (Together::SignIn, false, false, false),
            (Together::SignIn, true, true, true),
            (Together::Alone, false, false, false),
        ];
        for (together, on, operable, in_menu) in cases {
            assert_eq!(together.operable(on), operable, "{together:?} {on}");
            assert_eq!(together.in_menu(on), in_menu, "{together:?} {on}");
        }
    }
    use crate::{AppSettings, Io, Library, Transfer, TransferSource, TransferStage};

    const OPEN: usize = 1 << 10;

    enum Answer {
        Nothing,
        Fault(Fault),
        Check,
    }

    struct Service {
        slug: &'static str,
        stored: AtomicBool,
        guest: AtomicBool,
        restores: AtomicUsize,
        running: AtomicUsize,
        crowded: AtomicBool,
        sign_ins: AtomicUsize,
        sign_outs: AtomicUsize,
        reads: AtomicUsize,
        channel: Mutex<&'static str>,
        clients: Mutex<Vec<Weak<Shop>>>,
        answers: Mutex<VecDeque<Answer>>,
        gate: Semaphore,
    }

    struct Silent;

    impl PlaybackFactory for Silent {
        fn start(&self, _: PlaybackConfig) -> (Box<dyn Player>, Box<dyn PlaybackEvents>) {
            panic!("a session plays nothing")
        }
    }

    impl Service {
        fn new(slug: &'static str) -> Arc<Self> {
            Arc::new(Self {
                slug,
                stored: AtomicBool::new(true),
                guest: AtomicBool::new(false),
                restores: AtomicUsize::new(0),
                running: AtomicUsize::new(0),
                crowded: AtomicBool::new(false),
                sign_ins: AtomicUsize::new(0),
                sign_outs: AtomicUsize::new(0),
                reads: AtomicUsize::new(0),
                channel: Mutex::new("a"),
                clients: Mutex::default(),
                answers: Mutex::default(),
                gate: Semaphore::new(OPEN),
            })
        }

        fn shut(&self) {
            self.gate.forget_permits(OPEN);
        }

        fn let_through(&self) {
            self.gate.add_permits(OPEN);
        }

        fn restores(&self) -> usize {
            self.restores.load(Ordering::SeqCst)
        }

        fn running(&self) -> usize {
            self.running.load(Ordering::SeqCst)
        }

        fn living(&self) -> Vec<Arc<Shop>> {
            let clients = self.clients.lock().unwrap();
            clients.iter().filter_map(Weak::upgrade).collect()
        }

        fn answers(&self, answer: Answer) {
            self.answers.lock().unwrap().push_back(answer);
        }

        fn session(&self) -> ProviderSession {
            let shop = Shop::new(numbered("t", 1));
            self.clients.lock().unwrap().push(Arc::downgrade(&shop));
            ProviderSession {
                profile: UserProfile {
                    id: self.slug.into(),
                    display_name: self.slug.into(),
                    avatar: None,
                },
                api: shop,
                playback: Arc::new(Silent),
                shape: Shape::Saved,
                authenticated: true,
                features: Features::default(),
            }
        }
    }

    #[async_trait::async_trait]
    impl MusicProvider for Service {
        fn name(&self) -> &'static str {
            self.slug
        }

        fn slug(&self) -> &'static str {
            self.slug
        }

        fn plays_beside(&self) -> bool {
            matches!(self.slug, "soundcloud" | "youtube")
        }

        fn sign_in_options(&self) -> Vec<SignIn> {
            vec![SignIn::Secret]
        }

        fn stored(&self) -> bool {
            self.reads.fetch_add(1, Ordering::SeqCst);
            self.stored.load(Ordering::SeqCst)
        }

        fn stored_guest(&self) -> bool {
            self.guest.load(Ordering::SeqCst)
        }

        async fn restore(&self) -> Result<Option<ProviderSession>> {
            self.restores.fetch_add(1, Ordering::SeqCst);
            let others = self.running.fetch_add(1, Ordering::SeqCst);
            if others > 0 || !self.living().is_empty() {
                self.crowded.store(true, Ordering::SeqCst);
            }
            self.gate.acquire().await?.forget();
            self.gate.add_permits(1);
            self.running.fetch_sub(1, Ordering::SeqCst);
            let answer = self.answers.lock().unwrap().pop_front();
            match answer {
                Some(Answer::Nothing) => Ok(None),
                Some(Answer::Fault(fault)) => Err(fault.error()),
                Some(Answer::Check) => {
                    let check = challenge::Challenge {
                        url: "https://check.example".to_owned(),
                        landing: "check.example".to_owned(),
                        domain: "check.example".to_owned(),
                        proof: "passed".to_owned(),
                        script: None,
                        agent: None,
                        provider: self.slug,
                    };
                    let passed = challenge::pass(check).await;
                    Ok(passed.map(|_| self.session()))
                }
                None => Ok(Some(self.session())),
            }
        }

        async fn sign_in(
            &self,
            _: SignIn,
            _: PromptSink,
            _: InputSource,
        ) -> Result<ProviderSession> {
            self.sign_ins.fetch_add(1, Ordering::SeqCst);
            if self.running() > 0 {
                self.crowded.store(true, Ordering::SeqCst);
            }
            self.stored.store(true, Ordering::SeqCst);
            Ok(self.session())
        }

        fn identities(&self) -> Vec<Identity> {
            let active = *self.channel.lock().unwrap();
            ["a", "b"]
                .map(|id| Identity {
                    account: AccountChoice {
                        id: id.to_owned(),
                        name: id.to_owned(),
                        detail: None,
                    },
                    active: id == active,
                })
                .to_vec()
        }

        fn choose_identity(&self, id: &str) -> Result<()> {
            let known = ["a", "b"].into_iter().find(|known| *known == id);
            *self.channel.lock().unwrap() = known.ok_or_else(|| anyhow!("no such channel"))?;
            Ok(())
        }

        fn sign_out(&self) {
            self.sign_outs.fetch_add(1, Ordering::SeqCst);
            self.stored.store(false, Ordering::SeqCst);
        }
    }

    struct Bench {
        session: Entity<Session>,
        settings: Entity<AppSettings>,
        spotify: Arc<Service>,
        cloud: Arc<Service>,
        tube: Arc<Service>,
        deezer: Arc<Service>,
        io: Io,
        root: tempfile::TempDir,
    }

    impl Bench {
        fn new(cx: &mut TestAppContext) -> Self {
            let bench = Self::off(cx);
            bench.set(true, cx);
            bench
        }

        fn both(cx: &mut TestAppContext) -> Self {
            let bench = Self::among(true, cx);
            bench.set(true, cx);
            bench
        }

        fn off(cx: &mut TestAppContext) -> Self {
            Self::among(false, cx)
        }

        fn among(tubes: bool, cx: &mut TestAppContext) -> Self {
            rustls::crypto::ring::default_provider()
                .install_default()
                .ok();
            cx.executor().allow_parking();
            let root = tempfile::tempdir().unwrap();
            let io = Io::new().unwrap();
            cx.update(|cx| cx.set_global(io.clone()));
            let spotify = Service::new("spotify");
            let cloud = Service::new("soundcloud");
            let tube = Service::new("youtube");
            let deezer = Service::new("deezer");
            let files = Service::new("files");
            files.stored.store(false, Ordering::SeqCst);
            let settings = cx.new(|_| AppSettings::scratch(root.path()));
            let mut services: Vec<Arc<dyn MusicProvider>> =
                vec![spotify.clone(), cloud.clone(), deezer.clone()];
            if tubes {
                services.push(tube.clone());
            }
            let session =
                cx.new(|cx| Session::new(services, files, settings.clone(), io.clone(), cx));
            let bench = Self {
                session,
                settings,
                spotify,
                cloud,
                tube,
                deezer,
                io,
                root,
            };
            bench.act(cx, |session, cx| session.restore(cx));
            bench.main_is("spotify", cx);
            bench
        }

        fn act<T>(
            &self,
            cx: &mut TestAppContext,
            change: impl FnOnce(&mut Session, &mut Context<Session>) -> T,
        ) -> T {
            let answer = self.session.update(cx, change);
            cx.run_until_parked();
            answer
        }

        fn set(&self, on: bool, cx: &mut TestAppContext) {
            self.settings
                .update(cx, |settings, cx| settings.set_all_services(on, cx));
            cx.run_until_parked();
        }

        fn wake(&self, cx: &mut TestAppContext) -> SideStatus {
            self.act(cx, |session, cx| session.wake_side("soundcloud", cx))
        }

        fn status(&self, cx: &mut TestAppContext) -> SideStatus {
            self.session
                .read_with(cx, |session, _| session.side_status("soundcloud"))
        }

        fn until(&self, cx: &mut TestAppContext, met: impl Fn(&Session) -> bool) {
            let start = std::time::Instant::now();
            while start.elapsed() < Duration::from_secs(30) {
                cx.run_until_parked();
                if self.session.read_with(cx, |session, _| met(session)) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            panic!("the session never got there");
        }

        fn turns(&self, status: SideStatus, cx: &mut TestAppContext) {
            self.until(cx, |session| session.side_status("soundcloud") == status);
        }

        fn main_is(&self, slug: &str, cx: &mut TestAppContext) {
            self.until(cx, |session| {
                session.provider_slug() == Some(slug)
                    && matches!(session.state(), SessionState::SignedIn(_))
            });
        }

        fn waking(cx: &mut TestAppContext) -> Self {
            let bench = Self::new(cx);
            bench.cloud.shut();
            assert_eq!(bench.wake(cx), SideStatus::Waking);
            bench.until(cx, |_| bench.cloud.running() == 1);
            bench
        }

        fn awake(cx: &mut TestAppContext) -> Self {
            let bench = Self::new(cx);
            assert_eq!(bench.wake(cx), SideStatus::Waking);
            bench.turns(SideStatus::Live, cx);
            bench
        }

        fn settle(&self, cx: &mut TestAppContext) {
            self.until(cx, |_| self.cloud.running() == 0);
            self.settle_for(Duration::from_millis(30), cx);
        }

        fn settle_for(&self, wait: Duration, cx: &mut TestAppContext) {
            cx.run_until_parked();
            std::thread::sleep(wait);
            cx.run_until_parked();
        }

        fn main_untouched(&self, cx: &mut TestAppContext) {
            self.session.read_with(cx, |session, cx| {
                assert!(
                    matches!(session.state(), SessionState::SignedIn(it) if it.id == "spotify")
                );
                assert_eq!(session.provider_slug(), Some("spotify"));
                assert!(session.error.is_none());
                assert!(session.passed.is_empty());
                assert!(session.client().is_some());
                assert_eq!(self.settings.read(cx).provider(), Some("spotify"));
            });
            assert_eq!(self.spotify.restores(), 1);
            assert_eq!(self.spotify.sign_outs.load(Ordering::SeqCst), 0);
        }

        fn one_at_a_time(&self) {
            assert!(!self.cloud.crowded.load(Ordering::SeqCst));
            assert!(self.cloud.living().len() < 2);
        }

        fn song() -> TrackId {
            TrackId::Side(Arc::new(SideId {
                slot: "soundcloud".into(),
                id: "123".into(),
            }))
        }
    }

    #[gpui::test]
    fn a_side_woken_by_a_search_opens_no_check_and_can_be_woken_aloud(cx: &mut TestAppContext) {
        let bench = Bench::new(cx);
        let resting = |cx: &mut TestAppContext| {
            bench.session.read_with(cx, |session, cx| {
                let now = cx.background_executor().now();
                session.paces.resting("soundcloud", now)
            })
        };
        let hush = |cx: &mut TestAppContext| {
            bench.act(cx, |session, cx| {
                session.wake_side_quietly("soundcloud", cx)
            })
        };
        bench.cloud.answers(Answer::Check);
        assert_eq!(hush(cx), SideStatus::Waking);
        bench.until(cx, |session| {
            session.side_status("soundcloud") == SideStatus::Asleep
        });
        assert_eq!(resting(cx), Some(SideTrouble::Checked));

        bench.cloud.shut();
        bench.cloud.answers(Answer::Check);
        assert_eq!(hush(cx), SideStatus::Waking);
        bench.until(cx, |_| bench.cloud.running() == 1);
        assert_eq!(bench.wake(cx), SideStatus::Waking);
        bench.cloud.let_through();
        bench.until(cx, |session| session.side("soundcloud").is_some());
        assert_eq!(bench.cloud.restores(), 3);
    }

    #[gpui::test]
    fn a_search_asks_the_services_that_can_play_beside_the_main_one(cx: &mut TestAppContext) {
        let bench = Bench::off(cx);
        let seats = |cx: &mut TestAppContext| {
            let seats = bench
                .session
                .read_with(cx, |session, _| session.search_sides());
            seats.into_iter().map(|seat| seat.slot).collect::<Vec<_>>()
        };
        assert!(seats(cx).is_empty());
        assert_eq!(bench.cloud.restores(), 0);
        bench.set(true, cx);
        assert_eq!(seats(cx), ["soundcloud"]);
        bench.cloud.guest.store(true, Ordering::SeqCst);
        bench.act(cx, |session, _| session.look_up_sides());
        assert!(seats(cx).is_empty());
        bench.cloud.guest.store(false, Ordering::SeqCst);
        bench.act(cx, |session, _| session.look_up_sides());
        bench.act(cx, |session, cx| session.switch("soundcloud", cx));
        bench.main_is("soundcloud", cx);
        assert!(seats(cx).is_empty());
    }

    #[gpui::test]
    fn nothing_wakes_while_the_switch_is_off(cx: &mut TestAppContext) {
        let bench = Bench::off(cx);
        assert_eq!(bench.wake(cx), SideStatus::Asleep);
        bench.settle(cx);
        assert_eq!(bench.cloud.restores(), 0);
        bench.session.read_with(cx, |session, _| {
            assert_eq!(session.sides.capacity(), 0);
            assert!(session.quit.is_none());
            assert!(!session.side_eligible("soundcloud"));
        });
        bench.set(true, cx);
        bench.settle(cx);
        assert_eq!(bench.cloud.restores(), 0);
        bench.main_untouched(cx);
    }

    #[gpui::test]
    fn a_side_opens_once_beside_the_main_service(cx: &mut TestAppContext) {
        let bench = Bench::waking(cx);
        assert_eq!(bench.wake(cx), SideStatus::Waking);
        bench.cloud.let_through();
        bench.turns(SideStatus::Live, cx);
        assert_eq!(bench.wake(cx), SideStatus::Live);
        assert_eq!(bench.cloud.restores(), 1);
        bench.session.read_with(cx, |session, _| {
            let side = session.side("soundcloud").unwrap();
            assert_eq!(side.profile.id, "soundcloud");
            assert!(session.side_playback("soundcloud").is_some());
            assert!(session.side("deezer").is_none());
            let Some(Opening::Live(api, _, _)) = session.opening("soundcloud") else {
                panic!("a live side is opened again");
            };
            assert!(Arc::ptr_eq(&api, &side.api));
        });
        bench.main_untouched(cx);
        bench.one_at_a_time();
    }

    fn lives(bench: &Bench, slot: &str, cx: &mut TestAppContext) {
        bench.act(cx, |session, cx| session.wake_side(slot, cx));
        bench.until(cx, |session| session.side_status(slot) == SideStatus::Live);
    }

    #[gpui::test]
    fn two_sides_live_beside_the_main_service_without_touching_each_other(cx: &mut TestAppContext) {
        let bench = Bench::both(cx);
        for slot in ["soundcloud", "youtube"] {
            lives(&bench, slot, cx);
        }
        assert_eq!((bench.cloud.restores(), bench.tube.restores()), (1, 1));
        bench.session.read_with(cx, |session, _| {
            assert_eq!(session.side_services(), "soundcloud, youtube");
            for slot in ["soundcloud", "youtube"] {
                assert_eq!(session.side(slot).unwrap().profile.id, slot);
                let id = TrackId::from(format!("side:{slot}:7"));
                assert_eq!(session.owner_of(&id).unwrap().provider.slug(), slot);
            }
        });
        bench.main_untouched(cx);

        bench.act(cx, |session, cx| session.forget("youtube", cx));
        bench.session.read_with(cx, |session, _| {
            assert_eq!(session.side_status("youtube"), SideStatus::Asleep);
            assert!(session.side_gone("youtube") && !session.side_gone("soundcloud"));
            assert_eq!(session.side_status("soundcloud"), SideStatus::Live);
        });
        assert!(bench.cloud.stored());
        bench.main_untouched(cx);
    }

    #[gpui::test]
    fn a_search_asks_two_sides_in_one_order_and_no_guest(cx: &mut TestAppContext) {
        let bench = Bench::both(cx);
        let seats = |cx: &mut TestAppContext| {
            let seats = bench
                .session
                .read_with(cx, |session, _| session.search_sides());
            seats.into_iter().map(|seat| seat.slot).collect::<Vec<_>>()
        };
        assert_eq!(seats(cx), ["soundcloud", "youtube"]);
        lives(&bench, "youtube", cx);
        assert_eq!(seats(cx), ["soundcloud", "youtube"]);
        bench.tube.guest.store(true, Ordering::SeqCst);
        bench.act(cx, |session, _| session.look_up_sides());
        assert_eq!(seats(cx), ["soundcloud"]);
        assert!(
            bench
                .session
                .read_with(cx, |session, _| session.side_services().contains("youtube"))
        );
    }

    #[gpui::test]
    fn a_side_whose_network_is_blocked_needs_a_break_and_is_not_lost(cx: &mut TestAppContext) {
        let bench = Bench::both(cx);
        for (fault, trouble) in [
            (Fault::Blocked, SideTrouble::Resting),
            (Fault::Busy, SideTrouble::Resting),
            (Fault::Offline, SideTrouble::Unreachable),
            (Fault::Refused, SideTrouble::Unreachable),
        ] {
            bench.tube.answers(Answer::Fault(fault));
            bench.act(cx, |session, cx| {
                session.wake_side_quietly("youtube", cx);
            });
            bench.until(cx, |session| {
                session.side_status("youtube") == SideStatus::Failed
            });
            bench.session.read_with(cx, |session, _| {
                assert_eq!(session.side_trouble("youtube"), trouble, "{fault:?}")
            });
            cx.executor().advance_clock(Duration::from_secs(300));
        }
        lives(&bench, "youtube", cx);
        assert_eq!(bench.tube.restores(), 5);
        assert_eq!(bench.cloud.restores(), 0);
        bench.main_untouched(cx);
    }

    #[gpui::test]
    fn another_channel_starts_with_no_answers_of_the_last_one(cx: &mut TestAppContext) {
        let bench = Bench::both(cx);
        bench.act(cx, |session, cx| {
            let now = cx.background_executor().now();
            for slot in ["youtube", "soundcloud"] {
                session
                    .paces
                    .answered(slot, "night".to_owned(), Arc::default());
                session.paces.refused(slot, SideTrouble::Resting, now);
            }
            session.switch_identity("youtube", "b", cx).unwrap();
        });
        bench.act(cx, |session, cx| {
            let now = cx.background_executor().now();
            assert!(session.paces.known("youtube", "night").is_none());
            assert_eq!(session.paces.resting("youtube", now), None);
            assert!(session.paces.known("soundcloud", "night").is_some());
        });
    }

    #[gpui::test]
    fn one_side_that_fails_leaves_the_other(cx: &mut TestAppContext) {
        let bench = Bench::both(cx);
        bench.tube.answers(Answer::Fault(Fault::SignedOut));
        lives(&bench, "soundcloud", cx);
        bench.act(cx, |session, cx| session.wake_side("youtube", cx));
        bench.until(cx, |session| {
            session.side_status("youtube") == SideStatus::Failed
        });
        assert_eq!(bench.status(cx), SideStatus::Live);
        assert!(bench.tube.stored());
        assert_eq!(bench.tube.sign_outs.load(Ordering::SeqCst), 0);
        bench.main_untouched(cx);
        bench.one_at_a_time();
    }

    #[gpui::test]
    fn either_of_two_sides_can_be_the_main_service(cx: &mut TestAppContext) {
        let bench = Bench::both(cx);
        for (main, beside) in [("youtube", "soundcloud"), ("soundcloud", "youtube")] {
            bench.act(cx, |session, cx| session.switch(main, cx));
            bench.main_is(main, cx);
            bench.session.read_with(cx, |session, _| {
                assert_eq!(session.together(), Together::Ready);
                assert!(!session.side_eligible(main) && session.side_eligible(beside));
            });
            lives(&bench, beside, cx);
        }
        for service in [&bench.cloud, &bench.tube] {
            assert!(!service.crowded.load(Ordering::SeqCst));
            assert_eq!(service.living().len(), 1);
        }
    }

    #[gpui::test]
    fn a_guest_of_the_second_side_is_not_taken(cx: &mut TestAppContext) {
        let bench = Bench::both(cx);
        bench.tube.guest.store(true, Ordering::SeqCst);
        let status = bench.act(cx, |session, cx| session.wake_side("youtube", cx));
        assert_eq!(status, SideStatus::Asleep);
        assert_eq!(bench.tube.restores(), 0);
        lives(&bench, "soundcloud", cx);
    }

    #[gpui::test]
    fn with_the_switch_off_the_second_side_is_a_main_service_as_before(cx: &mut TestAppContext) {
        let bench = Bench::among(true, cx);
        bench.act(cx, |session, cx| session.switch("youtube", cx));
        bench.main_is("youtube", cx);
        bench.act(cx, |session, cx| {
            session.switch_identity("youtube", "b", cx).unwrap()
        });
        bench.main_is("youtube", cx);
        assert_eq!(bench.tube.restores(), 2);

        bench
            .settings
            .update(cx, |settings, cx| settings.set_offline_mode(true, cx));
        bench.act(cx, |session, cx| session.go_offline(cx));
        bench
            .settings
            .update(cx, |settings, cx| settings.set_offline_mode(false, cx));
        bench.act(cx, |session, cx| session.restore_if_offline(cx));
        bench.main_is("youtube", cx);
        assert_eq!(bench.tube.restores(), 3);

        bench.act(cx, |session, cx| {
            session.sign_in("youtube", SignIn::Secret, cx)
        });
        bench.until(cx, |_| bench.tube.sign_ins.load(Ordering::SeqCst) == 1);
        bench.main_is("youtube", cx);
        bench.until(cx, |_| bench.tube.living().len() == 1);
        assert_eq!(bench.tube.sign_outs.load(Ordering::SeqCst), 0);
        assert_eq!(bench.cloud.restores(), 0);
        bench.act(cx, |session, cx| session.sign_out(cx));
        bench.main_is("spotify", cx);
        assert!(!bench.tube.stored());
    }

    #[gpui::test]
    fn a_side_song_belongs_to_its_own_service(cx: &mut TestAppContext) {
        let bench = Bench::new(cx);
        bench.session.read_with(cx, |session, _| {
            assert_eq!(session.track_slug(&Bench::song()), Some("soundcloud"));
            let owner = session.owner_of(&Bench::song()).unwrap();
            assert_eq!(owner.provider.slug(), "soundcloud");
            assert_eq!(owner.id, "123");
            let main = session.owner_of(&TrackId::from("abc")).unwrap();
            assert_eq!((main.provider.slug(), &*main.id), ("spotify", "abc"));
            let gone = TrackId::from("side:nowhere:1");
            assert!(session.owner_of(&gone).is_none());
        });
        assert_eq!(bench.cloud.restores(), 0);
    }

    #[gpui::test]
    fn a_refused_side_leaves_the_main_service_alone(cx: &mut TestAppContext) {
        let bench = Bench::new(cx);
        bench.cloud.answers(Answer::Fault(Fault::SignedOut));
        bench.wake(cx);
        bench.turns(SideStatus::Failed, cx);
        bench.main_untouched(cx);
        cx.executor().advance_clock(Duration::from_secs(299));
        assert_eq!(bench.wake(cx), SideStatus::Failed);
        assert_eq!(bench.cloud.restores(), 1);
        assert_eq!(bench.cloud.sign_outs.load(Ordering::SeqCst), 0);
        assert!(bench.cloud.stored());

        cx.executor().advance_clock(Duration::from_secs(1));
        assert_eq!(bench.wake(cx), SideStatus::Waking);
        bench.turns(SideStatus::Live, cx);
        assert_eq!(bench.cloud.restores(), 2);
        bench.main_untouched(cx);
    }

    #[gpui::test]
    fn a_press_tries_a_refused_side_again_and_an_automatic_wake_does_not(cx: &mut TestAppContext) {
        let bench = Bench::new(cx);
        let refused = |cx: &mut TestAppContext| {
            bench
                .session
                .read_with(cx, |session, _| session.side_refused("soundcloud"))
        };
        let error = |cx: &mut TestAppContext| {
            bench.session.read_with(cx, |session, _| {
                let mut infos = session.providers();
                infos.find(|info| info.slug == "soundcloud").unwrap().error
            })
        };
        let press = |cx: &mut TestAppContext| {
            bench.act(cx, |session, cx| session.wake_side_now("soundcloud", cx))
        };
        for fault in [Fault::SignedOut, Fault::SignedOut, Fault::Offline] {
            bench.cloud.answers(Answer::Fault(fault));
        }
        for (restores, lapsed) in [(1, true), (2, true), (3, false)] {
            assert_eq!(press(cx), SideStatus::Waking);
            bench.turns(SideStatus::Failed, cx);
            assert_eq!(refused(cx), lapsed);
            assert_eq!(error(cx).is_some(), lapsed);
            assert_eq!(bench.wake(cx), SideStatus::Failed);
            assert_eq!(bench.cloud.restores(), restores);
        }
        assert_eq!(press(cx), SideStatus::Waking);
        bench.turns(SideStatus::Live, cx);
        assert_eq!(press(cx), SideStatus::Live);
        assert_eq!(bench.cloud.restores(), 4);
        bench.main_untouched(cx);
        bench.one_at_a_time();
    }

    #[gpui::test]
    fn a_cancelled_sign_in_still_tells_that_the_old_one_lapsed(cx: &mut TestAppContext) {
        let bench = Bench::new(cx);
        bench.cloud.answers(Answer::Fault(Fault::SignedOut));
        bench.wake(cx);
        bench.turns(SideStatus::Failed, cx);
        let refused = |cx: &mut TestAppContext| {
            bench
                .session
                .read_with(cx, |session, _| session.side_refused("soundcloud"))
        };
        bench.session.update(cx, |session, cx| {
            session.sign_in("soundcloud", SignIn::Secret, cx);
            session.cancel_sign_in(cx);
        });
        assert!(refused(cx));
        bench.main_untouched(cx);
        bench.act(cx, |session, cx| {
            session.sign_in("soundcloud", SignIn::Secret, cx)
        });
        bench.turns(SideStatus::Live, cx);
        assert!(!refused(cx));
        bench.main_untouched(cx);
    }

    #[gpui::test]
    fn a_side_out_of_reach_is_tried_again_only_later(cx: &mut TestAppContext) {
        let bench = Bench::new(cx);
        bench.cloud.answers(Answer::Fault(Fault::Offline));
        bench.cloud.answers(Answer::Nothing);
        bench.wake(cx);
        bench.turns(SideStatus::Failed, cx);
        assert_eq!(bench.wake(cx), SideStatus::Failed);
        assert_eq!(bench.cloud.restores(), 1);
        cx.executor().advance_clock(BACKOFF[1]);
        assert_eq!(bench.wake(cx), SideStatus::Waking);
        bench.turns(SideStatus::Failed, cx);
        cx.executor().advance_clock(BACKOFF[1]);
        assert_eq!(bench.wake(cx), SideStatus::Failed);
        cx.executor().advance_clock(BACKOFF[2]);
        assert_eq!(bench.wake(cx), SideStatus::Waking);
        bench.turns(SideStatus::Live, cx);
        assert_eq!(bench.cloud.restores(), 3);
        bench.main_untouched(cx);
        bench.one_at_a_time();
    }

    #[gpui::test]
    fn a_side_that_failed_is_tried_at_once_when_it_is_asked_for_again(cx: &mut TestAppContext) {
        let bench = Bench::new(cx);
        let hush = |cx: &mut TestAppContext| {
            bench.act(cx, |session, cx| {
                session.wake_side_quietly("soundcloud", cx)
            })
        };
        bench.cloud.answers(Answer::Fault(Fault::Offline));
        hush(cx);
        bench.turns(SideStatus::Failed, cx);
        assert_eq!(hush(cx), SideStatus::Failed);
        bench.act(cx, |session, cx| session.excuse_side("soundcloud", cx));
        assert_eq!(hush(cx), SideStatus::Waking);
        bench.turns(SideStatus::Live, cx);
        assert_eq!(bench.cloud.restores(), 2);
        bench.main_untouched(cx);
    }

    #[gpui::test]
    fn only_a_stored_account_of_an_admitted_service_may_wake(cx: &mut TestAppContext) {
        let bench = Bench::new(cx);
        let eligible = |slot: &'static str, cx: &mut TestAppContext| {
            bench
                .session
                .read_with(cx, |session, _| session.side_eligible(slot))
        };
        assert!(eligible("soundcloud", cx));
        assert!(!eligible("spotify", cx));
        assert!(!eligible("deezer", cx));
        assert!(!eligible("nowhere", cx));
        bench.cloud.guest.store(true, Ordering::SeqCst);
        assert_eq!(bench.wake(cx), SideStatus::Asleep);
        bench.cloud.guest.store(false, Ordering::SeqCst);
        bench.cloud.stored.store(false, Ordering::SeqCst);
        assert_eq!(bench.wake(cx), SideStatus::Asleep);
        bench.cloud.stored.store(true, Ordering::SeqCst);
        bench.act(cx, |session, cx| session.use_local(cx));
        assert_eq!(bench.wake(cx), SideStatus::Asleep);
        assert_eq!(bench.cloud.restores(), 0);
        assert_eq!(bench.deezer.restores(), 0);
    }

    #[gpui::test]
    fn what_is_drawn_reads_no_stored_account(cx: &mut TestAppContext) {
        let bench = Bench::off(cx);
        let told = |bench: &Bench, cx: &mut TestAppContext| {
            let reads = || {
                let services = [&bench.spotify, &bench.cloud, &bench.deezer];
                services.map(|service| service.reads.load(Ordering::SeqCst))
            };
            let before = reads();
            let told = bench.session.read_with(cx, |session, _| {
                (
                    session.side_stored("soundcloud"),
                    session.side_eligible("soundcloud"),
                    session.offers_sides(),
                )
            });
            assert_eq!(reads(), before);
            told
        };
        assert_eq!(told(&bench, cx), (true, false, true));
        bench.set(true, cx);
        assert_eq!(told(&bench, cx), (true, true, true));
        bench.session.read_with(cx, |session, _| {
            assert_eq!(session.side_services(), "soundcloud");
        });
        bench.act(cx, |session, cx| session.switch("soundcloud", cx));
        bench.main_is("soundcloud", cx);
        assert_eq!(told(&bench, cx), (true, false, false));
        bench.act(cx, |session, cx| session.switch("spotify", cx));
        bench.main_is("spotify", cx);
        bench.act(cx, |session, cx| session.forget("soundcloud", cx));
        assert_eq!(told(&bench, cx), (false, false, false));
        bench.act(cx, |session, cx| {
            session.sign_in("soundcloud", SignIn::Secret, cx)
        });
        bench.turns(SideStatus::Live, cx);
        assert_eq!(told(&bench, cx), (true, true, true));
    }

    #[gpui::test]
    fn a_sign_in_beside_the_main_service_leaves_it_alone(cx: &mut TestAppContext) {
        let bench = Bench::new(cx);
        bench.cloud.stored.store(false, Ordering::SeqCst);
        let events = Arc::new(AtomicUsize::new(0));
        let heard = events.clone();
        cx.update(|cx| {
            cx.subscribe(&bench.session, move |_, _: &SessionEvent, _| {
                heard.fetch_add(1, Ordering::SeqCst);
            })
            .detach();
        });
        bench.act(cx, |session, cx| {
            session.sign_in("soundcloud", SignIn::Secret, cx)
        });
        bench.turns(SideStatus::Live, cx);
        bench.main_untouched(cx);
        assert_eq!(events.load(Ordering::SeqCst), 0);
        assert_eq!(bench.cloud.restores(), 0);
        assert!(bench.cloud.stored());
        assert_eq!(bench.cloud.living().len(), 1);

        let toast = cx.update(|cx| {
            let toasts = Toasts::entity(cx);
            let toasts = toasts.read(cx);
            let told = |toast: &&Toast| toast.key == "side-signed-in";
            toasts.shown().iter().find(told).cloned()
        });
        cx.update(|cx| toast.unwrap().action.unwrap().run(cx));
        bench.main_is("soundcloud", cx);
        assert_eq!(bench.cloud.restores(), 0);
        bench.one_at_a_time();
    }

    #[gpui::test]
    fn a_sign_in_while_the_main_service_is_out_of_reach_waits_for_it(cx: &mut TestAppContext) {
        let bench = Bench::new(cx);
        let failure = Failure::new(&Fault::Offline.error());
        bench.act(cx, |session, _| {
            session.state = SessionState::Offline(failure.clone());
        });
        bench.act(cx, |session, cx| {
            session.sign_in("soundcloud", SignIn::Secret, cx)
        });
        bench.until(cx, |session| !session.is_pending());
        bench.session.read_with(cx, |session, _| {
            assert_eq!(session.state(), &SessionState::Offline(failure));
            assert_eq!(session.provider_slug(), Some("spotify"));
        });
        assert_eq!(bench.status(cx), SideStatus::Asleep);
        assert!(bench.cloud.stored());
    }

    #[gpui::test]
    fn a_sign_in_with_the_switch_off_takes_over(cx: &mut TestAppContext) {
        let bench = Bench::off(cx);
        bench.act(cx, |session, cx| {
            session.sign_in("soundcloud", SignIn::Secret, cx)
        });
        bench.main_is("soundcloud", cx);
        assert_eq!(bench.status(cx), SideStatus::Asleep);
        bench.set(true, cx);
        bench.act(cx, |session, cx| {
            session.sign_in("deezer", SignIn::Secret, cx)
        });
        bench.main_is("deezer", cx);
    }

    #[gpui::test]
    fn a_sign_in_gives_up_on_a_restore_that_hangs(cx: &mut TestAppContext) {
        let bench = Bench::waking(cx);
        bench.act(cx, |session, cx| {
            session.sign_in("soundcloud", SignIn::Secret, cx)
        });
        bench.turns(SideStatus::Live, cx);
        assert_eq!(bench.cloud.restores(), 1);
        assert_eq!(bench.cloud.living().len(), 1);
        bench.cloud.let_through();
        bench.settle_for(Duration::from_millis(50), cx);
        assert_eq!(bench.cloud.living().len(), 1);
    }

    #[gpui::test]
    fn offline_mode_lets_go_of_the_sides(cx: &mut TestAppContext) {
        let bench = Bench::awake(cx);
        bench
            .settings
            .update(cx, |settings, cx| settings.set_offline_mode(true, cx));
        bench.act(cx, |session, cx| session.go_offline(cx));
        assert_eq!(bench.status(cx), SideStatus::Asleep);
        assert_eq!(bench.wake(cx), SideStatus::Asleep);
        bench.until(cx, |_| bench.cloud.living().is_empty());
        assert_eq!(bench.cloud.restores(), 1);
    }

    #[gpui::test]
    fn a_restore_left_behind_by_offline_mode_holds_up_no_other(cx: &mut TestAppContext) {
        let bench = Bench::off(cx);
        bench.cloud.shut();
        bench.act(cx, |session, cx| session.switch("soundcloud", cx));
        bench.until(cx, |_| bench.cloud.running() == 1);
        let offline = |on: bool, cx: &mut TestAppContext| {
            bench
                .settings
                .update(cx, |settings, cx| settings.set_offline_mode(on, cx));
        };
        offline(true, cx);
        bench.act(cx, |session, cx| session.go_offline(cx));
        offline(false, cx);
        bench.act(cx, |session, cx| session.restore_if_offline(cx));
        bench.until(cx, |_| bench.cloud.restores() == 2);
        bench.cloud.let_through();
        bench.main_is("soundcloud", cx);
        assert_eq!(bench.cloud.living().len(), 1);
        assert_eq!(bench.cloud.sign_outs.load(Ordering::SeqCst), 0);
    }

    #[gpui::test]
    fn switching_to_a_waking_side_takes_its_restore_over(cx: &mut TestAppContext) {
        let bench = Bench::waking(cx);
        bench.act(cx, |session, cx| {
            session.switch("soundcloud", cx);
            assert!(session.sides.is_empty());
        });
        bench.cloud.let_through();
        bench.main_is("soundcloud", cx);
        assert_eq!(bench.cloud.restores(), 1);
        assert_eq!(bench.wake(cx), SideStatus::Asleep);
        bench.one_at_a_time();
        assert_eq!(bench.cloud.living().len(), 1);
    }

    #[gpui::test]
    fn switching_to_a_live_side_hands_its_client_over(cx: &mut TestAppContext) {
        let bench = Bench::awake(cx);
        let side = bench.cloud.living().remove(0);
        bench.act(cx, |session, cx| {
            session.switch("soundcloud", cx);
            assert!(session.sides.is_empty());
        });
        bench.main_is("soundcloud", cx);
        assert_eq!(bench.cloud.restores(), 1);
        assert!(Arc::ptr_eq(&side, &bench.cloud.living()[0]));
        bench.one_at_a_time();
    }

    #[gpui::test]
    fn another_channel_of_a_live_side_opens_with_a_client_of_its_own(cx: &mut TestAppContext) {
        let bench = Bench::awake(cx);
        let old = Arc::downgrade(&bench.cloud.living()[0]);
        bench.act(cx, |session, cx| {
            session.switch_identity("soundcloud", "b", cx).unwrap();
        });
        bench.main_is("soundcloud", cx);
        assert_eq!(bench.cloud.restores(), 2);
        assert!(old.upgrade().is_none());
        bench.one_at_a_time();

        bench.act(cx, |session, cx| session.switch("spotify", cx));
        bench.main_is("spotify", cx);
        bench.wake(cx);
        bench.turns(SideStatus::Live, cx);
        assert_eq!(bench.cloud.restores(), 3);
        bench.act(cx, |session, cx| {
            session.switch_identity("soundcloud", "b", cx).unwrap();
        });
        bench.main_is("soundcloud", cx);
        assert_eq!(bench.cloud.restores(), 3);
    }

    #[gpui::test]
    fn signing_the_main_service_out_moves_on_to_the_sides_client(cx: &mut TestAppContext) {
        let bench = Bench::awake(cx);
        bench.act(cx, |session, cx| session.sign_out(cx));
        bench.main_is("soundcloud", cx);
        assert_eq!(bench.cloud.restores(), 1);
        assert_eq!(bench.cloud.sign_outs.load(Ordering::SeqCst), 0);
        bench.one_at_a_time();
    }

    #[gpui::test]
    fn a_side_signed_out_while_waking_never_comes_up(cx: &mut TestAppContext) {
        let bench = Bench::waking(cx);
        bench.act(cx, |session, cx| session.forget("soundcloud", cx));
        assert_eq!(bench.status(cx), SideStatus::Asleep);
        bench.cloud.let_through();
        bench.settle(cx);
        bench.until(cx, |_| bench.cloud.living().is_empty());
        assert_eq!(bench.status(cx), SideStatus::Asleep);
        assert_eq!(bench.wake(cx), SideStatus::Asleep);
        assert_eq!(bench.cloud.restores(), 1);
        assert_eq!(bench.cloud.sign_outs.load(Ordering::SeqCst), 1);
        assert!(!bench.cloud.stored());
        bench.main_untouched(cx);
    }

    #[gpui::test]
    fn an_account_signed_in_anew_never_gets_the_old_client(cx: &mut TestAppContext) {
        let bench = Bench::waking(cx);
        bench.act(cx, |session, cx| session.forget("soundcloud", cx));
        bench.cloud.stored.store(true, Ordering::SeqCst);
        assert_eq!(bench.wake(cx), SideStatus::Waking);
        assert_eq!(bench.cloud.restores(), 1);
        bench.cloud.let_through();
        bench.turns(SideStatus::Live, cx);
        assert_eq!(bench.cloud.restores(), 2);
        bench.one_at_a_time();
    }

    #[gpui::test]
    fn a_like_never_moves_on_to_the_next_account(cx: &mut TestAppContext) {
        let bench = Bench::awake(cx);
        let library = cx.new(|cx| {
            let cache = Cache::at(bench.root.path().join("cache.sqlite"));
            Library::new(bench.session.clone(), bench.io.clone(), cache, cx)
        });
        let id = || TrackId::from("side:soundcloud:t0");
        let press = |cx: &mut TestAppContext| {
            let track = music::Track {
                id: Some(id()),
                ..Default::default()
            };
            library.update(cx, |library, cx| library.toggle(track, cx));
            for _ in 0..4000 {
                cx.executor().advance_clock(Duration::from_millis(10));
                bench.settle_for(Duration::from_millis(3), cx);
                if library.read_with(cx, |library, _| !library.pending(&id())) {
                    return;
                }
            }
        };
        let saved =
            |cx: &mut TestAppContext| library.read_with(cx, |library, _| library.saved(&id()));
        let told = |cx: &mut TestAppContext| {
            for _ in 0..60 {
                cx.executor().advance_clock(Duration::from_millis(200));
                bench.settle_for(Duration::from_millis(2), cx);
            }
            let clients = bench.cloud.living();
            let likes = clients.iter().map(|client| client.count("like"));
            likes.collect::<Vec<_>>()
        };
        type Change = fn(&mut Session, &mut Context<Session>);
        let changes: [Change; 2] = [
            |session, cx| {
                session.forget("soundcloud", cx);
                session.sign_in("soundcloud", SignIn::Secret, cx);
            },
            |session, cx| session.sign_in("soundcloud", SignIn::Secret, cx),
        ];
        for change in changes {
            press(cx);
            assert_eq!(told(cx), [1]);
            assert!(saved(cx));
            press(cx);
            assert!(!saved(cx));
            bench.act(cx, change);
            bench.turns(SideStatus::Live, cx);
            assert_eq!(told(cx), [0]);
            assert!(!saved(cx));
        }
        bench.main_untouched(cx);
        let mine = bench.spotify.living();
        assert!(mine.iter().all(|client| client.count("like") == 0));
    }

    #[gpui::test]
    fn a_sign_in_waits_for_the_restore_under_way(cx: &mut TestAppContext) {
        let bench = Bench::waking(cx);
        bench.act(cx, |session, cx| {
            session.sign_in("soundcloud", SignIn::Secret, cx)
        });
        std::thread::sleep(Duration::from_millis(30));
        assert_eq!(bench.cloud.sign_ins.load(Ordering::SeqCst), 0);
        bench.cloud.let_through();
        bench.turns(SideStatus::Live, cx);
        assert_eq!(bench.cloud.sign_ins.load(Ordering::SeqCst), 1);
        assert_eq!(bench.cloud.restores(), 1);
        bench.until(cx, |_| bench.cloud.living().len() == 1);
        bench.one_at_a_time();
    }

    #[gpui::test]
    fn turning_the_switch_off_and_on_keeps_to_one_restore(cx: &mut TestAppContext) {
        let bench = Bench::waking(cx);
        bench.set(false, cx);
        assert_eq!(bench.status(cx), SideStatus::Asleep);
        bench.set(true, cx);
        assert_eq!(bench.status(cx), SideStatus::Asleep);
        assert_eq!(bench.wake(cx), SideStatus::Waking);
        bench.set(false, cx);
        bench.set(true, cx);
        assert_eq!(bench.wake(cx), SideStatus::Waking);
        bench.cloud.let_through();
        bench.turns(SideStatus::Live, cx);
        assert_eq!(bench.cloud.restores(), 1);
        bench.one_at_a_time();
        bench.main_untouched(cx);
    }

    #[gpui::test]
    fn a_late_answer_reaches_nobody(cx: &mut TestAppContext) {
        let bench = Bench::waking(cx);
        bench.set(false, cx);
        bench.cloud.let_through();
        bench.settle(cx);
        bench.until(cx, |_| bench.cloud.living().is_empty());
        assert_eq!(bench.status(cx), SideStatus::Asleep);
        assert_eq!(bench.cloud.restores(), 1);
        bench.main_untouched(cx);
    }

    #[gpui::test]
    fn a_side_that_went_stale_is_let_go_before_it_is_restored(cx: &mut TestAppContext) {
        let bench = Bench::awake(cx);
        bench.cloud.living()[0].stale.store(true, Ordering::SeqCst);
        assert_eq!(bench.status(cx), SideStatus::Live);
        assert_eq!(bench.wake(cx), SideStatus::Waking);
        bench.turns(SideStatus::Live, cx);
        assert_eq!(bench.cloud.restores(), 2);
        bench.one_at_a_time();
        bench.main_untouched(cx);
    }

    #[gpui::test]
    fn a_side_waits_for_the_last_call_of_the_former_main_client(cx: &mut TestAppContext) {
        let bench = Bench::new(cx);
        bench.act(cx, |session, cx| session.switch("soundcloud", cx));
        bench.main_is("soundcloud", cx);
        let call = bench.cloud.living().remove(0);
        bench.act(cx, |session, cx| session.switch("spotify", cx));
        bench.main_is("spotify", cx);
        assert_eq!(bench.wake(cx), SideStatus::Waking);
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(bench.cloud.restores(), 1);
        drop(call);
        bench.turns(SideStatus::Live, cx);
        assert_eq!(bench.cloud.restores(), 2);
        bench.one_at_a_time();
    }

    #[gpui::test]
    fn a_transfer_shares_the_client_with_a_side(cx: &mut TestAppContext) {
        let bench = Bench::waking(cx);
        let library = cx.new(|cx| {
            let cache = Cache::at(bench.root.path().join("cache.sqlite"));
            Library::new(bench.session.clone(), bench.io.clone(), cache, cx)
        });
        let mine = bench.spotify.living().remove(0);
        mine.shelves.lock().unwrap().playlists.push((
            "source".into(),
            "Road trip".into(),
            vec!["s0".into()],
        ));
        let transfer = cx.new(|cx| {
            let database = Database::at(bench.root.path().join("jobs.sqlite"));
            Transfer::new(
                bench.session.clone(),
                library,
                database,
                bench.io.clone(),
                cx,
            )
        });
        transfer.update(cx, |transfer, cx| {
            let source = TransferSource::Playlist {
                id: ItemId::provider("source"),
                name: "Road trip".into(),
            };
            transfer.start(source, cx);
            let target = transfer
                .targets()
                .iter()
                .find(|target| target.slug == "soundcloud")
                .unwrap()
                .clone();
            transfer.aim(target, cx);
        });
        bench.until(cx, |_| mine.count("read") == 1);
        bench.settle_for(Duration::from_millis(30), cx);
        bench.cloud.let_through();
        let start = std::time::Instant::now();
        while transfer.read_with(cx, |it, _| it.stage() != Some(&TransferStage::Review)) {
            let stage = transfer.read_with(cx, |it, _| it.stage().cloned());
            assert!(start.elapsed() < Duration::from_secs(30), "{stage:?}");
            bench.settle_for(Duration::from_millis(2), cx);
        }
        bench.turns(SideStatus::Live, cx);
        bench.set(false, cx);
        assert_eq!(bench.cloud.living().len(), 1);
        bench.set(true, cx);
        bench.wake(cx);
        bench.turns(SideStatus::Live, cx);
        bench.act(cx, |session, cx| session.switch("soundcloud", cx));
        bench.main_is("soundcloud", cx);
        assert_eq!(bench.cloud.restores(), 1);
        bench.one_at_a_time();
    }

    #[gpui::test]
    fn quitting_waits_for_a_restore_and_starts_none(cx: &mut TestAppContext) {
        let bench = Bench::waking(cx);
        bench.cloud.answers(Answer::Fault(Fault::Offline));
        let waiting = bench.session.read_with(cx, |session, _| {
            let Some(Opening::Shared(opening)) = session.opening("soundcloud") else {
                panic!("a waking side is not shared");
            };
            opening
        });
        let waiting = bench.io.spawn(waiting);
        let cloud = bench.cloud.clone();
        let answer = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(400));
            cloud.let_through();
        });
        cx.update(|cx| cx.shutdown());
        assert_eq!(bench.cloud.running(), 0);
        answer.join().unwrap();
        let late = bench.io.handle().block_on(waiting).unwrap().unwrap();
        assert!(late.is_none());
        assert_eq!(bench.cloud.restores(), 1);
    }
}
