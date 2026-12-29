use super::*;
use crate::translation::{BEAT, GRACE};
use translate::sung;

const SONG: &str = "I keep a lantern burning for the boats\nNobody told the harbour we were coming\nMy pockets full of sand and little notes\nThe captain never learned to swim at all\nA window opens over sleeping streets";

fn verse(line: usize) -> &'static str {
    SONG.lines().nth(line).unwrap()
}

fn paid(cx: &mut TestAppContext) -> Bench {
    let bench = Bench::new(cx);
    bench.choose("maker/paid", cx);
    bench
}

impl Bench {
    fn part(&self, at: usize, lines: usize, stops: Option<bool>, cx: &mut TestAppContext) {
        let order = self.order(at);
        let told = |(at, line): (usize, &String)| {
            let known = order.known.get(at).cloned().flatten();
            known.or_else(|| (sung(line) && at < lines).then(|| format!("[{line}]")))
        };
        let flat = order.lines.iter().enumerate().map(told).collect::<Flat>();
        let missing = (0..flat.len())
            .filter(|&line| sung(&order.lines[line]) && flat[line].is_none())
            .collect::<Vec<_>>();
        order.parts.tell(|part| {
            part.left = missing.len();
            part.of = flat.len();
            part.stops = stops;
            part.told = Some(Told { flat, missing });
        });
        cx.run_until_parked();
    }

    fn wait(&self, time: Duration, cx: &mut TestAppContext) {
        cx.executor().advance_clock(time);
        cx.run_until_parked();
    }

    fn told(&self, take: u64, cx: &mut TestAppContext) -> usize {
        let lines = 0..SONG.lines().count();
        lines
            .filter(|&line| self.line(take, line, cx).is_some())
            .count()
    }

    fn broken(&self, at: usize, lines: usize, trouble: TranslatorTrouble, cx: &mut TestAppContext) {
        let lines = 0..lines;
        let flat = SONG.lines().enumerate();
        let flat = flat.map(|(at, line)| lines.contains(&at).then(|| format!("[{line}]")));
        let told = Told {
            flat: flat.collect(),
            missing: (lines.end..SONG.lines().count()).collect(),
        };
        let setback = Some(trouble.into());
        self.answer(at, Ok(Reply { told, setback }), cx);
    }

    fn close(&self, cx: &mut TestAppContext) {
        self.all.update(cx, |all, cx| all.unwatched(cx));
        cx.run_until_parked();
    }

    fn open_lyrics(&self, cx: &mut TestAppContext) {
        self.all.update(cx, |all, cx| all.watched(cx));
        self.look(cx);
    }
}

#[gpui::test]
fn lines_show_as_they_come(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    bench.show(1, SONG, cx);
    let waiting = |bench: &Bench, rows, cx: &mut TestAppContext| {
        bench.all.read_with(cx, |all, cx| all.waiting(1, rows, cx))
    };
    assert_eq!((bench.told(1, cx), waiting(&bench, 0..5, cx)), (0, (5, 5)));
    bench.part(0, 1, None, cx);
    assert_eq!((bench.told(1, cx), waiting(&bench, 0..5, cx)), (1, (4, 5)));
    assert_eq!(waiting(&bench, 0..1, cx), (0, 1));
    assert_eq!(bench.note(cx), Some(PackNote::Asking));
    bench.wait(BEAT, cx);
    bench.part(0, 3, None, cx);
    assert_eq!(bench.told(1, cx), 3);
    assert_eq!(bench.small(), 0);
    bench.tell(0, &[], cx);
    assert_eq!((bench.told(1, cx), waiting(&bench, 0..5, cx)), (5, (0, 0)));
    assert_eq!((bench.asked(), bench.small(), bench.note(cx)), (1, 0, None));
}

