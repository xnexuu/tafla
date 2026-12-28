use std::collections::HashSet;
use std::sync::Mutex;

use music::Features;
use music::connect::Shuffle;
use music::features::Radio;
use storage::Cache;

use super::*;
use crate::side_audit::main_service::Main;
use crate::{Devices, Io, Library, Network, Origin, QueuePosition, SmartShuffle};

const OURS: [&str; 7] = ["a", "b", "c", "d", "e", "f", "g"];
const MIXED: [&str; 9] = ["a", S1, "b", "c", S2, "d", "e", "f", "g"];

#[derive(Default)]
struct Picks {
    seeds: Mutex<Vec<String>>,
}

#[async_trait::async_trait]
impl Radio for Picks {
    async fn track_radio(
        &self,
        track_id: &str,
        _: Option<&str>,
    ) -> anyhow::Result<(Vec<Track>, Option<String>)> {
        self.seeds.lock().unwrap().push(track_id.to_owned());
        let picks = (0..3).map(|at| song(&format!("rec-{track_id}-{at}")));
        Ok((picks.collect(), None))
    }
}

struct Table<'a> {
    rig: Rig<'a>,
    picks: Arc<Picks>,
    _smart: gpui::Entity<SmartShuffle>,
    _root: tempfile::TempDir,
}

impl<'a> Table<'a> {
    fn new(recommends: bool, cx: &'a mut TestAppContext) -> Self {
        cx.executor().allow_parking();
        let mut rig = Rig::new(&["before", S1], SideStatus::Live, cx);
        let picks = Arc::new(Picks::default());
        let features = match recommends {
            true => Features::default().with::<dyn Radio>(picks.clone()),
            false => Features::default(),
        };
        let (session, settings) = rig.deck.owners();
        session.update(rig.deck.cx, |session, _| {
            session.use_provider(Arc::new(Tube));
            session.serve(OTHER, Main::new(), features);
        });
        let root = tempfile::tempdir().unwrap();
        let cache = Cache::at(root.path().join("cache.sqlite"));
        let playback = rig.deck.playback.clone();
        let queue = rig.deck.queue();
        let cx = &mut *rig.deck.cx;
        let io = cx.update(|cx| Io::global(cx));
        let library = cx.new(|cx| Library::new(session.clone(), io.clone(), cache, cx));
        let devices = cx.new(|cx| {
            Devices::new(
                playback.clone(),
                queue.clone(),
                library,
                settings.clone(),
                session.clone(),
                io.clone(),
                cx,
            )
        });
        let network = cx.new(|cx| Network::new(session.clone(), settings.clone(), io.clone(), cx));
        let smart = cx
            .new(|cx| SmartShuffle::new(playback, queue, session, settings, devices, &network, cx));
        Self {
            rig,
            picks,
            _smart: smart,
            _root: root,
        }
    }

    fn plays(&mut self, songs: &[&str], origin: Option<Origin>) {
        let songs = songs.iter().map(|id| song(id)).collect();
        self.rig
            .deck
            .act(|playback, cx| playback.start(songs, 0, origin, cx));
        self.rig.wait(SECOND);
    }

    fn press(&mut self) -> Shuffle {
        self.rig.deck.act(|playback, cx| playback.cycle_shuffle(cx));
        self.shown()
    }

    fn shown(&mut self) -> Shuffle {
        let playback = &self.rig.deck.playback;
        self.rig
            .deck
            .cx
            .read_entity(playback, |playback, cx| playback.shown_shuffle_mode(cx))
    }

    fn liked_plays(&mut self) -> bool {
        let playback = &self.rig.deck.playback;
        self.rig.deck.cx.read_entity(playback, |playback, cx| {
            playback.playing_from(&Origin::saved(), cx).is_some()
        })
    }

    fn rows(&mut self) -> Vec<(String, bool, Option<Origin>)> {
        let queue = self.rig.deck.queue();
        self.rig.deck.cx.read_entity(&queue, |queue, _| {
            let mut order = queue.order();
            let mut rows = Vec::new();
            let count = queue.upcoming().len();
            for at in 0..count {
                let recommended = queue.recommended(QueuePosition::Upcoming(at));
                let Some(track) = order.advance() else {
                    break;
                };
                let id = track.id.map(|id| id.to_string()).unwrap_or_default();
                rows.push((id, recommended, order.origin().cloned()));
            }
            rows
        })
    }

