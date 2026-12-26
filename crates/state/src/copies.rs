use std::collections::{HashMap, HashSet};
use std::time::Duration;

use gpui::{App, Context, Entity, Task, WeakEntity};
use i18n::FluentArgs;
use logic::matching;
use music::{SongRef, Track, TrackId};
use ui::clock;

use crate::{
    Outcome, Playback, QueuePlacement, Session, SessionEvent, Shelf, SideSeat, SideTrouble, Sonora,
    Target, Toast, Toasts, side_songs,
};

const NEAR: Duration = Duration::from_secs(3);
const OFFERED: Duration = Duration::from_secs(20);

pub struct Copies {
    session: Entity<Session>,
    playback: WeakEntity<Playback>,
    found: HashMap<TrackId, Vec<Track>>,
    refused: HashSet<TrackId>,
    looks: HashMap<TrackId, Look>,
}

struct Look {
    song: Track,
    toast: usize,
    asked: Vec<Asked>,
    offered: bool,
}

struct Asked {
    seat: SideSeat,
    answer: Option<Result<bool, SideTrouble>>,
    _task: Task<()>,
}

impl Copies {
    pub fn new(
        session: Entity<Session>,
        playback: &Entity<Playback>,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.subscribe(&session, |this, _, event, cx| match event {
            SessionEvent::SignedIn | SessionEvent::SignedOut => {
                this.found.clear();
                this.refused.clear();
                this.give_up(cx);
            }
            SessionEvent::Reconnected | SessionEvent::WentOffline | SessionEvent::LocalChanged => {}
        })
        .detach();
        cx.observe(&session, |this, session, cx| {
            if !this.looks.is_empty() && session.read(cx).search_sides().is_empty() {
                this.give_up(cx);
            }
        })
        .detach();
        Self {
            session,
            playback: playback.downgrade(),
            found: HashMap::new(),
            refused: HashSet::new(),
            looks: HashMap::new(),
        }
    }

    pub fn offered(&self, track: &Track, cx: &App) -> bool {
        !track.is_side() && self.stuck(track, cx)
    }

    pub fn helps(&self, track: &Track, cx: &App) -> bool {
        self.offered(track, cx) || self.held(track, cx).is_some()
    }

    pub fn held(&self, track: &Track, cx: &App) -> Option<Track> {
        if !self.stuck(track, cx) {
            return None;
        }
        let sonora = cx.try_global::<Sonora>()?;
        let sides = sonora.side_shelves.read(cx).liked().iter();
        let main = sonora.library.read(cx).state(Shelf::Streaming).tracks();
        let mut known = main.iter().chain(sides);
        known
            .find(|known| self.stands_in(track, known, cx))
            .cloned()
    }

    fn stands_in(&self, track: &Track, copy: &Track, cx: &App) -> bool {
        let coded = track.meta.isrc.is_some() && track.meta.isrc == copy.meta.isrc;
        copy.playable
            && copy.id != track.id
            && (coded || track.duration.abs_diff(copy.duration) <= NEAR)
            && !self.stuck(copy, cx)
            && self.seated(copy, cx)
            && matching::same(track, copy).is_some()
    }

    fn seated(&self, copy: &Track, cx: &App) -> bool {
        let session = self.session.read(cx);
        match copy.id.as_ref() {
            Some(TrackId::Side(side)) => {
                let seats = session.search_sides();
                seats.iter().any(|seat| *seat.slot == *side.slot)
            }
            Some(TrackId::Provider(_)) => session.client().is_some(),
            _ => false,
        }
    }

    pub fn of(&self, track: &Track, cx: &App) -> Vec<&Track> {
        let Some(found) = track.id.as_ref().and_then(|id| self.found.get(id)) else {
            return Vec::new();
        };
        found.iter().filter(|copy| self.seated(copy, cx)).collect()
    }

    pub fn offer(this: &Entity<Self>, toast: Toast, track: &Track, cx: &App) -> Toast {
        if !this.read(cx).helps(track, cx) {
            return toast;
        }
        let (copies, track) = (this.downgrade(), track.clone());
        toast.lingering(OFFERED).action("copy-look", move |cx| {
            copies.update(cx, |copies, cx| copies.look(&track, cx)).ok();
        })
    }

    pub(crate) fn refused(&mut self, track: &Track) {
        if let Some(id) = track.id.as_ref().filter(|id| id.of_main()) {
            self.refused.insert(id.clone());
        }
    }

