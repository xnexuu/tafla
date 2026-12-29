mod depot;
mod openrouter;
mod room;
#[cfg(test)]
mod tests;
mod text;

use std::collections::{BTreeMap, VecDeque};
use std::fmt::Write as _;
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::Context as _;
use gpui::{App, AppContext as _, BackgroundExecutor, Context, Entity, SharedString, Task};
use music::TrackId;
use music::features::TagEditing;
use serde::{Deserialize, Serialize};
use translate::{Language, Pair, detect_song, route};

use crate::{
    AppSettings, Io, Lyrics, LyricsState, Network, Playback, Queue, Reconnected, Session, Shelf,
};
use depot::{Depot, Progress, Shop};
use openrouter::{Gate, Order, Reply, Setback, too_much};
use text::{Flat, Key, Page, Text};

pub use depot::PackTrouble;
pub use openrouter::{
    KEYS_PAGE, KeyState, KeyTrouble, ModelChoice, ModelOffer, OpenRouter, TranslatorTrouble,
};
pub use text::Translation;
pub use translate::{Language as SongLanguage, Pair as LanguagePack};

const ENGINE: u32 = 1;
const RECENT: usize = 8;
const KEPT_BYTES: u64 = 32 * 1024 * 1024;
const TELLING: Duration = Duration::from_millis(400);
const MARK: usize = 12;
const LARGE_VERSION: &str = "openrouter:1";
const SETTLE: Duration = Duration::from_millis(1200);
const NOTICE: Duration = Duration::from_secs(12);
const GLANCE: Duration = Duration::from_secs(3);
const TURNED: usize = 64;

pub struct Translations {
    settings: Entity<AppSettings>,
    lyrics: Option<Entity<Lyrics>>,
    shop: Arc<dyn Shop>,
    cache: storage::Cache,
    lost: fn(&App) -> bool,
    to: Option<Language>,
    now: Option<Text>,
    ready: VecDeque<(Key, Option<Arc<Translation>>)>,
    meanwhile: Option<(Key, Arc<Translation>)>,
    work: Option<Work>,
    lacking: Vec<Pair>,
    unprepared: Option<Key>,
    fetching: Option<Fetching>,
    trouble: Option<(Pair, PackTrouble)>,
    declined: Vec<Pair>,
    renewed: Vec<Pair>,
    held: Option<Vec<(Pair, u64)>>,
    measuring: Option<Task<()>>,
    stale: bool,
    openrouter: Option<Entity<OpenRouter>>,
    mode: Mode,
    about: About,
    names: Option<Names>,
    unwritten: Unwritten,
    asks: Vec<Ask>,
    turned: VecDeque<Turned>,
    stopgaps: VecDeque<Key>,
    song: Option<u64>,
    picks: u64,
    fresh: Option<Fresh>,
    former: Option<(Key, Arc<Translation>)>,
    notice: Option<(TranslatorTrouble, Task<()>)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Computer,
    Large,
}

type Names = Rc<dyn Fn(&TrackId, &App) -> Task<(String, String)>>;
type Unwritten = Arc<Mutex<BTreeMap<String, Flat>>>;

#[derive(Clone, Default)]
struct About {
    title: String,
    artist: String,
    file: Option<TrackId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Recall {
    Any,
    Own,
    Nothing,
}

struct Fresh {
    song: u64,
    at: Instant,
    seen: bool,
}

struct Ask {
    key: Key,
    song: u64,
    to: Language,
    mark: String,
    sent: bool,
    gate: Gate,
    _task: Task<()>,
}

struct Turned {
    key: Key,
    song: u64,
    mark: String,
    for_good: bool,
}

struct Work {
    key: Key,
    _task: Task<()>,
}

struct Fetching {
    pair: Pair,
    progress: Arc<Progress>,
    _task: Task<()>,
    _telling: Task<()>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PackNote {
    Fetching {
        language: Language,
        size: Option<u64>,
        percent: Option<u32>,
    },
    Failed {
        language: Language,
        trouble: PackTrouble,
    },
    Asking,
    Trouble(TranslatorTrouble),
}

enum LargePlan {
    Nothing,
    Kept(Flat),
    Ask(Language),
    TooMuch,
}

enum Plan {
    Nothing,
    Kept(Flat),
    Make {
        from: Language,
        steps: Vec<Pair>,
        missing: Vec<Pair>,
    },
}

#[derive(Serialize, Deserialize)]
struct Kept {
    from: String,
    lines: Flat,
}

impl Translations {
    pub fn new(settings: Entity<AppSettings>, io: Io, cx: &mut Context<Self>) -> Self {
        let shop = Arc::new(Depot::standard(io.clone()));
        let openrouter = cx.new(|cx| OpenRouter::new(settings.clone(), io, cx));
        let mut all = Self::over(
            settings,
            shop,
            storage::Cache::standard(),
            Network::lost,
            cx,
        );
        all.join(openrouter, cx);
        all
    }

    fn join(&mut self, openrouter: Entity<OpenRouter>, cx: &mut Context<Self>) {
        cx.observe(&openrouter, |this, _, cx| {
            this.heed(cx);
            this.stale = true;
            cx.notify();
        })
        .detach();
        self.openrouter = Some(openrouter);
    }

    pub fn openrouter(&self) -> Option<&Entity<OpenRouter>> {
        self.openrouter.as_ref()
    }

