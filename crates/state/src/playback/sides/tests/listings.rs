use logic::transfer::shop::{Fault, Shop};
use music::MediaKind;

use super::*;
use crate::side_audit::main_service::{MAIN, Main, Service as MainService};
use crate::side_pages::tests::{Stand, offers};

struct Counter<'a> {
    rig: Rig<'a>,
    main: Arc<Main>,
    cloud: Arc<Stand>,
    tube: Arc<Stand>,
}

fn listing(kind: MediaKind, slot: &str, id: &str) -> SideListing {
    SideListing {
        at: SideId {
            slot: slot.into(),
            id: id.to_owned(),
        },
        kind,
        name: "List".to_owned(),
        owner: String::new(),
        cover: None,
        count: 0,
        year: 0,
        release: None,
        owned: true,
    }
}

impl<'a> Counter<'a> {
    fn new(cx: &'a mut TestAppContext) -> Self {
        cx.executor().allow_parking();
        let songs = ["a", "side:youtube:77", "b"];
        let mut rig = Rig::new(&songs, SideStatus::Live, cx);
        let main = Main::new();
        let (cloud, tube) = (Stand::new(SLOT), Stand::new(OTHER));
        let (session, _) = rig.deck.owners();
        session.update(rig.deck.cx, |session, cx| {
            session.use_provider(MainService::main());
            session.serve(MAIN, main.clone(), Default::default());
            for (slot, stand) in [(SLOT, &cloud), (OTHER, &tube)] {
                session.serve_side_with(slot, Shop::new(Vec::new()), offers(stand));
            }
            cx.notify();
        });
        rig.wait(SECOND);
        main.forget();
        Self {
            rig,
            main,
            cloud,
            tube,
        }
    }

    fn act(&mut self, act: impl FnOnce(&mut Playback, &mut Context<Playback>)) {
        self.rig.deck.act(act);
    }

    fn until(&mut self, met: impl Fn(&mut Self) -> bool) {
        let end = std::time::Instant::now() + Duration::from_secs(60);
        while !met(self) {
            assert!(std::time::Instant::now() < end, "it never came");
            self.rig.wait(Duration::from_millis(100));
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn engaged(&mut self, at: &SideId) -> bool {
        let playback = self.rig.deck.playback.clone();
        let read = |playback: &Playback, _: &App| playback.listing_engaged(at);
        self.rig.deck.cx.read_entity(&playback, read)
    }

    fn quiet_main(&self) {
        let calls = self.main.calls();
        let told: Vec<_> = calls.iter().filter(|it| it.says_something()).collect();
        assert!(told.is_empty(), "{told:?}");
    }
}

#[gpui::test]
fn a_list_starts_with_its_first_part_and_the_rest_follows(cx: &mut TestAppContext) {
    let mut desk = Counter::new(cx);
    let list = listing(MediaKind::Playlist, SLOT, "7");
    desk.act(|playback, cx| {
        playback.play_listing(&list, cx);
        playback.toggle_listing(&list, cx);
    });
    assert!(desk.engaged(&list.at));
    desk.until(|desk| desk.rig.queue().len() == 50);
    assert_eq!(desk.rig.now(), Some("side:soundcloud:0".into()));
    assert_eq!(desk.cloud.made(), ["songs 7"]);
    desk.until(|desk| desk.rig.queue().len() == 200);
    desk.rig.wait(SECOND * 3);
    assert_eq!(desk.cloud.made(), ["songs 7", "more 1", "more 2", "more 3"]);
    let whole: Vec<String> = (0..200).map(|at| format!("side:soundcloud:{at}")).collect();
    assert_eq!(desk.rig.queue(), whole);
    assert!(desk.rig.toasts().contains(&"side-cut".to_owned()));
    assert!(desk.engaged(&list.at));
    assert!(desk.tube.made().is_empty());
    desk.quiet_main();
}

#[gpui::test]
fn another_start_and_a_cleared_queue_end_the_filling(cx: &mut TestAppContext) {
    let mut desk = Counter::new(cx);
    let list = listing(MediaKind::Playlist, SLOT, "7");
    desk.act(|playback, cx| playback.play_listing(&list, cx));
    desk.until(|desk| desk.rig.queue().len() >= 50);
    desk.act(|playback, cx| playback.clear_queued(cx));
    desk.rig.wait(SECOND * 5);
    assert_eq!(desk.rig.queue(), ["side:soundcloud:0"]);

    desk.act(|playback, cx| playback.play_listing(&list, cx));
    desk.until(|desk| desk.rig.queue().len() >= 50);
    desk.act(|playback, cx| playback.start(vec![song("a"), song("b")], 0, None, cx));
    desk.rig.wait(SECOND * 5);
    assert_eq!(desk.rig.queue(), ["a", "b"]);
    assert!(!desk.engaged(&list.at));

    desk.act(|playback, cx| {
        playback.play_listing(&list, cx);
        playback.start(vec![song("b")], 0, None, cx);
    });
    desk.rig.wait(SECOND * 5);
    assert_eq!(desk.rig.queue(), ["b"]);
    desk.quiet_main();
}

#[gpui::test]
fn a_list_is_queued_next_or_after_from_its_own_account(cx: &mut TestAppContext) {
    let mut desk = Counter::new(cx);
    let (cloud, tube) = (
        listing(MediaKind::Album, SLOT, "9"),
        listing(MediaKind::Album, OTHER, "9"),
    );
    desk.act(|playback, cx| playback.enqueue_listing(&tube, QueuePlacement::End, cx));
    desk.until(|desk| desk.rig.queue().len() == 6);
    desk.act(|playback, cx| playback.enqueue_listing(&cloud, QueuePlacement::Next, cx));
    desk.until(|desk| desk.rig.queue().len() == 9);
    let queue = desk.rig.queue();
    assert_eq!(queue[0], "a");
    assert_eq!(
        queue[1..4],
        [
            "side:soundcloud:0",
            "side:soundcloud:1",
            "side:soundcloud:2"
        ]
    );
    assert_eq!(
        queue[4..7],
        ["side:youtube:0", "side:youtube:1", "side:youtube:2"]
    );
    assert_eq!(desk.cloud.made(), ["album 9"]);
    assert_eq!(desk.tube.made(), ["album 9"]);
    desk.quiet_main();
}

#[gpui::test]
fn a_list_that_cannot_be_read_leaves_the_queue_and_says_why(cx: &mut TestAppContext) {
    let mut desk = Counter::new(cx);
    let list = listing(MediaKind::Playlist, SLOT, "7");
    let before = desk.rig.queue();
    desk.cloud.fails([Some(Fault::Offline)]);
    desk.act(|playback, cx| playback.play_listing(&list, cx));
    desk.until(|desk| desk.rig.toasts().contains(&"side-unreachable".to_owned()));
    assert!(!desk.engaged(&list.at));
    assert_eq!(desk.rig.queue(), before);

    let (_, settings) = desk.rig.deck.owners();
    settings.update(desk.rig.deck.cx, |settings, cx| {
        settings.set_all_services(false, cx)
    });
    desk.rig.wait(SECOND);
    let asked = desk.cloud.made().len();
    desk.act(|playback, cx| {
        playback.play_listing(&list, cx);
        playback.enqueue_listing(&list, QueuePlacement::End, cx);
    });
    desk.rig.wait(SECOND * 3);
    assert_eq!(desk.cloud.made().len(), asked);
    assert!(desk.rig.toasts().contains(&CLOSED.to_owned()));
    desk.quiet_main();
}
