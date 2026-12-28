use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

use futures::future::BoxFuture;
use logic::transfer::shop::Shop;
use music::{Features, Shape};

use super::*;
use crate::{Io, Network};

type Ending<'a> = (Loss, [&'a str; 4], &'a [&'a str], &'a str, &'a [&'a str]);

const M1: &str = "m1";
const M2: &str = "m2";
const MINUTE: Duration = Duration::from_secs(60);

#[derive(Default)]
struct Line {
    cut: AtomicBool,
    hangs: AtomicU64,
    asked: AtomicUsize,
}

impl Line {
    fn up(&self) -> bool {
        !self.cut.load(Ordering::SeqCst)
    }

    async fn answers(self: Arc<Self>) -> bool {
        self.asked.fetch_add(1, Ordering::SeqCst);
        let up = self.up();
        if !up {
            let hangs = self.hangs.load(Ordering::SeqCst);
            tokio::time::sleep(Duration::from_secs(hangs)).await;
        }
        up
    }
}

struct Host {
    slug: &'static str,
    line: Arc<Line>,
    playback: Arc<dyn PlaybackFactory>,
}

#[async_trait::async_trait]
impl MusicProvider for Host {
    fn name(&self) -> &'static str {
        self.slug
    }

    fn slug(&self) -> &'static str {
        self.slug
    }

    fn plays_beside(&self) -> bool {
        self.slug != "main"
    }

    fn sign_in_options(&self) -> Vec<SignIn> {
        Vec::new()
    }

    fn stored(&self) -> bool {
        true
    }

    fn network_probe(&self) -> Option<BoxFuture<'static, bool>> {
        Some(Box::pin(self.line.clone().answers()))
    }

    async fn restore(&self) -> anyhow::Result<Option<ProviderSession>> {
        let up = self.line.clone().answers().await;
        anyhow::ensure!(up, "error sending request: connection refused");
        Ok(Some(ProviderSession {
            profile: UserProfile::default(),
            api: Shop::new(Vec::new()),
            playback: self.playback.clone(),
            shape: Shape::Saved,
            authenticated: true,
            features: Features::default(),
        }))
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Loss {
    Main,
    Side,
    Tube,
    Sides,
    MainAndSide,
    MainAndTube,
    Both,
}

impl Loss {
    fn takes(self) -> [bool; 3] {
        match self {
            Self::Main => [true, false, false],
            Self::Side => [false, true, false],
            Self::Tube => [false, false, true],
            Self::Sides => [false, true, true],
            Self::MainAndSide => [true, true, false],
            Self::MainAndTube => [true, false, true],
            Self::Both => [true, true, true],
        }
    }
}

struct World<'a> {
    rig: Rig<'a>,
    io: Io,
    network: gpui::Entity<Network>,
    lines: [Arc<Line>; 3],
    sounds: [Option<String>; 3],
    held: [Option<String>; 3],
    played: Vec<String>,
    loads: usize,
    songs: Vec<String>,
}

impl<'a> World<'a> {
    fn new(songs: &[&str], awake: bool, cx: &'a mut TestAppContext) -> Self {
        let io = Io::by_hand();
        let lines: [Arc<Line>; 3] = Default::default();
        let mut rig = Rig {
            deck: Deck::over(io.clone(), false, &["first"], cx),
            voice: Voice::default(),
            other: Voice::default(),
            gains: Gains::default(),
        };
        let maker = |named, voice: &Voice| -> Arc<dyn PlaybackFactory> {
            Arc::new(Maker {
                named,
                voice: Some(voice.clone()),
                joins: rig.deck.joins.clone(),
                gains: rig.gains.clone(),
                calls: rig.deck.log.clone(),
                gathers: false,
                jam: Default::default(),
            })
        };
        let (side, tube) = (maker("side ", &rig.voice), maker("tube ", &rig.other));
        let host = |slug, line: usize, playback: &Arc<dyn PlaybackFactory>| {
            Arc::new(Host {
                slug,
                line: lines[line].clone(),
                playback: playback.clone(),
            })
        };
        let status = match awake {
            true => SideStatus::Live,
            false => SideStatus::Asleep,
        };
        let (session, settings) = rig.deck.owners();
        settings.update(rig.deck.cx, |settings, cx| {
            settings.set_all_services(true, cx)
        });
        session.update(rig.deck.cx, |session, cx| {
            session.use_provider(host("main", 0, &side));
            session.sign_in_as(Some(UserProfile::default()), Features::default());
            session.seat_side(host(SLOT, 1, &side), status, Some(side.clone()), cx);
            if songs.iter().any(|id| id.contains(OTHER)) {
                session.seat_side(host(OTHER, 2, &tube), status, Some(tube.clone()), cx);
            }
        });
        let network = rig
            .deck
            .cx
            .new(|cx| Network::new(session.clone(), settings, io.clone(), cx));
        rig.deck
            .act(|playback, cx| playback.follow_network(&network, cx));
        rig.deck.calls();
        let tracks: Vec<Track> = songs.iter().map(|id| song(id)).collect();
        let mut world = Self {
            rig,
            io,
            network,
            lines,
            sounds: Default::default(),
            held: Default::default(),
            played: Vec::new(),
            loads: 0,
            songs: songs.iter().map(|id| (*id).to_owned()).collect(),
        };
        world
            .rig
            .deck
            .act(|playback, cx| playback.start(tracks, 0, None, cx));
        world.passes(Duration::from_secs(5));
        assert_eq!(world.shown(), (songs[0].to_owned(), PlaybackState::Playing));
        world
    }