    fn over(
        settings: Entity<AppSettings>,
        shop: Arc<dyn Shop>,
        cache: storage::Cache,
        lost: fn(&App) -> bool,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&settings, |this, _, cx| this.heed(cx)).detach();
        Self {
            to: wished(&settings, cx),
            settings,
            lyrics: None,
            shop,
            cache,
            lost,
            now: None,
            ready: VecDeque::new(),
            meanwhile: None,
            work: None,
            lacking: Vec::new(),
            unprepared: None,
            fetching: None,
            trouble: None,
            declined: Vec::new(),
            renewed: Vec::new(),
            held: None,
            measuring: None,
            stale: true,
            openrouter: None,
            mode: Mode::Computer,
            about: About::default(),
            names: None,
            unwritten: Unwritten::default(),
            asks: Vec::new(),
            turned: VecDeque::new(),
            stopgaps: VecDeque::new(),
            song: None,
            picks: 0,
            fresh: None,
            former: None,
            notice: None,
        }
    }

    pub fn follow(
        &mut self,
        lyrics: &Entity<Lyrics>,
        queue: &Entity<Queue>,
        playback: &Entity<Playback>,
        network: &Entity<Network>,
        (session, io): (&Entity<Session>, Io),
        cx: &mut Context<Self>,
    ) {
        self.lyrics = Some(lyrics.clone());
        let session = session.clone();
        self.names = Some(Rc::new(move |id, cx| tagged_names(&session, &io, id, cx)));
        cx.observe(network, |this, _, cx| {
            if Network::offline(cx) {
                this.halt(cx);
            }
        })
        .detach();
        cx.observe(lyrics, |this, _, cx| {
            this.stale = true;
            this.glance(cx);
        })
        .detach();
        cx.observe(queue, |this, _, _| this.stale = true).detach();
        let ticks = playback.read(cx).ticks().clone();
        cx.observe(&ticks, |this, _, _| this.stale = true).detach();
        cx.subscribe(network, |this, _, _: &Reconnected, cx| {
            this.stale = true;
            this.trouble = None;
            if let Some(openrouter) = &this.openrouter {
                openrouter.update(cx, |openrouter, _| openrouter.reconnected());
            }
            cx.notify();
        })
        .detach();
    }

    pub fn on(&self) -> bool {
        self.to.is_some()
    }

    pub fn language(&self) -> Option<Language> {
        self.to
    }

    pub fn wants_look(&self) -> bool {
        self.stale && self.to.is_some()
    }

    pub fn look(&mut self, cx: &mut Context<Self>) {
        self.heed(cx);
        if !self.wants_look() {
            return;
        }
        self.stale = false;
        let now = cx.background_executor().now();
        if let Some(fresh) = &mut self.fresh {
            fresh.seen |= now.saturating_duration_since(fresh.at) <= GLANCE;
        }
        self.fresh.take_if(|fresh| !fresh.seen);
        self.glance(cx);
        let next = match (&self.now, &self.lyrics) {
            (Some(now), Some(lyrics)) if self.known(&now.key).is_some() => {
                let upcoming = lyrics.read(cx).upcoming(cx);
                upcoming.map(|(take, sheet)| (now.song + 1, take, sheet.clone()))
            }
            _ => None,
        };
        let next = next.as_ref().map(|(song, take, sheet)| Page {
            song: *song,
            take: *take,
            sheet,
        });
        self.advance(next, cx);
    }

    pub fn shown(&self, take: u64) -> Option<&Arc<Translation>> {
        let now = self.now.as_ref().filter(|now| now.take == take)?;
        match self.known(&now.key) {
            Some(translation) => translation.as_ref(),
            None => [&self.meanwhile, &self.former]
                .into_iter()
                .flatten()
                .find(|(key, _)| *key == now.key)
                .map(|(_, translation)| translation),
        }
    }

    pub fn note(&self, cx: &App) -> Option<PackNote> {
        self.to?;
        if self.asking(cx).is_some() {
            return Some(PackNote::Asking);
        }
        if let Some((trouble, _)) = &self.notice {
            return Some(PackNote::Trouble(*trouble));
        }
        if let Some(fetching) = &self.fetching {
            let size = fetching.progress.size();
            return Some(PackNote::Fetching {
                language: fetching.pair.from,
                size,
                percent: size.map(|size| (fetching.progress.done() * 100 / size).min(100) as u32),
            });
        }
        let (pair, trouble) = self.trouble?;
        (self.lacking.contains(&pair) && !(self.lost)(cx)).then_some(PackNote::Failed {
            language: pair.from,
            trouble,
        })
    }

    pub fn stop(&mut self, cx: &mut Context<Self>) {
        if let Some(at) = self.asking(cx) {
            let ask = self.asks.remove(at);
            if let Some(now) = self.now.clone() {
                self.turn(&now, &ask.mark, true);
            }
            self.advance(None, cx);
            cx.notify();
            return;
        }
        if self.notice.take().is_some() {
            cx.notify();
            return;
        }
        let trouble = self.trouble.take().map(|(pair, _)| pair);
        if let Some(pair) = self.fetching.take().map(|now| now.pair).or(trouble) {
            self.declined.push(pair);
            cx.notify();
        }
    }

    pub fn can_repeat(&self) -> bool {
        self.mode == Mode::Large && self.to.is_some() && self.now.is_some()
    }

