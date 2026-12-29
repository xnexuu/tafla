mod answer;
mod client;
mod key;
mod models;
mod parts;
mod reader;
mod request;
mod stream;

use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures::future::BoxFuture;
use gpui::{App, Context, Entity, Task};
use serde::{Deserialize, Serialize};

use super::now;
use crate::{AppSettings, Io, Network, Translator};
use client::{Client, Exchange};
use key::{ApiKey, Safe, Vault};
use models::Catalogue;

pub use client::TranslatorTrouble;
pub use models::{ModelChoice, ModelOffer};

pub(super) use answer::Told;
pub(super) use client::{Reply, Setback};
pub(super) use parts::{Part, Parts, Tries};
pub(super) use request::{Gate, Order, too_much};

pub const KEYS_PAGE: &str = "https://openrouter.ai/settings/keys";
const KEPT_LIST: &str = "openrouter-models";
const LIST_FRESH: i64 = 24 * 60 * 60;
const LIST_STALE: i64 = 7 * LIST_FRESH;
const LEAST_REST: Duration = Duration::from_secs(60);
const MOST_REST: Duration = Duration::from_secs(60 * 60);
const DOUBLINGS: u32 = 6;

pub struct OpenRouter {
    settings: Entity<AppSettings>,
    exchange: Arc<dyn Exchange>,
    safe: Rc<dyn Safe>,
    cache: storage::Cache,
    lost: fn(&App) -> bool,
    held: Held,
    trouble: Option<KeyTrouble>,
    changing: Option<Task<()>>,
    checking: bool,
    reading: Option<Task<()>>,
    menu_opened: bool,
    list: Option<List>,
    recalled: bool,
    recalling: Option<Task<()>>,
    asked_fresh: Option<i64>,
    listing: Option<Task<()>>,
    choice: ModelChoice,
    gone: bool,
    translator: Translator,
    picks: u64,
    pauses: Vec<Pause>,
    told: Option<TranslatorTrouble>,
}

type Translating = BoxFuture<'static, Result<Reply, Setback>>;

enum Held {
    Unread,
    Missing,
    Shut(Instant),
    Kept(ApiKey),
}

