mod arriving;

use std::cell::{Cell, RefCell};
use std::sync::Mutex;

use anyhow::{Result, bail};
use futures::FutureExt as _;
use futures::channel::oneshot;
use gpui::{AppContext as _, TestAppContext};
use music::{Lyrics as Sheet, LyricsLine};
use serde_json::json;
use translate::{Language, Pair};

use super::answer::Told;
use super::models::Target;
use super::*;
use crate::translation::depot::{PackTrouble, Progress, Shop};
use crate::translation::text::{Flat, Page};
use crate::translation::{About, GLANCE, NOTICE, PackNote, SETTLE, Translations};

const KEY: &str = "sk-or-v1-pretend-0000000000007f3a";
const ENGLISH: &str = "I keep a lantern burning for the boats\nNobody told the harbour we were coming\n(ooh, ooh)\nMy pockets full of sand and little notes";
const OTHER: &str =
    "The baker sings before the city wakes\nAnd every street is smelling like a promise";
const POLISH: &str = "Wracam do domu nad ranem\nA w oknach gasną ostatnie światła\nNikt nie czeka na mnie przy drzwiach";

type Answer = oneshot::Sender<Result<Reply, Setback>>;

#[derive(Default)]
struct Pretend {
    asked: Mutex<Vec<(Order, Target, Option<Answer>)>>,
    checks: Mutex<Vec<Result<(), Setback>>>,
    checked: Mutex<usize>,
    lists: Mutex<Vec<Catalogue>>,
    listed: Mutex<usize>,
}

#[derive(Default)]
struct Drawer {
    key: RefCell<Option<ApiKey>>,
    locked: Cell<bool>,
    read: Cell<usize>,
}

#[derive(Default)]
struct Small {
    empty: bool,
    made: Mutex<Vec<Vec<String>>>,
}

struct Bench {
    pretend: Arc<Pretend>,
    drawer: Rc<Drawer>,
    small: Arc<Small>,
    settings: Entity<AppSettings>,
    openrouter: Entity<OpenRouter>,
    all: Entity<Translations>,
    root: tempfile::TempDir,
}

impl Exchange for Pretend {
    fn check(&self, _: ApiKey) -> BoxFuture<'static, Result<(), Setback>> {
        *self.checked.lock().unwrap() += 1;
        let told = self.checks.lock().unwrap().pop().unwrap_or(Ok(()));
        async move { told }.boxed()
    }

    fn catalogue(&self) -> BoxFuture<'static, Result<Catalogue>> {
        *self.listed.lock().unwrap() += 1;
        let list = self.lists.lock().unwrap().pop();
        async move { list.ok_or_else(|| anyhow::anyhow!("no list")) }.boxed()
    }

    fn translate(
        &self,
        _: ApiKey,
        order: Order,
        target: Target,
    ) -> BoxFuture<'static, Result<Reply, Setback>> {
        let (sender, answer) = oneshot::channel();
        let asked = (order, target, Some(sender));
        self.asked.lock().unwrap().push(asked);
        async move {
            answer
                .await
                .unwrap_or_else(|_| Err(TranslatorTrouble::Busy.into()))
        }
        .boxed()
    }
}

impl Safe for Rc<Drawer> {
    fn read(&self, _: &App) -> Task<Result<Option<ApiKey>>> {
        self.as_ref().read.set(self.as_ref().read.get() + 1);
        Task::ready(match self.locked.get() {
            true => Err(anyhow::anyhow!("there is no vault")),
            false => Ok(self.key.borrow().clone()),
        })
    }

    fn write(&self, key: &ApiKey, _: &App) -> Task<Result<()>> {
        Task::ready(self.put(Some(key.clone())))
    }

    fn remove(&self, _: &App) -> Task<Result<()>> {
        Task::ready(self.put(None))
    }
}

impl Drawer {
    fn put(&self, key: Option<ApiKey>) -> Result<()> {
        if self.locked.get() {
            bail!("there is no vault");
        }
        *self.key.borrow_mut() = key;
        Ok(())
    }
}

impl Shop for Small {
    fn missing(&self, steps: &[Pair]) -> Vec<Pair> {
        match self.empty {
            true => steps.to_vec(),
            false => Vec::new(),
        }
    }

    fn fetch(&self, _: Pair, _: Arc<Progress>) -> BoxFuture<'static, Result<(), PackTrouble>> {
        std::future::pending().boxed()
    }

    fn make(
        &self,
        lines: &[String],
        _: Language,
        _: Language,
    ) -> BoxFuture<'static, Result<Option<Flat>>> {
        self.made.lock().unwrap().push(lines.to_vec());
        let told = lines
            .iter()
            .map(|line| translate::sung(line).then(|| format!("<{line}>")))
            .collect();
        async move { Ok(Some(told)) }.boxed()
    }

    fn weed(&self, _: &[Pair]) -> Vec<Pair> {
        Vec::new()
    }

    fn held(&self) -> Vec<(Pair, u64)> {
        Vec::new()
    }

    fn remove(&self, _: Pair) {}
}

impl Bench {
    fn new(cx: &mut TestAppContext) -> Self {
        Self::with(true, Small::default(), cx)
    }

    fn with(key: bool, small: Small, cx: &mut TestAppContext) -> Self {
        let root = tempfile::tempdir().unwrap();
        let settings = cx.new(|_| AppSettings::scratch(root.path()));
        settings.update(cx, |settings, cx| {
            settings.set_lyrics_translation(true, cx);
            settings.set_lyrics_translation_language(Some("pl"), cx);
            settings.set_lyrics_translator(Translator::OpenRouter, cx);
        });
        let drawer = Rc::new(Drawer::default());
        *drawer.key.borrow_mut() = ApiKey::read(KEY).filter(|_| key);
        let (pretend, small) = (Arc::new(Pretend::default()), Arc::new(small));
        let (openrouter, all) = Self::open(&pretend, &drawer, &small, &settings, &root, cx);
        Self {
            pretend,
            drawer,
            small,
            settings,
            openrouter,
            all,
            root,
        }
    }