    pub fn repeat(&mut self, cx: &mut Context<Self>) {
        let (Some(to), Some(now), Some(openrouter)) =
            (self.to, self.now.clone(), self.openrouter.clone())
        else {
            return;
        };
        if self.mode != Mode::Large || self.asking(cx).is_some() {
            return;
        }
        let mark = self.mark(cx);
        openrouter.update(cx, |openrouter, _| openrouter.forgive(&mark));
        self.renew(true, cx);
        self.consult(now, to, Recall::Nothing, cx);
        cx.notify();
    }

    fn renew(&mut self, insisted: bool, cx: &App) {
        let mark = self.mark(cx);
        self.former = self.now.as_ref().and_then(|now| {
            let shown = self.shown(now.take).cloned()?;
            Some((now.key.clone(), shown))
        });
        if let Some(now) = &self.now {
            let ours = |one: &Turned| one.song == now.song || one.key == now.key;
            self.turned
                .retain(|one| one.mark != mark || !ours(one) || one.for_good && !insisted);
        }
        self.ready.clear();
        self.stopgaps.clear();
        self.notice = None;
        self.meanwhile = None;
        self.work = None;
        self.lacking.clear();
        self.stale = true;
    }

    pub fn retry(&mut self, cx: &mut Context<Self>) {
        self.trouble = None;
        self.fetch(cx);
        cx.notify();
    }

    pub fn held(&self) -> Option<&[(Pair, u64)]> {
        self.held.as_deref()
    }

    pub fn measure(&mut self, cx: &mut Context<Self>) {
        let shop = self.shop.clone();
        let held = cx.background_executor().spawn(async move { shop.held() });
        self.measuring = Some(cx.spawn(async move |this, cx| {
            let held = held.await;
            this.update(cx, |this, cx| {
                this.measuring = None;
                if this.held.as_ref() != Some(&held) {
                    this.held = Some(held);
                    cx.notify();
                }
            })
            .ok();
        }));
    }

    pub fn measuring(&self) -> bool {
        self.measuring.is_some()
    }

    pub fn remove(&mut self, pair: Pair, cx: &mut Context<Self>) {
        if let Some(held) = &mut self.held {
            held.retain(|(one, _)| *one != pair);
        }
        let shop = self.shop.clone();
        let removed = cx
            .background_executor()
            .spawn(async move { shop.remove(pair) });
        cx.spawn(async move |this, cx| {
            removed.await;
            this.update(cx, |this, cx| this.measure(cx)).ok();
        })
        .detach();
        cx.notify();
    }

    fn heed(&mut self, cx: &mut Context<Self>) {
        let to = wished(&self.settings, cx);
        if let Some(openrouter) = self.openrouter.clone().filter(|_| to.is_some()) {
            openrouter.update(cx, |openrouter, cx| openrouter.wake(cx));
        }
        let mode = self.wished_mode(cx);
        let openrouter = self.openrouter.as_ref().map(|one| one.read(cx));
        let picks = openrouter.map_or(0, OpenRouter::picks);
        let has_key = openrouter.is_some_and(OpenRouter::has_key);
        let picked = std::mem::replace(&mut self.picks, picks) != picks;
        if picked {
            let at = cx.background_executor().now();
            self.fresh = self.song.map(|song| Fresh {
                song,
                at,
                seen: false,
            });
        }
        if (to, mode) == (self.to, self.mode) {
            if picked && mode == Mode::Large {
                self.asks.retain(|ask| ask.sent);
                self.renew(false, cx);
                cx.notify();
            }
            return;
        }
        let former = self.now.as_ref().filter(|_| to == self.to).and_then(|now| {
            let shown = self.shown(now.take).cloned()?;
            Some((now.key.clone(), shown))
        });
        self.former = former;
        self.to = to;
        self.mode = mode;
        self.asks.retain(|ask| has_key && ask.sent);
        self.turned.clear();
        self.stopgaps.clear();
        self.notice = None;
        self.now = None;
        self.meanwhile = None;
        self.work = None;
        self.lacking.clear();
        self.unprepared = None;
        self.fetching = None;
        self.trouble = None;
        self.declined.clear();
        self.renewed.clear();
        self.ready.clear();
        self.stale = true;
        cx.notify();
    }

    fn wished_mode(&self, cx: &App) -> Mode {
        let large = self.openrouter.as_ref().is_some_and(|openrouter| {
            let openrouter = openrouter.read(cx);
            openrouter.wanted(cx) && openrouter.has_key()
        });
        match large {
            true => Mode::Large,
            false => Mode::Computer,
        }
    }

    fn waits(&self, cx: &App) -> bool {
        self.openrouter.as_ref().is_some_and(|openrouter| {
            let openrouter = openrouter.read(cx);
            openrouter.wanted(cx) && openrouter.reading_key()
        })
    }

    fn mark(&self, cx: &App) -> String {
        let choice = self.openrouter.as_ref().map(|one| one.read(cx).choice());
        choice.map_or_else(String::new, |choice| choice.mark().to_owned())
    }

    fn asking(&self, cx: &App) -> Option<usize> {
        let now = self.now.as_ref().filter(|_| self.mode == Mode::Large)?;
        let (mark, own) = (self.mark(cx), self.wants_own(now, cx));
        let ours = |ask: &Ask| ask.key == now.key || ask.sent && ask.song == now.song;
        let counts = |ask: &Ask| ask.mark == mark || !own && ask.sent;
        self.asks
            .iter()
            .position(|ask| Some(ask.to) == self.to && ours(ask) && counts(ask))
    }

