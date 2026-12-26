use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::anyhow;
use futures::FutureExt as _;
use music::features::{
    IsrcLookup, PlaylistBatch, PlaylistVisibility, PublicService, ServiceIds, SingleCopies,
};
use music::{Features, SongRef, TrackMeta};

use super::shop::{Fault, Shop, numbered, track};
use super::*;

const QUICK: Rhythm = Rhythm {
    lanes: 2,
    gap: Duration::ZERO,
    first_wait: Duration::from_millis(1),
    longest_wait: Duration::from_millis(4),
    busy_tries: 3,
    offline_tries: 1,
    settle: Duration::from_millis(1),
    patience: Duration::from_millis(200),
};

fn place(shop: &Arc<Shop>, batch: usize) -> Place {
    let mut features = Features::default()
        .fact(PlaylistBatch(batch))
        .fact(PublicService {
            domain: "shop.example",
            ids: ServiceIds::Page,
        })
        .with::<dyn IsrcLookup>(shop.clone())
        .with::<dyn PlaylistVisibility>(shop.clone());
    if shop.single {
        features = features.fact(SingleCopies);
    }
    Place::new(shop.clone(), &features, Pace::new(QUICK))
}

fn plan(count: usize) -> Plan {
    Plan {
        name: "Mine".into(),
        songs: (0..count).map(|at| format!("t{at}")).collect(),
        titles: (0..count).map(|at| format!("Song {at}")).collect(),
    }
}

#[derive(Default)]
struct Book(Arc<Mutex<Ledger>>);

impl Book {
    async fn copy(&self, plan: &Plan, place: &Place) -> Result<Summary, Halt> {
        let kept = self.0.clone();
        let keep = move |ledger: Ledger| {
            *kept.lock().unwrap() = ledger;
            std::future::ready(()).boxed()
        };
        let start = self.0.lock().unwrap().clone();
        copy(plan, start, place, &keep).await
    }

    fn ledger(&self) -> Ledger {
        self.0.lock().unwrap().clone()
    }
}

async fn looked(draft: &mut Draft, place: &Place) -> Result<(), Halt> {
    let answers = Mutex::new(Vec::new());
    let end = look(draft.waiting(), place, true, |row, picks| {
        answers.lock().unwrap().push((row, picks));
    })
    .await;
    for (row, picks) in answers.into_inner().unwrap() {
        draft.settle(row, picks);
    }
    end
}

#[tokio::test]
async fn a_playlist_is_searched_in_order_and_sorted_into_three_piles() {
    let shop = Shop::new(vec![
        track("t0", "First", "Artist", 200),
        track("t1", "Second (Live)", "Artist", 200),
    ]);
    let place = place(&shop, 10);
    let mut draft = Draft::new(vec![
        track("s0", "First", "Artist", 200),
        track("s1", "Second", "Artist", 200),
        track("s2", "Third", "Artist", 200),
    ]);
    looked(&mut draft, &place).await.unwrap();
    let standings: Vec<Standing> = draft.rows().iter().map(Row::standing).collect();
    assert_eq!(
        standings,
        [Standing::Found, Standing::Unsure, Standing::Missing]
    );
    assert_eq!(draft.confirm("Mine").unwrap().songs, ["t0"]);
    draft.accept_unsure();
    assert_eq!(draft.confirm("Mine").unwrap().songs, ["t0", "t1"]);
    draft.leave_out(0);
    assert_eq!(draft.confirm("Mine").unwrap().songs, ["t1"]);
    draft.take_back(0);
    assert_eq!(draft.tally().found, 2);
}

#[tokio::test]
async fn nothing_is_written_before_the_listener_confirms() {
    let shop = Shop::new(numbered("t", 5));
    let place = place(&shop, 10);
    let mut draft = Draft::new(numbered("s", 5));
    assert!(draft.confirm("Mine").is_none());
    looked(&mut draft, &place).await.unwrap();
    for call in ["create", "add", "hide"] {
        assert_eq!(shop.count(call), 0, "{call}");
    }
    assert!(draft.confirm("  ").is_none());
    let plan = draft.confirm(" Mine ").unwrap();
    let summary = Book::default().copy(&plan, &place).await.unwrap();
    assert_eq!(
        shop.holds(&summary.playlist),
        ["t0", "t1", "t2", "t3", "t4"]
    );
    assert_eq!(shop.shelves.lock().unwrap().private, [summary.playlist]);
    assert_eq!(shop.count("create Mine"), 1);
}

