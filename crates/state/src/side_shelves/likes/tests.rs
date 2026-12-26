use std::sync::atomic::Ordering;

use gpui::{AppContext as _, TestAppContext};
use logic::transfer::shop::{Fault, track};
use music::{TrackId, challenge};

use super::*;
use crate::side_pages::tests::{ONE, TWO};
use crate::side_shelves::tests::Hall;
use crate::{Io, Network};

const DAY: i64 = 24 * 60 * 60;

fn song(id: u32, date: Option<i64>) -> Track {
    let song = Track {
        added_at: date,
        ..track(&id.to_string(), &id.to_string(), "A", 200)
    };
    song.into_side(ONE)
}

struct Shelfful {
    hearts: Hearts,
    clock: Clock,
    asked: usize,
}

impl Shelfful {
    fn new() -> Self {
        Self {
            hearts: Hearts::default(),
            clock: Clock {
                now: Instant::now(),
                unix: 1_000 * DAY,
            },
            asked: 0,
        }
    }

    fn later(&mut self, time: Duration) {
        self.clock.now += time;
        self.clock.unix += time.as_secs() as i64;
    }

    fn read(&mut self, service: &[(u32, Option<i64>)], page: usize) -> usize {
        let before = self.asked;
        while let Some(from) = self.hearts.next(self.clock) {
            let at: usize = from.map_or(0, |from| from.parse().unwrap());
            let songs = service.iter().skip(at).take(page);
            let songs = songs.map(|(id, date)| song(*id, *date)).collect();
            let next = (at + page < service.len()).then(|| (at + page).to_string());
            self.hearts.take_in(songs, next, self.clock);
            self.asked += 1;
        }
        self.asked - before
    }

    fn ids(&self) -> Vec<u32> {
        let ids = self.hearts.rows.iter().map(|row| row.id().parse().unwrap());
        ids.collect()
    }
}

fn plain(ids: impl IntoIterator<Item = u32>) -> Vec<(u32, Option<i64>)> {
    ids.into_iter().map(|id| (id, None)).collect()
}

#[test]
fn a_first_opening_reads_page_by_page_and_later_ones_ask_once() {
    for (likes, page, first) in [
        (100, 200, 1),
        (1_000, 200, 5),
        (5_000, 200, 10),
        (100, 100, 1),
        (1_000, 100, 10),
        (5_000, 100, 20),
    ] {
        let mut shelf = Shelfful::new();
        let service = plain((0..likes).rev());
        assert_eq!(shelf.read(&service, page), first, "{likes} by {page}");
        let held = LIKES_ROUND.min(likes as usize);
        assert_eq!(shelf.hearts.rows.len(), held);
        assert_eq!(shelf.hearts.has_more(), likes as usize > held);
        assert_eq!(shelf.read(&service, page), 0);
        shelf.later(super::super::FRESH);
        assert_eq!(shelf.read(&service, page), 1);
        assert_eq!(shelf.hearts.rows.len(), held);

        shelf.later(Duration::from_secs(SWEPT as u64));
        assert_eq!(shelf.read(&service, page), first);
        while shelf.hearts.has_more() {
            shelf.hearts.deepen(LIKES_ROUND);
            shelf.read(&service, page);
        }
        assert_eq!(shelf.ids(), (0..likes).rev().collect::<Vec<_>>());
    }
}

#[test]
fn likes_changed_elsewhere_find_their_place() {
    let mut shelf = Shelfful::new();
    shelf.read(&plain((0..30).rev()), 5);
    shelf.later(super::super::FRESH);
    let mut service = plain((0..42).rev().filter(|id| *id != 28));
    assert_eq!(shelf.read(&service, 5), 3);
    assert_eq!(
        shelf.ids(),
        (0..42).rev().filter(|id| *id != 28).collect::<Vec<_>>()
    );
    let seen = shelf.hearts.rows.iter().filter(|row| row.seen.is_some());
    assert_eq!(seen.count(), 12);

    service.retain(|(id, _)| *id != 3);
    shelf.later(super::super::FRESH);
    assert_eq!(shelf.read(&service, 5), 1);
    assert!(shelf.ids().contains(&3));
    shelf.hearts.age_out();
    assert_eq!(shelf.read(&service, 5), 8);
    assert!(!shelf.ids().contains(&3));
}