    fn open(
        pretend: &Arc<Pretend>,
        drawer: &Rc<Drawer>,
        small: &Arc<Small>,
        settings: &Entity<AppSettings>,
        root: &tempfile::TempDir,
        cx: &mut TestAppContext,
    ) -> (Entity<OpenRouter>, Entity<Translations>) {
        let cache = storage::Cache::at(root.path().join("cache.sqlite"));
        let openrouter = cx.new(|cx| {
            OpenRouter::over(
                settings.clone(),
                pretend.clone(),
                Rc::new(drawer.clone()),
                cache.clone(),
                cx,
            )
        });
        let all = cx.new(|cx| {
            let small = small.clone();
            let mut all = Translations::over(settings.clone(), small, cache, |_| false, cx);
            all.join(openrouter.clone(), cx);
            all.about = About {
                title: "Lantern".to_owned(),
                artist: "The Nobodies".to_owned(),
                file: None,
            };
            all
        });
        all.update(cx, |all, cx| all.look(cx));
        cx.run_until_parked();
        (openrouter, all)
    }

    fn reopen(&mut self, cx: &mut TestAppContext) {
        let (openrouter, all) = Self::open(
            &self.pretend,
            &self.drawer,
            &self.small,
            &self.settings,
            &self.root,
            cx,
        );
        self.openrouter = openrouter;
        self.all = all;
    }

    fn see(&self, song: u64, take: u64, text: &str, cx: &mut TestAppContext) {
        let sheet = Sheet::Synced {
            lines: text
                .lines()
                .map(|line| LyricsLine {
                    text: line.to_owned(),
                    ..LyricsLine::default()
                })
                .collect(),
        };
        self.all.update(cx, |all, cx| {
            let sheet = &sheet;
            all.turn_to(Some(Page { song, take, sheet }), cx);
            all.advance(None, cx);
        });
        cx.run_until_parked();
    }

    fn settle(&self, cx: &mut TestAppContext) {
        cx.executor().advance_clock(SETTLE);
        cx.run_until_parked();
    }

    fn show(&self, song: u64, text: &str, cx: &mut TestAppContext) {
        self.see(song, song, text, cx);
        self.settle(cx);
    }

    fn answer(&self, at: usize, answer: Result<Reply, Setback>, cx: &mut TestAppContext) {
        let sender = self.pretend.asked.lock().unwrap()[at].2.take().unwrap();
        sender.send(answer).ok();
        cx.run_until_parked();
    }

    fn tell(&self, at: usize, missing: &[usize], cx: &mut TestAppContext) {
        let lines = self.order(at).lines;
        let line = |(at, line): (usize, &String)| {
            (translate::sung(line) && !missing.contains(&at)).then(|| format!("[{line}]"))
        };
        let told = Told {
            flat: lines.iter().enumerate().map(line).collect(),
            missing: missing.to_vec(),
        };
        let reply = Reply {
            told,
            setback: None,
        };
        self.answer(at, Ok(reply), cx);
    }

    fn answer_as(&self, at: usize, told: &str, cx: &mut TestAppContext) {
        let lines = self.order(at).lines;
        let told = Told {
            flat: lines.iter().map(|_| Some(told.to_owned())).collect(),
            missing: Vec::new(),
        };
        let reply = Reply {
            told,
            setback: None,
        };
        self.answer(at, Ok(reply), cx);
    }

    fn look(&self, cx: &mut TestAppContext) {
        self.all.update(cx, |all, cx| {
            all.stale = true;
            all.look(cx);
        });
        cx.run_until_parked();
    }

    fn pick(&self, model: &str, cx: &mut TestAppContext) {
        self.choose(model, cx);
        self.look(cx);
    }

    fn fail(&self, at: usize, trouble: TranslatorTrouble, cx: &mut TestAppContext) {
        self.answer(at, Err(trouble.into()), cx);
    }

    fn order(&self, at: usize) -> Order {
        self.pretend.asked.lock().unwrap()[at].0.clone()
    }

    fn models(&self, at: usize) -> Vec<String> {
        self.pretend.asked.lock().unwrap()[at].1.models.clone()
    }

    fn abandoned(&self, at: usize) -> bool {
        let asked = self.pretend.asked.lock().unwrap();
        asked[at].2.as_ref().unwrap().is_canceled()
    }

    fn asked(&self) -> usize {
        self.pretend.asked.lock().unwrap().len()
    }

    fn small(&self) -> usize {
        self.small.made.lock().unwrap().len()
    }

    fn line(&self, take: u64, line: usize, cx: &mut TestAppContext) -> Option<String> {
        self.all
            .read_with(cx, |all, _| Some(all.shown(take)?.line(line)?.to_string()))
    }

    fn note(&self, cx: &mut TestAppContext) -> Option<PackNote> {
        self.all.read_with(cx, |all, cx| all.note(cx))
    }

    fn wear(&self, translator: Translator, cx: &mut TestAppContext) {
        self.settings.update(cx, |settings, cx| {
            settings.set_lyrics_translator(translator, cx);
        });
        cx.run_until_parked();
    }

    fn choose(&self, model: &str, cx: &mut TestAppContext) {
        let choice = ModelChoice::read(model).unwrap();
        self.openrouter
            .update(cx, |openrouter, cx| openrouter.choose(choice, cx));
        cx.run_until_parked();
    }

    fn save(&self, key: &str, cx: &mut TestAppContext) -> (KeyState, Option<KeyTrouble>) {
        self.openrouter
            .update(cx, |openrouter, cx| openrouter.save_key(key, cx));
        cx.run_until_parked();
        self.key(cx)
    }

    fn key(&self, cx: &mut TestAppContext) -> (KeyState, Option<KeyTrouble>) {
        self.openrouter.read_with(cx, |openrouter, _| {
            (openrouter.key(), openrouter.key_trouble())
        })
    }
}