#[gpui::test]
fn many_small_arrivals_are_taken_together(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    bench.show(1, SONG, cx);
    let drawn = Rc::new(Cell::new(0));
    let counted = drawn.clone();
    let all = bench.all.clone();
    cx.update(|cx| {
        cx.observe(&all, move |_, _| counted.set(counted.get() + 1))
            .detach();
    });
    for lines in 1..=5 {
        for _ in 0..20 {
            bench.part(0, lines, None, cx);
        }
    }
    assert_eq!((drawn.get(), bench.told(1, cx)), (1, 1));
    bench.wait(BEAT, cx);
    assert_eq!((drawn.get(), bench.told(1, cx)), (2, 5));
    bench.wait(BEAT, cx);
    assert_eq!(drawn.get(), 2);
}

#[gpui::test]
fn a_song_skipped_early_is_paid_for_only_as_far_as_it_came(cx: &mut TestAppContext) {
    let mut bench = paid(cx);
    bench.show(1, SONG, cx);
    bench.part(0, 2, Some(true), cx);
    bench.see(2, 2, POLISH, cx);
    bench.wait(GRACE - BEAT, cx);
    assert!(!bench.abandoned(0));
    bench.wait(BEAT, cx);
    assert!(bench.abandoned(0));

    bench.see(3, 3, SONG, cx);
    assert_eq!((bench.asked(), bench.told(3, cx)), (1, 2));
    bench.settle(cx);
    assert_eq!((bench.asked(), bench.told(3, cx)), (2, 2));
    let order = bench.order(1);
    assert_eq!(order.lines.len(), 5);
    let waiting = |all: &Translations, cx: &App| all.waiting(3, 1..4, cx);
    assert_eq!(bench.all.read_with(cx, waiting), (2, 3));
    let known = order.known.iter().map(Option::is_some).collect::<Vec<_>>();
    assert_eq!(known, [true, true, false, false, false]);
    bench.part(1, 4, Some(true), cx);
    assert_eq!(bench.told(3, cx), 4);
    bench.tell(1, &[], cx);
    bench.reopen(cx);
    bench.show(4, SONG, cx);
    assert_eq!((bench.told(4, cx), bench.asked(), bench.small()), (5, 2, 0));
}

#[gpui::test]
fn a_song_skipped_late_is_finished(cx: &mut TestAppContext) {
    let bench = paid(cx);
    bench.show(1, SONG, cx);
    bench.part(0, 4, Some(true), cx);
    bench.see(2, 2, POLISH, cx);
    bench.wait(GRACE * 3, cx);
    assert!(!bench.abandoned(0));
    bench.tell(0, &[], cx);
    bench.show(3, SONG, cx);
    assert_eq!((bench.told(3, cx), bench.asked()), (5, 1));
}

#[gpui::test]
fn coming_back_within_three_seconds_changes_nothing(cx: &mut TestAppContext) {
    let bench = paid(cx);
    bench.show(1, SONG, cx);
    bench.part(0, 2, Some(true), cx);
    for song in [3, 5, 7] {
        bench.see(song - 1, song - 1, POLISH, cx);
        bench.wait(GRACE - BEAT, cx);
        bench.see(song, song, SONG, cx);
        assert_eq!(bench.told(song, cx), 2);
        bench.wait(GRACE * 2, cx);
        assert!(!bench.abandoned(0));
    }
    bench.tell(0, &[], cx);
    assert_eq!((bench.told(7, cx), bench.asked()), (5, 1));
}

#[gpui::test]
fn a_free_model_and_a_provider_that_goes_on_are_left_to_finish(cx: &mut TestAppContext) {
    for (free, stops) in [(true, Some(true)), (false, Some(false)), (false, None)] {
        let bench = match free {
            true => Bench::new(cx),
            false => paid(cx),
        };
        bench.show(1, SONG, cx);
        bench.part(0, 1, stops, cx);
        bench.see(2, 2, POLISH, cx);
        bench.wait(GRACE * 3, cx);
        assert!(!bench.abandoned(0), "{free} {stops:?}");
        bench.tell(0, &[], cx);
        bench.show(3, SONG, cx);
        assert_eq!((bench.told(3, cx), bench.asked()), (5, 1));
    }
}