    fn cuts(&self, loss: Loss, cut: bool) {
        for (line, taken) in self.lines.iter().zip(loss.takes()) {
            if taken {
                line.cut.store(cut, Ordering::SeqCst);
            }
        }
    }

    fn hangs(&self, time: Duration) {
        for line in &self.lines {
            line.hangs.store(time.as_secs(), Ordering::SeqCst);
        }
    }

    fn shown(&mut self) -> (String, PlaybackState) {
        let (name, state, _) = self.rig.shows();
        (name, state)
    }

    fn at(&mut self) -> u64 {
        self.rig.shows().2
    }

    fn tells(&mut self, engine: usize, event: BackendEvent) {
        match engine {
            0 => self.rig.main_says(event),
            _ => {
                let voice = match engine {
                    1 => &self.rig.voice,
                    _ => &self.rig.other,
                };
                let voice = voice.lock().unwrap().clone();
                voice.unwrap().unbounded_send(event).unwrap();
                self.rig.deck.cx.run_until_parked();
            }
        }
    }

    fn answers(&mut self) {
        loop {
            let calls = self.rig.deck.calls();
            if calls.is_empty() {
                break;
            }
            for call in calls {
                match (call.strip_prefix("side "), call.strip_prefix("tube ")) {
                    (Some(call), _) => self.carries_out(1, call),
                    (_, Some(call)) => self.carries_out(2, call),
                    (None, None) => self.carries_out(0, &call),
                }
            }
        }
        assert!(
            self.sounds.iter().flatten().count() < 2,
            "two songs sound at once: {:?}",
            self.sounds
        );
        let (shown, state) = self.shown();
        if state == PlaybackState::Playing {
            let sounding = self.sounds.iter().flatten().next().cloned();
            assert_eq!(sounding.as_ref(), Some(&shown), "silence is shown as music");
        }
        let mut queue = self.rig.queue();
        queue.sort();
        let mut songs = self.songs.clone();
        songs.sort();
        assert_eq!(queue, songs, "the queue lost a song");
    }

    fn carries_out(&mut self, engine: usize, call: &str) {
        let named = |id: &str| match engine {
            0 => id.to_owned(),
            1 => format!("side:{SLOT}:{id}"),
            _ => format!("side:{OTHER}:{id}"),
        };
        let words: Vec<&str> = call.split(' ').collect();
        match words[..] {
            ["load", id, at] => {
                self.loads += 1;
                self.sounds[engine] = None;
                self.held[engine] = None;
                let at = Duration::from_secs(at.parse().unwrap());
                let native = Some(TrackId::Provider(id.to_owned()));
                if self.lines[engine].up() {
                    self.sounds[engine] = Some(named(id));
                    self.played.push(named(id));
                    self.tells(engine, BackendEvent::Playing { id: native, at });
                } else {
                    let cause = Unplayable::Unreachable;
                    self.tells(engine, BackendEvent::Unavailable { id: native, cause });
                }
            }
            ["pause"] | ["stop"] | ["give", "way"] => {
                if let Some(id) = self.sounds[engine].take() {
                    self.held[engine] = Some(id.clone());
                    let native = id.rsplit(':').next().map(TrackId::from);
                    let at = Duration::from_secs(1);
                    self.tells(engine, BackendEvent::Paused { id: native, at });
                }
            }
            ["play"] => {
                if let Some(id) = self.held[engine].take() {
                    self.sounds[engine] = Some(id.clone());
                    let native = id.rsplit(':').next().map(TrackId::from);
                    let at = Duration::from_secs(1);
                    self.tells(engine, BackendEvent::Playing { id: native, at });
                }
            }
            _ => {}
        }
    }