fn big(line: &str) -> Option<String> {
    Some(format!("[{line}]"))
}

fn little(line: &str) -> Option<String> {
    Some(format!("<{line}>"))
}

fn first(text: &str) -> &str {
    text.lines().next().unwrap()
}

fn list(ids: &[&str]) -> Catalogue {
    let models = ids
        .iter()
        .map(|id| {
            json!({
                "id": id,
                "name": id,
                "architecture": { "output_modalities": ["text"] },
                "pricing": { "prompt": "0", "completion": "0" },
            })
        })
        .collect::<Vec<_>>();
    Catalogue::read(json!({ "data": models }).to_string().as_bytes()).unwrap()
}

#[gpui::test]
fn a_song_is_asked_for_once_and_kept(cx: &mut TestAppContext) {
    let mut bench = Bench::new(cx);
    bench.see(1, 1, ENGLISH, cx);
    assert_eq!(bench.note(cx), Some(PackNote::Asking));
    assert_eq!(bench.asked(), 0);
    bench.settle(cx);
    for _ in 0..3 {
        bench.see(1, 1, ENGLISH, cx);
    }
    assert_eq!(bench.asked(), 1);
    let order = bench.order(0);
    assert_eq!((order.title.as_str(), order.lines.len()), ("Lantern", 4));
    assert_eq!(
        (order.from, order.to),
        (Language::English, Language::Polish)
    );
    bench.tell(0, &[], cx);
    assert_eq!(bench.line(1, 0, cx), big(first(ENGLISH)));
    assert_eq!(bench.note(cx), None);

    bench.reopen(cx);
    bench.show(7, ENGLISH, cx);
    assert_eq!(bench.line(7, 0, cx), big(first(ENGLISH)));
    assert_eq!((bench.asked(), bench.small()), (1, 0));
}

#[gpui::test]
fn this_computer_sends_nothing_and_leaves_the_vault_alone(cx: &mut TestAppContext) {
    let mut bench = Bench::new(cx);
    bench.wear(Translator::Computer, cx);
    bench.drawer.read.set(0);
    bench.reopen(cx);
    bench.show(1, ENGLISH, cx);
    assert_eq!(bench.line(1, 0, cx), little(first(ENGLISH)));
    assert_eq!((bench.asked(), bench.drawer.read.get()), (0, 0));
    assert_eq!(*bench.pretend.listed.lock().unwrap(), 0);
}

#[gpui::test]
fn a_song_already_in_the_language_is_not_sent(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    bench.show(1, POLISH, cx);
    bench.show(2, "La la la\n♪", cx);
    assert_eq!((bench.asked(), bench.small(), bench.note(cx)), (0, 0, None));
}

#[gpui::test]
fn without_a_key_nothing_changes(cx: &mut TestAppContext) {
    let bench = Bench::with(false, Small::default(), cx);
    bench.show(1, ENGLISH, cx);
    assert_eq!(bench.line(1, 0, cx), little(first(ENGLISH)));
    assert_eq!(bench.key(cx), (KeyState::Missing, None));
    bench.wear(Translator::Computer, cx);
    bench.wear(Translator::OpenRouter, cx);
    assert_eq!(bench.line(1, 0, cx), little(first(ENGLISH)));
    assert_eq!((bench.asked(), bench.small()), (0, 1));

    let state = bench.save(KEY, cx);
    assert_eq!(state, (KeyState::Kept("7f3a".to_owned()), None));
    bench.show(1, ENGLISH, cx);
    assert_eq!(bench.asked(), 1);
}

#[gpui::test]
fn a_song_skipped_at_once_costs_nothing(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    bench.see(1, 1, ENGLISH, cx);
    bench.see(2, 2, OTHER, cx);
    bench.settle(cx);
    assert_eq!(bench.asked(), 1);
    assert_eq!(bench.order(0).lines[0], first(OTHER));
}

#[gpui::test]
fn a_song_left_after_it_was_sent_is_still_kept(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    bench.show(1, ENGLISH, cx);
    bench.show(2, OTHER, cx);
    assert_eq!(bench.asked(), 2);
    assert!(!bench.abandoned(0));
    bench.tell(0, &[], cx);
    assert_eq!(bench.line(2, 0, cx), None);
    assert_eq!(bench.note(cx), Some(PackNote::Asking));
    bench.tell(1, &[], cx);
    assert_eq!(bench.line(2, 0, cx), big(first(OTHER)));
    bench.show(3, ENGLISH, cx);
    assert_eq!(bench.line(3, 0, cx), big(first(ENGLISH)));
    assert_eq!(bench.asked(), 2);
}

#[gpui::test]
fn another_language_or_way_in_the_middle_pays_for_nothing_twice(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    let language = |code: &'static str, cx: &mut TestAppContext| {
        bench.settings.update(cx, |settings, cx| {
            settings.set_lyrics_translation_language(Some(code), cx);
        });
        cx.run_until_parked();
    };
    bench.show(1, ENGLISH, cx);
    language("de", cx);
    bench.show(1, ENGLISH, cx);
    assert_eq!(bench.order(1).to, Language::German);
    bench.wear(Translator::Computer, cx);
    bench.show(1, ENGLISH, cx);
    assert_eq!((bench.small(), bench.note(cx)), (1, None));
    bench.tell(0, &[], cx);
    bench.tell(1, &[], cx);
    assert_eq!(bench.line(1, 0, cx), little(first(ENGLISH)));
    bench.wear(Translator::OpenRouter, cx);
    for code in ["de", "pl"] {
        language(code, cx);
        bench.show(1, ENGLISH, cx);
        assert_eq!(bench.line(1, 0, cx), big(first(ENGLISH)));
    }
    assert_eq!(bench.asked(), 2);
}