#[tokio::test]
async fn a_song_with_an_isrc_costs_one_request_and_no_search() {
    let mut there = track("t0", "プラスティック・ラブ", "竹内まりや", 294);
    there.meta = TrackMeta {
        isrc: Some("JPWP08400660".into()),
        ..TrackMeta::default()
    }
    .into();
    let mut mine = track("s0", "Plastic Love", "Mariya Takeuchi", 294);
    mine.meta = there.meta.clone();
    let shop = Shop::new(vec![there]);
    let place = place(&shop, 10);
    let picks = find(&SongRef::of(&mine).unwrap(), &place, true)
        .await
        .unwrap();
    assert_eq!(picks[0].verdict, crate::matching::Verdict::Sure);
    assert_eq!((shop.count("isrc"), shop.count("search")), (1, 0));
}

#[tokio::test]
async fn a_song_listed_twice_is_searched_once_and_copied_twice() {
    let shop = Shop::new(numbered("t", 2));
    let place = place(&shop, 10);
    let mut rows = numbered("s", 2);
    rows.push(rows[0].clone());
    let mut draft = Draft::new(rows);
    looked(&mut draft, &place).await.unwrap();
    assert_eq!(shop.count("search"), 2);
    let plan = draft.confirm("Mine").unwrap();
    assert_eq!(plan.songs, ["t0", "t1", "t0"]);
    let summary = Book::default().copy(&plan, &place).await.unwrap();
    assert_eq!(shop.holds(&summary.playlist), ["t0", "t1", "t0"]);
    assert_eq!(summary.short, 0);
}

#[tokio::test]
async fn a_thousand_songs_never_ask_more_than_two_things_at_once() {
    let shop = Shop::new(numbered("t", 1000));
    let place = place(&shop, 100);
    let mut draft = Draft::new(numbered("s", 1000));
    looked(&mut draft, &place).await.unwrap();
    assert!(shop.busiest.load(Ordering::SeqCst) <= 2);
    let plan = draft.confirm("Mine").unwrap();
    let summary = Book::default().copy(&plan, &place).await.unwrap();
    assert_eq!(shop.holds(&summary.playlist).len(), 1000);
    assert_eq!(shop.holds(&summary.playlist), plan.songs);
    assert_eq!(shop.count("add"), 10);
}

#[tokio::test]
async fn a_search_told_to_slow_down_waits_and_goes_on() {
    let shop = Shop::new(numbered("t", 4));
    shop.fail("search", [Some(Fault::Busy), None, Some(Fault::Busy)]);
    let waits = Arc::new(AtomicUsize::new(0));
    let place = {
        let waits = waits.clone();
        let mut place = place(&shop, 10);
        place.pace = Pace::new(QUICK).on_wait(move |_| {
            waits.fetch_add(1, Ordering::SeqCst);
        });
        place
    };
    let mut draft = Draft::new(numbered("s", 4));
    looked(&mut draft, &place).await.unwrap();
    assert_eq!(draft.tally().found, 4);
    assert!(waits.load(Ordering::SeqCst) >= 1);
}

#[tokio::test]
async fn a_search_that_keeps_being_refused_stops_and_resumes_where_it_was() {
    let shop = Shop::new(numbered("t", 6));
    shop.fail("search", [None, None, None]);
    shop.fail("search", [Some(Fault::Busy); 12]);
    let place = place(&shop, 10);
    let mut draft = Draft::new(numbered("s", 6));
    let halt = looked(&mut draft, &place).await.unwrap_err();
    assert_eq!(halt.problem, Problem::Busy);
    let done = draft.looked();
    assert!((1..6).contains(&done), "{done}");
    assert!(draft.confirm("Mine").is_none());
    shop.shelves.lock().unwrap().faults.clear();
    let before = shop.count("search");
    place.rested();
    looked(&mut draft, &place).await.unwrap();
    assert_eq!(shop.count("search") - before, 6 - done);
    assert_eq!(draft.tally().found, 6);
}

#[tokio::test]
async fn one_song_the_service_chokes_on_does_not_stop_the_search() {
    let shop = Shop::new(numbered("t", 3));
    shop.fail("search", [Some(Fault::Refused), Some(Fault::Refused)]);
    let mut place = place(&shop, 10);
    place.pace = Pace::new(Rhythm { lanes: 1, ..QUICK });
    let mut draft = Draft::new(numbered("s", 3));
    looked(&mut draft, &place).await.unwrap();
    assert!(draft.rows()[0].unchecked());
    assert_eq!(draft.tally().found, 2);
}

#[tokio::test]
async fn a_signed_out_service_stops_at_once() {
    let shop = Shop::new(numbered("t", 3));
    shop.fail("search", [Some(Fault::SignedOut)]);
    let place = place(&shop, 10);
    let mut draft = Draft::new(numbered("s", 3));
    let halt = looked(&mut draft, &place).await.unwrap_err();
    assert_eq!(halt.problem, Problem::SignedOut);
    assert!(shop.count("search") <= 2);
}