    pub fn look(&mut self, track: &Track, cx: &mut Context<Self>) {
        let Some(id) = track.id.clone().filter(|_| self.stuck(track, cx)) else {
            return;
        };
        if let Some(look) = self.looks.get_mut(&id) {
            if !look.offered && !shown(look.toast, cx) {
                look.toast = Toasts::post(looking(track), cx);
            }
            return;
        }
        if let Some(copy) = self.of(track, cx).first().copied().cloned() {
            Toasts::post(self.telling(&copy, cx), cx);
            return;
        }
        if let Some(copy) = self.held(track, cx) {
            Toasts::post(self.telling(&copy, cx), cx);
            self.found.entry(id).or_default().push(copy);
            cx.notify();
            return;
        }
        if track.is_side() {
            return;
        }
        let seats = self.session.read(cx).search_sides();
        self.ask(id, track, seats, false, cx);
    }

    fn ask(
        &mut self,
        id: TrackId,
        track: &Track,
        seats: Vec<SideSeat>,
        loud: bool,
        cx: &mut Context<Self>,
    ) {
        let query = SongRef::of(track).and_then(|song| matching::queries(&song).into_iter().next());
        let Some(query) = query else {
            return;
        };
        let asked = seats
            .into_iter()
            .map(|seat| {
                let (session, id, query) = (self.session.clone(), id.clone(), query.clone());
                let task = cx.spawn(async move |this, cx| {
                    let found =
                        side_songs::search(&session, seat.slot, &query, loud, |_| {}, cx).await;
                    this.update(cx, |this, cx| {
                        this.answered(&id, seat.slot, found.as_deref().map_err(|it| *it), cx)
                    })
                    .ok();
                });
                Asked {
                    seat,
                    answer: None,
                    _task: task,
                }
            })
            .collect();
        let look = Look {
            song: track.clone(),
            toast: Toasts::post(looking(track), cx),
            asked,
            offered: false,
        };
        self.looks.insert(id, look);
        cx.notify();
    }

    fn answered(
        &mut self,
        id: &TrackId,
        slot: &str,
        found: Result<&[Track], SideTrouble>,
        cx: &mut Context<Self>,
    ) {
        let Some(look) = self.looks.get_mut(id) else {
            return;
        };
        let same = |track: &&Track| matching::same(&look.song, track).is_some();
        let copy = found.map(|tracks| tracks.iter().find(same).cloned());
        let answer = copy.as_ref().map(Option::is_some).map_err(|it| *it);
        if let Some(asked) = look.asked.iter_mut().find(|asked| asked.seat.slot == slot) {
            asked.answer = Some(answer);
        }
        let waiting = look.asked.iter().any(|asked| asked.answer.is_none());
        if let Ok(Some(copy)) = copy {
            let first = !std::mem::replace(&mut look.offered, true);
            let toast = look.toast;
            self.found.entry(id.clone()).or_default().push(copy.clone());
            if first {
                Toasts::settle(toast, self.telling(&copy, cx), cx);
            }
        }
        if !waiting
            && let Some(look) = self.looks.remove(id)
            && !look.offered
        {
            Toasts::settle(look.toast, empty_handed(id, &look, cx), cx);
        }
        cx.notify();
    }

    fn stuck(&self, track: &Track, cx: &App) -> bool {
        let session = self.session.read(cx);
        let grey = match track.id.as_ref() {
            Some(TrackId::Side(side)) => !track.playable || session.side_refused(&side.slot),
            Some(id) => id.of_main() && (!track.playable || self.refused.contains(id)),
            None => false,
        };
        grey && !session.search_sides().is_empty() && SongRef::of(track).is_some()
    }

    fn give_up(&mut self, cx: &mut Context<Self>) {
        for (_, look) in self.looks.drain() {
            if !look.offered {
                Toasts::close(look.toast, cx);
            }
        }
        cx.notify();
    }

    fn telling(&self, copy: &Track, cx: &App) -> Toast {
        let session = self.session.read(cx);
        let service = match copy.id.as_ref().and_then(TrackId::side) {
            Some(side) => session.service_at(&side.slot),
            None => session.provider_name(),
        };
        let act = |act: fn(&mut Playback, Track, &mut Context<Playback>)| {
            let (playback, copy) = (self.playback.clone(), copy.clone());
            move |cx: &mut App| {
                playback
                    .update(cx, |playback, cx| act(playback, copy.clone(), cx))
                    .ok();
            }
        };
        Toast::new(Outcome::Done, "copy-found")
            .name(service.unwrap_or_default())
            .detail(described(copy))
            .lingering(OFFERED)
            .action("common-play", act(Playback::play_here))
            .cancel(
                "copy-queue",
                act(|playback, copy, cx| {
                    playback.enqueue_tracks(vec![copy], None, QueuePlacement::End, cx)
                }),
            )
    }
}

