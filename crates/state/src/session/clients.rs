use std::cell::RefCell;
use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use anyhow::Result;
use music::{
    Features, MusicApi, MusicProvider, PlaybackFactory, ProviderSession, Shape, UserProfile,
};
use tokio::time::Instant;

use super::sides;

const LOOK: Duration = Duration::from_millis(20);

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

#[derive(Default)]
pub(super) struct Clients {
    berths: RefCell<HashMap<&'static str, Arc<Berth>>>,
}

#[derive(Default)]
struct Berth {
    turn: tokio::sync::Mutex<()>,
    kept: Mutex<Kept>,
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
            match ask {
                Some(ask) => ask.answer(&*provider, patience).await,
                None => Ok(provider.restore().await?.map(|it| Arc::new(it.into()))),
            }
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
            let _turn = berth.turn.lock().await;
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
        let restored = provider.restore().await;
        berth.kept().restoring = false;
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