    fn passes(&mut self, time: Duration) {
        let step = Duration::from_millis(250);
        let mut left = time;
        while !left.is_zero() {
            self.rig.deck.wait(step);
            self.io.passes(step);
            self.rig.deck.cx.run_until_parked();
            self.answers();
            left = left.saturating_sub(step);
        }
    }

    fn asks(&self) -> usize {
        let asked = self.lines.iter();
        asked.map(|line| line.asked.load(Ordering::SeqCst)).sum()
    }

    fn sounding(&self) -> usize {
        self.sounds.iter().position(Option::is_some).unwrap()
    }

    fn native(&self, engine: usize) -> Option<TrackId> {
        let id = self.sounds[engine].as_ref()?;
        id.rsplit(':').next().map(TrackId::from)
    }

    fn reaches(&mut self, at: u64) {
        let engine = self.sounding();
        let id = self.native(engine);
        let at = Duration::from_secs(at);
        self.tells(engine, BackendEvent::Position { id, at });
    }

    fn breaks_off(&mut self) {
        let engine = self.sounding();
        if self.lines[engine].up() {
            return;
        }
        let id = self.native(engine);
        self.sounds[engine] = None;
        let cause = Unplayable::Unreachable;
        self.tells(engine, BackendEvent::Unavailable { id, cause });
        self.answers();
    }

    fn ends(&mut self) {
        let engine = self.sounding();
        let id = self.native(engine);
        self.sounds[engine] = None;
        self.tells(engine, BackendEvent::Ended { id });
        self.answers();
    }

    fn gone(&mut self) -> bool {
        self.rig
            .deck
            .cx
            .read_entity(&self.network, |network, _| network.gone())
    }

    fn plays_out(&mut self) -> Vec<String> {
        self.played.clear();
        for _ in 0..12 {
            if self.sounds.iter().all(Option::is_none) {
                break;
            }
            self.ends();
            self.passes(Duration::from_secs(40));
        }
        std::mem::take(&mut self.played)
    }
}

#[gpui::test]
fn a_loss_in_the_middle_of_a_song(cx: &mut TestAppContext) {
    let table = [
        (
            Loss::Main,
            [M1, S1, M2, S2],
            S1,
            PlaybackState::Playing,
            0,
            true,
        ),
        (
            Loss::Main,
            [S1, M1, S2, M2],
            S1,
            PlaybackState::Playing,
            40,
            false,
        ),
        (
            Loss::Side,
            [M1, S1, M2, S2],
            M1,
            PlaybackState::Playing,
            40,
            false,
        ),
        (
            Loss::Side,
            [S1, M1, S2, M2],
            M1,
            PlaybackState::Playing,
            0,
            false,
        ),
        (
            Loss::Both,
            [M1, S1, M2, S2],
            M1,
            PlaybackState::Loading,
            40,
            true,
        ),
        (
            Loss::Both,
            [S1, M1, S2, M2],
            S1,
            PlaybackState::Loading,
            40,
            true,
        ),
    ];
    for (loss, songs, stays, state, at, gone) in &table {
        let case = format!("{loss:?} lost during {}", songs[0]);
        let mut world = World::new(songs, true, cx);
        world.reaches(40);
        world.cuts(*loss, true);
        world.breaks_off();
        world.passes(Duration::from_secs(45));
        assert_eq!(
            world.shown(),
            ((*stays).to_owned(), state.clone()),
            "{case}"
        );
        assert!(world.at().abs_diff(*at) <= 5, "{case}");
        assert_eq!(world.gone(), *gone, "{case}");

        world.passes(5 * MINUTE);
        assert!(world.loads < 12, "{case}: {} loads", world.loads);
        world.cuts(*loss, false);
        world.passes(MINUTE);
        assert_eq!(
            world.shown(),
            ((*stays).to_owned(), PlaybackState::Playing),
            "{case}"
        );
        assert!(!world.gone(), "{case}");
        world.plays_out();
    }
}