#[gpui::test]
fn a_provider_named_after_the_song_was_left_is_heeded(cx: &mut TestAppContext) {
    let bench = paid(cx);
    bench.show(1, SONG, cx);
    bench.see(2, 2, POLISH, cx);
    bench.wait(GRACE * 2, cx);
    assert!(!bench.abandoned(0));
    bench.part(0, 1, Some(true), cx);
    assert!(bench.abandoned(0));
    bench.show(3, SONG, cx);
    assert_eq!((bench.told(3, cx), bench.asked()), (1, 2));
}

#[gpui::test]
fn closed_lyrics_stop_the_answer(cx: &mut TestAppContext) {
    let bench = paid(cx);
    bench.open_lyrics(cx);
    bench.see(1, 1, SONG, cx);
    bench.close(cx);
    bench.settle(cx);
    assert_eq!(bench.asked(), 0);
    bench.open_lyrics(cx);
    bench.settle(cx);
    assert_eq!(bench.asked(), 1);

    bench.part(0, 3, Some(true), cx);
    bench.close(cx);
    bench.wait(GRACE / 2, cx);
    bench.open_lyrics(cx);
    bench.wait(GRACE * 2, cx);
    assert!(!bench.abandoned(0));
    bench.close(cx);
    bench.wait(GRACE, cx);
    assert!(bench.abandoned(0));
    assert_eq!((bench.asked(), bench.told(1, cx)), (1, 3));
    bench.open_lyrics(cx);
    bench.settle(cx);
    assert_eq!((bench.asked(), bench.told(1, cx)), (2, 3));
    bench.tell(1, &[], cx);
    assert_eq!(bench.told(1, cx), 5);
}

#[gpui::test]
fn going_back_and_forth_asks_three_times_at_most(cx: &mut TestAppContext) {
    let bench = paid(cx);
    for (round, song) in [1, 3, 5].into_iter().enumerate() {
        bench.show(song, SONG, cx);
        assert_eq!((bench.asked(), bench.told(song, cx)), (round + 1, round));
        bench.part(round, round + 1, Some(true), cx);
        bench.see(song + 1, song + 1, POLISH, cx);
        bench.wait(GRACE, cx);
        assert!(bench.abandoned(round));
    }
    for song in [7, 9] {
        bench.show(song, SONG, cx);
        assert_eq!((bench.asked(), bench.told(song, cx)), (3, 3));
        assert_eq!((bench.small(), bench.note(cx)), (0, None));
        bench.see(song + 1, song + 1, POLISH, cx);
    }
    bench.show(11, SONG, cx);
    bench.all.update(cx, |all, cx| all.repeat(cx));
    bench.settle(cx);
    assert_eq!((bench.asked(), bench.told(11, cx)), (4, 3));
    assert_eq!(bench.order(3).known[2], big(verse(2)));
    bench.tell(3, &[], cx);
    assert_eq!(bench.told(11, cx), 5);
}

#[gpui::test]
fn a_part_of_a_broken_answer_is_kept_as_a_part(cx: &mut TestAppContext) {
    let mut bench = Bench::new(cx);
    bench.show(1, SONG, cx);
    bench.part(0, 2, None, cx);
    bench.broken(0, 2, TranslatorTrouble::Busy, cx);
    assert_eq!(bench.line(1, 1, cx), big(verse(1)));
    assert_eq!(bench.line(1, 2, cx), little(verse(2)));
    assert_eq!((bench.asked(), bench.small()), (1, 1));
    bench.settle(cx);
    assert_eq!(bench.asked(), 1);

    bench.show(2, SONG, cx);
    assert_eq!((bench.asked(), bench.told(2, cx)), (1, 5));
    bench.wait(LEAST_REST, cx);
    bench.show(3, SONG, cx);
    assert_eq!((bench.asked(), bench.told(3, cx)), (2, 2));

    bench.reopen(cx);
    bench.show(4, SONG, cx);
    assert_eq!((bench.asked(), bench.told(4, cx)), (3, 2));
    let known = bench.order(2).known;
    assert_eq!((&known[1], &known[2]), (&big(verse(1)), &None));
    bench.tell(2, &[], cx);
    bench.reopen(cx);
    bench.show(5, SONG, cx);
    assert_eq!((bench.asked(), bench.line(5, 4, cx)), (3, big(verse(4))));
}

