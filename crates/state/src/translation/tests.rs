use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Result, bail};
use futures::FutureExt as _;
use futures::channel::oneshot;
use futures::future::BoxFuture;
use gpui::{AppContext as _, TestAppContext};
use music::{Lyrics as Sheet, LyricsLine};

use super::*;

const ENGLISH: &str = "I left the window open for the rain\nAnd every night I hear it call your name\n(ooh, ooh)\nThe morning train is waiting at the station";
const SPANISH: &str = "La noche está buena y no quiero perder\nTengo la botella y las ganas también\nQue mañana temprano te vas en el tren";
const POLISH: &str = "Wracam do domu nad ranem\nA w oknach gasną ostatnie światła\nNikt nie czeka na mnie przy drzwiach";

type Brought = oneshot::Sender<Result<(), PackTrouble>>;
type Asked = (Pair, Arc<Progress>, Option<Brought>);
type Made = oneshot::Sender<Result<Option<Flat>>>;

#[derive(Default)]
struct Counter {
    held: Mutex<Vec<Pair>>,
    broken: Mutex<Vec<Pair>>,
    asked: Mutex<Vec<Asked>>,
    made: Mutex<Vec<(Vec<String>, Option<Made>)>>,
    looked: Mutex<usize>,
}

struct Bench {
    counter: Arc<Counter>,
    settings: Entity<AppSettings>,
    all: Entity<Translations>,
    root: tempfile::TempDir,
}

static LOST: AtomicBool = AtomicBool::new(false);

impl Shop for Counter {
    fn missing(&self, steps: &[Pair]) -> Vec<Pair> {
        *self.looked.lock().unwrap() += 1;
        let held = self.held.lock().unwrap();
        let lacks = |step: &&Pair| !held.contains(step);
        steps.iter().filter(lacks).copied().collect()
    }

    fn fetch(
        &self,
        pair: Pair,
        progress: Arc<Progress>,
    ) -> BoxFuture<'static, Result<(), PackTrouble>> {
        let (sender, answer) = oneshot::channel();
        let asked = (pair, progress, Some(sender));
        self.asked.lock().unwrap().push(asked);
        async move { answer.await.unwrap_or(Err(PackTrouble::Failed)) }.boxed()
    }

    fn make(
        &self,
        lines: &[String],
        _: Language,
        _: Language,
    ) -> BoxFuture<'static, Result<Option<Flat>>> {
        let (sender, answer) = oneshot::channel();
        self.made
            .lock()
            .unwrap()
            .push((lines.to_vec(), Some(sender)));
        async move { answer.await? }.boxed()
    }

    fn weed(&self, steps: &[Pair]) -> Vec<Pair> {
        let broken = self.broken.lock().unwrap();
        let bad = steps.iter().filter(|step| broken.contains(step));
        bad.copied().inspect(|step| self.remove(*step)).collect()
    }

    fn held(&self) -> Vec<(Pair, u64)> {
        let held = self.held.lock().unwrap();
        held.iter().map(|pair| (*pair, 5)).collect()
    }

    fn remove(&self, pair: Pair) {
        self.held.lock().unwrap().retain(|held| *held != pair);
    }
}

impl Counter {
    fn pairs(&self) -> Vec<String> {
        let asked = self.asked.lock().unwrap();
        asked.iter().map(|(pair, ..)| pair.folder()).collect()
    }

    fn abandoned(&self, at: usize) -> bool {
        let asked = self.asked.lock().unwrap();
        asked[at].2.as_ref().unwrap().is_canceled()
    }

    fn jobs(&self) -> usize {
        self.made.lock().unwrap().len()
    }

    fn dropped(&self, at: usize) -> bool {
        let made = self.made.lock().unwrap();
        made[at].1.as_ref().unwrap().is_canceled()
    }
}

impl Bench {
    fn new(packs: &[&str], cx: &mut TestAppContext) -> Self {
        let root = tempfile::tempdir().unwrap();
        let settings = cx.new(|_| AppSettings::scratch(root.path()));
        let counter = Arc::new(Counter::default());
        counter
            .held
            .lock()
            .unwrap()
            .extend(packs.iter().map(|name| pack(name)));
        let mut bench = Self {
            all: Self::entity(&counter, &settings, &root, cx),
            counter,
            settings,
            root,
        };
        bench.wear(true, "pl", cx);
        bench
    }