#[gpui::test]
fn another_model_translates_the_song_on_show_at_once(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    bench.choose("maker/one", cx);
    bench.show(1, ENGLISH, cx);
    bench.answer_as(0, "one", cx);

    bench.pick("maker/two", cx);
    bench.show(1, ENGLISH, cx);
    assert_eq!(bench.models(1), ["maker/two"]);
    assert_eq!(bench.note(cx), Some(PackNote::Asking));
    assert_eq!(bench.line(1, 0, cx).as_deref(), Some("one"));
    bench.answer_as(1, "two", cx);
    assert_eq!(bench.line(1, 0, cx).as_deref(), Some("two"));

    for (model, told) in [("maker/one", "one"), ("maker/two", "two")] {
        bench.pick(model, cx);
        bench.show(1, ENGLISH, cx);
        assert_eq!(bench.line(1, 0, cx).as_deref(), Some(told));
    }
    assert_eq!((bench.asked(), bench.small()), (2, 0));
}

#[gpui::test]
fn another_way_translates_the_song_on_show_at_once(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    bench.choose("maker/one", cx);
    bench.show(1, ENGLISH, cx);
    bench.answer_as(0, "one", cx);
    bench.wear(Translator::Computer, cx);
    bench.look(cx);
    bench.show(1, ENGLISH, cx);
    assert_eq!(bench.line(1, 0, cx), little(first(ENGLISH)));
    bench.wear(Translator::OpenRouter, cx);
    bench.look(cx);
    bench.show(1, ENGLISH, cx);
    assert_eq!(bench.line(1, 0, cx).as_deref(), Some("one"));
    assert_eq!((bench.asked(), bench.small()), (1, 1));
}

#[gpui::test]
fn a_model_picked_while_the_first_still_works_waits_for_neither(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    bench.choose("maker/one", cx);
    bench.show(1, ENGLISH, cx);
    bench.pick("maker/two", cx);
    bench.show(1, ENGLISH, cx);
    assert_eq!(bench.asked(), 2);
    bench.answer_as(0, "one", cx);
    assert_eq!(bench.line(1, 0, cx).as_deref(), Some("one"));
    assert_eq!(bench.note(cx), Some(PackNote::Asking));
    bench.answer_as(1, "two", cx);
    assert_eq!(bench.line(1, 0, cx).as_deref(), Some("two"));
    bench.pick("maker/one", cx);
    bench.show(1, ENGLISH, cx);
    assert_eq!(bench.line(1, 0, cx).as_deref(), Some("one"));
    assert_eq!(bench.asked(), 2);
}

#[gpui::test]
fn other_songs_show_what_there_is_the_chosen_model_first(cx: &mut TestAppContext) {
    let mut bench = Bench::new(cx);
    bench.choose("maker/one", cx);
    bench.show(1, ENGLISH, cx);
    bench.answer_as(0, "one", cx);
    bench.pick("maker/two", cx);
    bench.show(1, ENGLISH, cx);
    bench.answer_as(1, "two", cx);
    bench.show(2, OTHER, cx);
    bench.answer_as(2, "two", cx);

    bench.pick("maker/one", cx);
    bench.reopen(cx);
    for (song, text, told) in [(3, ENGLISH, "one"), (4, OTHER, "two")] {
        bench.look(cx);
        bench.show(song, text, cx);
        assert_eq!(bench.line(song, 0, cx).as_deref(), Some(told));
    }
    bench.choose("maker/three", cx);
    bench.show(5, OTHER, cx);
    assert_eq!(bench.line(5, 0, cx).as_deref(), Some("two"));
    assert_eq!((bench.asked(), bench.small()), (3, 0));
}

#[gpui::test]
fn a_model_changed_behind_hidden_lyrics_sends_nothing(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    bench.choose("maker/one", cx);
    bench.show(1, ENGLISH, cx);
    bench.answer_as(0, "one", cx);
    bench.choose("maker/two", cx);
    cx.executor().advance_clock(GLANCE * 2);
    bench.look(cx);
    bench.show(1, ENGLISH, cx);
    assert_eq!(bench.line(1, 0, cx).as_deref(), Some("one"));
    assert_eq!(bench.asked(), 1);
}

#[gpui::test]
fn a_translation_of_the_small_one_counts_as_missing(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    bench.show(1, ENGLISH, cx);
    bench.fail(0, TranslatorTrouble::Busy, cx);
    assert_eq!(bench.line(1, 0, cx), little(first(ENGLISH)));
    cx.executor().advance_clock(LEAST_REST);
    for take in 1..4 {
        bench.see(1, take, ENGLISH, cx);
    }
    assert_eq!(bench.asked(), 1);
    bench.show(2, ENGLISH, cx);
    assert_eq!(bench.asked(), 2);
    bench.tell(1, &[], cx);
    assert_eq!(bench.line(2, 0, cx), big(first(ENGLISH)));
}

#[gpui::test]
fn a_model_that_fails_leaves_what_another_made(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    bench.choose("maker/one", cx);
    bench.show(1, ENGLISH, cx);
    bench.answer_as(0, "one", cx);
    bench.pick("maker/two", cx);
    bench.show(1, ENGLISH, cx);
    bench.fail(1, TranslatorTrouble::Limit, cx);
    assert_eq!(bench.line(1, 0, cx).as_deref(), Some("one"));
    for model in ["maker/one", "maker/two", "maker/one", "maker/two"] {
        bench.pick(model, cx);
        bench.show(1, ENGLISH, cx);
        assert_eq!(bench.line(1, 0, cx).as_deref(), Some("one"));
    }
    let limit = Some(PackNote::Trouble(TranslatorTrouble::Limit));
    assert_eq!(bench.note(cx), limit);
    assert_eq!((bench.asked(), bench.small()), (2, 0));
}