struct Pause {
    mark: String,
    trouble: TranslatorTrouble,
    until: Option<Instant>,
    slips: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyTrouble {
    Wrong,
    Unchecked,
    Vault,
    Stuck,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyState {
    Reading,
    Missing,
    Kept(String),
}

#[derive(Serialize, Deserialize)]
struct List {
    at: i64,
    models: Catalogue,
}

impl OpenRouter {
    pub(super) fn new(settings: Entity<AppSettings>, io: Io, cx: &mut Context<Self>) -> Self {
        let exchange = Arc::new(Client::standard(io));
        Self::over(
            settings,
            exchange,
            Rc::new(Vault),
            storage::Cache::standard(),
            cx,
        )
    }

    fn over(
        settings: Entity<AppSettings>,
        exchange: Arc<dyn Exchange>,
        safe: Rc<dyn Safe>,
        cache: storage::Cache,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&settings, |this, settings, cx| {
            let settings = settings.read(cx);
            let (choice, translator) = (
                settings.lyrics_translation_model(),
                settings.lyrics_translator(),
            );
            if choice != this.choice {
                this.gone = false;
            } else if translator == this.translator {
                return;
            }
            this.choice = choice;
            this.translator = translator;
            this.picks += 1;
            this.told = None;
            cx.notify();
        })
        .detach();
        Self {
            choice: settings.read(cx).lyrics_translation_model(),
            translator: settings.read(cx).lyrics_translator(),
            settings,
            exchange,
            safe,
            cache,
            lost: Network::lost,
            held: Held::Unread,
            trouble: None,
            changing: None,
            checking: false,
            reading: None,
            menu_opened: false,
            list: None,
            recalled: false,
            recalling: None,
            asked_fresh: None,
            listing: None,
            gone: false,
            picks: 0,
            pauses: Vec::new(),
            told: None,
        }
    }

    pub fn key(&self) -> KeyState {
        match &self.held {
            Held::Unread => KeyState::Reading,
            Held::Missing | Held::Shut(_) => KeyState::Missing,
            Held::Kept(key) => KeyState::Kept(key.tail().to_owned()),
        }
    }

    pub fn key_trouble(&self) -> Option<KeyTrouble> {
        self.trouble
    }

    pub fn changing(&self) -> bool {
        self.changing.is_some()
    }

    pub fn choice(&self) -> &ModelChoice {
        &self.choice
    }

    pub fn model_gone(&self) -> bool {
        self.gone
    }

    pub fn listing(&self) -> bool {
        self.recalling.is_some() || self.listing.is_some()
    }

    pub fn offers(&self) -> Vec<ModelOffer> {
        let list = self.list.as_ref();
        list.map(|list| list.models.offers()).unwrap_or_default()
    }

    pub fn offer(&self, id: &str) -> Option<ModelOffer> {
        self.list.as_ref()?.models.offer(id)
    }

    pub fn choose(&mut self, choice: ModelChoice, cx: &mut Context<Self>) {
        self.gone = false;
        self.settings.update(cx, |settings, cx| {
            settings.set_lyrics_translation_model(&choice, cx);
        });
        cx.notify();
    }

    pub fn visit(&mut self, cx: &mut Context<Self>) {
        if self.wanted(cx) {
            self.unlock(cx);
            self.refresh(LIST_FRESH, cx);
        }
    }

    pub fn open_menu(&mut self, cx: &mut Context<Self>) {
        self.unlock(cx);
        self.menu_opened = true;
        self.list_for_menu(cx);
    }

    fn list_for_menu(&mut self, cx: &mut Context<Self>) {
        if self.has_key() && std::mem::take(&mut self.menu_opened) {
            self.refresh(LIST_FRESH, cx);
        }
    }

    pub fn save_key(&mut self, typed: &str, cx: &mut Context<Self>) {
        let Some(key) = ApiKey::read(typed) else {
            self.trouble = Some(KeyTrouble::Wrong);
            cx.notify();
            return;
        };
        if (self.lost)(cx) {
            self.trouble = Some(KeyTrouble::Unchecked);
            cx.notify();
            return;
        }
        self.trouble = None;
        self.checking = true;
        let checking = self.exchange.check(key.clone());
        self.changing = Some(cx.spawn(async move |this, cx| {
            let checked = checking.await;
            this.update(cx, |this, _| this.checking = false).ok();
            let trouble = match checked {
                Ok(()) => {
                    let writing = this.update(cx, |this, cx| this.safe.write(&key, cx));
                    let Ok(writing) = writing else {
                        return;
                    };
                    match writing.await {
                        Ok(()) => None,
                        Err(error) => {
                            log::warn!("translation: the key was not kept: {error:#}");
                            Some(KeyTrouble::Vault)
                        }
                    }
                }
                Err(failed) if failed.trouble == TranslatorTrouble::WrongKey => {
                    Some(KeyTrouble::Wrong)
                }
                Err(_) => Some(KeyTrouble::Unchecked),
            };
            this.update(cx, |this, cx| {
                this.changing = None;
                this.trouble = trouble;
                if trouble.is_none() {
                    this.reading = None;
                    this.held = Held::Kept(key);
                    this.recover();
                }
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    pub fn remove_key(&mut self, cx: &mut Context<Self>) {
        let removing = self.safe.remove(cx);
        self.held = Held::Missing;
        self.reading = None;
        self.checking = false;
        self.trouble = None;
        self.recover();
        self.changing = Some(cx.spawn(async move |this, cx| {
            let removed = removing.await;
            this.update(cx, |this, cx| {
                this.changing = None;
                if let Err(error) = removed {
                    log::warn!("translation: the key was not removed: {error:#}");
                    this.trouble = Some(KeyTrouble::Stuck);
                }
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    pub(super) fn halt(&mut self, cx: &mut Context<Self>) {
        let listing = self.listing.take().is_some();
        let checking = std::mem::take(&mut self.checking);
        if checking {
            self.changing = None;
            self.trouble = Some(KeyTrouble::Unchecked);
        }
        if listing || checking {
            cx.notify();
        }
    }

    pub(super) fn wanted(&self, cx: &App) -> bool {
        let settings = self.settings.read(cx);
        settings.lyrics_translation() && settings.lyrics_translator() == Translator::OpenRouter
    }

    pub(super) fn wake(&mut self, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let shut = matches!(self.held, Held::Shut(until) if now < until);
        if self.wanted(cx) && !shut {
            self.unlock(cx);
        }
    }

    fn unlock(&mut self, cx: &mut Context<Self>) {
        if matches!(self.held, Held::Unread | Held::Shut(_)) && self.reading.is_none() {
            let reading = self.safe.read(cx);
            self.reading = Some(cx.spawn(async move |this, cx| {
                let read = reading.await;
                this.update(cx, |this, cx| {
                    this.reading = None;
                    this.held = match read {
                        Ok(key) => {
                            this.trouble = None;
                            key.map_or(Held::Missing, Held::Kept)
                        }
                        Err(error) => {
                            log::warn!("translation: the key cannot be read: {error:#}");
                            this.trouble = Some(KeyTrouble::Vault);
                            Held::Shut(cx.background_executor().now() + LEAST_REST)
                        }
                    };
                    this.list_for_menu(cx);
                    cx.notify();
                })
                .ok();
            }));
        }
        if !self.recalled {
            self.recalled = true;
            let cache = self.cache.clone();
            let recalled = cx.background_executor().spawn(async move {
                let read = |value: &str| serde_json::from_str::<List>(value).ok();
                cache.read(KEPT_LIST, read).ok().flatten().flatten()
            });
            self.recalling = Some(cx.spawn(async move |this, cx| {
                let recalled = recalled.await;
                this.update(cx, |this, cx| {
                    this.recalling = None;
                    this.list = recalled;
                    if let Some(fresh) = this.asked_fresh.take() {
                        this.refresh(fresh, cx);
                    }
                    cx.notify();
                })
                .ok();
            }));
        }
    }

    pub(super) fn renew(&mut self, cx: &mut Context<Self>) {
        self.refresh(LIST_STALE, cx);
    }

    fn refresh(&mut self, fresh: i64, cx: &mut Context<Self>) {
        if self.recalling.is_some() {
            self.asked_fresh = Some(fresh);
            return;
        }
        let held = self
            .list
            .as_ref()
            .is_some_and(|list| (0..fresh).contains(&(now() - list.at)));
        if held || self.listing.is_some() || (self.lost)(cx) {
            return;
        }
        let (listing, cache) = (self.exchange.catalogue(), self.cache.clone());
        self.listing = Some(cx.spawn(async move |this, cx| {
            let listed = listing.await;
            this.update(cx, |this, cx| {
                this.listing = None;
                match listed {
                    Ok(models) => {
                        let list = List { at: now(), models };
                        let kept = serde_json::to_string(&list).ok();
                        let at = list.at;
                        this.list = Some(list);
                        cx.background_executor()
                            .spawn(async move {
                                let written = kept.map(|kept| cache.write(KEPT_LIST, &kept, at));
                                if let Some(Err(error)) = written {
                                    log::warn!("translation: cannot keep the models: {error:#}");
                                }
                            })
                            .detach();
                    }
                    Err(error) => log::warn!("translation: cannot list the models: {error:#}"),
                }
                cx.notify();
            })
            .ok();
        }));
    }

    pub(super) fn reading_key(&self) -> bool {
        matches!(self.held, Held::Unread)
    }

    pub(super) fn has_key(&self) -> bool {
        matches!(self.held, Held::Kept(_))
    }

    pub(super) fn translate(&self, choice: &ModelChoice, order: Order) -> Option<Translating> {
        let Held::Kept(key) = &self.held else {
            return None;
        };
        let target = match &self.list {
            Some(list) => list.models.target(choice),
            None => Catalogue::default().target(choice),
        };
        Some(self.exchange.translate(key.clone(), order, target))
    }

    pub(super) fn greet(&self) {
        self.exchange.greet();
    }

    pub(super) fn costs_nothing(&self, choice: &ModelChoice) -> bool {
        let none = Catalogue::default();
        let models = self.list.as_ref().map_or(&none, |list| &list.models);
        models.costs_nothing(choice)
    }

    pub(super) fn rests(&self, mark: &str, cx: &App) -> Option<TranslatorTrouble> {
        let now = cx.background_executor().now();
        self.pauses
            .iter()
            .filter(|pause| pause.until.is_none_or(|until| now < until))
            .find(|pause| pause.mark == mark || pause.trouble == TranslatorTrouble::WrongKey)
            .map(|pause| pause.trouble)
    }

    pub(super) fn slipped(&mut self, mark: &str, setback: Setback, cx: &App) {
        let now = cx.background_executor().now();
        let slips = self
            .pauses
            .iter()
            .find(|pause| pause.mark == mark)
            .map_or(0, |pause| pause.slips);
        let of_the_song = matches!(
            setback.trouble,
            TranslatorTrouble::Refused | TranslatorTrouble::Muddled
        );
        let backoff = LEAST_REST * 2_u32.pow(slips.min(DOUBLINGS));
        let rest = setback.rest.unwrap_or_default().max(backoff.min(MOST_REST));
        let until = match setback.trouble {
            TranslatorTrouble::WrongKey => None,
            TranslatorTrouble::Gone => Some(now + rest.max(MOST_REST)),
            _ if of_the_song && setback.rest.is_none() && slips == 0 => Some(now),
            _ => Some(now + rest),
        };
        self.gone |= setback.trouble == TranslatorTrouble::Gone && self.choice.mark() == mark;
        self.pauses.retain(|pause| pause.mark != mark);
        self.pauses.push(Pause {
            mark: mark.to_owned(),
            trouble: setback.trouble,
            until,
            slips: slips.saturating_add(1),
        });
    }

    pub(super) fn tells(&mut self, trouble: TranslatorTrouble) -> bool {
        self.told.replace(trouble) != Some(trouble)
    }

    pub(super) fn worked(&mut self, mark: &str) {
        self.pauses.retain(|pause| pause.mark != mark);
        self.gone &= self.choice.mark() != mark;
        self.told = None;
    }

    pub(super) fn forgive(&mut self, mark: &str) {
        self.pauses
            .retain(|pause| pause.mark != mark || pause.trouble == TranslatorTrouble::Limit);
        self.told = None;
    }

    pub(super) fn reconnected(&mut self) {
        self.pauses
            .retain(|pause| pause.trouble != TranslatorTrouble::Offline);
        if self.told == Some(TranslatorTrouble::Offline) {
            self.told = None;
        }
    }

    pub(super) fn picks(&self) -> u64 {
        self.picks
    }

    fn recover(&mut self) {
        self.pauses.clear();
        self.told = None;
    }
}

#[cfg(test)]
mod tests;
