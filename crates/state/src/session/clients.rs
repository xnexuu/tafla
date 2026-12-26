use std::cell::RefCell;
use std::collections::HashMap;
use std::future::Future;
use std::pin::pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use anyhow::{Error, Result};
use music::{
    Features, MusicApi, MusicProvider, PlaybackFactory, ProviderSession, Shape, SignInFailure,
    SignInProblem, UserProfile,
};
use tokio::sync::watch;
use tokio::time::Instant;

use super::sides;

const RESTORE_PATIENCE: Duration = Duration::from_secs(60);
const RESTORE_LIMIT: Duration = Duration::from_secs(300);
const LOOK: Duration = Duration::from_millis(20);
const TURN_WAIT: Duration = match cfg!(test) {
    true => Duration::from_secs(1),
    false => Duration::from_secs(5),
};

pub struct Live {
    pub profile: UserProfile,
    pub api: Arc<dyn MusicApi>,
    pub playback: Arc<dyn PlaybackFactory>,
    pub features: Features,
    pub(super) shape: Shape,
    pub(crate) authenticated: bool,
}

impl From<ProviderSession> for Live {
    fn from(session: ProviderSession) -> Self {
        Self {
            profile: session.profile,
            api: session.api,
            playback: session.playback,
            features: session.features,
            shape: session.shape,
            authenticated: session.authenticated,
        }
    }
}

#[cfg(test)]
impl Live {
    pub(super) fn seated(api: Arc<dyn MusicApi>, playback: Arc<dyn PlaybackFactory>) -> Self {
        Self {
            profile: UserProfile {
                id: "side".to_owned(),
                display_name: "Side".to_owned(),
                avatar: None,
            },
            api,
            playback,
            features: Features::default(),
            shape: Shape::Saved,
            authenticated: true,
        }
    }
}

async fn reopen(provider: Arc<dyn MusicProvider>) -> Result<Option<Arc<Live>>> {
    let work = async move { provider.restore().await };
    let work = tokio::spawn(tokio::time::timeout(RESTORE_LIMIT, work));
    let session = match tokio::time::timeout(RESTORE_PATIENCE, work).await {
        Ok(answer) => answer???,
        Err(_) => return Err(too_slow()),
    };
    Ok(session.map(|session| Arc::new(session.into())))
}

fn too_slow() -> Error {
    anyhow::anyhow!("opening the stored account timed out")
}

pub(super) fn held_up(error: Error) -> Error {
    let unnamed = error.downcast_ref::<SignInFailure>().is_none();
    match unnamed && music::trouble::passing(&format!("{error:#}")) {
        true => error.context(SignInFailure(SignInProblem::Network)),
        false => error,
    }
}

#[derive(Default)]
pub(super) struct Clients {
    berths: RefCell<HashMap<&'static str, Arc<Berth>>>,
}

#[derive(Default)]
struct Berth {
    turn: tokio::sync::Mutex<()>,
    kept: Mutex<Kept>,
    given_up: watch::Sender<usize>,
}

#[derive(Default)]
struct Kept {
    reign: usize,
    waiting: usize,
    restoring: bool,
    live: Weak<Live>,
    api: Option<Weak<dyn MusicApi>>,
    handed: Option<Arc<Live>>,
}

struct Restoring<'a>(&'a Berth);

impl Drop for Restoring<'_> {
    fn drop(&mut self) {
        self.0.kept().restoring = false;
    }
}

struct Ask {
    berth: Arc<Berth>,
    reign: usize,
    shared: Option<Arc<Live>>,
}

impl Clients {
    pub fn shares(provider: &dyn MusicProvider) -> bool {
        sides::admitted(provider.kind())
    }