#[gpui::test]
fn going_back_to_a_model_that_refused_does_not_ask_it_again(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    bench.choose("maker/one", cx);
    bench.show(1, ENGLISH, cx);
    bench.fail(0, TranslatorTrouble::Muddled, cx);
    bench.pick("maker/two", cx);
    bench.show(1, ENGLISH, cx);
    bench.answer_as(1, "two", cx);
    bench.pick("maker/one", cx);
    bench.show(1, ENGLISH, cx);
    assert_eq!(bench.line(1, 0, cx).as_deref(), Some("two"));
    assert_eq!(bench.asked(), 2);
    bench.all.update(cx, |all, cx| all.repeat(cx));
    bench.settle(cx);
    assert_eq!(bench.asked(), 3);
}

#[gpui::test]
fn the_menu_lists_models_only_for_a_kept_key(cx: &mut TestAppContext) {
    for key in [true, false] {
        let mut bench = Bench::with(key, Small::default(), cx);
        bench.wear(Translator::Computer, cx);
        bench.reopen(cx);
        let openrouter = &bench.openrouter;
        openrouter.update(cx, |openrouter, cx| openrouter.open_menu(cx));
        cx.run_until_parked();
        assert_eq!(*bench.pretend.listed.lock().unwrap(), usize::from(key));
    }
}

#[gpui::test]
fn asking_again_asks_once_and_replaces_what_was_kept(cx: &mut TestAppContext) {
    let mut bench = Bench::new(cx);
    bench.show(1, ENGLISH, cx);
    bench.answer_as(0, "first", cx);
    let again = |bench: &Bench, cx: &mut TestAppContext| {
        bench.all.update(cx, |all, cx| all.repeat(cx));
        cx.run_until_parked();
    };
    again(&bench, cx);
    again(&bench, cx);
    bench.show(1, ENGLISH, cx);
    assert_eq!(bench.line(1, 0, cx).as_deref(), Some("first"));
    assert_eq!(bench.asked(), 2);
    bench.answer_as(1, "second", cx);
    bench.reopen(cx);
    bench.show(2, ENGLISH, cx);
    assert_eq!(bench.line(2, 0, cx).as_deref(), Some("second"));

    again(&bench, cx);
    bench.settle(cx);
    bench.fail(2, TranslatorTrouble::Busy, cx);
    assert_eq!(bench.line(2, 0, cx).as_deref(), Some("second"));
    assert_eq!((bench.asked(), bench.small()), (3, 0));
}

#[gpui::test]
fn what_the_large_one_leaves_out_the_small_one_fills(cx: &mut TestAppContext) {
    let mut bench = Bench::new(cx);
    bench.show(1, ENGLISH, cx);
    bench.tell(0, &[1], cx);
    let lines = ENGLISH.lines().collect::<Vec<_>>();
    assert_eq!(bench.line(1, 0, cx), big(lines[0]));
    assert_eq!(bench.line(1, 1, cx), little(lines[1]));
    assert_eq!(bench.small.made.lock().unwrap()[0], ["", lines[1], "", ""]);
    bench.reopen(cx);
    bench.show(2, ENGLISH, cx);
    assert_eq!(bench.line(2, 1, cx), little(lines[1]));
    assert_eq!((bench.asked(), bench.small()), (1, 1));
}

#[gpui::test]
fn a_few_lines_left_out_download_no_language(cx: &mut TestAppContext) {
    let small = Small {
        empty: true,
        ..Small::default()
    };
    let bench = Bench::with(true, small, cx);
    bench.show(1, ENGLISH, cx);
    bench.tell(0, &[1], cx);
    assert_eq!(bench.line(1, 1, cx), None);
    assert_eq!(bench.note(cx), None);
}

#[gpui::test]
fn after_an_error_the_small_one_takes_over_and_it_is_said_once(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    bench.show(1, ENGLISH, cx);
    bench.fail(0, TranslatorTrouble::Busy, cx);
    assert_eq!(bench.line(1, 0, cx), little(first(ENGLISH)));
    let busy = Some(PackNote::Trouble(TranslatorTrouble::Busy));
    assert_eq!(bench.note(cx), busy);
    cx.executor().advance_clock(NOTICE);
    cx.run_until_parked();
    assert_eq!(bench.note(cx), None);

    bench.show(2, OTHER, cx);
    assert_eq!(bench.line(2, 0, cx), little(first(OTHER)));
    assert_eq!((bench.asked(), bench.note(cx)), (1, None));

    cx.executor().advance_clock(LEAST_REST);
    let third = "Another harbour and another little song\nThe captain never learned to swim at all";
    bench.show(3, third, cx);
    assert_eq!(bench.asked(), 2);
    bench.fail(1, TranslatorTrouble::Busy, cx);
    assert_eq!(bench.note(cx), None);
    cx.executor().advance_clock(LEAST_REST);
    bench.show(4, POLISH, cx);
    bench.show(5, &third.replace("captain", "sailor"), cx);
    assert_eq!(bench.asked(), 2);
}

#[gpui::test]
fn no_error_ever_makes_a_loop(cx: &mut TestAppContext) {
    use TranslatorTrouble::*;
    for trouble in [
        WrongKey, NoCredits, Limit, Busy, Slow, Offline, Refused, Privacy, Muddled, Gone,
    ] {
        let bench = Bench::new(cx);
        bench.show(1, ENGLISH, cx);
        bench.fail(0, trouble, cx);
        for take in 1..6 {
            bench.see(1, take, ENGLISH, cx);
            bench.settle(cx);
        }
        assert_eq!(bench.asked(), 1, "{trouble:?}");
        assert_eq!(bench.line(5, 0, cx), little(first(ENGLISH)), "{trouble:?}");
    }
}

#[gpui::test]
fn one_song_turned_down_does_not_hold_up_the_next(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    bench.show(1, ENGLISH, cx);
    bench.fail(0, TranslatorTrouble::Refused, cx);
    bench.show(2, OTHER, cx);
    assert_eq!(bench.asked(), 2);
    bench.fail(1, TranslatorTrouble::Muddled, cx);
    bench.show(3, &OTHER.replace("baker", "painter"), cx);
    assert_eq!(bench.asked(), 2);
    cx.executor().advance_clock(LEAST_REST * 2);
    bench.show(4, ENGLISH, cx);
    assert_eq!(bench.asked(), 2);
    bench.show(5, &OTHER.replace("baker", "sailor"), cx);
    assert_eq!(bench.asked(), 3);
}