#[gpui::test]
fn a_loss_at_the_end_of_a_song(cx: &mut TestAppContext) {
    let table: &[Ending] = &[
        (Loss::Main, [M1, S1, M2, S2], &[S1, S2], M2, &[M2]),
        (Loss::Main, [S1, M1, S2, M2], &[S2], M1, &[M1, M2]),
        (Loss::Side, [M1, S1, M2, S2], &[M2], S1, &[S1, S2]),
        (Loss::Side, [S1, M1, S2, M2], &[M1, M2], S2, &[S2]),
        (Loss::Both, [M1, S1, M2, S2], &[], S1, &[S1, M2, S2]),
        (Loss::Both, [S1, M1, S2, M2], &[], M1, &[M1, S2, M2]),
    ];
    for awake in [true, false] {
        for (loss, songs, during, waits, after) in table {
            if !awake && songs[0] == S1 {
                continue;
            }
            let case = format!("{loss:?} lost at the end of {}, awake {awake}", songs[0]);
            let mut world = World::new(songs, awake, cx);
            world.played.clear();
            world.cuts(*loss, true);
            if !awake && *loss == Loss::Main {
                world.passes(MINUTE);
            }
            assert_eq!(world.plays_out(), *during, "{case}");
            assert_eq!(
                world.shown(),
                ((*waits).to_owned(), PlaybackState::Loading),
                "{case}"
            );
            world.loads = 0;
            world.passes(3 * MINUTE);
            assert!(world.loads <= 4, "{case}: {} loads", world.loads);

            world.cuts(*loss, false);
            world.passes(MINUTE);
            assert_eq!(world.shown().1, PlaybackState::Playing, "{case}");
            let mut played = std::mem::take(&mut world.played);
            played.extend(world.plays_out());
            assert_eq!(played, *after, "{case}");
        }
    }
}

#[gpui::test]
fn a_song_whose_service_hangs_as_it_signs_in_is_not_given_up(cx: &mut TestAppContext) {
    let songs = [M1, S1, M2, S2];
    let table: [(Loss, &[&str], &str, &[&str]); 2] = [
        (Loss::Side, &[M2], S1, &[S1, S2]),
        (Loss::Both, &[], M2, &[M2, S1, S2]),
    ];
    for hangs in [30, 50, 300] {
        for (loss, during, waits, after) in table {
            let case = format!("{loss:?} lost, a sign-in hangs for {hangs} s");
            let mut world = World::new(&songs, false, cx);
            world.played.clear();
            world.hangs(Duration::from_secs(hangs));
            world.cuts(loss, true);
            assert_eq!(world.plays_out(), *during, "{case}");
            let waiting = (waits.to_owned(), PlaybackState::Loading);
            assert_eq!(world.shown(), waiting, "{case}");
            world.passes(5 * MINUTE);
            assert_eq!(world.shown(), waiting, "{case}");
            assert!(world.loads <= 12, "{case}: {} loads", world.loads);

            world.cuts(loss, false);
            world.passes(3 * MINUTE);
            assert_eq!(world.shown().1, PlaybackState::Playing, "{case}");
            let mut played = std::mem::take(&mut world.played);
            played.extend(world.plays_out());
            assert_eq!(played, *after, "{case}");
        }
    }
}

#[gpui::test]
fn one_service_that_comes_back_first_plays_on_alone(cx: &mut TestAppContext) {
    for (back, songs, plays) in [
        (Loss::Side, [M1, S1, M2, S2], S1),
        (Loss::Main, [M1, S1, M2, S2], M1),
        (Loss::Side, [S1, M1, S2, M2], S1),
        (Loss::Main, [S1, M1, S2, M2], M1),
    ] {
        let case = format!("{back:?} back first during {}", songs[0]);
        let mut world = World::new(&songs, true, cx);
        world.reaches(40);
        world.cuts(Loss::Both, true);
        world.breaks_off();
        world.passes(2 * MINUTE);
        assert_eq!(world.shown().1, PlaybackState::Loading, "{case}");
        world.cuts(back, false);
        world.passes(MINUTE + Duration::from_secs(30));
        let playing = (plays.to_owned(), PlaybackState::Playing);
        assert_eq!(world.shown(), playing, "{case}");
        world.cuts(Loss::Both, false);
        world.passes(MINUTE);
        assert_eq!(world.shown(), playing, "{case}");
    }
}