#[test]
fn a_press_stands_first_at_once_and_a_late_answer_does_not_undo_it() {
    let mut shelf = Shelfful::new();
    let service = plain((0..6).rev());
    shelf.read(&service, 3);
    shelf.hearts.press(song(9, Some(5)), true, shelf.clock);
    assert_eq!(shelf.ids(), [9, 5, 4, 3, 2, 1, 0]);
    assert_eq!(shelf.hearts.rows[0].track.added_at, Some(shelf.clock.unix));
    shelf.hearts.press(song(4, None), false, shelf.clock);
    assert_eq!(shelf.ids(), [9, 5, 3, 2, 1, 0]);
    shelf.hearts.keep("9", true, shelf.clock.now);
    shelf.hearts.age_out();
    shelf.read(&service, 3);
    assert_eq!(shelf.ids(), [9, 5, 3, 2, 1, 0]);
    shelf.hearts.undo("4");
    assert_eq!(shelf.ids(), [9, 5, 4, 3, 2, 1, 0]);

    shelf.hearts.press(song(8, None), true, shelf.clock);
    shelf.hearts.undo("8");
    assert_eq!(shelf.ids(), [9, 5, 4, 3, 2, 1, 0]);
    shelf.later(RECENT);
    shelf.hearts.age_out();
    shelf.read(&service, 3);
    assert_eq!(shelf.ids(), [5, 4, 3, 2, 1, 0]);
}

#[test]
fn a_press_while_the_likes_are_read_loses_no_song() {
    let mut shelf = Shelfful::new();
    let service = plain((0..9).rev());
    let clock = shelf.clock;
    assert_eq!(shelf.hearts.next(clock), Some(None));
    let page = |from: usize| -> Vec<Track> {
        let songs = service.iter().skip(from).take(3);
        songs.map(|(id, _)| song(*id, None)).collect()
    };
    shelf.hearts.take_in(page(0), Some("3".into()), clock);
    shelf.hearts.press(song(20, None), true, clock);
    shelf.hearts.press(song(7, None), false, clock);
    shelf.hearts.take_in(page(3), Some("6".into()), clock);
    shelf.hearts.take_in(page(6), None, clock);
    assert_eq!(shelf.ids(), [20, 8, 6, 5, 4, 3, 2, 1, 0]);
}

#[test]
fn a_removal_that_still_waits_holds_however_long_and_goes_back_to_its_place() {
    for order in [["5", "4"], ["4", "5"]] {
        let mut shelf = Shelfful::new();
        let service = plain((0..8).rev());
        shelf.read(&service, 3);
        for id in [5, 4] {
            shelf.hearts.press(song(id, None), false, shelf.clock);
        }
        shelf.later(RECENT * 3);
        shelf.hearts.age_out();
        shelf.read(&service, 3);
        assert_eq!(shelf.ids(), [7, 6, 3, 2, 1, 0]);
        let ids = |kept: KeptHearts| -> Vec<String> {
            kept.rows.iter().map(|row| row.track.name.clone()).collect()
        };
        let whole = ["7", "6", "5", "4", "3", "2", "1", "0"];
        assert_eq!(ids(shelf.hearts.kept("ada".into(), false)), whole);
        let parted = ["7", "6", "3", "2", "1", "0"];
        assert_eq!(ids(shelf.hearts.kept("ada".into(), true)), parted);
        for id in order {
            shelf.hearts.undo(id);
        }
        assert_eq!(shelf.ids(), [7, 6, 5, 4, 3, 2, 1, 0], "{order:?}");
    }
}

