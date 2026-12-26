use std::sync::Arc;
use std::time::Duration;

use gpui::{AppContext as _, Entity, TestAppContext};
use logic::transfer::Rhythm;
use logic::transfer::shop::{Fault, Shop, numbered};
use music::features::{PlaylistBatch, PlaylistLimit};
use music::{
    Features, InputSource, ItemId, MusicProvider, PromptSink, ProviderSession, Shape, SignIn,
    UserProfile,
};
use storage::Database;

use super::*;
use crate::AppSettings;

const QUICK: Rhythm = Rhythm {
    lanes: 2,
    gap: Duration::ZERO,
    first_wait: Duration::from_millis(1),
    longest_wait: Duration::from_millis(2),
    busy_tries: 2,
    offline_tries: 1,
    settle: Duration::from_millis(1),
    patience: Duration::from_secs(5),
};

struct Service {
    slug: &'static str,
    shop: Arc<Shop>,
    batch: usize,
    limit: Option<usize>,
    stored: bool,
}

impl Service {
    fn features(&self) -> Features {
        let features = Features::default().fact(PlaylistBatch(self.batch));
        match self.limit {
            Some(limit) => features.fact(PlaylistLimit(limit)),
            None => features,
        }
    }
}

struct Silent;

impl music::PlaybackFactory for Silent {
    fn start(
        &self,
        _: music::PlaybackConfig,
    ) -> (Box<dyn music::Player>, Box<dyn music::PlaybackEvents>) {
        panic!("a transfer plays nothing")
    }
}

