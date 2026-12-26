use std::collections::{HashMap, HashSet, hash_map::Entry};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{AsyncApp, Context, Task};
use logic::matching;
use music::{Route, Track, TrackId};

use super::{Catalog, Hit, Kind, LIMIT, Leftover, Search, same_hit};
use crate::side_songs;
use crate::{SideSeat, SideTrouble};

const HOLD: Duration = Duration::from_millis(1500);
const MAIN_SONGS: usize = 8;
const SIDE_SONGS: usize = 6;
const SIDE_OTHERS: usize = 3;
const OTHERS: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HitSource {
    Main,
    Local,
    Side(Arc<str>),
}

impl Hit {
    pub fn source(&self) -> HitSource {
        if self.is_local() {
            return HitSource::Local;
        }
        match self {
            Hit::Song(track) => match track.id.as_ref().map(|id| (id.route(), id.side())) {
                Some((Route::Side(_), Some(side))) => HitSource::Side(side.slot.clone()),
                _ => HitSource::Main,
            },
            Hit::Set(set) => HitSource::Side(set.slot.clone()),
            Hit::Listing(listing) => HitSource::Side(listing.at.slot.clone()),
            Hit::Artist(_) | Hit::Album(_) | Hit::Playlist(_) | Hit::Radio(_) | Hit::Station(_) => {
                HitSource::Main
            }
        }
    }

    pub fn same(&self, other: &Hit) -> bool {
        same_hit(self, other)
    }