#[tokio::test]
async fn a_write_whose_answer_got_lost_is_not_sent_again() {
    for batch in [1, 4] {
        let shop = Shop::new(Vec::new());
        shop.fail(
            "add",
            [None, Some(Fault::LostAnswer), None, Some(Fault::Silence)],
        );
        let summary = Book::default()
            .copy(&plan(20), &place(&shop, batch))
            .await
            .unwrap();
        assert_eq!(shop.holds(&summary.playlist), plan(20).songs, "{batch}");
        assert_eq!(summary.short, 0);
    }
}

#[tokio::test]
async fn a_write_that_never_arrived_is_sent_again() {
    for batch in [1, 4] {
        let shop = Shop::new(Vec::new());
        shop.fail(
            "add",
            [
                None,
                Some(Fault::Offline),
                Some(Fault::Busy),
                Some(Fault::Busy),
            ],
        );
        let summary = Book::default()
            .copy(&plan(20), &place(&shop, batch))
            .await
            .unwrap();
        assert_eq!(shop.holds(&summary.playlist), plan(20).songs, "{batch}");
    }
}

#[tokio::test]
async fn a_copy_that_stopped_goes_on_without_adding_a_song_twice() {
    for batch in [1, 7] {
        for fault in [
            Fault::Offline,
            Fault::LostAnswer,
            Fault::Busy,
            Fault::SignedOut,
        ] {
            let shop = Shop::new(Vec::new());
            shop.fail("add", [None, None]);
            shop.fail("add", [Some(fault); 6]);
            shop.fail("read", [Some(Fault::Offline); 6]);
            let place = place(&shop, batch);
            let book = Book::default();
            let halt = book.copy(&plan(30), &place).await.unwrap_err();
            assert_eq!(halt.problem, Problem::Offline);
            assert_eq!(book.ledger().playlist.as_deref(), Some("made-0"));
            shop.shelves.lock().unwrap().faults.clear();
            place.rested();
            let summary = book.copy(&plan(30), &place).await.unwrap();
            assert_eq!(shop.holds("made-0"), plan(30).songs, "{batch} {fault:?}");
            assert_eq!(summary.added, 30);
            assert_eq!(shop.count("create"), 1);
        }
    }
}

#[tokio::test]
async fn a_service_that_only_refuses_writes_is_not_asked_forever() {
    let shop = Shop::new(Vec::new());
    shop.fail("add", [Some(Fault::Busy); 50]);
    let halt = Book::default()
        .copy(&plan(5), &place(&shop, 1))
        .await
        .unwrap_err();
    assert_eq!(halt.problem, Problem::Busy);
    assert_eq!(shop.count("add"), 1 + QUICK.busy_tries as usize);
    assert_eq!(shop.count("read"), QUICK.busy_tries as usize + 2);
}

#[tokio::test]
async fn cancelling_at_any_moment_leaves_a_copy_that_can_go_on() {
    for steps in (0..160).step_by(7) {
        let shop = Shop::new(Vec::new());
        let book = Book::default();
        let place = place(&shop, 1);
        let plan = plan(12);
        {
            let running = book.copy(&plan, &place);
            tokio::pin!(running);
            for _ in 0..steps {
                let done = tokio::select! {
                    biased;
                    _ = &mut running => true,
                    _ = tokio::task::yield_now() => false,
                };
                if done {
                    break;
                }
            }
        }
        let held = shop.holds("made-0");
        assert_eq!(held, plan.songs[..held.len()]);
        if book.ledger().added < 12 {
            book.copy(&plan, &place).await.unwrap();
        }
        assert_eq!(shop.holds("made-0"), plan.songs, "after {steps} steps");
        assert_eq!(shop.shelves.lock().unwrap().playlists.len(), 1);
    }
}

#[tokio::test]
async fn a_lost_create_is_found_and_an_older_namesake_stays_untouched() {
    let shop = Shop::new(Vec::new());
    shop.shelves
        .lock()
        .unwrap()
        .playlists
        .push(("old".into(), "Mine".into(), vec!["kept".into()]));
    shop.fail("create", [Some(Fault::LostAnswer)]);
    let summary = Book::default()
        .copy(&plan(3), &place(&shop, 10))
        .await
        .unwrap();
    assert_eq!(summary.playlist, "made-1");
    assert_eq!(shop.holds("old"), ["kept"]);
    assert_eq!(shop.holds("made-1"), plan(3).songs);
    assert_eq!(shop.count("create"), 1);
}

#[tokio::test]
async fn a_song_the_service_will_not_take_is_passed_over_and_named() {
    for batch in [1, 10] {
        let shop = Shop::new(Vec::new());
        shop.shelves.lock().unwrap().bad.push("t2".into());
        let summary = Book::default()
            .copy(&plan(5), &place(&shop, batch))
            .await
            .unwrap();
        assert_eq!(shop.holds(&summary.playlist), ["t0", "t1", "t3", "t4"]);
        assert_eq!(summary.refused, ["Song 2"]);
        assert_eq!((summary.added, summary.short), (4, 0));
    }
}