    fn wants_own(&self, text: &Text, cx: &App) -> bool {
        let fresh = self.fresh.as_ref();
        fresh.is_some_and(|fresh| fresh.seen && fresh.song == text.song) && !self.turned(text, cx)
    }

    fn turn(&mut self, text: &Text, mark: &str, for_good: bool) {
        self.turned.push_front(Turned {
            key: text.key.clone(),
            song: text.song,
            mark: mark.to_owned(),
            for_good,
        });
        self.turned.truncate(TURNED);
    }

    fn turned(&self, text: &Text, cx: &App) -> bool {
        let mark = self.mark(cx);
        self.turned
            .iter()
            .filter(|one| one.mark == mark)
            .any(|one| one.song == text.song || one.for_good && one.key == text.key)
    }

    fn halt(&mut self, cx: &mut Context<Self>) {
        if let Some(openrouter) = self.openrouter.clone() {
            openrouter.update(cx, |openrouter, cx| openrouter.halt(cx));
        }
        if self.asks.is_empty() {
            return;
        }
        self.asks.clear();
        self.stale = true;
        self.advance(None, cx);
        cx.notify();
    }

    fn stays_home(&self, about: &About, cx: &App) -> bool {
        about.file.is_some() && !self.settings.read(cx).lyrics_for_local_files()
    }

    fn free_to_send(&self, about: &About, mark: &str, cx: &App) -> bool {
        let openrouter = self.openrouter.as_ref();
        let rests = openrouter.is_none_or(|one| one.read(cx).rests(mark, cx).is_some());
        !rests && !self.stays_home(about, cx) && !(self.lost)(cx)
    }

    fn hold_back(&mut self, text: &Text, about: &About, mark: &str, cx: &mut Context<Self>) {
        let Some(openrouter) = self.openrouter.clone() else {
            return;
        };
        let rests = openrouter.read(cx).rests(mark, cx);
        if rests.is_none() && !self.stays_home(about, cx) {
            self.fail(text, mark, TranslatorTrouble::Offline.into(), cx);
            return;
        }
        if let Some(trouble) = rests
            && !self.stays_home(about, cx)
            && openrouter.update(cx, |openrouter, _| openrouter.tells(trouble))
        {
            self.tell_trouble(trouble, cx);
        }
        self.turn(text, mark, false);
        self.stale = true;
        self.advance(None, cx);
        cx.notify();
    }

    fn slipped(&mut self, mark: &str, setback: Setback, cx: &mut Context<Self>) {
        let Some(openrouter) = self.openrouter.clone() else {
            return;
        };
        openrouter.update(cx, |openrouter, cx| {
            openrouter.slipped(mark, setback, cx);
            cx.notify();
        });
        for ask in &self.asks {
            if openrouter.read(cx).rests(&ask.mark, cx).is_some() {
                ask.gate.shut();
            }
        }
    }

    fn outgrow(&mut self, text: &Text, cx: &App) {
        if self.mode == Mode::Large && self.stopgaps.contains(&text.key) && !self.turned(text, cx) {
            self.stopgaps.retain(|key| *key != text.key);
            self.ready.retain(|(key, _)| *key != text.key);
        }
    }

    fn follows(&self, take: u64) -> bool {
        self.now.as_ref().is_some_and(|now| now.take == take)
    }

    fn known(&self, key: &Key) -> Option<&Option<Arc<Translation>>> {
        self.ready
            .iter()
            .find(|(held, _)| held == key)
            .map(|(_, translation)| translation)
    }

    fn turn_to(&mut self, page: Option<Page<'_>>, cx: &mut Context<Self>) {
        let Some(to) = self.to else {
            return;
        };
        self.song = page.as_ref().map(|page| page.song);
        let Some(page) = page else {
            if self.now.take().is_some() {
                self.leave(None);
                cx.notify();
            }
            return;
        };
        if self.follows(page.take) {
            return;
        }
        let text = Text::new(&page, to);
        let before_song = self.now.as_ref().map(|now| now.song);
        let before = match self.now.take() {
            Some(before) if before.key == text.key => {
                if before.song != text.song {
                    self.outgrow(&text, cx);
                }
                self.now = Some(text);
                cx.notify();
                return;
            }
            before => before.filter(|before| before.song == text.song),
        };
        let told = before.and_then(|before| {
            let translation = self
                .known(&before.key)
                .cloned()
                .flatten()
                .or_else(|| self.meanwhile.as_ref().map(|(_, now)| now.clone()))?;
            Some(text.borrowed(&before, &translation))
        });
        self.leave(Some(&text.key));
        if before_song != Some(text.song) {
            self.outgrow(&text, cx);
        }
        if let Some(told) = told {
            self.borrow(&text, told);
        }
        self.now = Some(text);
        cx.notify();
    }

    fn borrow(&mut self, text: &Text, (flat, whole): (Vec<Option<SharedString>>, bool)) {
        if self.known(&text.key).is_some() {
            return;
        }
        let laid = text.laid(flat);
        match (whole, laid) {
            (true, laid) => self.keep(text.key.clone(), laid),
            (false, Some(laid)) => self.meanwhile = Some((text.key.clone(), laid)),
            (false, None) => {}
        }
    }

    fn leave(&mut self, next: Option<&Key>) {
        self.work = self.work.take().filter(|work| Some(&work.key) == next);
        self.lacking.clear();
        self.unprepared = None;
        self.meanwhile = None;
        self.asks
            .retain(|ask| ask.sent || next.is_some_and(|next| *next == ask.key));
        self.former
            .take_if(|(key, _)| next.is_none_or(|next| next != key));
    }