pub fn described(copy: &Track) -> String {
    let length = clock(copy.duration);
    let parts = [copy.name.as_str(), &copy.artists, &length];
    let told: Vec<&str> = parts.into_iter().filter(|part| !part.is_empty()).collect();
    told.join(" · ")
}

fn looking(track: &Track) -> Toast {
    Toast::new(Outcome::Loading, "copy-looking").name(track.name.clone())
}

fn shown(toast: usize, cx: &mut App) -> bool {
    let toasts = Toasts::entity(cx);
    toasts
        .read(cx)
        .shown()
        .iter()
        .any(|shown| shown.id == toast)
}

fn empty_handed(id: &TrackId, look: &Look, cx: &mut Context<Copies>) -> Toast {
    let troubles: Vec<(SideSeat, SideTrouble)> = look
        .asked
        .iter()
        .filter_map(|asked| Some((asked.seat, asked.answer?.err()?)))
        .collect();
    let toast = match troubles.len() == look.asked.len() {
        true => Toast::new(Outcome::Failed, "copy-unanswered"),
        false => Toast::new(Outcome::Info, "copy-none"),
    }
    .name(look.song.name.clone());
    if troubles.is_empty() {
        return toast.note("copy-none-note");
    }
    let told: Vec<String> = troubles
        .iter()
        .map(|(seat, trouble)| {
            let mut args = FluentArgs::new();
            args.set("name", seat.name);
            i18n::lookup(trouble.key(), Some(&args)).to_string()
        })
        .collect();
    let toast = toast.detail(told.join(". "));
    if troubles
        .iter()
        .any(|(_, trouble)| *trouble == SideTrouble::Lapsed)
    {
        return toast.open("toast-sign-in", Target::ProviderSettings);
    }
    let checked: Vec<SideSeat> = troubles
        .into_iter()
        .filter_map(|(seat, trouble)| (trouble == SideTrouble::Checked).then_some(seat))
        .take(1)
        .collect();
    if checked.is_empty() {
        return toast;
    }
    let (copies, id, song) = (cx.weak_entity(), id.clone(), look.song.clone());
    toast
        .lingering(OFFERED)
        .action("side-like-check", move |cx| {
            copies
                .update(cx, |copies, cx| {
                    if copies.offered(&song, cx) && !copies.looks.contains_key(&id) {
                        copies.ask(id.clone(), &song, checked.clone(), true, cx);
                    }
                })
                .ok();
        })
}

#[cfg(test)]
mod tests {
    use gpui::{AppContext as _, TestAppContext};
    use logic::transfer::shop::{Fault, track};
    use music::{PlaybackEvent, Unplayable};

    use super::*;
    use crate::playback::sides::tests::{Rig, SLOT, song};
    use crate::search::beside::tests::{Bench, ONE, TWO, stocked};
    use crate::side_songs::SEARCHING;
    use crate::{Queue, SideStatus};