#[test]
fn songs_without_a_date_keep_their_order_after_the_dated_ones() {
    let main = [Some(90), Some(50), Some(10)].map(|at| at.map(|day| day * DAY));
    let main: Vec<Track> = main
        .into_iter()
        .zip(1u32..)
        .map(|(date, id)| Track {
            id: Some(TrackId::Provider(id.to_string())),
            ..song(id, date)
        })
        .collect();
    let mut dated = Shelfful::new();
    dated.read(&[(21, Some(70 * DAY)), (22, Some(50 * DAY))], 5);
    let mut undated = Shelfful::new();
    undated.read(&plain([33, 34]), 5);
    undated.clock.unix = 80 * DAY;
    undated.later(super::super::FRESH);
    undated.read(&plain([31, 32, 33, 34]), 5);

    let sides = dated.hearts.rows.iter().chain(&undated.hearts.rows);
    let tracks: Vec<&Track> = main.iter().chain(sides.map(|row| &row.track)).collect();
    let mut order: Vec<(Age, String)> = ages(&main, None, 0)
        .into_iter()
        .chain(dated.hearts.ages(1))
        .chain(undated.hearts.ages(2))
        .zip(tracks)
        .map(|(age, track)| (age, track.name.clone()))
        .collect();
    order.sort_by(|a, b| b.cmp(a));
    let names: Vec<&str> = order.iter().map(|(_, name)| name.as_str()).collect();
    assert_eq!(names, ["1", "31", "32", "21", "2", "22", "3", "33", "34"]);

    let mine = [None, Some(9), None, Some(4), None].map(|date| song(1, date));
    let told = |arrival| -> Vec<Option<i64>> {
        let ages = ages(&mine, arrival, 0);
        ages.into_iter().map(|(at, _)| at).collect()
    };
    let newest = [Some(9), Some(9), Some(4), Some(4), None];
    assert_eq!(told(Some(Arrival::NewestFirst)), newest);
    let oldest = [None, Some(9), Some(9), Some(9), Some(9)];
    assert_eq!(told(Some(Arrival::OldestFirst)), oldest);
    assert_eq!(told(None), [None, Some(9), None, Some(4), None]);
}

fn liked(hall: &mut Hall) -> Vec<String> {
    hall.read(|shelves, _| {
        let ids = shelves.liked().iter().filter_map(|track| track.id.as_ref());
        ids.map(ToString::to_string).collect()
    })
}

fn look(hall: &mut Hall) {
    hall.act(|shelves, cx| shelves.look(SidePart::Likes, cx));
    hall.settle();
}

fn love(hall: &Hall, one: &[u32], two: &[u32]) {
    for (stand, ids) in [(&hall.bench.one, one), (&hall.bench.two, two)] {
        *stand.loved.lock().unwrap() = plain(ids.iter().copied());
    }
}

const BOTH: [&str; 6] = [
    "side:one:5",
    "side:one:4",
    "side:one:3",
    "side:one:2",
    "side:two:8",
    "side:two:7",
];

#[gpui::test]
fn likes_are_read_from_their_own_accounts_when_someone_looks(cx: &mut TestAppContext) {
    let mut hall = Hall::new(cx);
    love(&hall, &[5, 4, 3, 2], &[8, 7]);
    hall.wait(20);
    assert_eq!(hall.made(), [0, 0]);
    look(&mut hall);
    assert_eq!(liked(&mut hall), BOTH);
    assert_eq!(hall.bench.one.made(), ["likes first", "likes 3"]);
    assert_eq!(hall.bench.two.made(), ["likes first"]);
    look(&mut hall);
    hall.act(|shelves, cx| shelves.look(SidePart::Lists, cx));
    hall.settle();
    look(&mut hall);
    assert_eq!(hall.made(), [3, 2]);

    love(&hall, &[6, 5, 4, 3, 2], &[7]);
    hall.act(|shelves, cx| shelves.refresh(SidePart::Likes, cx));
    hall.settle();
    let now = liked(&mut hall);
    assert_eq!((now[0].as_str(), now.len()), ("side:one:6", 6));
    for stand in [&hall.bench.one, &hall.bench.two] {
        assert_eq!(stand.busiest.load(Ordering::SeqCst), 1);
    }
    hall.quiet_main();
}