    fn advance(&mut self, next: Option<Page<'_>>, cx: &mut Context<Self>) {
        let (Some(to), Some(now)) = (self.to, &self.now) else {
            return;
        };
        if self.known(&now.key).is_none() {
            let working = self.work.as_ref().is_some_and(|work| work.key == now.key)
                || self.asking(cx).is_some()
                || self.waits(cx);
            let large = self.mode == Mode::Large;
            let recall = match self.wants_own(now, cx) {
                true => Recall::Own,
                false => Recall::Any,
            };
            match (working, self.lacking.is_empty()) {
                (true, _) => {}
                (false, true) if large => self.consult(now.clone(), to, recall, cx),
                (false, true) => self.start(now.clone(), to, cx),
                (false, false) => self.fetch(cx),
            }
            return;
        }
        let ahead = self.mode == Mode::Computer && self.work.is_none();
        let Some(next) = next.filter(|_| ahead) else {
            return;
        };
        let next = Text::new(&next, to);
        if self.known(&next.key).is_none() && self.unprepared.as_ref() != Some(&next.key) {
            self.start(next, to, cx);
        }
    }

    fn consult(&mut self, text: Text, to: Language, recall: Recall, cx: &mut Context<Self>) {
        let mark = self.mark(cx);
        let (cache, asked, key) = (self.cache.clone(), text.clone(), text.key.clone());
        let unwritten = self.unwritten.clone();
        let plan = cx
            .background_executor()
            .spawn(async move { large_plan(&asked, to, &mark, recall, (&cache, &unwritten)) });
        let task = cx.spawn(async move |this, cx| {
            let plan = plan.await;
            this.update(cx, |this, cx| match plan {
                LargePlan::Nothing => this.made(&text, None, cx),
                LargePlan::Kept(flat) => this.made(&text, Some(flat), cx),
                LargePlan::TooMuch => {
                    this.work = None;
                    this.start(text, to, cx);
                }
                LargePlan::Ask(from) => {
                    this.work = None;
                    match this.turned(&text, cx) {
                        true => this.start(text, to, cx),
                        false => this.ask(text, from, to, cx),
                    }
                }
            })
            .ok();
        });
        self.work = Some(Work { key, _task: task });
    }

    fn ask(&mut self, text: Text, from: Language, to: Language, cx: &mut Context<Self>) {
        let Some(openrouter) = self.openrouter.clone() else {
            return;
        };
        let choice = openrouter.read(cx).choice().clone();
        let mark = choice.mark().to_owned();
        let about = self.about.clone();
        if !self.free_to_send(&about, &mark, cx) {
            self.hold_back(&text, &about, &mark, cx);
            return;
        }
        openrouter.update(cx, |openrouter, cx| openrouter.renew(cx));
        let known = self
            .meanwhile
            .as_ref()
            .filter(|(key, _)| *key == text.key)
            .map(|(_, translation)| translation.flat())
            .unwrap_or_default();
        let names = match &about.file {
            None => Task::ready((about.title.clone(), about.artist.clone())),
            Some(file) => self
                .names
                .as_ref()
                .map_or_else(|| Task::ready(Default::default()), |names| names(file, cx)),
        };
        let gate = Gate::default();
        let mut order = Order {
            title: String::new(),
            artist: String::new(),
            from,
            to,
            lines: text.lines.clone(),
            known,
            gate: gate.clone(),
        };
        let unwritten = self.unwritten.clone();
        let (shop, cache) = (self.shop.clone(), self.cache.clone());
        let (key, song, asked) = (text.key.clone(), text.song, mark.clone());
        let task = cx.spawn(async move |this, cx| {
            let background = cx.background_executor().clone();
            background.timer(SETTLE).await;
            (order.title, order.artist) = names.await;
            let sent = this.update(cx, |this, cx| {
                if !this.free_to_send(&about, &mark, cx) {
                    this.asks
                        .retain(|ask| ask.key != text.key || ask.mark != mark || ask.sent);
                    this.hold_back(&text, &about, &mark, cx);
                    return None;
                }
                let sending = this
                    .asks
                    .iter_mut()
                    .find(|ask| ask.key == text.key && ask.mark == mark && !ask.sent);
                if let Some(ask) = sending {
                    ask.sent = true;
                }
                openrouter.read(cx).translate(&choice, order)
            });
            let Ok(Some(translating)) = sent else {
                return;
            };
            let mut reply = translating.await;
            if let Ok(reply) = &mut reply {
                let keep = |flat: Flat| {
                    let (cache, key) = (cache.clone(), large_key(&text.key, &mark));
                    let unwritten = unwritten.clone();
                    background.spawn(async move {
                        let kept = write_down(&cache, &key, LARGE_VERSION, from, flat.clone());
                        let mut unwritten = held(&unwritten);
                        match kept {
                            true => unwritten.remove(&key),
                            false => unwritten.insert(key, flat),
                        };
                    })
                };
                keep(reply.told.flat.clone()).await;
                if fill(reply, &text, (from, to), shop, &background).await {
                    keep(reply.told.flat.clone()).detach();
                }
            }
            this.update(cx, |this, cx| {
                this.asked(text, to, &mark, reply, cx);
            })
            .ok();
        });
        self.asks.push(Ask {
            key,
            song,
            to,
            mark: asked,
            sent: false,
            gate,
            _task: task,
        });
        cx.notify();
    }