    fn entity(
        counter: &Arc<Counter>,
        settings: &Entity<AppSettings>,
        root: &tempfile::TempDir,
        cx: &mut TestAppContext,
    ) -> Entity<Translations> {
        let cache = storage::Cache::at(root.path().join("cache.sqlite"));
        let (shop, settings) = (counter.clone(), settings.clone());
        cx.new(|cx| Translations::over(settings, shop, cache, |_| false, cx))
    }

    fn reopen(&mut self, cx: &mut TestAppContext) {
        self.all = Self::entity(&self.counter, &self.settings, &self.root, cx);
    }

    fn wear(&mut self, on: bool, language: &str, cx: &mut TestAppContext) {
        self.settings.update(cx, |settings, cx| {
            settings.set_lyrics_translation(on, cx);
            settings.set_lyrics_translation_language(Some(language), cx);
        });
        cx.run_until_parked();
    }

    fn see(
        &self,
        song: u64,
        take: u64,
        sheet: &Sheet,
        next: Option<&Sheet>,
        cx: &mut TestAppContext,
    ) {
        self.all.update(cx, |all, cx| {
            all.turn_to(Some(Page { song, take, sheet }), cx);
            let next = next.map(|sheet| Page {
                song: song + 1,
                take: take + 100,
                sheet,
            });
            all.advance(next, cx);
        });
        cx.run_until_parked();
    }

    fn bring(&self, at: usize, answer: Result<(), PackTrouble>, cx: &mut TestAppContext) {
        let (pair, sender) = {
            let mut asked = self.counter.asked.lock().unwrap();
            (asked[at].0, asked[at].2.take().unwrap())
        };
        if answer.is_ok() {
            self.counter.held.lock().unwrap().push(pair);
        }
        sender.send(answer).unwrap();
        cx.run_until_parked();
    }

    fn tell(&self, at: usize, cx: &mut TestAppContext) {
        let (lines, sender) = {
            let mut made = self.counter.made.lock().unwrap();
            (made[at].0.clone(), made[at].1.take().unwrap())
        };
        let told = lines
            .iter()
            .map(|line| translate::sung(line).then(|| format!("<{line}>")))
            .collect();
        sender.send(Ok(Some(told))).unwrap();
        cx.run_until_parked();
    }

    fn breaks(&self, at: usize, cx: &mut TestAppContext) {
        let sender = self.counter.made.lock().unwrap()[at].1.take().unwrap();
        sender
            .send(Err(anyhow::anyhow!("model.bin is damaged")))
            .unwrap();
        cx.run_until_parked();
    }

    fn line(&self, take: u64, line: usize, cx: &mut TestAppContext) -> Option<String> {
        self.all
            .read_with(cx, |all, _| Some(all.shown(take)?.line(line)?.to_string()))
    }

    fn note(&self, cx: &mut TestAppContext) -> Option<PackNote> {
        self.all.read_with(cx, |all, cx| all.note(cx))
    }
}

fn pack(name: &str) -> Pair {
    let (from, to) = name.split_once('-').unwrap();
    Pair {
        from: Language::read(from).unwrap(),
        to: Language::read(to).unwrap(),
    }
}

fn synced(text: &str) -> Sheet {
    Sheet::Synced {
        lines: text
            .lines()
            .map(|line| LyricsLine {
                text: line.to_owned(),
                ..LyricsLine::default()
            })
            .collect(),
    }
}

#[gpui::test]
fn off_means_no_download_no_work_and_nothing_held(cx: &mut TestAppContext) {
    let mut bench = Bench::new(&["en-pl"], cx);
    bench.see(1, 1, &synced(ENGLISH), None, cx);
    bench.tell(0, cx);
    assert!(bench.line(1, 0, cx).is_some());

    bench.wear(false, "pl", cx);
    let looked = *bench.counter.looked.lock().unwrap();
    bench.see(2, 2, &synced(SPANISH), Some(&synced(ENGLISH)), cx);
    assert_eq!((bench.counter.jobs(), bench.counter.pairs().len()), (1, 0));
    assert_eq!(*bench.counter.looked.lock().unwrap(), looked);
    bench.all.read_with(cx, |all, _| {
        assert!(!all.wants_look() && all.shown(1).is_none());
        assert!(all.ready.is_empty() && all.now.is_none() && all.work.is_none());
    });
}

#[gpui::test]
fn a_new_install_translates_nothing(cx: &mut TestAppContext) {
    let root = tempfile::tempdir().unwrap();
    let settings = cx.new(|_| AppSettings::scratch(root.path()));
    let all = Bench::entity(&Arc::default(), &settings, &root, cx);
    all.read_with(cx, |all, _| assert!(!all.on()));
}