#[gpui::test]
fn a_loss_that_lasts_ends_in_a_pause_where_the_song_was(cx: &mut TestAppContext) {
    for songs in [[M1, S1], [S1, M1]] {
        let mut world = World::new(&songs, true, cx);
        world.reaches(40);
        world.cuts(Loss::Both, true);
        world.breaks_off();
        world.passes(32 * MINUTE);
        assert_eq!(world.shown(), (songs[0].to_owned(), PlaybackState::Paused));
        assert_eq!(world.at(), 40);
        assert!(world.loads < 40, "{} loads", world.loads);
        world.rig.deck.act(|playback, cx| playback.resume(cx));
        world.passes(2 * MINUTE);
        assert_eq!(world.shown(), (songs[0].to_owned(), PlaybackState::Loading));
        assert_eq!(world.at(), 40);
        world.cuts(Loss::Both, false);
        world.passes(MINUTE);
        assert_eq!(world.shown(), (songs[0].to_owned(), PlaybackState::Playing));
    }
}

#[gpui::test]
fn a_repeated_queue_goes_round_on_the_service_that_is_left(cx: &mut TestAppContext) {
    for (loss, plays) in [(Loss::Main, [S1, S2]), (Loss::Side, [M1, M2])] {
        let mut world = World::new(&[M1, S1, M2, S2], true, cx);
        world
            .rig
            .deck
            .act(|playback, cx| playback.set_repeat(Repeat::All, cx));
        world.cuts(loss, true);
        let played = world.plays_out();
        let (_, late) = played.split_at(2);
        assert!(
            late.iter().all(|id| plays.contains(&id.as_str())),
            "{played:?}"
        );
        assert!(
            plays.iter().all(|id| late.iter().any(|late| late == id)),
            "{played:?}"
        );
        assert!(world.loads < 40, "{} loads", world.loads);
    }
}

#[gpui::test]
fn next_goes_to_the_service_that_answers(cx: &mut TestAppContext) {
    for (loss, songs, plays) in [
        (Loss::Main, [M1, M2, S1, S2], S1),
        (Loss::Side, [S1, S2, M1, M2], M1),
    ] {
        let mut world = World::new(&songs, true, cx);
        world.cuts(loss, true);
        world.reaches(40);
        world.breaks_off();
        world.passes(Duration::from_secs(10));
        if loss == Loss::Main {
            assert_eq!(world.shown(), (M1.to_owned(), PlaybackState::Loading));
            world.rig.deck.act(|playback, cx| playback.next(cx));
        }
        world.passes(Duration::from_secs(5));
        assert_eq!(world.shown(), (plays.to_owned(), PlaybackState::Playing));
    }
    let mut world = World::new(&[M1, S1, M2], true, cx);
    world.cuts(Loss::Both, true);
    world.reaches(40);
    world.breaks_off();
    world.passes(Duration::from_secs(10));
    world.rig.deck.act(|playback, cx| playback.next(cx));
    world.passes(Duration::from_secs(5));
    assert_eq!(world.shown(), (M1.to_owned(), PlaybackState::Loading));
    world.rig.deck.act(|playback, cx| playback.pause(cx));
    world.cuts(Loss::Both, false);
    world.passes(2 * MINUTE);
    assert_eq!(world.shown(), (M1.to_owned(), PlaybackState::Paused));
}

#[gpui::test]
fn a_stuck_song_gives_way_once_its_service_is_known_to_be_out(cx: &mut TestAppContext) {
    for (loss, state, songs) in [
        (Loss::Main, (S1, PlaybackState::Playing), [S1, M1, M2]),
        (Loss::Both, (M1, PlaybackState::Loading), [M1, S1, M2]),
    ] {
        let mut world = World::new(&[M1, S1, M2], true, cx);
        world.reaches(40);
        world.cuts(loss, true);
        let network = world.network.clone();
        network.update(world.rig.deck.cx, |network, cx| {
            network.lose("timed out", cx)
        });
        world.passes(Duration::from_secs(10));
        let at = Duration::from_secs(40);
        let id = world.native(0);
        world.sounds[0] = None;
        world.tells(0, BackendEvent::Stalled { id, at });
        world.passes(Duration::from_secs(5));
        assert_eq!(world.shown(), (state.0.to_owned(), state.1), "{loss:?}");
        assert_eq!(world.rig.queue(), queued(&songs), "{loss:?}");
    }
}