    fn asked(
        &mut self,
        text: Text,
        to: Language,
        mark: &str,
        reply: Result<Reply, Setback>,
        cx: &mut Context<Self>,
    ) {
        self.asks
            .retain(|ask| ask.key != text.key || ask.mark != mark);
        self.stale = true;
        cx.notify();
        let Some(openrouter) = self.openrouter.clone() else {
            return;
        };
        let current = self.mark(cx) == mark;
        if self.mode != Mode::Large || self.to != Some(to) || !current && reply.is_err() {
            match reply {
                Ok(Reply { setback: None, .. }) => {
                    openrouter.update(cx, |openrouter, _| openrouter.worked(mark));
                }
                Ok(Reply {
                    setback: Some(setback),
                    ..
                })
                | Err(setback) => self.slipped(mark, setback, cx),
            }
            self.advance(None, cx);
            return;
        }
        let reply = match reply {
            Ok(reply) => reply,
            Err(setback) => {
                self.fail(&text, mark, setback, cx);
                return;
            }
        };
        match reply.setback {
            Some(setback) => self.slipped(mark, setback, cx),
            None => openrouter.update(cx, |openrouter, _| openrouter.worked(mark)),
        }
        let laid = text.told(reply.told.flat);
        let now = self.now.clone();
        if !current {
            let own = now.as_ref().is_some_and(|now| self.wants_own(now, cx));
            match now.filter(|now| now.key == text.key) {
                Some(_) if own => {
                    if let Some(laid) = laid {
                        self.former = Some((text.key, laid));
                    }
                }
                Some(_) => self.keep(text.key, laid),
                None => {}
            }
            self.advance(None, cx);
            return;
        }
        self.keep(text.key.clone(), laid.clone());
        if let Some(now) = now.filter(|now| now.song == text.song && now.key != text.key)
            && let Some(laid) = laid
        {
            let told = now.borrowed(&text, &laid);
            self.borrow(&now, told);
        }
    }

    fn fail(&mut self, text: &Text, mark: &str, setback: Setback, cx: &mut Context<Self>) {
        let Some(openrouter) = self.openrouter.clone() else {
            return;
        };
        self.slipped(mark, setback, cx);
        let news = openrouter.update(cx, |openrouter, _| openrouter.tells(setback.trouble));
        if news {
            self.tell_trouble(setback.trouble, cx);
        }
        let for_good = matches!(
            setback.trouble,
            TranslatorTrouble::Refused | TranslatorTrouble::Muddled
        );
        self.turn(text, mark, for_good);
        self.stale = true;
        self.advance(None, cx);
        cx.notify();
    }