    fn may_go(&self) -> bool {
        matches!(self, Hit::Playlist(_) | Hit::Radio(_)) || self.is_local()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SideAnswer {
    Waking,
    Asking,
    Found(usize),
    Trouble(SideTrouble),
}

impl SideAnswer {
    pub fn pending(self) -> bool {
        matches!(self, Self::Waking | Self::Asking)
    }
}

pub struct Asked {
    pub seat: SideSeat,
    pub answer: SideAnswer,
    rows: Vec<Hit>,
    _task: Option<Task<()>>,
}

impl Asked {
    fn take_in(&mut self, rows: &[Hit]) {
        self.answer = SideAnswer::Found(rows.len());
        self.rows = rows.to_vec();
    }
}

#[derive(Default)]
pub(super) struct Beside {
    asked: Vec<Asked>,
    pub(super) early: Option<Catalog>,
    holding: bool,
    hold: Option<Task<()>>,
    pub(super) landed: bool,
    lifted: bool,
    pub(super) late: bool,
    judged: HashSet<TrackId>,
    twins: Rc<HashMap<TrackId, TrackId>>,
}

pub struct Caps {
    mixed: bool,
    taken: Vec<(HitSource, Kind, usize)>,
    twins: Rc<HashMap<TrackId, TrackId>>,
    shown: HashSet<TrackId>,
}

impl Caps {
    pub fn admits(&mut self, hit: &Hit) -> bool {
        let song = song_of(hit);
        let host = song.and_then(|(id, _)| self.twins.get(id));
        if host.is_some_and(|host| self.shown.contains(host)) {
            return false;
        }
        let admitted = self.counts(hit);
        if let Some((id, _)) = song.filter(|_| admitted) {
            self.shown.insert(id.clone());
        }
        admitted
    }

    fn counts(&mut self, hit: &Hit) -> bool {
        let kind = hit.kind();
        let source = match hit.source() {
            HitSource::Local => HitSource::Main,
            source => source,
        };
        let most = match (&source, kind) {
            (HitSource::Side(_), Kind::Song) => SIDE_SONGS,
            (HitSource::Side(_), _) => SIDE_OTHERS,
            (_, Kind::Song) => MAIN_SONGS,
            (_, Kind::Artist | Kind::Album | Kind::Playlist) if self.mixed => OTHERS,
            _ => return true,
        };
        let known = self
            .taken
            .iter()
            .position(|(from, of, _)| (from, *of) == (&source, kind));
        let at = known.unwrap_or_else(|| {
            self.taken.push((source, kind, 0));
            self.taken.len() - 1
        });
        let count = &mut self.taken[at].2;
        *count += 1;
        *count <= most
    }
}

impl Search {
    pub fn asked(&self) -> &[Asked] {
        &self.beside.asked
    }

    pub fn side_landed(&self) -> bool {
        self.beside.landed
    }

    pub fn side_pending(&self) -> bool {
        self.beside.asked.iter().any(|side| side.answer.pending())
    }

    pub fn moves(&self) -> usize {
        self.moves
    }

    pub fn caps(&self, mixed: bool) -> Option<Caps> {
        let capped = !self.beside.asked.is_empty() && !self.beside.lifted;
        capped.then(|| Caps {
            mixed,
            taken: Vec::new(),
            twins: self.beside.twins.clone(),
            shown: self
                .best()
                .and_then(song_of)
                .map(|(id, _)| id.clone())
                .into_iter()
                .collect(),
        })
    }

    pub fn copies(&self, track: &Track) -> Vec<&Track> {
        let twins = &self.beside.twins;
        let Some(id) = track.id.as_ref().filter(|_| !twins.is_empty()) else {
            return Vec::new();
        };
        let host = twins.get(id).unwrap_or(id);
        let songs = self.hits.iter().filter_map(song_of);
        songs
            .filter(|(known, _)| *known != id && twins.get(known).unwrap_or(known) == host)
            .map(|(_, track)| track)
            .collect()
    }

    pub fn stand_in(&self, hit: &Hit) -> Option<Hit> {
        let Hit::Song(track) = hit else {
            return None;
        };
        let main = |track: &Track| track.id.as_ref().is_some_and(TrackId::of_main);
        if track.playable && main(track) {
            return None;
        }
        let copies = || self.copies(track).into_iter().filter(|copy| copy.playable);
        let copy = copies()
            .find(|copy| main(copy))
            .or_else(|| copies().next().filter(|_| !track.playable))?;
        Some(Hit::Song(Box::new(copy.clone())))
    }

    pub(super) fn pair_up(&mut self) {
        let mut twins = HashMap::clone(&self.beside.twins);
        let songs: Vec<(&TrackId, &Track)> = self.hits.iter().filter_map(song_of).collect();
        let held: HashSet<&TrackId> = songs.iter().map(|(id, _)| *id).collect();
        self.beside.judged.retain(|id| held.contains(id));
        let before = twins.len();
        twins.retain(|twin, host| held.contains(twin) && held.contains(host));
        let parted = twins.len() < before;
        for (at, (id, track)) in songs.iter().enumerate() {
            if !self.beside.judged.insert((*id).clone()) {
                continue;
            }
            let host = songs[..at]
                .iter()
                .filter(|(known, _)| !twins.contains_key(known) && known.route() != id.route())
                .filter(|(known, _)| known.side().is_some() || id.side().is_some())
                .filter(|(_, held)| matching::same(held, track).is_some())
                .min_by_key(|(known, held)| match known.route() {
                    Route::Main if held.playable => 0,
                    Route::Local => 1,
                    Route::Main => 2,
                    Route::Side(_) => 3,
                });
            if let Some((host, _)) = host {
                twins.insert((*id).clone(), (*host).clone());
            }
        }
        self.beside.twins = Rc::new(twins);
        if parted {
            self.moves += 1;
        }
    }

    pub fn ask_side_again(&mut self, slot: &str, cx: &mut Context<Self>) {
        let Some(at) = self
            .beside
            .asked
            .iter()
            .position(|side| side.seat.slot == slot)
        else {
            return;
        };
        let SideAnswer::Trouble(trouble) = self.beside.asked[at].answer else {
            return;
        };
        let slot = self.beside.asked[at].seat.slot;
        self.session
            .update(cx, |session, cx| session.excuse_side(slot, cx));
        let task = self.reach(slot, trouble == SideTrouble::Checked, cx);
        let side = &mut self.beside.asked[at];
        side.answer = SideAnswer::Waking;
        side._task = Some(task);
        cx.notify();
    }

    pub(super) fn ask_sides(&mut self, cx: &mut Context<Self>) {
        if self.suggesting || self.query.is_empty() || !self.beside.asked.is_empty() {
            return;
        }
        let session = self.session.read(cx);
        let seats = session.search_sides();
        if seats.is_empty() || session.read_link(&self.query).is_some() {
            return;
        }
        let kept: Vec<_> = seats
            .iter()
            .map(|seat| session.paces.known_all(seat.slot, &self.query))
            .collect();
        for (seat, kept) in seats.into_iter().zip(kept) {
            let mut side = Asked {
                seat,
                answer: SideAnswer::Waking,
                rows: Vec::new(),
                _task: None,
            };
            match kept {
                Some(rows) => side.take_in(&rows),
                None => side._task = Some(self.reach(seat.slot, false, cx)),
            }
            self.beside.asked.push(side);
        }
        if !self.loading {
            return self.land(cx);
        }
        let mut early = self.catalog.clone();
        early.drop_leftover(self.leftover);
        self.beside.early = Some(early);
        self.beside.holding = true;
        self.beside.hold = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(HOLD).await;
            this.update(cx, |this, cx| this.let_in(cx)).ok();
        }));
    }

    pub(super) fn let_in(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.beside.holding) {
            self.land(cx);
        }
    }

    pub(super) fn keep_sides(&mut self, cx: &mut Context<Self>) {
        if self.beside.asked.is_empty() {
            return;
        }
        let seats = self.session.read(cx).search_sides();
        let before = self.beside.asked.len();
        self.beside.asked.retain(|side| seats.contains(&side.seat));
        if self.beside.asked.len() == before {
            return;
        }
        self.moves += 1;
        if self.beside.asked.is_empty() {
            self.beside = Beside::default();
            return self.rank(cx);
        }
        self.hits.retain(|hit| match hit.source() {
            HitSource::Side(slot) => seats.iter().any(|seat| *seat.slot == *slot),
            HitSource::Main | HitSource::Local => true,
        });
        self.pair_up();
        cx.notify();
    }

    pub(super) fn in_place(&mut self, ranked: Vec<Hit>) -> Vec<Hit> {
        let mut full: HashMap<Kind, usize> = HashMap::new();
        let mut places: HashMap<String, usize> = HashMap::new();
        let mut fresh: Vec<Option<Hit>> = Vec::with_capacity(ranked.len());
        for hit in ranked {
            *full.entry(hit.kind()).or_default() += 1;
            if let Entry::Vacant(place) = places.entry(hit.key()) {
                place.insert(fresh.len());
                fresh.push(Some(hit));
            }
        }
        let mut kept = Vec::with_capacity(self.hits.len() + fresh.len());
        for hit in std::mem::take(&mut self.hits) {
            let found = places.get(&hit.key()).and_then(|at| fresh[*at].take());
            let crowded = full.get(&hit.kind()).is_some_and(|count| *count >= LIMIT);
            match found {
                Some(found) => kept.push(found),
                None if hit.may_go() && !crowded => self.moves += 1,
                None => kept.push(hit),
            }
        }
        kept.extend(fresh.into_iter().flatten());
        kept
    }

    fn land(&mut self, cx: &mut Context<Self>) {
        let mut rows = Vec::new();
        for side in &mut self.beside.asked {
            rows.append(&mut side.rows);
        }
        if !rows.is_empty() {
            if let Some(early) = self.beside.early.take() {
                self.catalog = early;
                self.leftover = Leftover::default();
                self.preview_hits = None;
                self.hits = self.ranked(&self.catalog, cx);
                self.moves += 1;
            }
            if !self.beside.landed {
                self.beside.late = self.loading;
            }
            self.hits.append(&mut rows);
            self.beside.landed = true;
            self.pair_up();
        }
        if !self.beside.landed && !self.side_pending() {
            self.beside.lifted = true;
        }
        cx.notify();
    }

    fn reach(&self, slot: &'static str, loud: bool, cx: &mut Context<Self>) -> Task<()> {
        let session = self.session.clone();
        let query = self.query.clone();
        cx.spawn(async move |this, cx| {
            let asking = |cx: &mut AsyncApp| {
                this.update(cx, |this, cx| this.told(slot, SideAnswer::Asking, cx))
                    .ok();
            };
            let found = side_songs::search_all(&session, slot, &query, loud, asking, cx).await;
            this.update(cx, |this, cx| this.answered(slot, found, cx))
                .ok();
        })
    }

    fn told(&mut self, slot: &str, answer: SideAnswer, cx: &mut Context<Self>) {
        let asked = &mut self.beside.asked;
        if let Some(side) = asked.iter_mut().find(|side| side.seat.slot == slot) {
            side.answer = answer;
            cx.notify();
        }
    }

    fn answered(
        &mut self,
        slot: &str,
        found: Result<Arc<[Hit]>, SideTrouble>,
        cx: &mut Context<Self>,
    ) {
        match found {
            Ok(rows) => {
                let asked = &mut self.beside.asked;
                if let Some(side) = asked.iter_mut().find(|side| side.seat.slot == slot) {
                    side.take_in(&rows);
                }
            }
            Err(trouble) => self.told(slot, SideAnswer::Trouble(trouble), cx),
        }
        match self.beside.holding {
            true => cx.notify(),
            false => self.land(cx),
        }
    }
}