    pub fn open(
        &self,
        provider: Arc<dyn MusicProvider>,
        patience: Duration,
    ) -> impl Future<Output = Result<Option<Arc<Live>>>> + Send + use<> {
        let ask = self.berth(&*provider).map(Ask::new);
        async move {
            let opened = match ask {
                Some(ask) => {
                    let answer = ask.answer(&*provider, patience);
                    let answer = tokio::time::timeout(RESTORE_PATIENCE, answer).await;
                    answer.unwrap_or_else(|_| Err(too_slow()))
                }
                None => reopen(provider).await,
            };
            opened.map_err(held_up)
        }
    }

    pub fn sign_in<F>(
        &self,
        provider: &dyn MusicProvider,
        signing: F,
    ) -> impl Future<Output = Result<Arc<Live>>> + Send + use<F>
    where
        F: Future<Output = Result<ProviderSession>> + Send,
    {
        let berth = self.berth(provider);
        async move {
            let Some(berth) = berth else {
                return Ok(Arc::new(signing.await?.into()));
            };
            let mut turn = pin!(berth.turn.lock());
            let _turn = match tokio::time::timeout(TURN_WAIT, &mut turn).await {
                Ok(turn) => turn,
                Err(_) => {
                    log::warn!("session: a sign-in gives up on the restore ahead of it");
                    berth.give_up();
                    turn.await
                }
            };
            let live = Arc::new(signing.await?.into());
            berth.forget();
            berth.kept().keep(&live);
            Ok(live)
        }
    }

    pub fn forget(&self, provider: &dyn MusicProvider) {
        if let Some(berth) = self.berth(provider) {
            berth.forget();
        }
    }

    pub fn give_up(&self, provider: &dyn MusicProvider) {
        if let Some(berth) = self.berth(provider) {
            berth.give_up();
        }
    }

    pub fn close(&self) -> impl Future<Output = ()> + Send + use<> {
        let berths: Vec<Arc<Berth>> = self
            .berths
            .borrow()
            .values()
            .filter(|berth| {
                berth.forget();
                berth.kept().restoring
            })
            .cloned()
            .collect();
        async move {
            for berth in berths {
                drop(berth.turn.lock().await);
            }
        }
    }

    fn berth(&self, provider: &dyn MusicProvider) -> Option<Arc<Berth>> {
        Self::shares(provider).then(|| {
            self.berths
                .borrow_mut()
                .entry(provider.slug())
                .or_default()
                .clone()
        })
    }
}

impl Berth {
    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn forget(&self) {
        let left = {
            let mut kept = self.kept();
            kept.reign += 1;
            kept.live = Weak::new();
            kept.handed.take()
        };
        drop(left);
    }

    fn give_up(&self) {
        self.forget();
        self.given_up.send_replace(self.kept().reign);
    }

    async fn let_go(&self, patience: Duration) {
        let held = || {
            let kept = self.kept();
            kept.api.as_ref().is_some_and(|api| api.strong_count() > 0)
        };
        let until = Instant::now() + patience;
        while held() {
            if Instant::now() >= until {
                if !patience.is_zero() {
                    log::warn!("session: opening an account a call is still using");
                }
                return;
            }
            tokio::time::sleep(LOOK).await;
        }
    }
}

impl Kept {
    fn keep(&mut self, live: &Arc<Live>) {
        self.live = Arc::downgrade(live);
        self.api = Some(Arc::downgrade(&live.api));
    }
}

impl Ask {
    fn new(berth: Arc<Berth>) -> Self {
        let (reign, shared) = {
            let mut kept = berth.kept();
            kept.waiting += 1;
            (kept.reign, kept.live.upgrade())
        };
        Self {
            berth,
            reign,
            shared,
        }
    }

    async fn answer(
        mut self,
        provider: &dyn MusicProvider,
        patience: Duration,
    ) -> Result<Option<Arc<Live>>> {
        let berth = self.berth.clone();
        let reign = self.reign;
        let mut given_up = berth.given_up.subscribe();
        tokio::select! {
            biased;
            _ = given_up.wait_for(|until| *until > reign) => Ok(None),
            answer = self.take_turn(&berth, provider, patience) => answer,
        }
    }