#[async_trait::async_trait]
impl MusicProvider for Service {
    fn name(&self) -> &'static str {
        self.slug
    }

    fn slug(&self) -> &'static str {
        self.slug
    }

    fn sign_in_options(&self) -> Vec<SignIn> {
        Vec::new()
    }

    fn stored(&self) -> bool {
        self.stored
    }

    async fn restore(&self) -> anyhow::Result<Option<ProviderSession>> {
        Ok(Some(ProviderSession {
            profile: UserProfile {
                id: "me".into(),
                display_name: "Me".into(),
                avatar: None,
            },
            api: self.shop.clone(),
            playback: Arc::new(Silent),
            shape: Shape::Saved,
            authenticated: true,
            features: self.features(),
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

struct Bench {
    transfer: Entity<Transfer>,
    session: Entity<Session>,
    library: Entity<Library>,
    io: Io,
    mine: Arc<Shop>,
    theirs: Arc<Shop>,
    database: Database,
    _root: tempfile::TempDir,
}

impl Bench {
    fn new(songs: usize, batch: usize, cx: &mut TestAppContext) -> Self {
        Self::limited(songs, batch, None, cx)
    }

    fn limited(songs: usize, batch: usize, limit: Option<usize>, cx: &mut TestAppContext) -> Self {
        rustls::crypto::ring::default_provider()
            .install_default()
            .ok();
        cx.executor().allow_parking();
        let root = tempfile::tempdir().unwrap();
        let io = Io::new().unwrap();
        cx.update(|cx| cx.set_global(io.clone()));
        let mine = Shop::new(Vec::new());
        mine.shelves.lock().unwrap().playlists.push((
            "source".into(),
            "Road trip".into(),
            Vec::new(),
        ));
        let mine = Arc::new(Shop {
            listed: numbered("s", songs),
            ..Arc::into_inner(mine).unwrap()
        });
        let theirs = Shop::new(numbered("t", songs));
        let service = |slug, shop: &Arc<Shop>, stored| {
            Arc::new(Service {
                slug,
                shop: shop.clone(),
                batch,
                limit,
                stored,
            })
        };
        let from = service("from", &mine, true);
        let to = service("to", &theirs, true);
        let away = service("away", &theirs, false);
        let deezer = service("deezer", &theirs, true);
        let files = service("files", &theirs, false);
        let settings = cx.new(|_| AppSettings::scratch(root.path()));
        let session = cx.new(|cx| {
            Session::new(
                vec![from.clone(), to, away, deezer],
                files,
                settings,
                io.clone(),
                cx,
            )
        });
        session.update(cx, |session, _| {
            session.serve("from", mine.clone(), from.features())
        });
        let library = cx.new(|cx| {
            let cache = storage::Cache::at(root.path().join("cache.sqlite"));
            Library::new(session.clone(), io.clone(), cache, cx)
        });
        let database = Database::at(root.path().join("jobs.sqlite"));
        let transfer = Self::fresh(&session, &library, &database, &io, cx);
        Self {
            transfer,
            session,
            library,
            io,
            mine,
            theirs,
            database,
            _root: root,
        }
    }

    fn fresh(
        session: &Entity<Session>,
        library: &Entity<Library>,
        database: &Database,
        io: &Io,
        cx: &mut TestAppContext,
    ) -> Entity<Transfer> {
        cx.new(|cx| {
            Transfer::paced(
                session.clone(),
                library.clone(),
                database.clone(),
                io.clone(),
                QUICK,
                cx,
            )
        })
    }

    fn restart(&mut self, cx: &mut TestAppContext) {
        let gate = self.transfer.update(cx, |transfer, _| {
            transfer.task = None;
            transfer.gate.clone()
        });
        while gate.try_lock().is_err() {
            cx.run_until_parked();
            std::thread::sleep(Duration::from_millis(1));
        }
        self.transfer = Self::fresh(&self.session, &self.library, &self.database, &self.io, cx);
    }

    fn update(
        &self,
        cx: &mut TestAppContext,
        change: impl FnOnce(&mut Transfer, &mut Context<Transfer>),
    ) {
        self.transfer.update(cx, change);
    }

    fn start(&self, cx: &mut TestAppContext) {
        self.update(cx, |transfer, cx| {
            let source = TransferSource::Playlist {
                id: ItemId::provider("source"),
                name: "Road trip".into(),
            };
            transfer.start(source, cx);
            let target = transfer.targets()[0].clone();
            transfer.aim(target, cx);
        });
    }

    fn stage(&self, cx: &mut TestAppContext) -> Option<TransferStage> {
        self.transfer
            .read_with(cx, |transfer, _| transfer.stage().cloned())
    }

    fn until(&self, cx: &mut TestAppContext, met: impl Fn(&Transfer) -> bool) {
        let start = std::time::Instant::now();
        while start.elapsed() < Duration::from_secs(60) {
            cx.run_until_parked();
            if self.transfer.read_with(cx, |transfer, _| met(transfer)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("still {:?}", self.stage(cx));
    }

    fn reviewed(&self, cx: &mut TestAppContext) {
        self.until(cx, |transfer| {
            transfer.stage() == Some(&TransferStage::Review)
        });
    }

    fn finished(&self, cx: &mut TestAppContext) {
        self.until(cx, |transfer| {
            matches!(transfer.stage(), Some(TransferStage::Done(_)))
        });
    }

    fn copied(&self) -> Vec<String> {
        self.theirs.holds("made-0")
    }

    fn wanted(songs: usize) -> Vec<String> {
        (0..songs).map(|at| format!("t{at}")).collect()
    }
}

#[gpui::test]
fn only_other_signed_in_services_are_offered(cx: &mut TestAppContext) {
    let bench = Bench::new(1, 1, cx);
    bench.update(cx, |transfer, cx| {
        let liked = TransferSource::Liked {
            shelf: Shelf::Streaming,
            name: "Liked".into(),
        };
        transfer.start(liked, cx);
        let slugs: Vec<&str> = transfer
            .targets()
            .iter()
            .map(|target| target.slug.as_ref())
            .collect();
        assert_eq!(slugs, ["to"]);
    });
}

#[gpui::test]
fn the_copy_waits_for_the_listener_and_then_keeps_the_order(cx: &mut TestAppContext) {
    let bench = Bench::new(12, 5, cx);
    bench.start(cx);
    bench.reviewed(cx);
    assert_eq!(bench.theirs.count("create"), 0);
    assert_eq!(bench.theirs.count("add"), 0);
    bench.update(cx, |transfer, cx| {
        assert_eq!(transfer.progress(), (12, 12));
        transfer.leave_out(3, cx);
        transfer.confirm("Road trip", cx);
    });
    bench.finished(cx);
    let mut wanted = Bench::wanted(12);
    wanted.remove(3);
    assert_eq!(bench.copied(), wanted);
    assert_eq!(bench.mine.count("add"), 0);
    assert_eq!(bench.mine.count("create"), 0);
    let store = Store::new(bench.database.clone());
    bench.until(cx, |_| store.read().unwrap().is_none());
}

#[gpui::test]
fn a_playlist_that_cannot_hold_every_song_takes_the_first_ones(cx: &mut TestAppContext) {
    let bench = Bench::limited(6, 3, Some(4), cx);
    bench.start(cx);
    bench.reviewed(cx);
    bench.update(cx, |transfer, cx| {
        assert_eq!(transfer.playlist_limit(), Some(4));
        transfer.leave_out(1, cx);
        transfer.confirm("Road trip", cx);
        assert_eq!(transfer.progress().1, 4);
    });
    bench.finished(cx);
    assert_eq!(bench.copied(), ["t0", "t2", "t3", "t4"]);
}

#[gpui::test]
fn cancelling_the_search_writes_nothing(cx: &mut TestAppContext) {
    let bench = Bench::new(200, 5, cx);
    bench.start(cx);
    bench.until(cx, |transfer| transfer.progress().0 > 0);
    bench.update(cx, |transfer, cx| transfer.stop(cx));
    assert_eq!(bench.stage(cx), None);
    cx.run_until_parked();
    std::thread::sleep(Duration::from_millis(30));
    let asked = bench.theirs.count("search");
    std::thread::sleep(Duration::from_millis(30));
    assert_eq!(bench.theirs.count("search"), asked);
    assert_eq!(bench.theirs.count("create"), 0);
}

#[gpui::test]
fn a_stopped_copy_goes_on_from_where_it_was(cx: &mut TestAppContext) {
    let bench = Bench::new(60, 1, cx);
    bench.start(cx);
    bench.reviewed(cx);
    bench.update(cx, |transfer, cx| transfer.confirm("Road trip", cx));
    bench.until(cx, |transfer| transfer.progress().0 > 3);
    let stopped = TransferStage::Paused(TransferProblem::Stopped);
    bench.update(cx, |transfer, cx| {
        for _ in 0..2 {
            transfer.stop(cx);
            assert_eq!(transfer.stage(), Some(&stopped));
            assert!(transfer.place.is_none());
            transfer.resume(cx);
            assert_eq!(transfer.stage(), Some(&TransferStage::Opening));
        }
    });
    bench.finished(cx);
    assert_eq!(bench.copied(), Bench::wanted(60));
    assert_eq!(bench.theirs.count("create"), 1);
}

#[gpui::test]
fn a_lost_connection_pauses_and_a_resume_adds_nothing_twice(cx: &mut TestAppContext) {
    let bench = Bench::new(10, 1, cx);
    bench
        .theirs
        .fail("add", [None, None, Some(Fault::LostAnswer)]);
    bench.theirs.fail("read", [Some(Fault::Offline); 4]);
    bench.start(cx);
    bench.reviewed(cx);
    bench.update(cx, |transfer, cx| transfer.confirm("Road trip", cx));
    bench.until(cx, |transfer| {
        transfer.stage() == Some(&TransferStage::Paused(TransferProblem::Offline))
    });
    bench.theirs.shelves.lock().unwrap().faults.clear();
    bench.update(cx, |transfer, cx| transfer.resume(cx));
    bench.finished(cx);
    assert_eq!(bench.copied(), Bench::wanted(10));
}

#[gpui::test]
fn a_pause_names_the_service_that_failed(cx: &mut TestAppContext) {
    let bench = Bench::new(3, 1, cx);
    let signed_out = TransferStage::Paused(TransferProblem::SignedOut);
    let named = |transfer: &Transfer, cx: &App| transfer.troubled(cx).unwrap().name;
    bench.mine.fail("read", [Some(Fault::SignedOut); 4]);
    bench.start(cx);
    bench.until(cx, |transfer| transfer.stage() == Some(&signed_out));
    bench.mine.shelves.lock().unwrap().faults.clear();
    bench.update(cx, |transfer, cx| {
        assert_eq!(named(transfer, cx).as_ref(), "from");
        transfer.resume(cx);
    });
    bench.reviewed(cx);
    bench.theirs.fail("list", [Some(Fault::SignedOut); 4]);
    bench.update(cx, |transfer, cx| transfer.confirm("Road trip", cx));
    bench.until(cx, |transfer| transfer.stage() == Some(&signed_out));
    bench.update(cx, |transfer, cx| {
        assert_eq!(named(transfer, cx).as_ref(), "to");
    });
}

#[gpui::test]
fn a_copy_cut_short_by_a_restart_is_offered_again(cx: &mut TestAppContext) {
    let mut bench = Bench::new(40, 1, cx);
    bench.start(cx);
    bench.reviewed(cx);
    bench.update(cx, |transfer, cx| transfer.confirm("Road trip", cx));
    bench.until(cx, |transfer| transfer.progress().0 > 3);
    bench.restart(cx);
    bench.until(cx, |transfer| {
        transfer.stage() == Some(&TransferStage::Paused(TransferProblem::Interrupted))
    });
    bench.update(cx, |transfer, cx| {
        assert_eq!(transfer.title().as_ref(), "Road trip");
        transfer.resume(cx);
    });
    bench.finished(cx);
    assert_eq!(bench.copied(), Bench::wanted(40));
    assert_eq!(bench.theirs.count("create"), 1);
}

#[gpui::test]
fn a_copy_done_out_of_sight_keeps_saying_that_a_song_was_left_out(cx: &mut TestAppContext) {
    let bench = Bench::new(4, 1, cx);
    bench.theirs.shelves.lock().unwrap().bad.push("t2".into());
    bench.start(cx);
    bench.reviewed(cx);
    bench.update(cx, |transfer, cx| {
        transfer.confirm("Road trip", cx);
        transfer.hide(cx);
    });
    bench.finished(cx);
    cx.executor().advance_clock(Duration::from_secs(60));
    cx.run_until_parked();
    let toasts = cx.update(Toasts::entity);
    toasts.read_with(cx, |toasts, _| {
        assert!(
            toasts
                .shown()
                .iter()
                .any(|toast| toast.outcome == Outcome::Warning && toast.count == Some(1))
        );
    });
}

#[gpui::test]
fn a_second_copy_waits_for_the_first(cx: &mut TestAppContext) {
    let bench = Bench::new(3, 1, cx);
    bench.start(cx);
    bench.reviewed(cx);
    bench.update(cx, |transfer, cx| {
        transfer.hide(cx);
        assert!(!transfer.shown());
        let other = TransferSource::Playlist {
            id: ItemId::provider("other"),
            name: "Other".into(),
        };
        transfer.start(other, cx);
        assert!(transfer.shown());
        assert_eq!(transfer.title().as_ref(), "Road trip");
        assert_eq!(transfer.stage(), Some(&TransferStage::Review));
    });
}
