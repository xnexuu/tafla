use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use anyhow::Result;
use futures::FutureExt as _;
use gpui::{AppContext as _, TestAppContext};
use logic::transfer::shop::{Fault, Shop};
use music::challenge::{self, Challenge};
use music::features::{Features, PlainLikes};
use music::{PlaybackConfig, PlaybackEvents, PlaybackFactory, Player, UserProfile};
use storage::Cache;
use tokio::sync::Semaphore;

use super::*;
use crate::playback::sides::tests::{OTHER, Rig, SLOT, song};
use crate::playback::tests::Deck;
use crate::side_audit::main_service::{MAIN, Main, Service};
use crate::{Io, SideStatus};

const SERVICES: [(&str, &str); 3] = [
    (MAIN, "Spotify"),
    (SLOT, "SoundCloud"),
    (OTHER, "YouTube Music"),
];
const NATIVE: &str = "9081726354";
const SIDE: &str = "side:soundcloud:1";
const SECOND: Duration = Duration::from_secs(1);
const OPEN: usize = 1 << 10;

struct Silent;

impl PlaybackFactory for Silent {
    fn start(&self, _: PlaybackConfig) -> (Box<dyn Player>, Box<dyn PlaybackEvents>) {
        panic!("nothing plays here")
    }
}

struct Cloud {
    told: Mutex<Vec<String>>,
    likes: Mutex<LikesRead>,
    faults: Mutex<VecDeque<Fault>>,
    gate: Semaphore,
}

impl Cloud {
    fn new(likes: LikesRead) -> Arc<Self> {
        Arc::new(Self {
            told: Mutex::default(),
            likes: Mutex::new(likes),
            faults: Mutex::default(),
            gate: Semaphore::new(OPEN),
        })
    }

    fn fail(&self, fault: Fault) {
        self.faults.lock().unwrap().push_back(fault);
    }

    fn told(&self) -> Vec<String> {
        self.told.lock().unwrap().clone()
    }

    async fn hear(&self, call: String) -> Result<()> {
        self.told.lock().unwrap().push(call);
        self.gate.acquire().await?.forget();
        self.gate.add_permits(1);
        let fault = self.faults.lock().unwrap().pop_front();
        match fault {
            None => Ok(()),
            Some(Fault::Silence) => std::future::pending().await,
            Some(Fault::Challenged) => {
                let check = Challenge {
                    url: "https://check.example".to_owned(),
                    landing: "check.example".to_owned(),
                    domain: "check.example".to_owned(),
                    proof: "passed".to_owned(),
                    script: None,
                    agent: None,
                    provider: "SoundCloud",
                };
                match challenge::pass(check).await {
                    Some(_) => Ok(()),
                    None => Err(Fault::Challenged.error()),
                }
            }
            Some(fault) => Err(fault.error()),
        }
    }
}

#[async_trait::async_trait]
impl PlainLikes for Cloud {
    async fn read_likes(&self, id: &str) -> Result<LikesRead> {
        self.hear(format!("read {id}")).await?;
        Ok(self.likes.lock().unwrap().clone())
    }

    async fn set_liked(&self, id: &str, liked: bool) -> Result<()> {
        self.hear(format!("{id} {liked}")).await
    }
}

struct Desk<'a> {
    rig: Rig<'a>,
    cloud: Arc<Cloud>,
    main: Arc<Main>,
    library: Entity<Library>,
    root: tempfile::TempDir,
}

impl<'a> Desk<'a> {
    fn new(cx: &'a mut TestAppContext) -> Self {
        Self::knowing(LikesRead::All(Vec::new()), cx)
    }

    fn knowing(likes: LikesRead, cx: &'a mut TestAppContext) -> Self {
        cx.executor().allow_parking();
        let mut rig = Rig::new(&[SIDE, "side:soundcloud:2", "b"], SideStatus::Live, cx);
        let main = Main::new();
        let (session, _) = rig.deck.owners();
        session.update(rig.deck.cx, |session, _| {
            session.use_provider(Service::main());
            session.serve(MAIN, main.clone(), Default::default());
        });
        let root = tempfile::tempdir().unwrap();
        let cloud = Cloud::new(likes);
        let library = Self::open(&mut rig, &root);
        let mut desk = Self {
            rig,
            cloud,
            main,
            library,
            root,
        };
        let cloud = desk.cloud.clone();
        desk.owner("ada", cloud);
        desk.wait(SECOND);
        desk.main.forget();
        desk
    }