#[gpui::test]
fn kept_likes_show_at_once_and_never_to_another_account(cx: &mut TestAppContext) {
    let mut hall = Hall::new(cx);
    love(&hall, &[5, 4, 3, 2], &[8, 7]);
    look(&mut hall);
    hall.restart();
    assert_eq!(liked(&mut hall), BOTH);
    assert_eq!(hall.made(), [2, 1]);
    look(&mut hall);
    assert_eq!(hall.made(), [3, 2]);
    hall.act(|shelves, _| shelves.leave());

    Hall::owned(&mut hall.bench, ONE, "eve");
    hall.wait(5);
    assert_eq!(liked(&mut hall), BOTH[4..]);
    hall.restart();
    assert_eq!(liked(&mut hall), BOTH[4..]);
    hall.bench.session(|session, _| session.paces.forget(TWO));
    hall.wait(5);
    assert!(liked(&mut hall).is_empty());
    hall.bench.allow(false);
    hall.wait(5);
    look(&mut hall);
    assert_eq!(hall.made(), [3, 2]);
    hall.quiet_main();
}

#[gpui::test]
fn a_reading_stops_when_the_page_is_left_and_goes_on_later(cx: &mut TestAppContext) {
    let mut hall = Hall::new(cx);
    love(&hall, &[], &[8]);
    hall.act(|shelves, cx| shelves.look(SidePart::Likes, cx));
    while hall.bench.one.made().len() < 3 {
        hall.wait(1);
    }
    hall.act(|shelves, _| shelves.leave());
    hall.wait(5);
    let asked = hall.bench.one.made().len();
    hall.wait(40);
    assert_eq!(hall.bench.one.made().len(), asked);
    look(&mut hall);
    let made = hall.bench.one.made();
    assert_eq!(made.iter().filter(|call| *call == "likes first").count(), 1);
    assert_eq!(liked(&mut hall).len(), 601);
    hall.quiet_main();
}

#[gpui::test]
fn a_service_in_trouble_keeps_the_likes_it_has(cx: &mut TestAppContext) {
    let _window = crate::challenge::window();
    let mut hall = Hall::new(cx);
    love(&hall, &[5, 4, 3, 2], &[8, 7]);
    hall.bench.one.fails([None, Some(Fault::Challenged)]);
    look(&mut hall);
    let trouble = |hall: &mut Hall| {
        hall.read(|shelves, _| shelves.shelf(ONE).unwrap().trouble(SidePart::Likes))
    };
    assert_eq!(trouble(&mut hall), Some(SideTrouble::Checked));
    assert!(challenge::wanted().is_none());
    assert_eq!(liked(&mut hall).len(), 5);
    look(&mut hall);
    assert_eq!(hall.made(), [2, 1]);
    hall.act(|shelves, cx| shelves.retry(SidePart::Likes, ONE, cx));
    hall.settle();
    assert_eq!(trouble(&mut hall), None);
    assert_eq!(liked(&mut hall), BOTH);
    assert_eq!(hall.bench.one.made()[2], "likes 3");
    hall.quiet_main();
}

#[gpui::test]
fn a_heart_pressed_anywhere_joins_and_leaves_the_likes(cx: &mut TestAppContext) {
    let mut hall = Hall::new(cx);
    love(&hall, &[5, 4], &[8, 7]);
    look(&mut hall);
    let (session, _) = hall.bench.deck.owners();
    let root = tempfile::tempdir().unwrap();
    let cache = storage::Cache::at(root.path().join("cache.sqlite"));
    let library = hall.bench.deck.cx.new(|cx| {
        let io = Io::global(cx);
        Library::new(session, io, cache, cx)
    });
    hall.act(|shelves, cx| shelves.follow_hearts(&library, cx));
    let shelves = hall.shelves.clone();
    library.update(hall.bench.deck.cx, |library, cx| {
        library.learn_from(&shelves, cx)
    });
    let press = |hall: &mut Hall, id: u32| {
        library.update(hall.bench.deck.cx, |library, cx| {
            library.toggle(song(id, None), cx)
        });
        hall.wait(1);
    };
    press(&mut hall, 9);
    let first = [
        "side:one:9",
        "side:one:5",
        "side:one:4",
        "side:two:8",
        "side:two:7",
    ];
    assert_eq!(liked(&mut hall), first);
    hall.wait(20);
    assert_eq!(liked(&mut hall), first);
    assert_eq!(hall.bench.shops[1].count(""), 1);

    hall.act(|shelves, cx| shelves.refresh(SidePart::Likes, cx));
    hall.settle();
    assert_eq!(liked(&mut hall), first);
    press(&mut hall, 5);
    assert_eq!(liked(&mut hall), [first[0], first[2], first[3], first[4]]);
    let gone = |reign| SideHeart {
        track: song(4, None),
        liked: false,
        reign,
        stage: HeartStage::Told,
    };
    hall.act(|shelves, cx| shelves.hear(&gone(77), cx));
    assert_eq!(liked(&mut hall).len(), 4);
    hall.act(|shelves, cx| shelves.hear(&gone(0), cx));
    assert_eq!(liked(&mut hall), [first[0], first[3], first[4]]);
    assert!(hall.bench.shops[0].count("") == 0 && hall.bench.shops[2].count("") == 0);
    assert_eq!(hall.bench.main.made(), Vec::<String>::new());
    assert!(!hall.bench.deck.cx.update(|cx| Network::lost(cx)));
}