#[gpui::test]
fn a_loss_the_session_finds_itself_still_asks_the_other_service(cx: &mut TestAppContext) {
    let mut world = World::new(&[M1, S1], true, cx);
    world.cuts(Loss::Main, true);
    let network = world.network.clone();
    let (session, _) = world.rig.deck.owners();
    session.update(world.rig.deck.cx, |_, cx| {
        network.update(cx, |network, cx| {
            network.lose("timed out", cx);
            assert!(network.gone());
        });
    });
    world.passes(Duration::from_secs(10));
    let gone = |network: &Network, _: &gpui::App| (network.gone(), network.gone_to("soundcloud"));
    assert_eq!(world.rig.deck.cx.read_entity(&network, gone), (true, false));
}

#[gpui::test]
fn without_the_switch_a_loss_asks_nothing_of_another_service(cx: &mut TestAppContext) {
    let mut world = World::new(&[M1, M2], false, cx);
    let (_, settings) = world.rig.deck.owners();
    settings.update(world.rig.deck.cx, |settings, cx| {
        settings.set_all_services(false, cx)
    });
    world.reaches(40);
    world.cuts(Loss::Both, true);
    world.breaks_off();
    world.loads = 0;
    world.passes(3 * MINUTE);
    assert_eq!(world.shown(), (M1.to_owned(), PlaybackState::Loading));
    assert_eq!(world.loads, 3);
    world.cuts(Loss::Both, false);
    world.passes(MINUTE);
    assert_eq!(world.shown(), (M1.to_owned(), PlaybackState::Playing));
    assert_eq!(world.plays_out(), [M2]);
    assert_eq!(world.lines[1].asked.load(Ordering::SeqCst), 0);
    world
        .rig
        .deck
        .act(|playback, _| assert!(playback.sides.unused()));
}

fn queued(songs: &[&str]) -> Vec<String> {
    songs.iter().map(|id| (*id).to_owned()).collect()
}

#[gpui::test]
fn offline_mode_holds_a_queue_of_both_services(cx: &mut TestAppContext) {
    for songs in [[M1, S1, M2, S2], [S1, M1, S2, M2]] {
        let mut world = World::new(&songs, true, cx);
        let network = world.network.clone();
        world.rig.deck.act(|_, cx| {
            network.update(cx, |network, _| network.switch_off());
        });
        let asked = world.asks();
        world.ends();
        world.passes(5 * MINUTE);
        assert_eq!(
            world.shown(),
            (songs[1].to_owned(), PlaybackState::Paused),
            "{songs:?}"
        );
        assert_eq!(world.rig.queue(), queued(&songs));
        assert_eq!(world.asks(), asked);
    }
}

#[gpui::test]
fn one_of_three_services_or_two_of_them_lost_in_the_middle_of_a_song(cx: &mut TestAppContext) {
    let table = [
        (Loss::Tube, [T1, S1, M1], S1, false),
        (Loss::Tube, [T1, M1, S1], M1, false),
        (Loss::Side, [S1, T1, M1], T1, false),
        (Loss::Main, [M1, T1, S1], T1, true),
        (Loss::Sides, [T1, S1, M1], M1, false),
        (Loss::Sides, [S1, T1, M1], M1, false),
        (Loss::MainAndSide, [M1, S1, T1], T1, true),
        (Loss::MainAndTube, [M1, T1, S1], S1, true),
        (Loss::MainAndTube, [T1, M1, S1], S1, true),
        (Loss::MainAndSide, [S1, M1, T1], T1, true),
    ];
    for (loss, songs, plays, gone) in table {
        let case = format!("{loss:?} lost during {}", songs[0]);
        let mut world = World::new(&songs, true, cx);
        world.reaches(40);
        world.cuts(loss, true);
        world.breaks_off();
        world.passes(MINUTE + Duration::from_secs(30));
        let playing = (plays.to_owned(), PlaybackState::Playing);
        assert_eq!(world.shown(), playing, "{case}");
        assert_eq!(world.gone(), gone, "{case}");
        world.passes(5 * MINUTE);
        assert!(world.loads < 16, "{case}: {} loads", world.loads);
        world.cuts(loss, false);
        world.passes(MINUTE);
        assert_eq!(world.shown(), playing, "{case}");
        assert!(!world.gone(), "{case}");
        let mut rest = world.plays_out();
        rest.sort();
        let mut left: Vec<String> = queued(&songs);
        left.retain(|id| id != plays);
        left.sort();
        assert_eq!(rest, left, "{case}");
    }
}