#[gpui::test]
fn after_a_limit_nothing_is_asked_until_it_is_over(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    bench.show(1, ENGLISH, cx);
    let hours = Duration::from_secs(5 * 60 * 60);
    let limit = Setback {
        trouble: TranslatorTrouble::Limit,
        rest: Some(hours),
    };
    bench.answer(0, Err(limit), cx);
    cx.executor().advance_clock(hours - 3 * SETTLE);
    bench.show(2, OTHER, cx);
    assert_eq!(bench.asked(), 1);
    cx.executor().advance_clock(3 * SETTLE);
    bench.show(3, &OTHER.replace("baker", "painter"), cx);
    assert_eq!(bench.asked(), 2);
}

#[gpui::test]
fn a_wrong_key_waits_for_another_one(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    bench.show(1, ENGLISH, cx);
    bench.fail(0, TranslatorTrouble::WrongKey, cx);
    cx.executor().advance_clock(100 * MOST_REST);
    bench.show(2, OTHER, cx);
    assert_eq!(bench.asked(), 1);
    bench.save(KEY, cx);
    bench.show(3, &OTHER.replace("baker", "painter"), cx);
    assert_eq!(bench.asked(), 2);
}

#[gpui::test]
fn offline_sends_nothing_until_the_network_is_back(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    bench.all.update(cx, |all, _| all.lost = |_| true);
    bench.show(1, ENGLISH, cx);
    let offline = Some(PackNote::Trouble(TranslatorTrouble::Offline));
    assert_eq!((bench.asked(), bench.note(cx)), (0, offline));
    assert_eq!(bench.line(1, 0, cx), little(first(ENGLISH)));
    bench.all.update(cx, |all, _| all.lost = |_| false);
    bench
        .openrouter
        .update(cx, |openrouter, _| openrouter.reconnected());
    bench.show(2, OTHER, cx);
    assert_eq!(bench.asked(), 1);
}

#[gpui::test]
fn offline_neither_checks_a_key_nor_lists_models(cx: &mut TestAppContext) {
    let bench = Bench::with(false, Small::default(), cx);
    bench
        .openrouter
        .update(cx, |openrouter, _| openrouter.lost = |_| true);
    let unchecked = (KeyState::Missing, Some(KeyTrouble::Unchecked));
    assert_eq!(bench.save(KEY, cx), unchecked);
    bench
        .openrouter
        .update(cx, |openrouter, cx| openrouter.visit(cx));
    cx.run_until_parked();
    assert_eq!(*bench.pretend.checked.lock().unwrap(), 0);
    assert_eq!(*bench.pretend.listed.lock().unwrap(), 0);
}

#[gpui::test]
fn stopping_leaves_the_song_to_the_small_one(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    bench.show(1, ENGLISH, cx);
    bench.all.update(cx, |all, cx| all.stop(cx));
    cx.run_until_parked();
    assert!(bench.abandoned(0));
    assert_eq!(bench.line(1, 0, cx), little(first(ENGLISH)));
    assert_eq!(bench.note(cx), None);
    bench.show(2, OTHER, cx);
    assert_eq!(bench.asked(), 2);
}

#[gpui::test]
fn a_model_that_is_gone_is_never_replaced_by_another(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    bench.choose("maker/gone", cx);
    bench.show(1, ENGLISH, cx);
    bench.fail(0, TranslatorTrouble::Gone, cx);
    bench.settle(cx);
    let gone = Some(PackNote::Trouble(TranslatorTrouble::Gone));
    assert_eq!(bench.note(cx), gone);
    assert_eq!(bench.line(1, 0, cx), little(first(ENGLISH)));
    bench.show(2, OTHER, cx);
    assert_eq!(bench.asked(), 1);
    let model = |settings: &AppSettings, _: &App| settings.lyrics_translation_model();
    let kept = ModelChoice::Model("maker/gone".to_owned());
    assert_eq!(bench.settings.read_with(cx, model), kept);
    let gone = |openrouter: &OpenRouter, _: &App| openrouter.model_gone();
    assert!(bench.openrouter.read_with(cx, gone));
    bench.pick("maker/here", cx);
    assert!(!bench.openrouter.read_with(cx, gone));
    bench.show(2, OTHER, cx);
    assert_eq!(bench.models(1), ["maker/here"]);
}

#[gpui::test]
fn the_list_is_kept_and_decides_nothing_alone(cx: &mut TestAppContext) {
    let mut bench = Bench::new(cx);
    let listed = |bench: &Bench| *bench.pretend.listed.lock().unwrap();
    bench.choose("maker/old", cx);
    let lists = vec![list(&["maker/new"]), list(&["maker/old", "maker/new"])];
    *bench.pretend.lists.lock().unwrap() = lists;
    let visit = |bench: &Bench, cx: &mut TestAppContext| {
        bench
            .openrouter
            .update(cx, |openrouter, cx| openrouter.visit(cx));
        cx.run_until_parked();
    };
    visit(&bench, cx);
    visit(&bench, cx);
    assert_eq!(listed(&bench), 1);
    bench.reopen(cx);
    visit(&bench, cx);
    assert_eq!(listed(&bench), 1);
    bench.openrouter.update(cx, |openrouter, cx| {
        openrouter.list.as_mut().unwrap().at -= LIST_FRESH;
        openrouter.visit(cx);
    });
    cx.run_until_parked();
    assert_eq!(listed(&bench), 2);
    bench.openrouter.read_with(cx, |openrouter, _| {
        assert!(!openrouter.model_gone());
        assert_eq!(openrouter.choice().as_str(), "maker/old");
    });
    bench.show(1, ENGLISH, cx);
    assert_eq!(bench.models(0), ["maker/old"]);
}

