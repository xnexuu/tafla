use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{Context, Entity, EventEmitter, Task};
use music::{MediaKind, SideId, SideListing, Track};

use crate::playback::SideLikesRead;
use crate::side_songs::{self, Manner};
use crate::snapshot::{KeptList, KeptLists, Snapshots};
use crate::{Io, Network, Session, SideSeat, SideTrouble};
pub use likes::{Age, LIKES_ROUND, ages, whole_liked};
pub(crate) use likes::{HeartStage, with_side_likes};
use likes::{Hearts, Merged};

mod likes;

const FRESH: Duration = Duration::from_secs(10 * 60);
const MISSED: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidePart {
    Likes,
    Lists,
}

const PARTS: [SidePart; 2] = [SidePart::Likes, SidePart::Lists];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShelfPick {
    #[default]
    All,
    Main,
    Local,
    Side(&'static str),
}

pub struct SideShelf {
    pub seat: SideSeat,
    reign: u64,
    owner: Option<String>,
    lists: Option<Vec<SideListing>>,
    lists_at: Option<Instant>,
    listing: Option<Task<()>>,
    hearts: Hearts,
    troubles: [Option<(SideTrouble, Instant)>; 2],
    restoring: Option<Task<()>>,
}

impl SideShelf {
    pub fn is_reading(&self, part: SidePart) -> bool {
        match part {
            SidePart::Likes => self.hearts.reading.is_some(),
            SidePart::Lists => self.listing.is_some(),
        }
    }

    pub fn trouble(&self, part: SidePart) -> Option<SideTrouble> {
        self.troubles[part as usize].map(|(trouble, _)| trouble)
    }

    pub fn count(&self) -> Option<usize> {
        self.lists.as_ref().map(Vec::len)
    }

    fn fail(&mut self, part: SidePart, trouble: SideTrouble, now: Instant) {
        self.troubles[part as usize] = Some((trouble, now));
    }

    fn due(&self, part: SidePart, now: Instant) -> bool {
        let due = match part {
            SidePart::Likes => self.hearts.due(now),
            SidePart::Lists => self.lists_at.is_none_or(|at| now >= at + FRESH),
        };
        due && self.restoring.is_none() && self.trouble(part).is_none() && !self.is_reading(part)
    }
}

pub struct SideShelves {
    session: Entity<Session>,
    snapshots: Snapshots,
    io: Io,
    reigns: HashMap<&'static str, u64>,
    shelves: Vec<SideShelf>,
    rows: Vec<SideListing>,
    liked: Vec<Track>,
    liked_ages: Vec<Age>,
    revision: usize,
    merged: RefCell<Option<Merged>>,
    picks: [ShelfPick; 2],
    shown: Option<SidePart>,
    held: bool,
    waiting: bool,
    settling: bool,
}

impl EventEmitter<SideLikesRead> for SideShelves {}

impl SideShelves {
    pub fn new(
        session: Entity<Session>,
        cache: storage::Cache,
        io: Io,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&session, |this, _, cx| this.follow(cx)).detach();
        let mut shelves = Self {
            session,
            snapshots: Snapshots::new(cache),
            io,
            reigns: HashMap::new(),
            shelves: Vec::new(),
            rows: Vec::new(),
            liked: Vec::new(),
            liked_ages: Vec::new(),
            revision: 0,
            merged: RefCell::default(),
            picks: Default::default(),
            shown: None,
            held: false,
            waiting: false,
            settling: false,
        };
        shelves.follow(cx);
        shelves
    }

    pub fn look(&mut self, part: SidePart, cx: &mut Context<Self>) {
        if self.shown != Some(part) {
            self.leave();
        }
        self.shown = Some(part);
        let now = cx.background_executor().now();
        for shelf in &mut self.shelves {
            let told = &mut shelf.troubles[part as usize];
            if told.is_some_and(|(_, at)| now >= at + MISSED) {
                *told = None;
            }
        }
        self.go_on(cx);
    }

    pub fn leave(&mut self) {
        self.shown = None;
        self.held = false;
        for shelf in &mut self.shelves {
            shelf.hearts.reading = None;
        }
    }

    pub fn refresh(&mut self, part: SidePart, cx: &mut Context<Self>) {
        for shelf in &mut self.shelves {
            shelf.troubles[part as usize] = None;
            match part {
                SidePart::Likes => {
                    shelf.hearts.reading = None;
                    shelf.hearts.age_out();
                }
                SidePart::Lists => shelf.lists_at = None,
            }
            let slot = shelf.seat.slot;
            self.session
                .update(cx, |session, cx| session.excuse_side(slot, cx));
        }
        self.go_on(cx);
        cx.notify();
    }

    pub fn retry(&mut self, part: SidePart, slot: &str, cx: &mut Context<Self>) {
        let mut shelves = self.shelves.iter_mut();
        let Some(shelf) = shelves.find(|shelf| shelf.seat.slot == slot) else {
            return;
        };
        let Some((trouble, _)) = shelf.troubles[part as usize].take() else {
            return;
        };
        let slot = shelf.seat.slot;
        self.session
            .update(cx, |session, cx| session.excuse_side(slot, cx));
        let manner = match trouble {
            SideTrouble::Checked => Manner::Checked,
            _ => Manner::Pressed,
        };
        self.read(part, slot, manner, cx);
        cx.notify();
    }

    pub fn choose(&mut self, part: SidePart, pick: ShelfPick, cx: &mut Context<Self>) {
        if self.pick(part) != pick {
            self.picks[part as usize] = pick;
            cx.notify();
        }
    }

    pub fn pick(&self, part: SidePart) -> ShelfPick {
        self.picks[part as usize]
    }

    pub fn shelves(&self) -> &[SideShelf] {
        &self.shelves
    }

    pub fn shelf(&self, slot: &str) -> Option<&SideShelf> {
        self.shelves.iter().find(|shelf| shelf.seat.slot == slot)
    }

    pub fn rows(&self) -> &[SideListing] {
        &self.rows
    }

    fn follow(&mut self, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        let mut forgotten = HashSet::new();
        for slot in session.side_slots() {
            let reign = session.side_reign(slot);
            if self.reigns.insert(slot, reign).unwrap_or_default() != reign {
                forgotten.insert(slot);
            }
        }
        for shelf in &self.shelves {
            let slot = shelf.seat.slot;
            let owner = session.side(slot).map(|live| &live.profile.id);
            if owner.zip(shelf.owner.as_ref()).is_some_and(|(a, b)| a != b) {
                forgotten.insert(slot);
            }
        }
        let seats: Vec<(SideSeat, u64)> = session
            .search_sides()
            .into_iter()
            .map(|seat| (seat, session.side_reign(seat.slot)))
            .collect();
        for slot in forgotten.iter().copied() {
            let snapshots = self.snapshots.clone();
            drop(self.io.spawn_blocking(move || snapshots.forget_shelf(slot)));
        }
        let before = self.shelves.len();
        self.shelves.retain(|shelf| {
            let seated = seats.iter().any(|(seat, _)| *seat == shelf.seat);
            seated && !forgotten.contains(shelf.seat.slot)
        });
        let mut changed = self.shelves.len() != before;
        for (seat, reign) in &seats {
            if self.shelf(seat.slot).is_some() {
                continue;
            }
            let known = !forgotten.contains(seat.slot);
            let restoring = known.then(|| self.recall(seat.slot, cx));
            changed = true;
            self.shelves.push(SideShelf {
                seat: *seat,
                reign: *reign,
                owner: None,
                lists: None,
                lists_at: None,
                listing: None,
                hearts: Hearts::default(),
                troubles: [None; 2],
                restoring,
            });
        }
        if changed {
            let place = |shelf: &SideShelf| seats.iter().position(|(seat, _)| *seat == shelf.seat);
            self.shelves.sort_by_key(place);
            self.settle(cx);
        }
        self.go_on(cx);
    }

    pub fn hold(&mut self, held: bool, cx: &mut Context<Self>) {
        self.held = held;
        if !held && self.waiting {
            self.settle(cx);
        }
    }

    fn settle(&mut self, cx: &mut Context<Self>) {
        self.waiting = false;
        let lists = self.shelves.iter().flat_map(|shelf| &shelf.lists);
        self.rows = lists.flatten().cloned().collect();
        self.settle_likes();
        for part in PARTS {
            if let ShelfPick::Side(slot) = self.pick(part)
                && self.shelf(slot).is_none()
            {
                self.picks[part as usize] = ShelfPick::All;
            }
        }
        if self.shelves.is_empty() {
            self.picks = Default::default();
        }
        cx.notify();
    }

    fn go_on(&mut self, cx: &mut Context<Self>) {
        let Some(part) = self.shown.filter(|_| !Network::lost(cx)) else {
            return;
        };
        let now = cx.background_executor().now();
        let due = self.shelves.iter().filter(|shelf| shelf.due(part, now));
        let due: Vec<&'static str> = due.map(|shelf| shelf.seat.slot).collect();
        for slot in due {
            self.read(part, slot, Manner::Quiet, cx);
        }
    }

    fn read(&mut self, part: SidePart, slot: &'static str, manner: Manner, cx: &mut Context<Self>) {
        match part {
            SidePart::Likes => self.read_likes(slot, manner, cx),
            SidePart::Lists => self.read_lists(slot, manner, cx),
        }
    }

    fn read_lists(&mut self, slot: &'static str, manner: Manner, cx: &mut Context<Self>) {
        let session = self.session.clone();
        let Some(shelf) = self.shelves.iter_mut().find(|it| it.seat.slot == slot) else {
            return;
        };
        let reign = shelf.reign;
        shelf.listing = Some(cx.spawn(async move |this, cx| {
            let read = side_songs::lists(&session, slot, manner, reign, cx).await;
            this.update(cx, |this, cx| this.land_lists(slot, reign, read, cx))
                .ok();
        }));
        cx.notify();
    }

    fn land_lists(
        &mut self,
        slot: &'static str,
        reign: u64,
        read: Result<Vec<SideListing>, SideTrouble>,
        cx: &mut Context<Self>,
    ) {
        let now = cx.background_executor().now();
        let session = self.session.read(cx);
        let ours = session.side_eligible(slot) && session.side_reign(slot) == reign;
        let owner = session.side(slot).map(|live| live.profile.id.clone());
        let mut shelves = self.shelves.iter_mut();
        let Some(shelf) = shelves.find(|shelf| shelf.seat.slot == slot && shelf.reign == reign)
        else {
            return;
        };
        shelf.listing = None;
        if !ours {
            return;
        }
        match read {
            Ok(mut lists) => {
                let mut seen = HashSet::new();
                lists.retain(|list| *list.at.slot == *slot && seen.insert(list.at.id.clone()));
                shelf.lists_at = Some(now);
                shelf.owner.clone_from(&owner);
                if let Some(owner) = owner {
                    let kept = KeptLists {
                        owner,
                        lists: lists.iter().map(KeptList::from).collect(),
                    };
                    let snapshots = self.snapshots.clone();
                    let write = move || snapshots.keep_lists(slot, &kept);
                    drop(self.io.spawn_blocking(write));
                }
                shelf.lists = Some(lists);
            }
            Err(trouble) => shelf.fail(SidePart::Lists, trouble, now),
        }
        self.settle(cx);
    }

    fn recall(&self, slot: &'static str, cx: &mut Context<Self>) -> Task<()> {
        let snapshots = self.snapshots.clone();
        let read = self
            .io
            .spawn_blocking(move || (snapshots.lists(slot), snapshots.hearts(slot)));
        cx.spawn(async move |this, cx| {
            let (lists, hearts) = read.await.unwrap_or_default();
            this.update(cx, |this, cx| {
                let live = this.session.read(cx).side(slot);
                let owner = live.map(|live| live.profile.id.clone());
                let ours = |kept: &str| owner.as_ref().is_none_or(|owner| owner == kept);
                let mut shelves = this.shelves.iter_mut();
                let Some(shelf) = shelves.find(|shelf| shelf.seat.slot == slot) else {
                    return;
                };
                shelf.restoring = None;
                if let Some(kept) = lists.filter(|kept| ours(&kept.owner)) {
                    let slot: Arc<str> = slot.into();
                    let lists = kept.lists.into_iter().map(|list| list.placed(&slot));
                    shelf.lists = Some(lists.collect());
                    shelf.owner = Some(kept.owner);
                }
                let known = shelf.owner.clone();
                let same = |kept: &str| known.as_ref().is_none_or(|owner| owner == kept);
                if let Some(kept) = hearts.filter(|kept| ours(&kept.owner) && same(&kept.owner)) {
                    shelf.owner = Some(kept.owner.clone());
                    shelf.hearts.restore(kept, slot);
                }
                this.settle(cx);
                this.follow(cx);
            })
            .ok();
        })
    }
}