#[gpui::test]
fn songs_wait_while_a_row_is_aimed_at_but_a_press_does_not(cx: &mut TestAppContext) {
    let mut hall = Hall::new(cx);
    love(&hall, &[5, 4], &[8, 7]);
    hall.act(|shelves, cx| {
        shelves.look(SidePart::Likes, cx);
        shelves.hold(true, cx);
    });
    hall.settle();
    assert!(liked(&mut hall).is_empty());
    hall.act(|shelves, cx| shelves.hold(false, cx));
    assert_eq!(liked(&mut hall).len(), 4);
    let revision = hall.read(|shelves, _| shelves.revision);
    hall.act(|shelves, cx| shelves.hold(false, cx));
    assert_eq!(hall.read(|shelves, _| shelves.revision), revision);
}

#[gpui::test]
fn the_whole_list_is_one_and_the_main_songs_stay_as_they_are(cx: &mut TestAppContext) {
    let mut hall = Hall::new(cx);
    love(&hall, &[5], &[8, 7]);
    look(&mut hall);
    let main = Arc::new(vec![
        track("1", "First", "A", 9),
        track("2", "Second", "A", 9),
    ]);
    let (first, again, moved) = hall.read(|shelves, _| {
        let newest = Some(Arrival::NewestFirst);
        let first = shelves.merged(main.clone(), newest);
        let again = shelves.merged(main.clone(), newest);
        (
            first,
            again,
            shelves.merged(Arc::new(main.to_vec()), newest),
        )
    });
    assert!(Arc::ptr_eq(&first, &again) && !Arc::ptr_eq(&first, &moved));
    let ids: Vec<String> = first
        .iter()
        .filter_map(|track| track.id.as_ref().map(ToString::to_string))
        .collect();
    assert_eq!(ids, ["1", "2", "side:one:5", "side:two:8", "side:two:7"]);
    assert_eq!(main.len(), 2);
    hall.quiet_main();
}

#[gpui::test]
fn quitting_under_an_undo_keeps_the_song_taken_out(cx: &mut TestAppContext) {
    let mut hall = Hall::new(cx);
    love(&hall, &[5, 4, 3], &[8]);
    look(&mut hall);
    hall.wait(30);
    let press = |stage| SideHeart {
        track: song(4, None),
        liked: false,
        reign: 0,
        stage,
    };
    hall.act(|shelves, cx| shelves.hear(&press(HeartStage::Pressed), cx));
    let rest = ["side:one:5", "side:one:3", "side:two:8"];
    assert_eq!(liked(&mut hall), rest);
    hall.act(|shelves, _| shelves.leave());
    hall.restart();
    assert_eq!(liked(&mut hall).len(), 4);

    hall.act(|shelves, cx| {
        shelves.hear(&press(HeartStage::Pressed), cx);
        shelves.write_pressed();
    });
    hall.restart();
    assert_eq!(liked(&mut hall), rest);
}