#[gpui::test]
fn what_waits_is_held_back_when_a_limit_or_offline_comes(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    bench.show(1, ENGLISH, cx);
    bench.see(2, 2, OTHER, cx);
    bench.fail(0, TranslatorTrouble::Limit, cx);
    bench.settle(cx);
    assert_eq!(bench.asked(), 1);
    assert_eq!(bench.line(2, 0, cx), little(first(OTHER)));

    let bench = Bench::new(cx);
    bench.see(1, 1, ENGLISH, cx);
    bench.all.update(cx, |all, _| all.lost = |_| true);
    bench.settle(cx);
    assert_eq!(bench.asked(), 0);
    assert_eq!(bench.line(1, 0, cx), little(first(ENGLISH)));
}

#[gpui::test]
fn a_song_left_behind_keeps_its_answer_however_many_follow(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    let songs =
        ["baker", "painter", "sailor", "farmer", "teacher"].map(|who| OTHER.replace("baker", who));
    for (at, text) in songs.iter().enumerate() {
        bench.show(at as u64, text, cx);
    }
    for at in 0..songs.len() {
        assert!(!bench.abandoned(at), "{at}");
        bench.tell(at, &[], cx);
    }
    for (at, text) in songs.iter().enumerate() {
        let song = 10 + at as u64;
        bench.show(song, text, cx);
        assert_eq!(bench.line(song, 0, cx), big(first(text)));
    }
    assert_eq!(bench.asked(), songs.len());
}

#[gpui::test]
fn a_full_disk_makes_nothing_paid_for_twice(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    let cache = storage::Cache::at(bench.root.path().join("cache.sqlite"));
    let fails = |what: &str| {
        format!(
            "CREATE TRIGGER full_{what} BEFORE {what} ON lyrics_translations
             BEGIN SELECT RAISE(FAIL, 'disk full'); END;"
        )
    };
    let again = |bench: &Bench, cx: &mut TestAppContext| {
        bench.wear(Translator::Computer, cx);
        bench.wear(Translator::OpenRouter, cx);
    };
    bench.show(1, ENGLISH, cx);
    bench.tell(0, &[], cx);
    cache
        .open()
        .unwrap()
        .execute_batch(&fails("UPDATE"))
        .unwrap();
    again(&bench, cx);
    bench.show(2, ENGLISH, cx);
    assert_eq!(bench.line(2, 0, cx), big(first(ENGLISH)));
    assert_eq!(bench.asked(), 1);

    cache
        .open()
        .unwrap()
        .execute_batch(&fails("INSERT"))
        .unwrap();
    bench.show(3, OTHER, cx);
    bench.tell(1, &[], cx);
    again(&bench, cx);
    bench.choose("maker/another", cx);
    bench.show(4, OTHER, cx);
    assert_eq!(bench.line(4, 0, cx), big(first(OTHER)));
    assert_eq!(bench.asked(), 2);
}

#[gpui::test]
fn a_file_goes_out_only_when_files_may_and_named_by_its_tags(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    let switch = |on: bool, cx: &mut TestAppContext| {
        bench.settings.update(cx, |settings, cx| {
            settings.set_lyrics_for_local_files(on, cx);
        });
        cx.run_until_parked();
    };
    let file = music::TrackId::from("local:C:/private folder/diary.mp3".to_owned());
    assert!(file.is_local());
    bench.all.update(cx, |all, _| all.about.file = Some(file));
    switch(false, cx);
    bench.show(1, ENGLISH, cx);
    assert_eq!(bench.line(1, 0, cx), little(first(ENGLISH)));
    bench.all.update(cx, |all, cx| all.repeat(cx));
    bench.settle(cx);
    assert_eq!((bench.asked(), bench.note(cx)), (0, None));

    switch(true, cx);
    bench.see(2, 2, OTHER, cx);
    switch(false, cx);
    bench.settle(cx);
    assert_eq!(bench.asked(), 0);

    switch(true, cx);
    bench.show(3, ENGLISH, cx);
    let order = bench.order(0);
    assert_eq!((order.title.as_str(), order.artist.as_str()), ("", ""));
    bench.all.update(cx, |all, _| {
        let tagged = || Task::ready(("Tagged".to_owned(), String::new()));
        all.names = Some(Rc::new(move |_, _| tagged()));
    });
    bench.show(4, OTHER, cx);
    let order = bench.order(1);
    assert_eq!(
        (order.title.as_str(), order.artist.as_str()),
        ("Tagged", "")
    );
}

#[gpui::test]
fn offline_mode_clears_what_waits_and_stops_what_runs(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    bench.show(1, ENGLISH, cx);
    bench.see(2, 2, OTHER, cx);
    bench.all.update(cx, |all, cx| {
        all.lost = |_| true;
        all.halt(cx);
    });
    bench.settle(cx);
    assert!(bench.abandoned(0));
    assert_eq!(bench.asked(), 1);
    assert_eq!(bench.line(2, 0, cx), little(first(OTHER)));
}

#[gpui::test]
fn a_whole_book_stays_on_this_computer(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    let long = [ENGLISH; 101].join("\n");
    let wide = ["the harbour lights are burning low tonight "
        .repeat(12)
        .as_str(); 45]
        .join("\n");
    for (song, text) in [(1, &long), (2, &wide)] {
        bench.show(song, text, cx);
        assert_eq!(bench.asked(), 0);
        assert!(bench.line(song, 0, cx).is_some());
    }
}