#[gpui::test]
fn a_queue_of_three_services_plays_on_without_the_lost_ones(cx: &mut TestAppContext) {
    let songs = [M1, S1, T1, M2, S2, T2];
    for (loss, during) in [
        (Loss::Tube, &[S1, M2, S2][..]),
        (Loss::Side, &[T1, M2, T2]),
        (Loss::Main, &[S1, T1, S2, T2]),
        (Loss::Sides, &[M2]),
        (Loss::MainAndTube, &[S1, S2]),
        (Loss::MainAndSide, &[T1, T2]),
    ] {
        for awake in [true, false] {
            let case = format!("{loss:?} lost, awake {awake}");
            let mut world = World::new(&songs, awake, cx);
            world.played.clear();
            world.cuts(loss, true);
            if !awake && loss.takes()[0] {
                world.passes(MINUTE);
            }
            assert_eq!(world.plays_out(), *during, "{case}");
            assert_eq!(world.shown().1, PlaybackState::Loading, "{case}");
            world.loads = 0;
            world.passes(3 * MINUTE);
            assert!(world.loads <= 6, "{case}: {} loads", world.loads);
            world.cuts(loss, false);
            world.passes(MINUTE);
            assert_eq!(world.shown().1, PlaybackState::Playing, "{case}");
            let mut played = std::mem::take(&mut world.played);
            played.extend(world.plays_out());
            played.sort();
            let mut left = queued(&songs[1..]);
            left.retain(|id| !during.contains(&id.as_str()));
            left.sort();
            assert_eq!(played, left, "{case}");
        }
    }
}

#[gpui::test]
fn the_first_of_three_services_to_come_back_plays_on_alone(cx: &mut TestAppContext) {
    for songs in [[M1, S1, T1], [S1, T1, M1], [T1, M1, S1]] {
        for (back, plays) in [(Loss::Main, M1), (Loss::Side, S1), (Loss::Tube, T1)] {
            let case = format!("{back:?} back first during {}", songs[0]);
            let mut world = World::new(&songs, true, cx);
            world.reaches(40);
            world.cuts(Loss::Both, true);
            world.breaks_off();
            world.passes(2 * MINUTE);
            assert_eq!(world.shown().1, PlaybackState::Loading, "{case}");
            world.cuts(back, false);
            world.passes(2 * MINUTE);
            let playing = (plays.to_owned(), PlaybackState::Playing);
            assert_eq!(world.shown(), playing, "{case}");
            world.cuts(Loss::Both, false);
            world.passes(MINUTE);
            assert_eq!(world.shown(), playing, "{case}");
        }
    }
}

#[gpui::test]
fn a_repeated_queue_of_three_services_goes_round_on_those_left(cx: &mut TestAppContext) {
    for (loss, plays) in [
        (Loss::Tube, &[M1, S1][..]),
        (Loss::Main, &[S1, T1]),
        (Loss::Sides, &[M1]),
        (Loss::MainAndSide, &[T1]),
    ] {
        let mut world = World::new(&[M1, S1, T1], true, cx);
        world
            .rig
            .deck
            .act(|playback, cx| playback.set_repeat(Repeat::All, cx));
        world.cuts(loss, true);
        let played = world.plays_out();
        let (_, late) = played.split_at(played.len().min(3));
        let case = format!("{loss:?}: {played:?}");
        assert!(late.iter().all(|id| plays.contains(&id.as_str())), "{case}");
        assert!(
            plays.iter().all(|id| late.iter().any(|late| late == id)),
            "{case}"
        );
        assert!(world.loads < 40, "{case}: {} loads", world.loads);
    }
}