    fn open(rig: &mut Rig, root: &tempfile::TempDir) -> Entity<Library> {
        let (session, _) = rig.deck.owners();
        let playback = rig.deck.playback.clone();
        let cache = Cache::at(root.path().join("cache.sqlite"));
        let cx = &mut *rig.deck.cx;
        let io = cx.update(|cx| Io::global(cx));
        cx.new(|cx| {
            let mut library = Library::new(session, io, cache, cx);
            library.follow(&playback, cx);
            library
        })
    }

    fn owner(&mut self, owner: &str, cloud: Arc<Cloud>) {
        let (session, _) = self.rig.deck.owners();
        let features = Features::default().with::<dyn PlainLikes>(cloud);
        session.update(self.rig.deck.cx, |session, cx| {
            session.hand_side_over(SLOT, owner, Shop::new(Vec::new()), features, cx)
        });
        self.rig.deck.cx.run_until_parked();
    }

    fn leave(&mut self) {
        let (session, _) = self.rig.deck.owners();
        session.update(self.rig.deck.cx, |session, cx| {
            session.paces.forget(SLOT);
            cx.notify();
        });
    }

    fn act(&mut self, act: impl FnOnce(&mut Library, &mut Context<Library>)) {
        self.library.update(self.rig.deck.cx, act);
        self.rig.deck.cx.run_until_parked();
    }