fn song_of(hit: &Hit) -> Option<(&TrackId, &Track)> {
    match hit {
        Hit::Song(track) => Some((track.id.as_ref()?, track)),
        _ => None,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::Arc;

    use gpui::{AppContext as _, Entity, TestAppContext};
    use logic::transfer::shop::{Fault, Shop, track};
    use music::features::{Features, MixedSearch, PlainSearch, SearchRow};
    use music::{
        Album, ArtistRef, InputSource, ItemId, MusicApi, MusicProvider, PlaybackConfig,
        PlaybackEvents, PlaybackFactory, Player, Playlist, PromptSink, ProviderSession,
        SavedArtist, SignIn, UserProfile, challenge,
    };
    use storage::{Cache, Database};
    use tokio::sync::Semaphore;

    use super::*;
    use crate::playback::tests::Deck;
    use crate::side_songs::SEARCHING as PATIENCE;
    use crate::{Io, Library, Network, PlaylistHit, RadioStations, SideStatus};

    const MAIN: &str = "main";
    pub(crate) const ONE: &str = "one";
    pub(crate) const TWO: &str = "two";
    const OPEN: usize = 1 << 10;
    const STEP: Duration = Duration::from_millis(20);

    struct Service(&'static str);

    #[async_trait::async_trait]
    impl MusicProvider for Service {
        fn name(&self) -> &'static str {
            self.0
        }

        fn slug(&self) -> &'static str {
            self.0
        }

        fn plays_beside(&self) -> bool {
            self.0 != MAIN
        }

        fn sign_in_options(&self) -> Vec<SignIn> {
            Vec::new()
        }

        fn stored(&self) -> bool {
            true
        }

        async fn restore(&self) -> anyhow::Result<Option<ProviderSession>> {
            std::future::pending().await
        }

        async fn sign_in(
            &self,
            _: SignIn,
            _: PromptSink,
            _: InputSource,
        ) -> anyhow::Result<ProviderSession> {
            anyhow::bail!("nothing to sign in to")
        }

        fn sign_out(&self) {}
    }

    struct Silent;

    impl PlaybackFactory for Silent {
        fn start(&self, _: PlaybackConfig) -> (Box<dyn Player>, Box<dyn PlaybackEvents>) {
            panic!("a search plays nothing")
        }
    }

    pub(crate) struct Bench<'a> {
        pub(crate) deck: Deck<'a>,
        search: Entity<Search>,
        typed: Entity<Search>,
        pub(crate) main: Arc<Shop>,
        pub(crate) one: Arc<Shop>,
        pub(crate) two: Arc<Shop>,
        _root: tempfile::TempDir,
    }

    fn shop(prefix: &str, count: usize) -> Arc<Shop> {
        let songs = (0..count)
            .map(|at| {
                let mut song = track(&format!("{prefix}{at}"), "Night", prefix, 200);
                song.album_id = Some(ItemId::provider(format!("{prefix}-album")));
                song.album = format!("{prefix} album").into();
                song.artist_refs = vec![ArtistRef {
                    id: Some(ItemId::provider(format!("{prefix}-artist"))),
                    name: format!("{prefix} artist"),
                    ..ArtistRef::default()
                }]
                .into();
                song
            })
            .collect();
        Arc::new(Shop {
            songs,
            gate: Some(Semaphore::new(OPEN)),
            ..Shop::default()
        })
    }

    fn shut(shop: &Shop) {
        shop.gate.as_ref().unwrap().forget_permits(OPEN);
    }

    fn open(shop: &Shop) {
        shop.gate.as_ref().unwrap().add_permits(OPEN);
    }

    fn seat(deck: &mut Deck, one: &Arc<Shop>, two: &Arc<Shop>) {
        let (session, _) = deck.owners();
        session.update(deck.cx, |session, cx| {
            for (slot, api) in [(ONE, one.clone()), (TWO, two.clone())] {
                let playback = Some(Arc::new(Silent) as Arc<dyn PlaybackFactory>);
                let service = Arc::new(Service(slot));
                session.seat_side(service, SideStatus::Live, playback, cx);
                session.serve_side(slot, api);
            }
        });
    }

    impl<'a> Bench<'a> {
        fn new(cx: &'a mut TestAppContext) -> Self {
            Self::with([shop("m", 25), shop("o", 25), shop("t", 25)], cx)
        }

        pub(crate) fn with([main, one, two]: [Arc<Shop>; 3], cx: &'a mut TestAppContext) -> Self {
            cx.executor().allow_parking();
            let mut deck = Deck::new(false, &["first"], cx);
            let (session, settings) = deck.owners();
            settings.update(deck.cx, |settings, cx| settings.set_all_services(true, cx));
            session.update(deck.cx, |session, _| {
                for slug in [ONE, TWO, MAIN] {
                    session.use_provider(Arc::new(Service(slug)));
                }
                session.serve(MAIN, main.clone(), Default::default());
                let me = UserProfile {
                    id: "me".to_owned(),
                    display_name: "Me".to_owned(),
                    avatar: None,
                };
                session.sign_in_as(Some(me), Default::default());
            });
            seat(&mut deck, &one, &two);
            let root = tempfile::tempdir().unwrap();
            let cx = &mut *deck.cx;
            let io = cx.update(|cx| Io::global(cx));
            let cache = Cache::at(root.path().join("cache.sqlite"));
            let database = Database::at(root.path().join("state.sqlite"));
            let library = cx.new(|cx| Library::new(session.clone(), io.clone(), cache, cx));
            let stations =
                cx.new(|cx| RadioStations::new(session.clone(), database, io.clone(), cx));
            let make = |cx: &mut Context<Search>| {
                let (library, stations) = (library.clone(), stations.clone());
                Search::new(session.clone(), library, stations, io.clone(), cx)
            };
            let search = cx.new(|cx| make(cx).with_column_previews());
            let typed = cx.new(make);
            cx.run_until_parked();
            for shop in [&main, &one, &two] {
                shop.shelves.lock().unwrap().calls.clear();
            }
            Self {
                deck,
                search,
                typed,
                main,
                one,
                two,
                _root: root,
            }
        }

        fn ask(&mut self, query: &str) {
            self.search
                .update(self.deck.cx, |search, cx| search.ask(query, cx));
        }

        fn again(&mut self, slot: &str) {
            self.search
                .update(self.deck.cx, |search, cx| search.ask_side_again(slot, cx));
        }

        fn read<T>(&mut self, read: impl FnOnce(&Search) -> T) -> T {
            self.deck
                .cx
                .read_entity(&self.search, |search, _| read(search))
        }

        fn until(&mut self, met: impl Fn(&Search) -> bool) {
            for _ in 0..350 {
                self.deck.wait(STEP);
                if self.read(&met) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(3));
            }
            panic!("the search never got there");
        }

        fn settle(&mut self) {
            self.until(|search| !search.is_loading() && !search.side_pending());
        }

        fn rows(&mut self) -> Vec<String> {
            self.read(|search| search.hits().iter().map(Hit::key).collect())
        }

        fn shown(&mut self, mixed: bool) -> Vec<String> {
            self.read(|search| {
                let mut caps = search.caps(mixed);
                let admitted = search
                    .hits()
                    .iter()
                    .filter(|hit| caps.as_mut().is_none_or(|caps| caps.admits(hit)));
                admitted.map(Hit::key).collect()
            })
        }

        fn songs(&mut self) -> Vec<String> {
            let songs = self.shown(false).into_iter();
            songs
                .filter_map(|key| key.strip_prefix("song:").map(str::to_owned))
                .collect()
        }

        fn answers(&mut self) -> Vec<(&'static str, SideAnswer)> {
            self.read(|search| {
                let asked = search.asked().iter();
                asked.map(|side| (side.seat.slot, side.answer)).collect()
            })
        }

        fn copies(&mut self, id: &str) -> Vec<String> {
            self.read(|search| {
                let song = track(id, "", "", 0);
                let song = Track {
                    id: Some(TrackId::from(id)),
                    ..song
                };
                let copies = search.copies(&song).into_iter();
                copies
                    .filter_map(|copy| copy.id.as_ref().map(ToString::to_string))
                    .collect()
            })
        }

        pub(crate) fn allow(&mut self, on: bool) {
            let (_, settings) = self.deck.owners();
            settings.update(self.deck.cx, |settings, cx| {
                settings.set_all_services(on, cx);
                cx.notify();
            });
            self.deck.cx.run_until_parked();
            if on {
                seat(&mut self.deck, &self.one, &self.two);
                self.deck.cx.run_until_parked();
            }
        }
    }

    pub(crate) fn stocked(prefix: &str, songs: &[(usize, Track)]) -> Arc<Shop> {
        let mut stock = shop(prefix, 25).songs.clone();
        for (at, song) in songs {
            stock[*at] = song.clone();
        }
        Arc::new(Shop {
            songs: stock,
            gate: Some(Semaphore::new(OPEN)),
            ..Shop::default()
        })
    }

    fn dawn(id: &str) -> Track {
        track(id, "Dawn", "Ann", 180)
    }

    fn numbered(prefix: &str, count: usize) -> Vec<String> {
        (0..count).map(|at| format!("{prefix}{at}")).collect()
    }

    fn asked_for(shop: &Shop) -> Vec<String> {
        shop.shelves.lock().unwrap().calls.clone()
    }

    #[gpui::test]
    fn every_service_follows_the_main_one_in_a_block_of_its_own(cx: &mut TestAppContext) {
        let mut bench = Bench::new(cx);
        bench.ask("night");
        bench.settle();
        let blocks = [
            numbered("m", 8),
            numbered("side:one:o", 6),
            numbered("side:two:t", 6),
        ];
        assert_eq!(bench.songs(), blocks.concat());
        assert_eq!(
            bench.answers(),
            [
                (ONE, SideAnswer::Found(LIMIT)),
                (TWO, SideAnswer::Found(LIMIT))
            ]
        );
        let whole = |bench: &mut Bench, source: HitSource| {
            bench.read(|search| {
                let hits = search.hits().iter();
                hits.filter(|hit| hit.kind() == Kind::Song && hit.source() == source)
                    .count()
            })
        };
        for source in [
            HitSource::Main,
            HitSource::Side(ONE.into()),
            HitSource::Side(TWO.into()),
        ] {
            assert_eq!(whole(&mut bench, source), LIMIT);
        }
        for shop in [&bench.one, &bench.two] {
            assert_eq!(asked_for(shop), ["search night"]);
        }
        assert_eq!(asked_for(&bench.main), ["search night"]);
    }

    #[gpui::test]
    fn a_late_answer_never_moves_a_row_already_drawn(cx: &mut TestAppContext) {
        #[derive(Clone, Copy, Debug, PartialEq)]
        enum Step {
            Main,
            One,
            Two,
            Hold,
        }
        use Step::*;
        let orders = [
            [Main, One, Two, Hold],
            [One, Two, Main, Hold],
            [One, Hold, Main, Two],
            [One, Hold, Two, Main],
            [Hold, Two, One, Main],
            [Hold, Main, Two, One],
            [Two, Main, Hold, One],
        ];
        for order in orders {
            let mut bench = Bench::new(cx);
            for shop in [&bench.main, &bench.one, &bench.two] {
                shut(shop);
            }
            bench.ask("night");
            bench.deck.wait(Duration::from_millis(300));
            let mut drawn: Option<(usize, [Vec<String>; 3])> = None;
            for step in order {
                match step {
                    Main => {
                        open(&bench.main);
                        bench.until(|search| !search.is_loading());
                    }
                    One | Two => {
                        let (slot, shop) = match step {
                            One => (ONE, bench.one.clone()),
                            _ => (TWO, bench.two.clone()),
                        };
                        open(&shop);
                        bench.until(|search| {
                            let mut asked = search.asked().iter();
                            asked.any(|side| {
                                side.seat.slot == slot && side.answer == SideAnswer::Found(LIMIT)
                            })
                        });
                    }
                    Hold => bench.deck.wait(HOLD),
                }
                let moves = bench.read(Search::moves);
                let rows = [bench.rows(), bench.shown(false), bench.shown(true)];
                if let Some((before, drawn)) = &drawn {
                    assert_eq!(*before, moves, "{order:?} at {step:?}");
                    for (drawn, rows) in drawn.iter().zip(&rows) {
                        assert!(rows.starts_with(drawn), "{order:?} at {step:?}");
                    }
                }
                drawn = bench.read(Search::side_landed).then_some((moves, rows));
            }
            let mut songs = bench.songs();
            songs.sort();
            let mut all = [
                numbered("m", 8),
                numbered("side:one:o", 6),
                numbered("side:two:t", 6),
            ]
            .concat();
            all.sort();
            assert_eq!(songs, all, "{order:?}");
        }
    }

    #[gpui::test]
    fn an_early_block_leaves_no_rows_of_the_last_search_behind(cx: &mut TestAppContext) {
        let mut bench = Bench::new(cx);
        bench.allow(false);
        bench.ask("night");
        bench.settle();
        assert_eq!(bench.songs().len(), LIMIT);
        bench.allow(true);
        shut(&bench.main);
        bench.ask("last night");
        bench.until(|search| !search.side_pending());
        assert!(bench.songs().iter().all(|id| id.starts_with('m')));
        bench.deck.wait(HOLD);
        let blocks = [numbered("side:one:o", 6), numbered("side:two:t", 6)];
        assert_eq!(bench.songs(), blocks.concat());
    }

    #[gpui::test]
    fn a_failing_service_says_so_and_holds_up_nobody(cx: &mut TestAppContext) {
        let mut bench = Bench::new(cx);
        bench.one.fail("search", [Some(Fault::Offline)]);
        shut(&bench.two);
        bench.ask("night");
        bench.until(|search| !search.is_loading() && search.asked()[1].answer.pending());
        bench.until(|search| !search.asked()[0].answer.pending());
        let lost = SideAnswer::Trouble(SideTrouble::Unreachable);
        assert_eq!(bench.answers(), [(ONE, lost), (TWO, SideAnswer::Asking)]);
        assert_eq!(bench.songs(), numbered("m", 8));
        assert!(bench.read(|search| search.error().is_none()));
        assert!(!bench.deck.cx.update(|cx| Network::lost(cx)));

        bench.deck.wait(PATIENCE);
        assert_eq!(bench.answers(), [(ONE, lost), (TWO, lost)]);
        assert_eq!(bench.songs(), numbered("m", LIMIT));

        open(&bench.two);
        for slot in [ONE, TWO] {
            bench.again(slot);
            bench.settle();
        }
        let blocks = [
            numbered("m", LIMIT),
            numbered("side:one:o", LIMIT),
            numbered("side:two:t", LIMIT),
        ];
        assert_eq!(bench.songs(), blocks.concat());
    }

    struct Plain(Arc<Shop>, std::sync::Mutex<Vec<String>>);

    #[async_trait::async_trait]
    impl PlainSearch for Plain {
        async fn plain_search(&self, query: &str) -> anyhow::Result<Vec<Track>> {
            self.1.lock().unwrap().push(query.to_owned());
            Ok(self.0.songs.clone())
        }
    }

    #[gpui::test]
    fn a_search_is_one_request_to_every_service(cx: &mut TestAppContext) {
        let mut bench = Bench::new(cx);
        let plain = Arc::new(Plain(bench.two.clone(), Default::default()));
        let features = Features::default().with::<dyn PlainSearch>(plain.clone());
        let (session, _) = bench.deck.owners();
        let two = bench.two.clone();
        session.update(bench.deck.cx, |session, _| {
            session.serve_side_with(TWO, two, features)
        });
        bench.ask("night");
        bench.settle();
        let found = SideAnswer::Found(LIMIT);
        assert_eq!(bench.answers(), [(ONE, found), (TWO, found)]);
        assert_eq!(asked_for(&bench.one), ["search night"]);
        assert_eq!(*plain.1.lock().unwrap(), ["night"]);
        assert_eq!(bench.two.count(""), 0);
    }

    struct Everything(Arc<Shop>);

    #[async_trait::async_trait]
    impl MixedSearch for Everything {
        async fn mixed_search(&self, query: &str) -> anyhow::Result<Vec<SearchRow>> {
            let songs = MusicApi::search(&*self.0, query).await?;
            let artist = |at: usize| SavedArtist {
                id: ItemId::provider(format!("artist{at}")),
                name: "m artist".to_owned(),
                ..SavedArtist::default()
            };
            let album = Album {
                id: ItemId::provider("album"),
                name: "Night".to_owned(),
                ..Album::default()
            };
            let playlist = Playlist {
                id: ItemId::provider("list"),
                name: "Nights".to_owned(),
                ..Playlist::default()
            };
            Ok((0..5)
                .map(|at| SearchRow::Artist(artist(at)))
                .chain(songs.into_iter().map(SearchRow::Song))
                .chain([SearchRow::Album(album), SearchRow::Playlist(playlist)])
                .collect())
        }
    }

    impl Bench<'_> {
        fn answer_everything(&mut self) {
            let features =
                Features::default().with::<dyn MixedSearch>(Arc::new(Everything(self.one.clone())));
            let (session, _) = self.deck.owners();
            let one = self.one.clone();
            session.update(self.deck.cx, |session, _| {
                session.serve_side_with(ONE, one, features)
            });
        }

        fn best(&mut self) -> Option<String> {
            self.read(|search| search.best().map(Hit::key))
        }
    }

    #[gpui::test]
    fn one_answer_brings_a_services_artists_albums_and_playlists_too(cx: &mut TestAppContext) {
        let mut bench = Bench::new(cx);
        bench.answer_everything();
        bench.ask("night");
        bench.settle();
        assert_eq!(asked_for(&bench.one), ["search night"]);
        assert_eq!(bench.answers()[0], (ONE, SideAnswer::Found(LIMIT + 7)));
        for mixed in [false, true] {
            let shown = bench.shown(mixed);
            let beside: Vec<&String> = shown
                .iter()
                .filter(|key| key.contains(":side:one:") && !key.starts_with("song:"))
                .collect();
            assert_eq!(
                beside,
                [
                    "artist:side:one:artist0",
                    "artist:side:one:artist1",
                    "artist:side:one:artist2",
                    "album:side:one:album",
                    "playlist:side:one:list",
                ]
            );
            assert!(shown.contains(&"artist:m-artist".to_owned()), "{shown:?}");
        }
        assert!(bench.best().unwrap().ends_with("m0"));
        bench.read(|search| {
            assert!(search.catalog.artists.is_empty() && search.catalog.playlists.is_empty());
            for hit in search.hits() {
                if let Hit::Listing(listing) = hit {
                    assert_eq!(hit.source(), HitSource::Side(ONE.into()));
                    assert_eq!(&*listing.at.slot, ONE);
                }
            }
        });
        bench.ask("last night");
        bench.settle();
        bench.ask("night");
        bench.settle();
        assert_eq!(bench.one.count("search"), 2);
    }

    #[gpui::test]
    fn another_service_leads_only_when_the_main_one_found_nothing(cx: &mut TestAppContext) {
        let mut bench = Bench::new(cx);
        shut(&bench.main);
        bench.ask("night");
        bench.deck.wait(HOLD);
        bench.until(Search::side_landed);
        assert!(!bench.rows().is_empty());
        assert_eq!(bench.best(), None);
        open(&bench.main);
        bench.settle();
        assert_eq!(bench.best().as_deref(), Some("song:m0"));
        assert!(bench.read(Search::best_stands_apart));

        let mut bench = Bench::with([shop("m", 0), shop("o", 3), shop("t", 3)], cx);
        bench.ask("night");
        bench.settle();
        let best = bench.best().unwrap();
        assert!(best.starts_with("song:side:"), "{best}");
        assert!(bench.read(Search::best_stands_apart));
    }

    #[gpui::test]
    fn a_shared_song_plays_from_the_main_service_whoever_answered_first(cx: &mut TestAppContext) {
        for playable in [true, false] {
            let own = Track {
                playable,
                ..dawn("dawn")
            };
            let stock = [
                stocked("m", &[(1, own)]),
                stocked("o", &[(2, dawn("a"))]),
                shop("t", 25),
            ];
            let mut bench = Bench::with(stock, cx);
            shut(&bench.main);
            bench.ask("dawn night");
            bench.deck.wait(HOLD);
            bench.until(Search::side_landed);
            let before = bench.songs();
            assert!(before.contains(&"side:one:a".to_owned()));
            open(&bench.main);
            bench.settle();
            let after = bench.songs();
            assert!(after.starts_with(&before), "{after:?}");
            assert!(!after.contains(&"dawn".to_owned()), "{after:?}");
            let starts = bench.read(|search| {
                let mut hits = search.hits().iter();
                let shown = hits.find(|hit| hit.id().as_deref() == Some("side:one:a"));
                search.stand_in(shown.unwrap()).map(|hit| hit.key())
            });
            let main = playable.then(|| "song:dawn".to_owned());
            assert_eq!(starts, main);
        }
    }

    #[gpui::test]
    fn a_blocked_network_is_a_break_and_a_slow_service_still_lands(cx: &mut TestAppContext) {
        let mut bench = Bench::new(cx);
        bench.two.fail("search", [Some(Fault::Blocked)]);
        shut(&bench.one);
        bench.ask("night");
        bench.until(|search| !search.is_loading() && !search.asked()[1].answer.pending());
        let resting = SideAnswer::Trouble(SideTrouble::Resting);
        assert_eq!(bench.answers(), [(ONE, SideAnswer::Asking), (TWO, resting)]);
        let main = bench.songs();
        assert_eq!(main, numbered("m", 8));
        open(&bench.one);
        bench.settle();
        let rows = [main, numbered("side:one:o", 6)].concat();
        assert_eq!(bench.songs(), rows);

        bench.ask("last night");
        bench.settle();
        let found = SideAnswer::Found(LIMIT);
        assert_eq!(bench.answers(), [(ONE, found), (TWO, resting)]);
        assert_eq!(bench.one.count("search"), 2);
        assert_eq!(bench.two.count("search"), 1);
        bench.deck.wait(Duration::from_secs(5));
        bench.again(TWO);
        bench.settle();
        assert_eq!(bench.answers(), [(ONE, found), (TWO, found)]);
        assert_eq!(bench.songs(), [rows, numbered("side:two:t", 6)].concat());
    }

    #[gpui::test]
    fn a_service_that_slows_down_is_left_alone_for_a_while(cx: &mut TestAppContext) {
        let mut bench = Bench::new(cx);
        bench.one.fail("search", [Some(Fault::Busy)]);
        bench.ask("night");
        bench.settle();
        let resting = SideAnswer::Trouble(SideTrouble::Resting);
        assert_eq!(bench.answers()[0], (ONE, resting));
        bench.ask("last night");
        bench.settle();
        bench.again(ONE);
        bench.settle();
        assert_eq!(bench.answers()[0], (ONE, resting));
        assert_eq!(bench.one.count("search"), 1);
        assert_eq!(bench.two.count("search"), 2);
        bench.deck.wait(Duration::from_secs(5));
        bench.again(ONE);
        bench.settle();
        assert_eq!(bench.answers()[0], (ONE, SideAnswer::Found(LIMIT)));
        assert_eq!(bench.one.count("search"), 2);
    }

    #[gpui::test]
    fn a_new_search_drops_the_one_before_and_keeps_its_distance(cx: &mut TestAppContext) {
        let mut bench = Bench::new(cx);
        shut(&bench.one);
        bench.ask("first night");
        let one = bench.one.clone();
        bench.until(|_| one.count("search") == 1);
        bench.ask("second night");
        bench.deck.wait(STEP);
        bench.ask("third night");
        bench.deck.wait(STEP);
        assert_eq!(bench.one.count("search"), 1);
        open(&bench.one);
        bench.settle();
        assert_eq!(
            asked_for(&bench.one),
            ["search first night", "search third night"]
        );
        assert_eq!(bench.answers()[0], (ONE, SideAnswer::Found(LIMIT)));
    }

    #[gpui::test]
    fn the_same_words_are_not_sent_twice(cx: &mut TestAppContext) {
        let mut bench = Bench::new(cx);
        for query in ["night", "last night", "night", "last night"] {
            bench.ask(query);
            bench.settle();
            assert_eq!(bench.songs().len(), 20, "{query}");
        }
        assert_eq!(bench.one.count("search"), 2);
        assert_eq!(bench.two.count("search"), 2);
    }

    #[gpui::test]
    fn nobody_but_the_main_service_hears_typing_or_a_search_with_the_switch_off(
        cx: &mut TestAppContext,
    ) {
        let mut bench = Bench::new(cx);
        let typed = bench.typed.clone();
        typed.update(bench.deck.cx, |typed, cx| typed.ask("night", cx));
        bench.deck.wait(Duration::from_millis(300));
        let main = bench.main.clone();
        bench.until(|_| main.count("search") == 1);
        bench.deck.wait(HOLD);
        bench.deck.cx.read_entity(&typed, |typed, _| {
            assert!(typed.asked().is_empty() && !typed.hits().is_empty())
        });

        bench.allow(false);
        bench.ask("night");
        bench.settle();
        assert!(bench.answers().is_empty());
        assert_eq!(bench.songs(), numbered("m", LIMIT));
        assert!(bench.read(|search| search.caps(true).is_none()));
        for shop in [&bench.one, &bench.two] {
            assert_eq!(shop.count(""), 0);
        }

        bench.allow(true);
        bench.ask("night");
        bench.settle();
        assert_eq!(bench.songs().len(), 20);
        bench.allow(false);
        assert!(bench.answers().is_empty());
        assert_eq!(bench.songs(), numbered("m", LIMIT));
    }

    #[gpui::test]
    fn a_check_waits_until_the_listener_asks_for_it(cx: &mut TestAppContext) {
        let _window = crate::challenge::window();
        let mut bench = Bench::new(cx);
        let wall = [Some(Fault::Challenged), Some(Fault::Challenged)];
        bench.one.fail("search", wall);
        bench.ask("night");
        bench.settle();
        let checked = SideAnswer::Trouble(SideTrouble::Checked);
        assert_eq!(bench.answers()[0], (ONE, checked));
        assert!(challenge::wanted().is_none());
        bench.ask("last night");
        bench.settle();
        assert_eq!(bench.answers()[0], (ONE, checked));
        assert_eq!(bench.one.count("search"), 1);

        bench.again(ONE);
        let start = std::time::Instant::now();
        let (_, answer) = loop {
            bench.deck.wait(STEP);
            if let Some(wanted) = challenge::wanted() {
                break wanted;
            }
            assert!(start.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(3));
        };
        assert!(bench.read(|search| search.side_pending()));
        answer.give(Some("passed=1".to_owned()));
        bench.settle();
        assert_eq!(bench.answers()[0], (ONE, SideAnswer::Found(LIMIT)));
    }

    #[gpui::test]
    fn a_new_ranking_leaves_the_drawn_rows_in_their_places(cx: &mut TestAppContext) {
        let list = |id: &str| {
            Hit::Playlist(PlaylistHit {
                id: ItemId::provider(id),
                name: id.to_owned(),
                owner: String::new(),
                cover: None,
            })
        };
        let song = |id: &str| Hit::Song(Box::new(track(id, id, "Someone", 200)));
        let side = Hit::Song(Box::new(track("1", "1", "Someone", 200).into_side(ONE)));
        let bench = Bench::new(cx);
        let keys = bench.search.update(bench.deck.cx, |search, _| {
            search.hits = vec![list("gone"), song("a"), side, song("late"), list("kept")];
            let moves = search.moves;
            let ranked = vec![song("b"), list("kept"), song("b"), song("a")];
            let kept = search.in_place(ranked);
            assert_eq!(search.moves, moves + 1);
            kept.iter().map(Hit::key).collect::<Vec<_>>()
        });
        let left = ["song:a", "song:side:one:1", "song:late", "playlist:kept"];
        assert_eq!(keys, [&left[..], &["song:b"]].concat());
    }

    #[gpui::test]
    fn a_song_two_services_have_shows_once_and_says_where_else_it_is(cx: &mut TestAppContext) {
        let main = stocked(
            "m",
            &[(1, dawn("dawn")), (12, track("deep", "Deep", "Ann", 99))],
        );
        let one = stocked(
            "o",
            &[
                (0, dawn("a")),
                (2, track("live", "Dawn (Live)", "Ann", 180)),
                (3, track("deep", "Deep", "Ann", 99)),
            ],
        );
        let two = stocked("t", &[(5, dawn("b"))]);
        let mut bench = Bench::with([main, one, two], cx);
        bench.ask("dawn deep alone twilight night");
        bench.settle();
        let side = |slot: &str, ids: &[&str]| -> Vec<String> {
            ids.iter().map(|id| format!("side:{slot}:{id}")).collect()
        };
        let blocks = [
            ["m0", "dawn", "m2", "m3", "m4", "m5", "m6", "m7"]
                .map(str::to_owned)
                .to_vec(),
            side(ONE, &["o1", "live", "deep", "o4", "o5", "o6"]),
            side(TWO, &["t0", "t1", "t2", "t3", "t4", "t6"]),
        ];
        assert_eq!(bench.songs(), blocks.concat());
        assert_eq!(bench.copies("dawn"), ["side:one:a", "side:two:b"]);
        assert_eq!(bench.copies("side:one:a"), ["dawn", "side:two:b"]);
        assert_eq!(bench.copies("side:one:live"), Vec::<String>::new());
        let whole = bench.read(|search| {
            let hits = search.hits().iter();
            hits.filter(|hit| hit.source() == HitSource::Side(ONE.into()))
                .count()
        });
        assert_eq!(whole, LIMIT);
        for shop in [&bench.one, &bench.two] {
            assert_eq!(asked_for(shop), ["search dawn deep alone twilight night"]);
        }

        let (session, _) = bench.deck.owners();
        session.update(bench.deck.cx, |session, cx| session.lose_side(ONE, cx));
        bench.deck.cx.run_until_parked();
        assert_eq!(bench.copies("dawn"), ["side:two:b"]);
        bench.allow(false);
        assert_eq!(bench.copies("dawn"), Vec::<String>::new());
    }

    #[gpui::test]
    fn a_song_that_cannot_play_here_starts_the_copy_that_can(cx: &mut TestAppContext) {
        let greyed = Track {
            playable: false,
            ..dawn("dawn")
        };
        let alone = Track {
            playable: false,
            ..track("alone", "Alone", "Ann", 180)
        };
        let main = stocked("m", &[(0, greyed), (1, alone)]);
        let mut bench = Bench::with([main, shop("o", 25), stocked("t", &[(3, dawn("b"))])], cx);
        bench.ask("dawn deep alone twilight night");
        bench.settle();
        let songs = bench.songs();
        assert!(songs.contains(&"dawn".to_owned()));
        assert!(!songs.contains(&"side:two:b".to_owned()));
        let starts = |bench: &mut Bench, id: &str| {
            bench.read(|search| {
                let mut hits = search.hits().iter();
                let hit = hits.find(|hit| hit.id().as_deref() == Some(id)).unwrap();
                search.stand_in(hit).map(|hit| hit.key())
            })
        };
        assert_eq!(
            starts(&mut bench, "dawn").as_deref(),
            Some("song:side:two:b")
        );
        assert_eq!(starts(&mut bench, "alone"), None);
        assert_eq!(starts(&mut bench, "m3"), None);
    }

    #[gpui::test]
    fn no_order_of_answers_moves_a_drawn_row_when_services_share_songs(cx: &mut TestAppContext) {
        for order in [[0, 1, 2], [1, 0, 2], [1, 2, 0], [2, 1, 0], [2, 0, 1]] {
            let twilight = |id: &str| track(id, "Twilight", "Ann", 90);
            let stock = [
                stocked("m", &[(1, dawn("dawn"))]),
                stocked("o", &[(2, dawn("a")), (4, twilight("c"))]),
                stocked("t", &[(0, dawn("b")), (1, twilight("d"))]),
            ];
            let mut bench = Bench::with(stock, cx);
            let shops = [bench.main.clone(), bench.one.clone(), bench.two.clone()];
            shops.iter().for_each(|shop| shut(shop));
            bench.ask("dawn deep alone twilight night");
            bench.deck.wait(HOLD);
            let mut drawn: Vec<String> = Vec::new();
            for at in order {
                open(&shops[at]);
                bench.until(|search| match at {
                    0 => !search.is_loading(),
                    at => !search.asked()[at - 1].answer.pending(),
                });
                bench.deck.wait(STEP);
                let songs = bench.songs();
                assert!(
                    songs.starts_with(&drawn),
                    "{order:?}: {drawn:?} to {songs:?}"
                );
                drawn = songs;
            }
            let shown = |ids: [&str; 3]| {
                ids.iter()
                    .filter(|id| drawn.contains(&(**id).into()))
                    .count()
            };
            assert_eq!(shown(["dawn", "side:one:a", "side:two:b"]), 1, "{order:?}");
            assert_eq!(shown(["side:one:c", "side:two:d", "-"]), 1, "{order:?}");
        }
    }

    #[gpui::test]
    fn a_service_that_signed_out_takes_its_rows_along(cx: &mut TestAppContext) {
        let mut bench = Bench::new(cx);
        bench.ask("night");
        bench.settle();
        let (session, _) = bench.deck.owners();
        session.update(bench.deck.cx, |session, cx| session.lose_side(ONE, cx));
        bench.deck.cx.run_until_parked();
        let blocks = [numbered("m", 8), numbered("side:two:t", 6)];
        assert_eq!(bench.songs(), blocks.concat());
        assert_eq!(bench.answers(), [(TWO, SideAnswer::Found(LIMIT))]);
    }

    #[gpui::test]
    fn nothing_of_another_service_but_its_tagged_songs_is_kept(cx: &mut TestAppContext) {
        let mut bench = Bench::new(cx);
        bench.ask("night");
        bench.settle();
        bench.read(|search| {
            for hit in search.hits() {
                match hit {
                    Hit::Song(song) if hit.is_side() => {
                        assert_eq!(song.album_id, None);
                        assert!(song.artist_refs.iter().all(|artist| artist.id.is_none()));
                    }
                    hit => {
                        let id = hit.id().unwrap();
                        assert!(id.starts_with('m'), "{hit:?}");
                    }
                }
            }
            let catalog = &search.catalog;
            let ids = catalog.tracks.iter().filter_map(|track| track.id.as_ref());
            assert!(ids.into_iter().all(TrackId::of_main));
            assert_eq!(catalog.albums, Vec::<Album>::new());
        });
    }
}