impl From<&SideListing> for KeptList {
    fn from(listing: &SideListing) -> Self {
        Self {
            id: listing.at.id.clone(),
            name: listing.name.clone(),
            by: listing.owner.clone(),
            cover: listing.cover.clone(),
            count: listing.count,
            owned: listing.owned,
        }
    }
}

impl KeptList {
    fn placed(self, slot: &Arc<str>) -> SideListing {
        SideListing {
            at: SideId {
                slot: slot.clone(),
                id: self.id,
            },
            kind: MediaKind::Playlist,
            name: self.name,
            owner: self.by,
            cover: self.cover,
            count: self.count,
            year: 0,
            release: None,
            owned: self.owned,
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::atomic::Ordering;

    use gpui::{App, AppContext as _, TestAppContext};
    use logic::transfer::shop::Fault;
    use music::challenge;
    use storage::Cache;

    use super::*;
    use crate::side_pages::tests::{Bench, ONE, TWO, offers};

    const STEP: Duration = Duration::from_millis(100);

    pub(crate) struct Hall<'a> {
        pub(crate) bench: Bench<'a>,
        root: tempfile::TempDir,
        pub(crate) shelves: Entity<SideShelves>,
    }

    impl<'a> Hall<'a> {
        pub(crate) fn new(cx: &'a mut TestAppContext) -> Self {
            let mut bench = Bench::new(cx);
            for (slot, owner) in [(ONE, "ada"), (TWO, "bob")] {
                Self::owned(&mut bench, slot, owner);
            }
            let root = tempfile::tempdir().unwrap();
            let shelves = Self::shelves(&mut bench, &root);
            let mut hall = Self {
                bench,
                root,
                shelves,
            };
            hall.settle();
            hall
        }

        pub(crate) fn owned(bench: &mut Bench<'a>, slot: &'static str, owner: &str) {
            let (stand, shop) = match slot == ONE {
                true => (bench.one.clone(), bench.shops[1].clone()),
                false => (bench.two.clone(), bench.shops[2].clone()),
            };
            bench.session(|session, cx| {
                session.hand_side_over(slot, owner, shop, offers(&stand), cx);
            });
        }

        fn shelves(bench: &mut Bench<'a>, root: &tempfile::TempDir) -> Entity<SideShelves> {
            let (session, _) = bench.deck.owners();
            let cache = Cache::at(root.path().join("cache.sqlite"));
            let shelves = bench.deck.cx.new(|cx| {
                let io = Io::global(cx);
                SideShelves::new(session, cache, io, cx)
            });
            bench.deck.cx.run_until_parked();
            shelves
        }

        pub(crate) fn restart(&mut self) {
            self.wait(30);
            self.shelves = Self::shelves(&mut self.bench, &self.root);
            self.settle();
        }

        pub(crate) fn act(
            &mut self,
            act: impl FnOnce(&mut SideShelves, &mut Context<SideShelves>),
        ) {
            self.shelves.update(self.bench.deck.cx, act);
        }

        pub(crate) fn read<T>(&mut self, read: impl FnOnce(&SideShelves, &App) -> T) -> T {
            self.bench.deck.cx.read_entity(&self.shelves, read)
        }

        pub(crate) fn wait(&mut self, steps: usize) {
            for _ in 0..steps {
                self.bench.deck.wait(STEP);
                std::thread::sleep(Duration::from_millis(4));
            }
        }

        fn look(&mut self) {
            self.act(|shelves, cx| shelves.look(SidePart::Lists, cx));
            self.settle();
        }

        pub(crate) fn until(&mut self, met: impl Fn(&SideShelves) -> bool) {
            let end = Instant::now() + Duration::from_secs(60);
            while !self.read(|shelves, _| met(shelves)) {
                assert!(Instant::now() < end, "the shelves never got there");
                self.wait(1);
            }
        }

        pub(crate) fn settle(&mut self) {
            self.wait(1);
            self.until(|shelves| {
                let mut shelves = shelves.shelves.iter();
                shelves.all(|it| {
                    it.restoring.is_none() && !PARTS.iter().any(|part| it.is_reading(*part))
                })
            });
        }

        fn rows(&mut self) -> Vec<String> {
            self.read(|shelves, _| shelves.rows().iter().map(|it| it.at.to_string()).collect())
        }

        pub(crate) fn made(&self) -> [usize; 2] {
            [self.bench.one.made().len(), self.bench.two.made().len()]
        }

        pub(crate) fn quiet_main(&self) {
            assert_eq!(self.bench.main.made(), Vec::<String>::new());
            assert!(self.bench.shops.iter().all(|shop| shop.count("") == 0));
        }
    }

    const ALL: [&str; 2] = ["side:one:7", "side:two:7"];

    #[gpui::test]
    fn lists_are_read_once_someone_looks_and_each_from_its_own_account(cx: &mut TestAppContext) {
        let mut hall = Hall::new(cx);
        hall.wait(20);
        assert_eq!(hall.made(), [0, 0]);
        assert_eq!(hall.rows(), Vec::<String>::new());

        hall.look();
        assert_eq!(hall.rows(), ALL);
        assert_eq!(hall.bench.one.made(), ["lists "]);
        assert_eq!(hall.bench.two.made(), ["lists "]);
        let names = hall.read(|shelves, _| {
            let lists = shelves.rows().iter();
            lists.map(|list| list.name.clone()).collect::<Vec<_>>()
        });
        assert_eq!(names, ["one list", "two list"]);

        hall.act(|shelves, _| shelves.leave());
        hall.look();
        assert_eq!(hall.made(), [1, 1]);
        hall.act(|shelves, _| shelves.leave());
        hall.bench.deck.wait(FRESH);
        hall.wait(5);
        assert_eq!(hall.made(), [1, 1]);
        hall.look();
        assert_eq!(hall.made(), [2, 2]);
        hall.act(|shelves, cx| shelves.refresh(SidePart::Lists, cx));
        hall.settle();
        assert_eq!(hall.made(), [3, 3]);
        for stand in [&hall.bench.one, &hall.bench.two] {
            assert_eq!(stand.busiest.load(Ordering::SeqCst), 1);
        }
        hall.quiet_main();
    }

    #[gpui::test]
    fn lists_kept_on_disk_show_at_once_and_only_to_their_own_account(cx: &mut TestAppContext) {
        let mut hall = Hall::new(cx);
        hall.look();
        hall.restart();
        assert_eq!(hall.rows(), ALL);
        assert_eq!(hall.made(), [1, 1]);

        Hall::owned(&mut hall.bench, ONE, "eve");
        hall.wait(5);
        assert_eq!(hall.rows(), ["side:two:7"]);
        hall.restart();
        assert_eq!(hall.rows(), ["side:two:7"]);

        hall.bench.session(|session, _| session.paces.forget(TWO));
        hall.wait(5);
        assert_eq!(hall.rows(), Vec::<String>::new());
        hall.restart();
        assert_eq!(hall.rows(), Vec::<String>::new());
        hall.quiet_main();
    }

    #[gpui::test]
    fn an_answer_to_the_account_before_is_never_listed(cx: &mut TestAppContext) {
        let mut hall = Hall::new(cx);
        hall.bench.one.shut();
        hall.act(|shelves, cx| shelves.look(SidePart::Lists, cx));
        hall.until(|shelves| shelves.rows().len() == 1);
        hall.act(|shelves, _| shelves.leave());
        hall.bench.session(|session, _| session.paces.forget(ONE));
        hall.bench.one.open();
        hall.wait(20);
        assert_eq!(hall.rows(), ["side:two:7"]);
        hall.look();
        assert_eq!(hall.rows(), ALL);
        hall.quiet_main();
    }

    #[gpui::test]
    fn a_service_that_is_gone_leaves_the_library(cx: &mut TestAppContext) {
        let mut hall = Hall::new(cx);
        hall.look();
        hall.act(|shelves, cx| shelves.choose(SidePart::Lists, ShelfPick::Side(ONE), cx));
        hall.bench.allow(false);
        hall.wait(5);
        assert_eq!(hall.rows(), Vec::<String>::new());
        assert_eq!(
            hall.read(|shelves, _| shelves.pick(SidePart::Lists)),
            ShelfPick::All
        );
        hall.look();
        hall.act(|shelves, cx| shelves.refresh(SidePart::Lists, cx));
        hall.wait(20);
        assert_eq!(hall.made(), [1, 1]);

        hall.act(|shelves, _| shelves.leave());
        hall.bench.allow(true);
        hall.wait(5);
        assert_eq!(hall.rows(), ALL);
        assert_eq!(hall.made(), [1, 1]);
        hall.bench.session(|session, cx| session.lose_side(ONE, cx));
        hall.wait(5);
        assert_eq!(hall.rows(), ["side:two:7"]);
        hall.quiet_main();
    }

    #[gpui::test]
    fn a_service_in_trouble_keeps_its_rows_and_is_not_asked_over_and_over(cx: &mut TestAppContext) {
        let _window = crate::challenge::window();
        let mut hall = Hall::new(cx);
        hall.look();
        hall.bench.one.fails([Some(Fault::Challenged), None]);
        hall.act(|shelves, cx| shelves.refresh(SidePart::Lists, cx));
        hall.settle();
        assert_eq!(hall.rows(), ALL);
        let trouble =
            |hall: &mut Hall| hall.read(|it, _| it.shelf(ONE).unwrap().trouble(SidePart::Lists));
        assert_eq!(trouble(&mut hall), Some(SideTrouble::Checked));
        assert!(challenge::wanted().is_none());
        for _ in 0..3 {
            hall.act(|shelves, _| shelves.leave());
            hall.look();
        }
        assert_eq!(hall.made(), [2, 2]);
        hall.act(|shelves, cx| shelves.retry(SidePart::Lists, ONE, cx));
        hall.settle();
        assert_eq!(trouble(&mut hall), None);
        assert_eq!(hall.made(), [3, 2]);
        hall.quiet_main();
    }
}