    fn wait(&mut self, time: Duration) {
        for _ in 0..time.as_millis().div_ceil(100) {
            self.rig.wait(Duration::from_millis(100));
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn look(&mut self) {
        self.rig.wait(Duration::from_millis(10));
        std::thread::sleep(Duration::from_millis(3));
    }

    fn until(&mut self, met: impl Fn(&mut Self) -> bool) {
        for _ in 0..4000 {
            if met(self) {
                return;
            }
            self.look();
        }
        panic!("it never came to that: {:?}", self.cloud.told());
    }

    fn saved(&mut self, id: &str) -> bool {
        self.library
            .read_with(self.rig.deck.cx, |library, _| library.saved(&id.into()))
    }

    fn pending(&mut self, id: &str) -> bool {
        self.library
            .read_with(self.rig.deck.cx, |library, _| library.pending(&id.into()))
    }

    fn takes(&mut self, id: &str) -> bool {
        self.library.read_with(self.rig.deck.cx, |library, cx| {
            library.takes_heart(&id.into(), cx)
        })
    }

    fn kept(&self) -> Vec<String> {
        let cache = Cache::at(self.root.path().join("cache.sqlite"));
        let kept = crate::snapshot::Snapshots::new(cache).likes(SLOT);
        kept.map(|kept| kept.liked).unwrap_or_default()
    }

    fn press(&mut self, id: &str) {
        let track = song(id);
        self.act(|library, cx| library.toggle(track, cx));
    }

    fn answered(&mut self) {
        self.until(|desk| !desk.pending(SIDE));
    }

    fn notes(&mut self) -> Vec<(String, Option<String>)> {
        let toasts = self.rig.deck.cx.update(Toasts::entity);
        toasts.read_with(self.rig.deck.cx, |toasts, _| {
            let shown = toasts.shown().iter();
            shown
                .map(|toast| {
                    (
                        toast.key.to_string(),
                        toast.note.as_ref().map(|it| it.to_string()),
                    )
                })
                .collect()
        })
    }

    fn undo(&mut self) {
        let toasts = self.rig.deck.cx.update(Toasts::entity);
        let run = toasts.read_with(self.rig.deck.cx, |toasts, _| {
            let mut shown = toasts.shown().iter().filter(|it| it.key != "side-liked");
            shown.find_map(|toast| Some((toast.id, toast.action.clone()?)))
        });
        let (id, action) = run.expect("a toast with a button");
        self.rig.deck.cx.update(|cx| {
            action.run(cx);
            Toasts::close(id, cx);
        });
        self.rig.deck.cx.run_until_parked();
    }

    fn quiet_main(&self) {
        let calls = self.main.calls();
        let told: Vec<_> = calls.iter().filter(|it| it.says_something()).collect();
        assert!(told.is_empty(), "{told:?}");
    }
}

#[gpui::test]
fn a_heart_reaches_only_the_service_of_its_song_whatever_the_main_one(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    for (main, _) in SERVICES {
        let mut deck = Deck::new(false, &["first"], cx);
        let (session, settings) = deck.owners();
        let clients = SERVICES.map(|(slug, name)| (slug, name, Main::new()));
        settings.update(deck.cx, |settings, cx| settings.set_all_services(true, cx));
        session.update(deck.cx, |session, cx| {
            let me = UserProfile {
                id: "me".to_owned(),
                display_name: "Me".to_owned(),
                avatar: None,
            };
            session.sign_in_as(Some(me), Features::default());
            for (slug, name, client) in &clients {
                if *slug == main {
                    session.use_provider(Arc::new(Service { name, slug }));
                    session.serve(slug, client.clone(), client.features());
                }
            }
            for (slug, name, client) in &clients {
                if *slug != main && *slug != MAIN {
                    let service = Arc::new(Service { name, slug });
                    session.seat_side(service, SideStatus::Live, Some(Arc::new(Silent)), cx);
                    session.serve_side_with(slug, client.clone(), client.features());
                }
            }
        });
        let root = tempfile::tempdir().unwrap();
        let cache = Cache::at(root.path().join("cache.sqlite"));
        let io = deck.cx.update(|cx| Io::global(cx));
        let library = deck
            .cx
            .new(|cx| Library::new(session.clone(), io, cache, cx));

        for (slug, _, _) in &clients {
            if *slug == MAIN && main != MAIN {
                continue;
            }
            for (_, _, client) in &clients {
                client.forget();
            }
            let track = match *slug == main {
                true => song(NATIVE),
                false => song(NATIVE).into_side(slug),
            };
            let id = track.id.clone().unwrap();
            let done = library.update(deck.cx, |library, cx| library.save_track(track, true, cx));
            for _ in 0..4000 {
                deck.wait(Duration::from_millis(10));
                std::thread::sleep(Duration::from_millis(3));
                if library.read_with(deck.cx, |library, _| !library.pending(&id)) {
                    break;
                }
            }
            assert_eq!(done.now_or_never(), Some(Ok(true)), "{main} {slug}");
            let shown = library.read_with(deck.cx, |library, _| library.saved(&id));
            assert!(shown || *slug == main, "{main} {slug}");
            for (of, _, client) in &clients {
                let calls = client.calls();
                let told: Vec<_> = calls
                    .iter()
                    .filter(|call| call.about.contains(NATIVE))
                    .map(|call| format!("{} {}", call.name, call.about))
                    .collect();
                let expected = match (of == slug, *slug == main) {
                    (true, true) => vec![format!("set_track_saved \"{NATIVE}\" | true")],
                    (true, false) => vec![format!("set_liked \"{NATIVE}\" | true")],
                    (false, _) => Vec::new(),
                };
                assert_eq!(
                    told, expected,
                    "{of} with {main} as the main one, asked of {slug}"
                );
            }
        }
    }
}

#[gpui::test]
fn a_like_shows_at_once_and_is_put_back_when_the_service_refuses(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    assert!(desk.takes(SIDE) && !desk.saved(SIDE));
    desk.cloud.gate.forget_permits(OPEN);
    desk.press(SIDE);
    assert!(desk.saved(SIDE) && desk.pending(SIDE));
    desk.press(SIDE);
    desk.cloud.gate.add_permits(OPEN);
    desk.answered();
    assert!(desk.saved(SIDE));
    assert_eq!(desk.cloud.told(), ["1 true"]);
    let told = ("side-liked".to_owned(), Some("side-liked-note".to_owned()));
    assert!(desk.notes().contains(&told));

    let cases = [
        (Fault::Refused, None),
        (Fault::Offline, Some("side-unreachable")),
        (Fault::SignedOut, Some("side-lapsed")),
        (Fault::Busy, Some("side-resting")),
    ];
    for (fault, note) in cases {
        desk.cloud.fail(fault);
        desk.press("side:soundcloud:2");
        desk.until(|desk| !desk.pending("side:soundcloud:2"));
        assert!(!desk.saved("side:soundcloud:2"), "{fault:?}");
        let told = ("side-like-failed".to_owned(), note.map(str::to_owned));
        assert!(desk.notes().contains(&told), "{fault:?} {:?}", desk.notes());
    }

    let before = desk.cloud.told().len();
    desk.press("side:soundcloud:2");
    assert!(!desk.saved("side:soundcloud:2") && !desk.pending("side:soundcloud:2"));
    assert_eq!(desk.cloud.told().len(), before);
    desk.quiet_main();
}

#[gpui::test]
fn a_taken_back_like_waits_for_its_toast_and_undo_sends_nothing(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.press(SIDE);
    desk.answered();
    desk.press(SIDE);
    assert!(!desk.saved(SIDE) && !desk.pending(SIDE));
    desk.wait(SECOND);
    assert_eq!(desk.cloud.told(), ["1 true"]);
    let keys: Vec<_> = desk.notes().into_iter().map(|(key, _)| key).collect();
    assert!(keys.contains(&"side-unliked".to_owned()), "{keys:?}");
    desk.undo();
    desk.wait(SECOND * 6);
    assert!(desk.saved(SIDE));
    assert_eq!(desk.cloud.told(), ["1 true"]);

    desk.press(SIDE);
    desk.wait(SECOND * 6);
    desk.answered();
    assert!(!desk.saved(SIDE));
    assert_eq!(desk.cloud.told(), ["1 true", "1 false"]);
    desk.quiet_main();
}

#[gpui::test]
fn a_press_belongs_to_the_account_it_was_made_on(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.press(SIDE);
    desk.answered();
    desk.press(SIDE);
    let next = Cloud::new(LikesRead::All(Vec::new()));
    desk.leave();
    desk.owner("bea", next.clone());
    assert!(!desk.saved(SIDE));
    desk.wait(SECOND * 6);
    assert_eq!(desk.cloud.told(), ["1 true"]);
    assert!(next.told().is_empty());

    desk.cloud = next.clone();
    next.gate.forget_permits(OPEN);
    desk.press(SIDE);
    desk.until(|desk| !desk.cloud.told().is_empty());
    let third = Cloud::new(LikesRead::All(Vec::new()));
    desk.owner("cat", third.clone());
    next.gate.add_permits(OPEN);
    desk.wait(SECOND * 3);
    assert!(!desk.saved(SIDE) && !desk.pending(SIDE));
    assert_eq!(next.told(), ["1 true"]);
    assert!(third.told().is_empty());
    desk.quiet_main();
}

#[gpui::test]
fn a_check_opens_only_when_the_listener_asks_for_it(cx: &mut TestAppContext) {
    let _window = crate::challenge::window();
    let mut desk = Desk::new(cx);
    desk.cloud.fail(Fault::Challenged);
    desk.press(SIDE);
    desk.answered();
    assert!(challenge::wanted().is_none());
    assert!(!desk.saved(SIDE));
    let told = (
        "side-like-failed".to_owned(),
        Some("side-checked".to_owned()),
    );
    assert!(desk.notes().contains(&told), "{:?}", desk.notes());

    desk.cloud.fail(Fault::Challenged);
    desk.undo();
    let mut asked = None;
    for _ in 0..4000 {
        desk.look();
        asked = asked.or_else(challenge::wanted);
        if asked.is_some() {
            break;
        }
    }
    let (_, answer) = asked.expect("the check is shown");
    answer.give(Some("passed=1".to_owned()));
    desk.answered();
    assert!(desk.saved(SIDE));
}

#[gpui::test]
fn the_playing_song_is_asked_about_once_and_never_in_a_burst(cx: &mut TestAppContext) {
    let known = LikesRead::All(vec!["2".to_owned()]);
    let mut desk = Desk::knowing(known, cx);
    desk.wait(SECOND * 5);
    assert!(desk.cloud.told().is_empty());
    assert!(!desk.saved("side:soundcloud:2"));

    desk.rig.side_plays(0);
    desk.wait(SECOND * 2);
    assert!(desk.cloud.told().is_empty());
    desk.until(|desk| desk.saved("side:soundcloud:2"));
    assert!(!desk.saved(SIDE));
    assert_eq!(desk.cloud.told(), ["read 1"]);

    desk.rig.deck.act(|playback, cx| playback.next(cx));
    desk.wait(SECOND);
    desk.rig.side_plays(0);
    desk.wait(SECOND * 6);
    assert_eq!(desk.cloud.told(), ["read 1"]);
    desk.quiet_main();
}

#[gpui::test]
fn a_refused_press_leaves_the_heart_to_what_the_service_says(cx: &mut TestAppContext) {
    let mut desk = Desk::knowing(LikesRead::All(vec!["1".to_owned()]), cx);
    desk.cloud.fail(Fault::Refused);
    desk.press(SIDE);
    desk.answered();
    assert!(!desk.saved(SIDE));
    desk.rig.side_plays(0);
    desk.until(|desk| desk.saved(SIDE));
    assert_eq!(desk.cloud.told(), ["1 true", "read 1"]);

    for (read, liked) in [
        (LikesRead::Song(true), true),
        (LikesRead::Song(false), false),
        (LikesRead::Newest(vec!["2".to_owned()]), false),
        (LikesRead::All(vec!["1".to_owned()]), true),
    ] {
        desk.leave();
        desk.wait(SECOND);
        desk.cloud.gate.forget_permits(OPEN);
        desk.press(SIDE);
        desk.act(|library, cx| {
            let now = cx.background_executor().now();
            library.beside.account(SLOT).unwrap().learn("1", read, now);
        });
        assert!(desk.saved(SIDE));
        desk.cloud.fail(Fault::Refused);
        desk.cloud.gate.add_permits(OPEN);
        desk.answered();
        assert_eq!(desk.saved(SIDE), liked);
    }
}

#[gpui::test]
fn an_answer_on_its_way_leaves_a_heart_pressed_meanwhile(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.cloud.gate.forget_permits(OPEN);
    desk.rig.side_plays(0);
    desk.until(|desk| desk.cloud.told() == ["read 1"]);
    desk.press(SIDE);
    desk.cloud.gate.add_permits(OPEN);
    desk.until(|desk| desk.cloud.told().len() == 2);
    desk.answered();
    desk.wait(SECOND);
    assert!(desk.saved(SIDE));
    assert_eq!(desk.cloud.told(), ["read 1", "1 true"]);
}

#[gpui::test]
fn likes_are_kept_for_the_next_start_and_only_for_their_account(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.press(SIDE);
    desk.answered();
    desk.until(|desk| desk.kept() == ["1"]);

    desk.library = Desk::open(&mut desk.rig, &desk.root);
    desk.until(|desk| desk.saved(SIDE));
    assert_eq!(desk.cloud.told(), ["1 true"]);

    desk.owner("bea", Cloud::new(LikesRead::All(Vec::new())));
    assert!(!desk.saved(SIDE));
    desk.until(|desk| desk.kept().is_empty());
    desk.library = Desk::open(&mut desk.rig, &desk.root);
    desk.wait(SECOND * 2);
    assert!(!desk.saved(SIDE));
}

#[gpui::test]
fn no_heart_is_left_with_the_switch_off(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.press(SIDE);
    desk.answered();
    desk.press(SIDE);
    let (_, settings) = desk.rig.deck.owners();
    settings.update(desk.rig.deck.cx, |settings, cx| {
        settings.set_all_services(false, cx);
        cx.notify();
    });
    desk.wait(SECOND * 6);
    assert!(!desk.takes(SIDE) && !desk.saved(SIDE) && !desk.pending(SIDE));
    assert_eq!(desk.cloud.told(), ["1 true"]);
    desk.press(SIDE);
    desk.act(|library, cx| library.save_tracks(vec![song(SIDE)], true, cx));
    desk.wait(SECOND * 2);
    assert_eq!(desk.cloud.told(), ["1 true"]);
    desk.quiet_main();
}

#[gpui::test]
fn a_selection_of_both_services_is_liked_on_each_one_song_at_a_time(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    let songs = [SIDE, "b", "side:soundcloud:2"].map(song).to_vec();
    desk.cloud.gate.forget_permits(OPEN);
    desk.act(|library, cx| library.save_tracks(songs.clone(), true, cx));
    desk.until(|desk| desk.cloud.told().len() == 1);
    desk.wait(SECOND * 3);
    assert_eq!(desk.cloud.told().len(), 1);
    desk.cloud.gate.add_permits(OPEN);
    desk.until(|desk| desk.cloud.told().len() == 2);
    let liked = |desk: &Desk| {
        let mut calls = desk.main.calls();
        calls.retain(|it| it.name == "set_track_saved");
        calls
    };
    desk.until(|desk| !liked(desk).is_empty());
    let told = liked(&desk);
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].about, "\"b\" | true");