#[gpui::test]
fn a_song_in_the_language_read_leaves_no_trace(cx: &mut TestAppContext) {
    let bench = Bench::new(&[], cx);
    bench.see(1, 1, &synced(POLISH), None, cx);
    bench.see(2, 2, &synced("♪\nOoh, ooh\nLa la la"), None, cx);
    bench.see(3, 3, &Sheet::default(), None, cx);
    assert_eq!((bench.counter.jobs(), bench.counter.pairs().len()), (0, 0));
    assert_eq!(bench.note(cx), None);
    assert_eq!(bench.line(3, 0, cx), None);
}

#[gpui::test]
fn the_way_through_english_brings_two_packs_one_after_the_other(cx: &mut TestAppContext) {
    let bench = Bench::new(&[], cx);
    bench.see(1, 1, &synced(SPANISH), None, cx);
    assert_eq!(bench.counter.pairs(), ["es-en"]);
    let fetching = |language, size, percent| {
        Some(PackNote::Fetching {
            language,
            size,
            percent,
        })
    };
    assert_eq!(bench.note(cx), fetching(Language::Spanish, None, None));
    bench.counter.asked.lock().unwrap()[0].1.set(25, 100);
    let told = fetching(Language::Spanish, Some(100), Some(25));
    assert_eq!(bench.note(cx), told);

    bench.bring(0, Ok(()), cx);
    assert_eq!(bench.counter.pairs(), ["es-en", "en-pl"]);
    assert_eq!(bench.note(cx), fetching(Language::English, None, None));
    assert_eq!(bench.counter.jobs(), 0);
    bench.bring(1, Ok(()), cx);
    assert_eq!((bench.note(cx), bench.counter.jobs()), (None, 1));
    bench.tell(0, cx);
    let line = bench.line(1, 1, cx).unwrap();
    assert_eq!(line, "<Tengo la botella y las ganas también>");
}

#[gpui::test]
fn a_kept_translation_needs_no_packs_the_next_time(cx: &mut TestAppContext) {
    let mut bench = Bench::new(&["en-pl"], cx);
    bench.see(1, 1, &synced(ENGLISH), None, cx);
    bench.tell(0, cx);
    let told = bench.line(1, 0, cx);
    assert_eq!(bench.line(1, 2, cx), None);

    bench.counter.remove(pack("en-pl"));
    bench.reopen(cx);
    bench.see(1, 7, &synced(ENGLISH), None, cx);
    assert_eq!(bench.line(7, 0, cx), told);
    assert_eq!((bench.counter.jobs(), bench.counter.pairs().len()), (1, 0));

    bench.wear(true, "de", cx);
    bench.see(1, 7, &synced(ENGLISH), None, cx);
    assert_eq!(bench.line(7, 0, cx), None);
    assert_eq!(bench.counter.pairs(), ["en-de"]);
}

#[gpui::test]
fn a_translation_by_another_engine_or_pack_is_made_again(cx: &mut TestAppContext) {
    let bench = Bench::new(&["en-pl"], cx);
    let sheet = synced(ENGLISH);
    let page = Page {
        song: 1,
        take: 1,
        sheet: &sheet,
    };
    let text = Text::new(&page, Language::Polish);
    let cache = bench.all.read_with(cx, |all, _| all.cache.clone());
    let recalled = |cache: &storage::Cache| recalled(cache, &text, Language::Polish);
    let lines = vec![Some("a".to_owned()), None, None, None];
    store(
        &cache,
        &text.key,
        Language::English,
        Language::Polish,
        lines.clone(),
    );
    assert_eq!(recalled(&cache), Some(lines));
    let (_, value) = cache.translation(text.key.as_str(), 1).unwrap().unwrap();
    cache
        .keep_translation(text.key.as_str(), "0:old", &value, 1, KEPT_BYTES)
        .unwrap();
    assert_eq!(recalled(&cache), None);
}

#[gpui::test]
fn another_song_stops_the_work_but_not_the_download(cx: &mut TestAppContext) {
    let bench = Bench::new(&["en-pl"], cx);
    bench.see(1, 1, &synced(ENGLISH), None, cx);
    assert_eq!(bench.counter.jobs(), 1);
    bench.see(2, 2, &synced(SPANISH), None, cx);
    assert!(bench.counter.dropped(0));
    assert_eq!(bench.counter.pairs(), ["es-en"]);

    bench.see(3, 3, &synced(POLISH), None, cx);
    assert!(!bench.counter.abandoned(0));
    bench.bring(0, Ok(()), cx);
    assert_eq!((bench.counter.pairs().len(), bench.counter.jobs()), (1, 1));
}