#[tokio::test]
async fn a_full_playlist_stops_the_copy_and_keeps_its_place() {
    let shop = Shop::new(Vec::new());
    shop.shelves
        .lock()
        .unwrap()
        .bad
        .extend((5..20).map(|at| format!("t{at}")));
    let book = Book::default();
    for _ in 0..2 {
        let halt = book.copy(&plan(20), &place(&shop, 1)).await.unwrap_err();
        assert_eq!(halt.problem, Problem::Refused);
        assert_eq!(book.ledger().added, 5);
        assert!(book.ledger().refused.is_empty());
    }
}

#[tokio::test]
async fn going_on_after_a_stop_passes_over_the_songs_that_caused_it() {
    for batch in [1, 10] {
        let shop = Shop::new(Vec::new());
        shop.shelves
            .lock()
            .unwrap()
            .bad
            .extend((3..6).map(|at| format!("t{at}")));
        let place = place(&shop, batch);
        let book = Book::default();
        let halt = book.copy(&plan(8), &place).await.unwrap_err();
        assert_eq!(halt.problem, Problem::Refused);
        assert_eq!(book.ledger().added, 3);
        let summary = book.copy(&plan(8), &place).await.unwrap();
        assert_eq!(
            shop.holds(&summary.playlist),
            ["t0", "t1", "t2", "t6", "t7"]
        );
        assert_eq!(summary.refused, ["Song 3", "Song 4", "Song 5"]);
    }
}

#[tokio::test]
async fn a_service_that_keeps_one_copy_of_a_song_is_not_read_as_short() {
    let shop = Arc::new(Shop {
        single: true,
        ..Shop::default()
    });
    let mut twice = plan(3);
    twice.songs.push("t0".into());
    twice.titles.push("Song 0".into());
    shop.fail("add", [None, None, None, Some(Fault::LostAnswer)]);
    let summary = Book::default()
        .copy(&twice, &place(&shop, 1))
        .await
        .unwrap();
    assert_eq!(shop.holds(&summary.playlist), ["t0", "t1", "t2"]);
    assert_eq!(summary.short, 0);
}

#[tokio::test]
async fn a_playlist_that_cannot_be_hidden_is_reported() {
    let shop = Shop::new(Vec::new());
    shop.fail("hide", [Some(Fault::Refused)]);
    let summary = Book::default()
        .copy(&plan(2), &place(&shop, 10))
        .await
        .unwrap();
    assert!(summary.exposed);
}

#[tokio::test]
async fn a_picked_song_survives_a_new_search_of_its_row() {
    let shop = Shop::new(numbered("t", 3));
    let place = place(&shop, 10);
    let mut draft = Draft::new(numbered("s", 1));
    looked(&mut draft, &place).await.unwrap();
    let found = seek(draft.rows()[0].song(), "Artist Song number2", &place, true)
        .await
        .unwrap();
    draft.offer(0, found);
    assert_eq!(draft.confirm("Mine").unwrap().songs, ["t0"]);
    draft.choose(0, 0);
    assert_eq!(draft.confirm("Mine").unwrap().songs, ["t2"]);
}

#[test]
fn a_ledger_survives_its_stored_form() {
    let ledger = Ledger {
        playlist: Some("made-0".into()),
        added: 7,
        refused: vec![2],
        sending: 1,
        ..Ledger::default()
    };
    let stored = serde_json::to_string(&ledger).unwrap();
    assert_eq!(serde_json::from_str::<Ledger>(&stored).unwrap(), ledger);
}

#[test]
fn refusals_are_told_apart() {
    let table = [
        (
            "tidal refused /x: no (429 Too Many Requests, 0)",
            Problem::Busy,
        ),
        ("playlist/create failed (503): busy", Problem::Busy),
        (
            "cannot reach tidal: error sending request",
            Problem::Offline,
        ),
        ("operation timed out", Problem::Offline),
        (
            "browse/edit_playlist failed (401 Unauthorized): no credentials",
            Problem::SignedOut,
        ),
        (
            "apple music answered 401 Unauthorized for POST /me: no reason given",
            Problem::SignedOut,
        ),
        (
            "tidal refused /tracks/401: not ready (401 Unauthorized, 4005)",
            Problem::Refused,
        ),
        ("not a soundcloud track", Problem::Refused),
        ("YouTube refused the edit: STATUS_FAILED", Problem::Refused),
        ("cannot add the track 1429503", Problem::Refused),
    ];
    for (text, problem) in table {
        assert_eq!(Problem::of(&anyhow!(text)), problem, "{text}");
    }
    assert_eq!(Problem::of(&Fault::SignedOut.error()), Problem::SignedOut);
    assert_eq!(Problem::of(&Fault::Busy.error()), Problem::Busy);
}