#[gpui::test]
fn with_translation_off_the_settings_page_asks_nobody(cx: &mut TestAppContext) {
    let mut bench = Bench::new(cx);
    let turn = |bench: &Bench, on: bool, cx: &mut TestAppContext| {
        bench.settings.update(cx, |settings, cx| {
            settings.set_lyrics_translation(on, cx);
        });
        cx.run_until_parked();
    };
    turn(&bench, false, cx);
    bench.drawer.read.set(0);
    bench.reopen(cx);
    let visit = |bench: &Bench, cx: &mut TestAppContext| {
        bench
            .openrouter
            .update(cx, |openrouter, cx| openrouter.visit(cx));
        cx.run_until_parked();
        (
            bench.drawer.read.get(),
            *bench.pretend.listed.lock().unwrap(),
        )
    };
    assert_eq!(visit(&bench, cx), (0, 0));
    turn(&bench, true, cx);
    assert_eq!(visit(&bench, cx), (1, 1));
}

#[gpui::test]
fn a_vault_that_did_not_open_is_tried_again(cx: &mut TestAppContext) {
    let mut bench = Bench::new(cx);
    bench.drawer.locked.set(true);
    bench.reopen(cx);
    bench.show(1, ENGLISH, cx);
    assert_eq!(bench.line(1, 0, cx), little(first(ENGLISH)));
    assert_eq!((bench.asked(), bench.drawer.read.get()), (0, 2));
    bench.drawer.locked.set(false);
    cx.executor().advance_clock(LEAST_REST);
    bench.look(cx);
    assert_eq!(bench.key(cx), (KeyState::Kept("7f3a".to_owned()), None));
    bench.show(2, ENGLISH, cx);
    assert_eq!(bench.asked(), 1);
}

#[gpui::test]
fn a_key_that_cannot_be_deleted_is_forgotten_all_the_same(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    bench.show(1, ENGLISH, cx);
    bench.drawer.locked.set(true);
    bench
        .openrouter
        .update(cx, |openrouter, cx| openrouter.remove_key(cx));
    cx.run_until_parked();
    let (state, trouble) = bench.key(cx);
    assert_eq!(state, KeyState::Missing);
    assert!(trouble.is_some());
    assert!(bench.abandoned(0));
    bench.show(2, OTHER, cx);
    assert_eq!(bench.asked(), 1);
}

#[gpui::test]
fn better_lyrics_of_the_same_song_ask_only_for_what_is_new(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    bench.show(1, ENGLISH, cx);
    let longer = format!("{ENGLISH}\nAnd nobody will ever know the reason");
    bench.see(1, 2, &longer, cx);
    bench.settle(cx);
    assert_eq!(bench.asked(), 1);
    bench.tell(0, &[], cx);
    assert_eq!(bench.line(2, 0, cx), big(first(ENGLISH)));
    bench.see(1, 2, &longer, cx);
    bench.settle(cx);
    assert_eq!(bench.asked(), 2);
    let order = bench.order(1);
    assert_eq!(order.known[0], big(first(ENGLISH)));
    assert_eq!((order.known.len(), &order.known[4]), (5, &None));
}

#[gpui::test]
fn a_wrong_key_is_said_at_once_and_not_kept(cx: &mut TestAppContext) {
    let bench = Bench::with(false, Small::default(), cx);
    let missing = |trouble| (KeyState::Missing, Some(trouble));
    assert_eq!(bench.save("not a key", cx), missing(KeyTrouble::Wrong));
    assert_eq!(*bench.pretend.checked.lock().unwrap(), 0);
    *bench.pretend.checks.lock().unwrap() = vec![
        Err(TranslatorTrouble::Offline.into()),
        Err(TranslatorTrouble::WrongKey.into()),
    ];
    assert_eq!(bench.save(KEY, cx), missing(KeyTrouble::Wrong));
    assert_eq!(bench.save(KEY, cx), missing(KeyTrouble::Unchecked));
    assert_eq!(*bench.drawer.key.borrow(), None);
}

#[gpui::test]
fn a_system_without_a_vault_keeps_no_key(cx: &mut TestAppContext) {
    let mut bench = Bench::with(false, Small::default(), cx);
    bench.drawer.locked.set(true);
    let none = (KeyState::Missing, Some(KeyTrouble::Vault));
    assert_eq!(bench.save(KEY, cx), none);
    bench.reopen(cx);
    assert_eq!(bench.key(cx), none);
    bench.show(1, ENGLISH, cx);
    assert_eq!((bench.asked(), bench.small()), (0, 1));
}

#[gpui::test]
fn a_removed_key_is_gone_and_stops_what_runs(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    bench.show(1, ENGLISH, cx);
    bench
        .openrouter
        .update(cx, |openrouter, cx| openrouter.remove_key(cx));
    cx.run_until_parked();
    assert_eq!(bench.key(cx), (KeyState::Missing, None));
    assert_eq!(*bench.drawer.key.borrow(), None);
    assert!(bench.abandoned(0));
    bench.show(1, ENGLISH, cx);
    assert_eq!((bench.asked(), bench.small()), (1, 1));
}

#[gpui::test]
fn the_key_is_in_no_file(cx: &mut TestAppContext) {
    let bench = Bench::with(false, Small::default(), cx);
    bench.save(KEY, cx);
    bench.choose("maker/one", cx);
    bench.show(1, ENGLISH, cx);
    bench.tell(0, &[], cx);
    cx.executor().advance_clock(Duration::from_secs(5));
    cx.run_until_parked();
    let mut looked = Vec::new();
    for file in std::fs::read_dir(bench.root.path()).unwrap() {
        let path = file.unwrap().path();
        let Ok(held) = std::fs::read(&path) else {
            continue;
        };
        let held = String::from_utf8_lossy(&held);
        assert!(
            !held.contains("sk-or") && !held.contains("7f3a"),
            "{path:?}"
        );
        looked.push(path.file_name().unwrap().to_string_lossy().into_owned());
    }
    assert!(
        looked.iter().any(|name| name == "settings.toml"),
        "{looked:?}"
    );
    assert!(
        looked.iter().any(|name| name == "cache.sqlite"),
        "{looked:?}"
    );
    let settings = std::fs::read_to_string(bench.root.path().join("settings.toml")).unwrap();
    assert!(
        settings.contains("translator = \"openrouter\""),
        "{settings}"
    );
}