    fn tell_trouble(&mut self, trouble: TranslatorTrouble, cx: &mut Context<Self>) {
        let fading = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(NOTICE).await;
            this.update(cx, |this, cx| {
                this.notice = None;
                cx.notify();
            })
            .ok();
        });
        self.notice = Some((trouble, fading));
    }

    fn start(&mut self, text: Text, to: Language, cx: &mut Context<Self>) {
        if self.mode == Mode::Large && !self.stopgaps.contains(&text.key) {
            self.stopgaps.push_front(text.key.clone());
            self.stopgaps.truncate(RECENT);
        }
        let (shop, cache) = (self.shop.clone(), self.cache.clone());
        let key = text.key.clone();
        let task = cx.spawn(async move |this, cx| {
            let background = cx.background_executor().clone();
            let (stock, kept, asked) = (shop.clone(), cache.clone(), text.clone());
            let plan = background
                .spawn(async move { plan(&asked, to, stock.as_ref(), &kept) })
                .await;
            let (from, steps) = match plan {
                Plan::Nothing => {
                    this.update(cx, |this, cx| this.made(&text, None, cx)).ok();
                    return;
                }
                Plan::Kept(flat) => {
                    this.update(cx, |this, cx| this.made(&text, Some(flat), cx))
                        .ok();
                    return;
                }
                Plan::Make { missing, .. } if !missing.is_empty() => {
                    this.update(cx, |this, cx| this.lacks(&text, missing, cx))
                        .ok();
                    return;
                }
                Plan::Make { from, steps, .. } => (from, steps),
            };
            match shop.make(&text.lines, from, to).await {
                Ok(Some(flat)) => {
                    let (key, kept) = (text.key.clone(), flat.clone());
                    background
                        .spawn(async move { store(&cache, &key, from, to, kept) })
                        .detach();
                    this.update(cx, |this, cx| this.made(&text, Some(flat), cx))
                        .ok();
                }
                Ok(None) => {
                    this.update(cx, |this, _| this.work = None).ok();
                }
                Err(error) => {
                    log::warn!("translation: cannot translate a song: {error:#}");
                    let weeded = background.spawn(async move { shop.weed(&steps) }).await;
                    this.update(cx, |this, cx| this.broke(&text, weeded, cx))
                        .ok();
                }
            }
        });
        self.work = Some(Work { key, _task: task });
    }

    fn made(&mut self, text: &Text, flat: Option<Flat>, cx: &mut Context<Self>) {
        self.work = None;
        self.stale = true;
        let laid = flat.and_then(|flat| text.told(flat));
        self.keep(text.key.clone(), laid);
        cx.notify();
    }

    fn keep(&mut self, key: Key, laid: Option<Arc<Translation>>) {
        self.ready.retain(|(held, _)| *held != key);
        self.ready.push_front((key, laid));
        self.ready.truncate(RECENT);
        self.former
            .take_if(|(key, _)| self.ready.front().is_some_and(|(kept, _)| kept == key));
    }

    fn lacks(&mut self, text: &Text, missing: Vec<Pair>, cx: &mut Context<Self>) {
        self.work = None;
        match self.now.as_ref().is_some_and(|now| now.key == text.key) {
            true => {
                self.lacking = missing;
                self.fetch(cx);
            }
            false => self.unprepared = Some(text.key.clone()),
        }
    }

    fn broke(&mut self, text: &Text, weeded: Vec<Pair>, cx: &mut Context<Self>) {
        self.work = None;
        self.stale = true;
        let again = weeded.iter().any(|pair| !self.renewed.contains(pair));
        self.renewed.extend(weeded);
        self.held = None;
        if !again {
            self.keep(text.key.clone(), None);
        }
        cx.notify();
    }

    fn fetch(&mut self, cx: &mut Context<Self>) {
        let Some(&pair) = self.lacking.first() else {
            return;
        };
        let refused = self.declined.contains(&pair)
            || self.trouble.is_some_and(|(troubled, _)| troubled == pair);
        if self.fetching.is_some() || refused || (self.lost)(cx) {
            return;
        }
        let progress = Arc::new(Progress::default());
        let bringing = self.shop.fetch(pair, progress.clone());
        let task = cx.spawn(async move |this, cx| {
            let brought = bringing.await;
            this.update(cx, |this, cx| this.fetched(pair, brought, cx))
                .ok();
        });
        self.fetching = Some(Fetching {
            pair,
            progress,
            _task: task,
            _telling: Self::tell(cx),
        });
        cx.notify();
    }

    fn fetched(&mut self, pair: Pair, brought: Result<(), PackTrouble>, cx: &mut Context<Self>) {
        self.fetching = None;
        self.stale = true;
        match brought {
            Ok(()) => {
                self.lacking.retain(|lacking| *lacking != pair);
                self.unprepared = None;
                self.measure(cx);
                self.advance(None, cx);
            }
            Err(trouble) => self.trouble = Some((pair, trouble)),
        }
        cx.notify();
    }

    fn tell(cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            let mut told = 0;
            loop {
                cx.background_executor().timer(TELLING).await;
                let telling = this.update(cx, |this, cx| {
                    let Some(fetching) = &this.fetching else {
                        return false;
                    };
                    let done = fetching.progress.done();
                    if done != told {
                        told = done;
                        cx.notify();
                    }
                    true
                });
                if !telling.unwrap_or(false) {
                    break;
                }
            }
        })
    }

    fn glance(&mut self, cx: &mut Context<Self>) {
        let (Some(_), Some(lyrics)) = (self.to, self.lyrics.clone()) else {
            return;
        };
        let lyrics = lyrics.read(cx);
        let about = lyrics.about().map(|(id, title, artist)| About {
            title: title.to_owned(),
            artist: artist.to_owned(),
            file: id.is_local().then(|| id.clone()),
        });
        self.about = about.unwrap_or_default();
        let (song, take) = (lyrics.song(), lyrics.revision());
        if self.follows(take) {
            return;
        }
        let sheet = match lyrics.state() {
            LyricsState::Ready => lyrics.current().map(|hit| hit.lyrics.clone()),
            _ => None,
        };
        let page = sheet.as_ref().map(|sheet| Page { song, take, sheet });
        self.turn_to(page, cx);
    }
}

fn wished(settings: &Entity<AppSettings>, cx: &App) -> Option<Language> {
    let settings = settings.read(cx);
    settings
        .lyrics_translation()
        .then(|| match settings.lyrics_translation_language() {
            Some(code) => Language::read(code),
            None => app_language(),
        })?
}

pub fn app_language() -> Option<Language> {
    Language::read(i18n::language().id())
}

pub fn language_name(language: Language) -> SharedString {
    i18n::lookup(
        match language {
            Language::Albanian => "language-sq",
            Language::Catalan => "language-ca",
            Language::ChineseSimplified => "language-zh-hans",
            Language::ChineseTraditional => "language-zh-hant",
            Language::Czech => "language-cs",
            Language::English => "language-en",
            Language::French => "language-fr",
            Language::German => "language-de",
            Language::Indonesian => "language-id",
            Language::Italian => "language-it",
            Language::Japanese => "language-ja",
            Language::Korean => "language-ko",
            Language::Persian => "language-fa",
            Language::Polish => "language-pl",
            Language::Portuguese => "language-pt",
            Language::Russian => "language-ru",
            Language::Spanish => "language-es",
            Language::Turkish => "language-tr",
            Language::Ukrainian => "language-uk",
            Language::Vietnamese => "language-vi",
        },
        None,
    )
}

fn plan(text: &Text, to: Language, shop: &dyn Shop, cache: &storage::Cache) -> Plan {
    let Some(from) = detect_song(&text.lines) else {
        return Plan::Nothing;
    };
    let Some(steps) = route(from, to) else {
        return Plan::Nothing;
    };
    if let Some(flat) = recalled(cache, text, to) {
        return Plan::Kept(flat);
    }
    Plan::Make {
        from,
        missing: shop.missing(&steps),
        steps,
    }
}