    struct Counter<'a> {
        bench: Bench<'a>,
        copies: Entity<Copies>,
    }

    fn dawn(id: &str) -> Track {
        track(id, "Dawn", "Ann", 180)
    }

    fn greyed() -> Track {
        Track {
            playable: false,
            ..dawn("dawn")
        }
    }

    impl<'a> Counter<'a> {
        fn new(one: &[(usize, Track)], two: &[(usize, Track)], cx: &'a mut TestAppContext) -> Self {
            let shops = [stocked("m", &[]), stocked("o", one), stocked("t", two)];
            let mut bench = Bench::with(shops, cx);
            let (session, _) = bench.deck.owners();
            let playback = bench.deck.playback.clone();
            let copies = bench.deck.cx.new(|cx| Copies::new(session, &playback, cx));
            let offered = copies.clone();
            bench.deck.act(|playback, _| playback.offer_copies(offered));
            Self { bench, copies }
        }

        fn offers(&mut self, track: &Track) -> bool {
            let copies = self.copies.clone();
            self.bench
                .deck
                .cx
                .update(|cx| copies.read(cx).offered(track, cx))
        }

        fn known(&mut self, track: &Track) -> Vec<String> {
            let copies = self.copies.clone();
            self.bench.deck.cx.update(|cx| {
                let found = copies.read(cx).of(track, cx).into_iter();
                found
                    .filter_map(|copy| copy.id.as_ref().map(ToString::to_string))
                    .collect()
            })
        }

        fn look(&mut self, track: &Track) {
            self.copies
                .update(self.bench.deck.cx, |copies, cx| copies.look(track, cx));
            for _ in 0..700 {
                self.bench.deck.wait(Duration::from_millis(20));
                let looks = |copies: &Copies, _: &App| copies.looks.is_empty();
                if self.bench.deck.cx.read_entity(&self.copies, looks) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            panic!("the look never ended");
        }

        fn asked(&self) -> [Vec<String>; 3] {
            let bench = &self.bench;
            [&bench.main, &bench.one, &bench.two]
                .map(|shop| shop.shelves.lock().unwrap().calls.clone())
        }

        fn toasts(&mut self) -> Vec<(String, Option<String>)> {
            let toasts = self.bench.deck.cx.update(Toasts::entity);
            self.bench.deck.cx.read_entity(&toasts, |toasts, _| {
                let shown = toasts.shown().iter();
                shown
                    .map(|toast| {
                        let action = toast.action.as_ref().map(|action| action.key.to_string());
                        (toast.key.to_string(), action)
                    })
                    .collect()
            })
        }

        fn clear(&mut self) {
            self.bench.deck.cx.update(Toasts::clear);
        }
    }

    fn said(key: &str, action: Option<&str>) -> Vec<(String, Option<String>)> {
        vec![(key.to_owned(), action.map(str::to_owned))]
    }

    #[gpui::test]
    fn a_greyed_song_is_looked_up_on_a_press_with_one_request_to_each_service(
        cx: &mut TestAppContext,
    ) {
        let mut counter = Counter::new(&[(3, dawn("a"))], &[(0, dawn("b"))], cx);
        assert!(counter.offers(&greyed()));
        assert!(!counter.offers(&dawn("dawn")));
        assert!(!counter.offers(&greyed().into_side(ONE)));
        assert_eq!(counter.asked().concat(), Vec::<String>::new());

        counter.look(&greyed());
        let once = [
            vec![],
            vec!["search Ann Dawn".to_owned()],
            vec!["search Ann Dawn".to_owned()],
        ];
        assert_eq!(counter.asked(), once);
        let mut known = counter.known(&greyed());
        known.sort();
        assert_eq!(known, ["side:one:a", "side:two:b"]);
        assert_eq!(counter.toasts(), said("copy-found", Some("common-play")));

        counter.look(&greyed());
        assert_eq!(counter.asked(), once);

        let (session, _) = counter.bench.deck.owners();
        session.update(counter.bench.deck.cx, |session, cx| {
            session.lose_side(ONE, cx)
        });
        assert_eq!(counter.known(&greyed()), ["side:two:b"]);
    }

    #[gpui::test]
    fn no_other_service_is_told_of_a_greyed_side_song(cx: &mut TestAppContext) {
        let mut counter = Counter::new(&[(0, dawn("a"))], &[(0, dawn("b"))], cx);
        counter.look(&greyed().into_side(ONE));
        assert_eq!(counter.asked().concat(), Vec::<String>::new());
        assert!(counter.toasts().is_empty());
    }

    #[gpui::test]
    fn a_liked_twin_stands_in_for_a_greyed_song_unless_it_is_grey_too(cx: &mut TestAppContext) {
        let mut counter = Counter::new(&[], &[], cx);
        let copies = counter.copies.clone();
        let mut stands = |song: &Track, copy: &Track| {
            let deck = &mut counter.bench.deck;
            deck.cx
                .update(|cx| copies.read(cx).stands_in(song, copy, cx))
        };
        let (grey, side) = (greyed(), dawn("a").into_side(ONE));
        assert!(stands(&grey, &side));
        assert!(stands(&greyed().into_side(ONE), &dawn("dawn")));
        assert!(!stands(&grey, &greyed().into_side(ONE)));
        assert!(!stands(&grey, &dawn("a").into_side("nobody")));
        assert!(!stands(
            &grey,
            &track("a", "Dawn (Live)", "Ann", 180).into_side(ONE)
        ));
        assert!(!stands(&grey, &grey));
        assert_eq!(counter.asked().concat(), Vec::<String>::new());
    }

    #[gpui::test]
    fn nothing_alike_is_offered_when_no_service_has_the_recording(cx: &mut TestAppContext) {
        let live = track("a", "Dawn (Live)", "Ann", 180);
        let cover = track("b", "Dawn", "Someone Else", 180);
        let mut counter = Counter::new(&[(0, live)], &[(0, cover)], cx);
        counter.look(&greyed());
        assert!(counter.known(&greyed()).is_empty());
        assert_eq!(counter.toasts(), said("copy-none", None));
    }

    #[gpui::test]
    fn a_service_that_rests_or_signed_out_is_not_asked(cx: &mut TestAppContext) {
        let mut counter = Counter::new(&[(0, dawn("a"))], &[], cx);
        counter.bench.one.fail("search", [Some(Fault::Busy)]);
        counter.look(&greyed());
        assert_eq!(counter.toasts(), said("copy-none", None));
        counter.look(&greyed());
        assert_eq!(counter.bench.one.count("search"), 1);
        assert_eq!(counter.bench.two.count("search"), 1);

        let (session, _) = counter.bench.deck.owners();
        session.update(counter.bench.deck.cx, |session, cx| {
            session.lose_side(TWO, cx)
        });
        counter.clear();
        counter.look(&greyed());
        assert_eq!(counter.toasts(), said("copy-unanswered", None));
        assert_eq!(counter.bench.one.count("search"), 1);
        assert_eq!(counter.bench.two.count("search"), 1);

        counter.bench.deck.wait(SEARCHING);
        counter.look(&greyed());
        assert_eq!(counter.known(&greyed()), ["side:one:a"]);
    }

    #[gpui::test]
    fn with_the_switch_off_nothing_is_offered_or_asked(cx: &mut TestAppContext) {
        let mut counter = Counter::new(&[(0, dawn("a"))], &[], cx);
        counter.bench.allow(false);
        counter.look(&greyed());
        assert!(!counter.offers(&greyed()));
        assert!(counter.toasts().is_empty());
        counter
            .bench
            .deck
            .act(|playback, cx| playback.tell_unavailable(&greyed(), cx));
        assert_eq!(counter.toasts(), said("toast-track-unavailable", None));
        assert_eq!(counter.asked().concat(), Vec::<String>::new());
    }

    #[gpui::test]
    fn a_song_refused_when_its_turn_comes_can_be_looked_up(cx: &mut TestAppContext) {
        let mut counter = Counter::new(&[(0, dawn("a"))], &[], cx);
        for (cause, offered) in [(Unplayable::TimedOut, false), (Unplayable::Failed, true)] {
            counter.clear();
            counter
                .bench
                .deck
                .act(|playback, cx| playback.start(vec![dawn("dawn"), dawn("next")], 0, None, cx));
            counter
                .bench
                .deck
                .hear(|id| PlaybackEvent::Unavailable { id, cause });
            let actions: Vec<Option<String>> = counter
                .toasts()
                .into_iter()
                .map(|(_, action)| action)
                .collect();
            let look = offered.then(|| "copy-look".to_owned());
            assert_eq!(actions, [look], "{cause:?}");
            assert_eq!(counter.offers(&dawn("dawn")), offered, "{cause:?}");
        }
        assert_eq!(counter.asked().concat(), Vec::<String>::new());
        counter.look(&dawn("dawn"));
        assert_eq!(counter.known(&dawn("dawn")), ["side:one:a"]);
    }

    #[gpui::test]
    fn a_copy_plays_where_the_queue_stands_and_leaves_the_rest_of_it(cx: &mut TestAppContext) {
        let copy = format!("side:{SLOT}:9");
        let mut rig = Rig::new(&["first", "last"], SideStatus::Live, cx);
        rig.deck.plays(0);
        rig.deck
            .act(|playback, cx| playback.play_here(song("9").into_side(SLOT), cx));
        let queue = rig.deck.queue();
        let ids = |queue: &Queue, _: &App| -> Vec<String> {
            let songs = queue.tracks().filter_map(|track| track.id.as_ref());
            songs.map(ToString::to_string).collect()
        };
        assert_eq!(
            rig.deck.cx.read_entity(&queue, ids),
            ["first", &copy, "last"]
        );
        let playback = rig.deck.playback.clone();
        let current = |playback: &Playback, _: &App| playback.track().and_then(|it| it.id.clone());
        assert_eq!(
            rig.deck.cx.read_entity(&playback, current),
            Some(TrackId::from(copy.as_str()))
        );
    }
}