    fn drawn(&mut self) -> Vec<(String, bool, Option<Origin>)> {
        let end = std::time::Instant::now() + Duration::from_secs(20);
        loop {
            self.rig.deck.cx.run_until_parked();
            let rows = self.rows();
            if rows.iter().any(|row| row.1) {
                return rows;
            }
            assert!(std::time::Instant::now() < end, "nothing was recommended");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn on_recommended(&mut self) -> bool {
        let queue = self.rig.deck.queue();
        self.rig.deck.cx.read_entity(&queue, |queue, _| {
            queue
                .current()
                .and_then(|track| track.id.as_ref())
                .is_some_and(|id| id.to_string().starts_with("rec-"))
        })
    }

    fn skip(&mut self) {
        self.rig.deck.act(|playback, cx| playback.next(cx));
        self.rig.wait(SECOND);
    }

    fn mix(&mut self) {
        self.plays(&MIXED, Some(Origin::saved()));
        assert_eq!(self.press(), Shuffle::On);
        assert_eq!(self.press(), Shuffle::Smart);
        self.drawn();
    }

    fn relaunch(&mut self, kept: crate::queue::Resume) {
        let (session, settings) = self.rig.deck.owners();
        self.rig.deck.act(|playback, cx| playback.teardown(cx));
        let queue = self.rig.deck.queue();
        queue.update(self.rig.deck.cx, |queue, cx| {
            let ids: Vec<TrackId> = queue.ids().into_iter().collect();
            queue.remove_tracks(&ids, cx);
        });
        settings.update(self.rig.deck.cx, |settings, cx| {
            settings.set_resume(Some(kept), cx);
        });
        self.rig.deck.cx.run_until_parked();
        session.update(self.rig.deck.cx, |_, cx| cx.emit(SessionEvent::SignedIn));
        self.rig.wait(SECOND);
    }
}

const S1: &str = "side:soundcloud:1";
const S2: &str = "side:soundcloud:2";

#[gpui::test]
fn shared_liked_songs_cycle_through_smart_shuffle(cx: &mut TestAppContext) {
    let mut table = Table::new(true, cx);
    table.plays(&MIXED, Some(Origin::saved()));
    assert_eq!(table.press(), Shuffle::On);
    assert_eq!(table.press(), Shuffle::Smart);
    assert_eq!(table.press(), Shuffle::Off);
}

#[gpui::test]
fn recommendations_for_shared_liked_songs_come_from_the_main_ones(cx: &mut TestAppContext) {
    let mut table = Table::new(true, cx);
    table.mix();
    let rows = table.drawn();
    let seeds = table.picks.seeds.lock().unwrap().clone();
    assert!(!seeds.is_empty());
    assert!(
        seeds.iter().all(|seed| OURS.contains(&seed.as_str())),
        "{seeds:?}"
    );
    let first = rows.iter().position(|row| row.1).unwrap();
    assert!(first > 0 && rows[first + 1..].iter().any(|row| !row.1));
    for (id, _, origin) in &rows {
        if id.starts_with("side:") {
            assert_eq!(origin, &None, "{id}");
        }
    }
}

#[gpui::test]
fn smart_shuffle_stays_with_the_liked_songs_it_was_started_on(cx: &mut TestAppContext) {
    let mut table = Table::new(true, cx);
    table.mix();
    let mut steps = 0;
    while !table.on_recommended() {
        table.skip();
        steps += 1;
        assert!(steps < 20);
    }
    assert_eq!(table.shown(), Shuffle::Smart);
    assert!(table.liked_plays());
    table.skip();
    assert_eq!(table.shown(), Shuffle::Smart);
    assert!(table.liked_plays());
    table.rig.deck.act(|playback, cx| playback.previous(cx));
    table.rig.wait(SECOND);
    assert_eq!(table.shown(), Shuffle::Smart);
    assert_eq!(table.press(), Shuffle::Off);
    assert!(table.liked_plays());
    assert_eq!(table.press(), Shuffle::On);
    assert_eq!(table.press(), Shuffle::Smart);
    table.drawn();
    table
        .rig
        .deck
        .act(|playback, cx| playback.enqueue(song("by-hand"), cx));
    table.skip();
    assert_eq!(table.shown(), Shuffle::Smart);
    assert!(table.liked_plays());
}

#[gpui::test]
fn a_restart_keeps_smart_shuffle_on_the_shared_liked_songs(cx: &mut TestAppContext) {
    let mut table = Table::new(true, cx);
    table.mix();
    let (_, settings) = table.rig.deck.owners();
    let kept = table
        .rig
        .deck
        .cx
        .read_entity(&settings, |settings, _| settings.resume().cloned())
        .unwrap();
    let text = serde_json::to_string(&kept).unwrap();
    table.relaunch(serde_json::from_str(&text).unwrap());
    assert_eq!(table.shown(), Shuffle::Smart);
    assert!(table.liked_plays());
    let held: HashSet<String> = table.rig.queue().into_iter().collect();
    assert!(MIXED.iter().all(|id| held.contains(*id)), "{held:?}");
    table.drawn();
}

#[gpui::test]
fn a_queue_saved_before_the_list_was_kept_loads_without_smart_shuffle(cx: &mut TestAppContext) {
    let mut table = Table::new(true, cx);
    table.mix();
    let (_, settings) = table.rig.deck.owners();
    let kept = table
        .rig
        .deck
        .cx
        .read_entity(&settings, |settings, _| settings.resume().cloned())
        .unwrap();
    let mut old = serde_json::to_value(&kept).unwrap();
    assert!(old.as_object_mut().unwrap().remove("list").is_some());
    table.relaunch(serde_json::from_value(old).unwrap());
    assert_eq!(table.shown(), Shuffle::On);
    let held: HashSet<String> = table.rig.queue().into_iter().collect();
    assert!(MIXED.iter().all(|id| held.contains(*id)), "{held:?}");
}

#[gpui::test]
fn what_plays_after_the_liked_songs_is_not_them(cx: &mut TestAppContext) {
    let mut table = Table::new(true, cx);
    for next in [&MIXED[..], &["solo"]] {
        table.mix();
        table.plays(next, None);
        assert_eq!(table.shown(), Shuffle::On);
        assert!(!table.liked_plays());
        let (_, settings) = table.rig.deck.owners();
        let kept = table
            .rig
            .deck
            .cx
            .read_entity(&settings, |settings, _| settings.resume().cloned());
        assert!(!serde_json::to_string(&kept).unwrap().contains("\"list\""));
        assert_eq!(table.press(), Shuffle::Off);
    }
}

#[gpui::test]
fn shared_liked_songs_queued_into_nothing_take_smart_shuffle(cx: &mut TestAppContext) {
    let mut table = Table::new(true, cx);
    let queue = table.rig.deck.queue();
    queue.update(table.rig.deck.cx, |queue, cx| {
        let ids: Vec<TrackId> = queue.ids().into_iter().collect();
        queue.remove_tracks(&ids, cx);
    });
    let songs = MIXED.iter().map(|id| song(id)).collect();
    table
        .rig
        .deck
        .act(|playback, cx| playback.insert_all(songs, 0, Some(Origin::saved()), cx));
    table.rig.wait(SECOND);
    assert_eq!(table.press(), Shuffle::On);
    assert_eq!(table.press(), Shuffle::Smart);
}

#[gpui::test]
fn shared_liked_songs_offer_no_smart_shuffle_without_recommendations(cx: &mut TestAppContext) {
    let mut table = Table::new(false, cx);
    table.plays(&MIXED, Some(Origin::saved()));
    assert_eq!(table.press(), Shuffle::On);
    assert_eq!(table.press(), Shuffle::Off);
}

#[gpui::test]
fn liked_songs_with_none_of_the_main_service_offer_no_smart_shuffle(cx: &mut TestAppContext) {
    let mut table = Table::new(true, cx);
    table.plays(&[S1, S2], Some(Origin::saved()));
    assert_eq!(table.press(), Shuffle::On);
    assert_eq!(table.press(), Shuffle::Off);
}