fn large_plan(
    text: &Text,
    to: Language,
    mark: &str,
    recall: Recall,
    kept: (&storage::Cache, &Unwritten),
) -> LargePlan {
    let Some(from) = detect_song(&text.lines).filter(|from| route(*from, to).is_some()) else {
        return LargePlan::Nothing;
    };
    match recalled_large(kept, text, mark, recall) {
        Some(flat) => LargePlan::Kept(flat),
        None if too_much(&text.lines) => LargePlan::TooMuch,
        None => LargePlan::Ask(from),
    }
}

async fn fill(
    reply: &mut Reply,
    text: &Text,
    (from, to): (Language, Language),
    shop: Arc<dyn Shop>,
    background: &BackgroundExecutor,
) -> bool {
    let steps = route(from, to).unwrap_or_default();
    if reply.told.missing.is_empty() {
        return false;
    }
    let stock = shop.clone();
    let lacking = background.spawn(async move { stock.missing(&steps) }).await;
    if !lacking.is_empty() {
        return false;
    }
    let left = |(at, line): (usize, &String)| match reply.told.missing.contains(&at) {
        true => line.clone(),
        false => String::new(),
    };
    let lines = text.lines.iter().enumerate().map(left).collect::<Vec<_>>();
    let Ok(Some(small)) = shop.make(&lines, from, to).await else {
        return false;
    };
    for &line in &reply.told.missing {
        reply.told.flat[line] = small.get(line).cloned().flatten();
    }
    true
}

fn large_key(key: &Key, mark: &str) -> String {
    format!("{}:openrouter:{mark}", key.as_str())
}

fn held(unwritten: &Unwritten) -> MutexGuard<'_, BTreeMap<String, Flat>> {
    unwritten.lock().unwrap_or_else(PoisonError::into_inner)
}

fn tagged_names(
    session: &Entity<Session>,
    io: &Io,
    id: &TrackId,
    cx: &App,
) -> Task<(String, String)> {
    let editor = Shelf::of_track(id)
        .and_then(|shelf| session.read(cx).features_of(shelf).get::<dyn TagEditing>());
    let Some(editor) = editor else {
        return Task::ready(Default::default());
    };
    let id = id.to_string();
    let read = io.spawn(async move { editor.track_tags(&id).await });
    cx.background_executor().spawn(async move {
        match crate::join(read).await {
            Ok(tags) => (tags.title, tags.artists.join(", ")),
            Err(error) => {
                log::warn!("translation: cannot read the tags of a file: {error:#}");
                Default::default()
            }
        }
    })
}

fn recalled_large(
    (cache, unwritten): (&storage::Cache, &Unwritten),
    text: &Text,
    mark: &str,
    recall: Recall,
) -> Option<Flat> {
    if recall == Recall::Nothing {
        return None;
    }
    let own = large_key(&text.key, mark);
    let any = large_key(&text.key, "");
    let read = |(version, value): (String, String)| {
        let kept = serde_json::from_str::<Kept>(&value).ok()?;
        (version == LARGE_VERSION && kept.lines.len() == text.lines.len()).then_some(kept.lines)
    };
    let warn = |error: &anyhow::Error| {
        log::warn!("translation: cannot recall a translation: {error:#}");
    };
    let whole = |flat: &&Flat| flat.len() == text.lines.len();
    if let Some(flat) = held(unwritten).get(&own).filter(whole) {
        return Some(flat.clone());
    }
    let found = cache.translation(&own, now()).inspect_err(warn);
    found.ok().flatten().and_then(read).or_else(|| {
        if recall == Recall::Own {
            return None;
        }
        let near = held(unwritten)
            .range(any.clone()..)
            .next()
            .filter(|(key, _)| key.starts_with(&any))
            .map(|(_, flat)| flat.clone());
        if let Some(flat) = near.filter(|flat| whole(&flat)) {
            return Some(flat);
        }
        let found = cache.translation_under(&any, now()).inspect_err(warn);
        found.ok()?.and_then(read)
    })
}

fn recalled(cache: &storage::Cache, text: &Text, to: Language) -> Option<Flat> {
    let (made_by, value) = cache
        .translation(text.key.as_str(), now())
        .inspect_err(|error| log::warn!("translation: cannot recall a translation: {error:#}"))
        .ok()??;
    let kept: Kept = serde_json::from_str(&value).ok()?;
    let from = Language::read(&kept.from)?;
    (made_by == version(from, to) && kept.lines.len() == text.lines.len()).then_some(kept.lines)
}

fn store(cache: &storage::Cache, key: &Key, from: Language, to: Language, lines: Flat) {
    write_down(cache, key.as_str(), &version(from, to), from, lines);
}

fn write_down(
    cache: &storage::Cache,
    key: &str,
    version: &str,
    from: Language,
    lines: Flat,
) -> bool {
    let kept = Kept {
        from: from.code().to_owned(),
        lines,
    };
    let stored = serde_json::to_string(&kept)
        .context("cannot write it down")
        .and_then(|value| cache.keep_translation(key, version, &value, now(), KEPT_BYTES));
    stored
        .inspect_err(|error| log::warn!("translation: cannot keep a translation: {error:#}"))
        .is_ok()
}

fn version(from: Language, to: Language) -> String {
    let mut version = ENGINE.to_string();
    for step in route(from, to).unwrap_or_default() {
        for file in step.files() {
            write!(version, ":{}", &file.hash[..MARK]).ok();
        }
    }
    version
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64)
}