#[gpui::test]
fn stopping_offline_and_a_removed_key_keep_what_came(cx: &mut TestAppContext) {
    for way in 0..3 {
        let bench = paid(cx);
        bench.show(1, SONG, cx);
        bench.part(0, 2, Some(false), cx);
        match way {
            0 => bench.all.update(cx, |all, cx| all.stop(cx)),
            1 => bench.all.update(cx, |all, cx| {
                all.lost = |_| true;
                all.halt(cx);
            }),
            _ => bench
                .openrouter
                .update(cx, |openrouter, cx| openrouter.remove_key(cx)),
        }
        cx.run_until_parked();
        assert!(bench.abandoned(0), "{way}");
        if way < 2 {
            assert_eq!(bench.line(1, 0, cx), big(verse(0)), "{way}");
            assert_eq!(bench.line(1, 3, cx), little(verse(3)), "{way}");
            continue;
        }
        bench.save(KEY, cx);
        bench.show(2, SONG, cx);
        assert_eq!((bench.asked(), bench.told(2, cx)), (2, 2));
    }
}

#[gpui::test]
fn another_model_in_the_middle_starts_its_own(cx: &mut TestAppContext) {
    let bench = paid(cx);
    bench.show(1, SONG, cx);
    bench.part(0, 2, Some(true), cx);
    bench.pick("maker/other", cx);
    bench.show(1, SONG, cx);
    assert_eq!((bench.asked(), bench.told(1, cx)), (2, 2));
    assert!(bench.order(1).known.is_empty());
    bench.part(1, 3, Some(true), cx);
    assert_eq!(bench.told(1, cx), 3);
    bench.tell(0, &[], cx);
    bench.tell(1, &[], cx);
    assert_eq!(bench.told(1, cx), 5);
    for model in ["maker/paid", "maker/other"] {
        bench.pick(model, cx);
        bench.show(1, SONG, cx);
        assert_eq!((bench.asked(), bench.told(1, cx)), (2, 5));
    }
}

#[gpui::test]
fn asking_again_that_breaks_loses_no_line(cx: &mut TestAppContext) {
    let mut bench = Bench::new(cx);
    bench.show(1, SONG, cx);
    bench.answer_as(0, "first", cx);
    bench.all.update(cx, |all, cx| all.repeat(cx));
    bench.settle(cx);
    bench.part(1, 1, None, cx);
    assert_eq!(bench.line(1, 0, cx), big(verse(0)));
    assert_eq!(bench.line(1, 1, cx).as_deref(), Some("first"));
    bench.broken(1, 1, TranslatorTrouble::Slow, cx);
    assert_eq!(bench.told(1, cx), 5);
    bench.reopen(cx);
    bench.show(2, SONG, cx);
    assert_eq!(bench.line(2, 0, cx), big(verse(0)));
    assert_eq!(bench.line(2, 4, cx).as_deref(), Some("first"));
    assert_eq!((bench.asked(), bench.small()), (2, 0));
}

#[gpui::test]
fn a_part_reaches_better_lyrics_of_the_same_song(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    bench.show(1, SONG, cx);
    bench.part(0, 2, None, cx);
    let longer = format!("{SONG}\nAnd nobody will ever know the reason");
    bench.see(1, 2, &longer, cx);
    assert_eq!(bench.told(2, cx), 2);
    bench.wait(BEAT, cx);
    bench.part(0, 4, None, cx);
    assert_eq!((bench.told(2, cx), bench.asked()), (4, 1));
    bench.tell(0, &[], cx);
    assert_eq!(bench.told(2, cx), 5);
}