#[gpui::test]
fn another_language_or_the_switch_stops_everything(cx: &mut TestAppContext) {
    let mut bench = Bench::new(&["en-pl"], cx);
    bench.see(1, 1, &synced(ENGLISH), None, cx);
    bench.wear(true, "de", cx);
    assert!(bench.counter.dropped(0));
    bench.see(1, 1, &synced(ENGLISH), None, cx);
    assert_eq!(bench.counter.pairs(), ["en-de"]);
    bench.wear(false, "de", cx);
    assert!(bench.counter.abandoned(0));
    assert_eq!(bench.note(cx), None);
}

#[gpui::test]
fn lyrics_from_a_better_source_keep_what_was_already_told(cx: &mut TestAppContext) {
    let bench = Bench::new(&["en-pl"], cx);
    bench.see(1, 1, &lyrics::plain(ENGLISH), None, cx);
    bench.tell(0, cx);
    let told = bench.line(1, 0, cx);

    bench.see(1, 2, &synced(ENGLISH), None, cx);
    assert_eq!(
        (bench.line(2, 0, cx), bench.counter.jobs()),
        (told.clone(), 1)
    );

    let longer = format!("{ENGLISH}\nAnd nobody will ever know the reason");
    bench.see(1, 3, &synced(&longer), None, cx);
    assert_eq!(
        (bench.line(3, 0, cx), bench.counter.jobs()),
        (told.clone(), 2)
    );
    assert_eq!(bench.line(3, 4, cx), None);
    bench.see(1, 4, &synced(ENGLISH), None, cx);
    assert!(bench.counter.dropped(1));
    bench.see(1, 5, &synced(&longer), None, cx);
    bench.tell(2, cx);
    assert_eq!(bench.line(5, 0, cx), told);
    assert!(bench.line(5, 4, cx).is_some());

    bench.see(2, 6, &synced(&longer.replace("night", "day")), None, cx);
    assert_eq!(bench.line(6, 0, cx), None);
}

#[gpui::test]
fn the_next_song_is_ready_before_it_starts_but_downloads_nothing(cx: &mut TestAppContext) {
    let bench = Bench::new(&["en-pl"], cx);
    let other = "Somebody painted the river blue tonight\nAnd I forgot the reason why we came";
    let (now, next) = (synced(ENGLISH), synced(other));
    bench.see(1, 1, &now, Some(&next), cx);
    assert_eq!(bench.counter.jobs(), 1);
    bench.tell(0, cx);
    bench.see(1, 1, &now, Some(&next), cx);
    bench.see(1, 1, &now, Some(&next), cx);
    assert_eq!(bench.counter.jobs(), 2);
    bench.see(2, 2, &next, None, cx);
    assert!(!bench.counter.dropped(1));
    bench.tell(1, cx);
    assert!(bench.line(2, 0, cx).is_some());

    bench.see(2, 2, &next, Some(&synced(SPANISH)), cx);
    bench.see(2, 2, &next, Some(&synced(SPANISH)), cx);
    assert_eq!((bench.counter.pairs().len(), bench.counter.jobs()), (0, 2));
    bench.see(3, 3, &synced(SPANISH), None, cx);
    assert_eq!(bench.counter.pairs(), ["es-en"]);
}

#[gpui::test]
fn a_refused_download_waits_for_the_listener(cx: &mut TestAppContext) {
    let bench = Bench::new(&[], cx);
    let sheet = synced(ENGLISH);
    bench.see(1, 1, &sheet, None, cx);
    bench.bring(0, Err(PackTrouble::Room), cx);
    let failed = PackNote::Failed {
        language: Language::English,
        trouble: PackTrouble::Room,
    };
    for take in 1..5 {
        bench.see(take, take, &sheet, None, cx);
        assert_eq!(bench.note(cx), Some(failed.clone()));
    }
    assert_eq!(bench.counter.pairs().len(), 1);
    bench.all.update(cx, |all, cx| all.retry(cx));
    assert_eq!(bench.counter.pairs().len(), 2);
    assert!(matches!(bench.note(cx), Some(PackNote::Fetching { .. })));
}