    desk.answered();
    desk.wait(SECOND);
    desk.act(|library, cx| library.save_tracks(songs[..1].to_vec(), false, cx));
    let keys: Vec<_> = desk.notes().into_iter().map(|(key, _)| key).collect();
    assert!(keys.contains(&"side-unliked".to_owned()), "{keys:?}");
}

#[gpui::test]
fn a_song_the_service_calls_unliked_leaves_the_shared_list_too(cx: &mut TestAppContext) {
    for (read, gone) in [
        (LikesRead::Song(false), 1),
        (LikesRead::All(vec!["2".to_owned()]), 1),
        (LikesRead::Newest(vec!["2".to_owned()]), 0),
        (LikesRead::Song(true), 0),
    ] {
        let case = format!("{read:?}");
        let mut desk = Desk::knowing(read, cx);
        let told = std::rc::Rc::new(std::cell::Cell::new(0));
        let library = desk.library.clone();
        desk.rig.deck.cx.update(|cx| {
            let told = told.clone();
            cx.subscribe(&library, move |_, heart: &SideHeart, _| {
                assert_eq!((heart.stage, heart.liked), (HeartStage::Told, false));
                assert_eq!(heart.track.id, Some(SIDE.into()));
                told.set(told.get() + 1);
            })
            .detach();
        });
        desk.rig.side_plays(0);
        desk.until(|desk| !desk.cloud.told().is_empty());
        desk.wait(SECOND);
        assert_eq!(told.get(), gone, "{case}");
    }
}