    async fn take_turn(
        &mut self,
        berth: &Berth,
        provider: &dyn MusicProvider,
        patience: Duration,
    ) -> Result<Option<Arc<Live>>> {
        let _turn = berth.turn.lock().await;
        let latest = {
            let kept = berth.kept();
            if kept.reign != self.reign {
                return Ok(None);
            }
            kept.live.upgrade()
        };
        let shared = self.shared.take();
        let found = latest.or(shared);
        if let Some(live) = found.filter(|live| live.api.alive()) {
            return Ok(Some(live));
        }
        berth.let_go(patience).await;
        {
            let mut kept = berth.kept();
            if kept.reign != self.reign {
                return Ok(None);
            }
            kept.restoring = true;
        }
        let restoring = Restoring(berth);
        let restored = provider.restore().await;
        drop(restoring);
        let Some(session) = restored? else {
            return Ok(None);
        };
        let live = Arc::new(Live::from(session));
        let mut kept = berth.kept();
        if kept.reign != self.reign {
            drop(kept);
            return Ok(None);
        }
        kept.keep(&live);
        if kept.waiting > 1 {
            kept.handed = Some(live.clone());
        }
        drop(kept);
        Ok(Some(live))
    }
}

impl Drop for Ask {
    fn drop(&mut self) {
        let left = {
            let mut kept = self.berth.kept();
            kept.waiting -= 1;
            match kept.waiting {
                0 => kept.handed.take(),
                _ => None,
            }
        };
        drop(left);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use logic::transfer::shop::Shop;
    use music::{InputSource, PlaybackConfig, PlaybackEvents, Player, PromptSink, SignIn};

    use super::*;
    use crate::session::Failure;

    struct Silent;

    impl PlaybackFactory for Silent {
        fn start(&self, _: PlaybackConfig) -> (Box<dyn Player>, Box<dyn PlaybackEvents>) {
            panic!("nothing plays here")
        }
    }

    struct Slow {
        slug: &'static str,
        restores: AtomicUsize,
    }

    #[async_trait::async_trait]
    impl MusicProvider for Slow {
        fn name(&self) -> &'static str {
            self.slug
        }

        fn slug(&self) -> &'static str {
            self.slug
        }

        fn sign_in_options(&self) -> Vec<SignIn> {
            Vec::new()
        }

        fn stored(&self) -> bool {
            true
        }

        async fn restore(&self) -> Result<Option<ProviderSession>> {
            if self.restores.fetch_add(1, Ordering::SeqCst) == 0 {
                return std::future::pending().await;
            }
            Ok(Some(ProviderSession {
                profile: UserProfile::default(),
                api: Shop::new(Vec::new()),
                playback: Arc::new(Silent),
                shape: Shape::Saved,
                authenticated: true,
                features: Features::default(),
            }))
        }

        async fn sign_in(
            &self,
            _: SignIn,
            _: PromptSink,
            _: InputSource,
        ) -> Result<ProviderSession> {
            anyhow::bail!("nothing to sign in to")
        }

        fn sign_out(&self) {}
    }

    #[tokio::test(start_paused = true)]
    async fn a_restore_that_never_answers_reads_as_no_network_and_blocks_no_other() {
        for slug in ["soundcloud", "deezer"] {
            let clients = Clients::default();
            let slow = Arc::new(Slow {
                slug,
                restores: AtomicUsize::new(0),
            });
            let start = Instant::now();
            let hung = clients.open(slow.clone(), Duration::ZERO).await;
            assert!(Failure::new(&hung.err().unwrap()).offline(), "{slug}");
            assert_eq!(start.elapsed().as_secs(), RESTORE_PATIENCE.as_secs());
            let opened = clients.open(slow, Duration::ZERO).await.unwrap();
            assert!(opened.is_some(), "{slug}");
            assert_eq!(start.elapsed().as_secs(), RESTORE_PATIENCE.as_secs());
        }
    }
}