#[gpui::test]
fn a_stopped_download_stays_stopped_until_it_is_turned_on_again(cx: &mut TestAppContext) {
    let mut bench = Bench::new(&[], cx);
    let sheet = synced(ENGLISH);
    bench.see(1, 1, &sheet, None, cx);
    bench.all.update(cx, |all, cx| all.stop(cx));
    cx.run_until_parked();
    assert!(bench.counter.abandoned(0));
    bench.see(1, 1, &sheet, None, cx);
    bench.see(2, 2, &sheet, None, cx);
    assert_eq!((bench.counter.pairs().len(), bench.note(cx)), (1, None));
    bench.wear(false, "pl", cx);
    bench.wear(true, "pl", cx);
    bench.see(2, 2, &sheet, None, cx);
    assert_eq!(bench.counter.pairs().len(), 2);
}

#[gpui::test]
fn a_damaged_pack_is_asked_for_once_more(cx: &mut TestAppContext) {
    let bench = Bench::new(&["en-pl"], cx);
    let sheet = synced(ENGLISH);
    bench.counter.broken.lock().unwrap().push(pack("en-pl"));
    bench.see(1, 1, &sheet, None, cx);
    bench.breaks(0, cx);
    bench.see(1, 1, &sheet, None, cx);
    assert_eq!(bench.counter.pairs(), ["en-pl"]);
    bench.bring(0, Ok(()), cx);
    assert_eq!(bench.counter.jobs(), 2);
    bench.breaks(1, cx);
    for _ in 0..3 {
        bench.see(1, 1, &sheet, None, cx);
    }
    assert_eq!((bench.counter.pairs().len(), bench.counter.jobs()), (1, 2));
    assert_eq!(bench.line(1, 0, cx), None);
}

#[gpui::test]
fn without_a_network_nothing_is_tried_and_nothing_is_said(cx: &mut TestAppContext) {
    let bench = Bench::new(&[], cx);
    let sheet = synced(ENGLISH);
    LOST.store(true, Ordering::Relaxed);
    let lost = |_: &App| LOST.load(Ordering::Relaxed);
    bench.all.update(cx, |all, _| all.lost = lost);
    bench.see(1, 1, &sheet, None, cx);
    bench.see(1, 1, &sheet, None, cx);
    assert_eq!((bench.counter.pairs().len(), bench.note(cx)), (0, None));
    LOST.store(false, Ordering::Relaxed);
    bench.see(1, 1, &sheet, None, cx);
    assert_eq!(bench.counter.pairs(), ["en-pl"]);
    bench.bring(0, Err(PackTrouble::Failed), cx);
    assert!(bench.note(cx).is_some());
    LOST.store(true, Ordering::Relaxed);
    assert_eq!(bench.note(cx), None);
}

#[gpui::test]
fn a_deleted_language_is_gone_from_the_list_at_once(cx: &mut TestAppContext) {
    let bench = Bench::new(&["en-pl", "es-en"], cx);
    bench.all.update(cx, |all, cx| all.measure(cx));
    cx.run_until_parked();
    let held = |cx: &mut TestAppContext| {
        bench.all.read_with(cx, |all, _| {
            let held = all.held().unwrap().iter();
            held.map(|(pair, _)| pair.folder()).collect::<Vec<_>>()
        })
    };
    assert_eq!(held(cx), ["en-pl", "es-en"]);
    let gone = pack("es-en");
    bench.all.update(cx, |all, cx| all.remove(gone, cx));
    assert_eq!(held(cx), ["en-pl"]);
    cx.run_until_parked();
    assert_eq!(held(cx), ["en-pl"]);
}

#[gpui::test]
fn every_language_of_the_app_can_be_read_in(_: &mut TestAppContext) {
    for language in i18n::Language::ALL {
        assert!(Language::read(language.id()).is_some(), "{language:?}");
    }
}

#[test]
fn old_translations_make_room_for_new_ones() -> Result<()> {
    let root = tempfile::tempdir()?;
    let cache = storage::Cache::at(root.path().join("cache.sqlite"));
    let long = "x".repeat(40);
    for (at, key) in ["one", "two", "three"].iter().enumerate() {
        cache.keep_translation(key, "1", &long, at as i64, 100)?;
        cache.translation("one", 10)?;
    }
    let held = |key: &str| cache.translation(key, 0).map(|found| found.is_some());
    if held("two")? || !held("one")? || !held("three")? {
        bail!("the least used went last");
    }
    Ok(())
}
