use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use anyhow::Result;
use async_trait::async_trait;
use gpui::{AppContext as _, Entity, Subscription, TestAppContext};
use logic::transfer::shop::Shop;
use music::kept::Away;
use music::{
    Features, InputSource, ItemId, MusicProvider, PlaybackConfig, PlaybackEvents, PlaybackFactory,
    Player, Playlist, PromptSink, ProviderSession, Shape, SignIn, Track, TrackId, UserProfile,
};
use state::{
    Addition, AppSettings, Detail, Hit, Io, Library, RadioStations, Search, Session, SessionState,
    Shelf,
};
use storage::{Cache, Database};

mod mosaics;

const MAIN: &str = "spotify";
const SIDE: &str = "soundcloud";
const TUBE: &str = "youtube";
const FILE: &str = "file";

static ONE_SCAN: Mutex<()> = Mutex::new(());

fn alone() -> MutexGuard<'static, ()> {
    ONE_SCAN.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Silent;

impl PlaybackFactory for Silent {
    fn start(&self, _: PlaybackConfig) -> (Box<dyn Player>, Box<dyn PlaybackEvents>) {
        panic!("nothing plays here")
    }
}

struct Service {
    slug: &'static str,
    stored: AtomicBool,
    shop: Arc<Shop>,
}

impl Service {
    fn new(slug: &'static str) -> Arc<Self> {
        Arc::new(Self {
            slug,
            stored: AtomicBool::new(true),
            shop: Shop::new(vec![song(slug, "7"), song(slug, slug)]),
        })
    }

    fn session(&self) -> ProviderSession {
        ProviderSession {
            profile: UserProfile {
                id: "me".to_owned(),
                display_name: "Me".to_owned(),
                avatar: None,
            },
            api: self.shop.clone(),
            playback: Arc::new(Silent),
            shape: Shape::Saved,
            authenticated: true,
            features: Features::default(),
        }
    }
}

#[async_trait]
impl MusicProvider for Service {
    fn name(&self) -> &'static str {
        self.slug
    }

    fn slug(&self) -> &'static str {
        self.slug
    }

    fn plays_beside(&self) -> bool {
        self.slug != MAIN
    }

    fn sign_in_options(&self) -> Vec<SignIn> {
        vec![SignIn::Default]
    }

    fn stored(&self) -> bool {
        self.stored.load(Ordering::SeqCst)
    }

    async fn restore(&self) -> Result<Option<ProviderSession>> {
        Ok(self.stored().then(|| self.session()))
    }

    async fn sign_in(&self, _: SignIn, _: PromptSink, _: InputSource) -> Result<ProviderSession> {
        self.stored.store(true, Ordering::SeqCst);
        Ok(self.session())
    }

    fn sign_out(&self) {
        self.stored.store(false, Ordering::SeqCst);
    }
}

struct Run {
    root: PathBuf,
    settings: Entity<AppSettings>,
    session: Entity<Session>,
    library: Entity<Library>,
    page: Entity<Detail>,
    strays: Rc<RefCell<Vec<String>>>,
    _watch: Subscription,
}

fn song(slug: &str, id: &str) -> Track {
    Track {
        id: Some(TrackId::from(id)),
        name: format!("{slug} {id}"),
        playable: true,
        artists: "Someone".into(),
        album: "Album".into(),
        duration: Duration::from_secs(180),
        ..Track::default()
    }
}

fn strays(session: &Session, tracks: &[Track]) -> Vec<String> {
    let main = session.provider_slug().unwrap_or_default();
    let astray = |track: &&Track| {
        let slot = match track.id.as_ref() {
            Some(TrackId::Provider(_)) => main,
            Some(TrackId::Side(side)) => &side.slot,
            _ => return false,
        };
        !track.name.starts_with(slot)
    };
    tracks
        .iter()
        .filter(astray)
        .map(|track| format!("{:?} is {} under {main}", track.id, track.name))
        .collect()
}

fn write_song(path: &Path) {
    let samples: Vec<u8> = (0..16_000_u32)
        .flat_map(|at| ((at * 7 % 997) as i16).to_le_bytes())
        .collect();
    let size = samples.len() as u32;
    let mut bytes = Vec::new();
    bytes.extend(b"RIFF");
    bytes.extend((36 + size).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16_u32.to_le_bytes());
    for half in [1_u16, 1] {
        bytes.extend(half.to_le_bytes());
    }
    bytes.extend(8_000_u32.to_le_bytes());
    bytes.extend(16_000_u32.to_le_bytes());
    for half in [2_u16, 16] {
        bytes.extend(half.to_le_bytes());
    }
    bytes.extend(b"data");
    bytes.extend(size.to_le_bytes());
    bytes.extend(samples);
    std::fs::write(path, bytes).unwrap();
}

impl Run {
    fn start(root: &Path, services: &[Arc<Service>], cx: &mut TestAppContext) -> Self {
        let run = Self::launch(root, services, cx);
        run.led_by(MAIN, cx);
        run
    }

    fn launch(root: &Path, services: &[Arc<Service>], cx: &mut TestAppContext) -> Self {
        rustls::crypto::ring::default_provider()
            .install_default()
            .ok();
        cx.executor().allow_parking();
        let io = Io::new().unwrap();
        cx.update(|cx| cx.set_global(io.clone()));
        let settings = cx.new(|_| AppSettings::scratch(root));
        let folder = root.join("music");
        settings.update(cx, |settings, cx| {
            settings.set_all_services(true, cx);
            settings.set_provider(Some(MAIN), cx);
            let folders = folder.exists().then_some(folder);
            settings.set_local_folders(folders.into_iter().collect(), cx);
        });
        let cache = Cache::at(root.join("cache.sqlite"));
        let files = local::LocalProvider::new(
            root.join("cache"),
            Database::at(root.join("state.sqlite")),
            cache.clone(),
        );
        let files = Arc::new(files.sizing_covers(crate::sized_cover));
        let services = services
            .iter()
            .map(|service| service.clone() as Arc<dyn MusicProvider>)
            .collect();
        let session = cx.new(|cx| Session::new(services, files, settings.clone(), io.clone(), cx));
        let library = cx.new(|cx| Library::new(session.clone(), io.clone(), cache, cx));
        let page = cx.new(|cx| Detail::new(session.clone(), library.clone(), io, cx));
        let found = Rc::<RefCell<Vec<String>>>::default();
        let (noted, watched) = (found.clone(), session.clone());
        let watch = cx.update(|cx| {
            cx.observe(&page, move |page, cx| {
                let seen = strays(watched.read(cx), page.read(cx).tracks());
                noted.borrow_mut().extend(seen);
            })
        });
        session.update(cx, |session, cx| session.restore(cx));
        Self {
            root: root.to_owned(),
            settings,
            session,
            library,
            page,
            strays: found,
            _watch: watch,
        }
    }

    fn until(
        &self,
        what: &str,
        cx: &mut TestAppContext,
        done: impl Fn(&Self, &mut TestAppContext) -> bool,
    ) {
        let started = Instant::now();
        loop {
            cx.run_until_parked();
            if done(self, cx) {
                assert_eq!(*self.strays.borrow(), [""; 0], "{what}");
                return;
            }
            assert!(
                started.elapsed() < Duration::from_secs(60),
                "{what}: {:?}, rows {:?}",
                self.shown(cx),
                self.rows()
            );
            std::thread::sleep(Duration::from_millis(2));
            cx.executor().advance_clock(Duration::from_millis(100));
        }
    }

    fn led_by(&self, slug: &str, cx: &mut TestAppContext) {
        self.until(slug, cx, |run, cx| {
            run.session.read_with(cx, |session, _| {
                matches!(session.state(), SessionState::SignedIn(_))
                    && session.provider_slug() == Some(slug)
            })
        });
    }

    fn shown(&self, cx: &mut TestAppContext) -> Vec<(String, bool)> {
        self.page.read_with(cx, |page, _| {
            page.tracks()
                .iter()
                .map(|track| {
                    let id = track.id.as_ref().unwrap();
                    let id = match id.is_local() {
                        true => FILE.to_owned(),
                        false => id.to_string(),
                    };
                    (id, track.playable)
                })
                .collect()
        })
    }

    fn shows(&self, what: &str, wanted: &[(&str, bool)], cx: &mut TestAppContext) {
        let wanted: Vec<_> = wanted
            .iter()
            .map(|(id, playable)| ((*id).to_owned(), *playable))
            .collect();
        self.until(what, cx, |run, cx| {
            let count = run.library.read_with(cx, |library, _| {
                let playlist = listed(library).find(|it| it.name == "Road");
                playlist.map(|playlist| playlist.track_count as usize)
            });
            run.shown(cx) == wanted && count == Some(wanted.len())
        });
    }

    fn away(&self, id: &str, cx: &mut TestAppContext) -> Option<Away> {
        self.session
            .read_with(cx, |session, _| session.away(&TrackId::from(id)))
    }

    fn rows(&self) -> Vec<String> {
        let connection = Database::at(self.root.join("state.sqlite")).open().unwrap();
        let mut query = connection
            .prepare("SELECT track_id FROM playlist_tracks ORDER BY playlist_id, position")
            .unwrap();
        let rows = query.query_map([], |row| row.get::<_, String>(0)).unwrap();
        rows.map(|row| {
            let row = row.unwrap();
            match TrackId::from(&row).is_local() {
                true => FILE.to_owned(),
                false => row,
            }
        })
        .collect()
    }

    fn has_files(&self, cx: &mut TestAppContext) {
        self.until("the files are open", cx, |run, cx| {
            run.session
                .read_with(cx, |session, _| session.local_client().is_some())
        });
    }

    fn opens(&self, cx: &mut TestAppContext) -> ItemId {
        self.has_files(cx);
        self.until("the playlist is listed", cx, |run, cx| {
            run.library
                .read_with(cx, |library, _| listed(library).any(|it| it.name == "Road"))
        });
        let id = self.library.read_with(cx, |library, _| {
            let playlist = listed(library).find(|it| it.name == "Road");
            playlist.unwrap().id.clone()
        });
        self.page.update(cx, |page, cx| page.open_playlist(&id, cx));
        id
    }

    fn switches(&self, on: bool, cx: &mut TestAppContext) {
        self.settings
            .update(cx, |settings, cx| settings.set_all_services(on, cx));
    }

    fn makes(&self, songs: Vec<Track>, cx: &mut TestAppContext) {
        self.has_files(cx);
        let songs = self
            .session
            .read_with(cx, |session, _| Addition::songs(songs, session));
        self.library.update(cx, |library, cx| {
            library.create_playlist("Road".to_owned(), songs, Shelf::Local, cx)
        });
    }
}

fn listed(library: &Library) -> impl Iterator<Item = &Playlist> {
    library.state(Shelf::Local).playlists().iter()
}

fn asked_nothing_foreign(services: &[Arc<Service>]) {
    for service in services {
        let shelves = service.shop.shelves.lock().unwrap();
        for call in &shelves.calls {
            assert!(
                ["likes", "list"].iter().any(|own| call.starts_with(own)),
                "{} heard {call}",
                service.slug
            );
        }
        assert!(shelves.playlists.is_empty());
    }
}

#[gpui::test]
fn a_playlist_of_every_service_outlives_whatever_the_accounts_do(cx: &mut TestAppContext) {
    let _alone = alone();
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    let folder = root.join("music");
    std::fs::create_dir(&folder).unwrap();
    write_song(&folder.join("own.wav"));
    let services = [Service::new(MAIN), Service::new(SIDE)];
    let run = Run::start(root, &services, cx);
    let own = Track {
        id: Some(TrackId::Local(folder.join("own.wav"))),
        ..Track::default()
    };
    let songs = vec![
        song(MAIN, "7"),
        own,
        song(SIDE, "7").into_side(SIDE),
        song(MAIN, MAIN),
    ];
    run.makes(songs, cx);
    run.opens(cx);
    let kept = [
        "side:spotify:7",
        FILE,
        "side:soundcloud:7",
        "side:spotify:spotify",
    ];
    let led_by_main = [
        ("7", true),
        (FILE, true),
        ("side:soundcloud:7", true),
        (MAIN, true),
    ];
    run.shows("made", &led_by_main, cx);
    assert_eq!(run.rows(), kept);

    drop(run);
    let run = Run::start(root, &services, cx);
    let id = run.opens(cx);
    run.shows("started again", &led_by_main, cx);

    run.switches(false, cx);
    let without_sides = [
        ("7", true),
        (FILE, true),
        ("side:soundcloud:7", false),
        (MAIN, true),
    ];
    run.shows("switched off", &without_sides, cx);
    assert_eq!(run.away("side:soundcloud:7", cx), Some(Away::SwitchOff));
    run.switches(true, cx);
    run.shows("switched on", &led_by_main, cx);

    run.session
        .update(cx, |session, cx| session.switch(SIDE, cx));
    run.led_by(SIDE, cx);
    let led_by_side = [
        ("side:spotify:7", false),
        (FILE, true),
        ("7", true),
        ("side:spotify:spotify", false),
    ];
    run.shows("led by the other service", &led_by_side, cx);
    assert_eq!(run.away("side:spotify:7", cx), Some(Away::MainOnly));

    run.session
        .update(cx, |session, cx| session.switch(MAIN, cx));
    run.led_by(MAIN, cx);
    run.shows("led by the first again", &led_by_main, cx);

    assert!(run.page.update(cx, |page, cx| page.move_track(3, 0, cx)));
    let kept = [
        "side:spotify:spotify",
        "side:spotify:7",
        FILE,
        "side:soundcloud:7",
    ];
    run.until("moved", cx, |run, _| run.rows() == kept);
    let led_by_main = [
        (MAIN, true),
        ("7", true),
        (FILE, true),
        ("side:soundcloud:7", true),
    ];
    run.shows("moved", &led_by_main, cx);

    run.session
        .update(cx, |session, cx| session.remove_local_folder(&folder, cx));
    let no_file = [(MAIN, true), ("7", true), ("side:soundcloud:7", true)];
    run.shows("no music folder", &no_file, cx);
    assert_eq!(run.rows(), kept);
    let aside = root.join("aside");
    std::fs::rename(&folder, &aside).unwrap();
    drop(run);
    let run = Run::start(root, &services, cx);
    assert_eq!(run.opens(cx), id);
    run.shows("started without a music folder", &no_file, cx);
    run.switches(false, cx);
    let no_file_no_side = [(MAIN, true), ("7", true), ("side:soundcloud:7", false)];
    run.shows("switched off without a folder", &no_file_no_side, cx);
    run.switches(true, cx);

    services[1].sign_out();
    drop(run);
    let run = Run::start(root, &services, cx);
    run.opens(cx);
    run.shows("signed out of the side", &no_file_no_side, cx);
    assert_eq!(run.away("side:soundcloud:7", cx), Some(Away::SignedOut));
    run.session.update(cx, |session, cx| session.sign_out(cx));
    let nobody = [
        ("side:spotify:spotify", false),
        ("side:spotify:7", false),
        ("side:soundcloud:7", false),
    ];
    run.shows("signed out of both", &nobody, cx);
    assert_eq!(run.rows(), kept);

    drop(run);
    for service in &services {
        service.stored.store(true, Ordering::SeqCst);
    }
    std::fs::rename(&aside, &folder).unwrap();
    let run = Run::start(root, &services, cx);
    run.opens(cx);
    run.shows("everything is back", &led_by_main, cx);
    assert_eq!(run.rows(), kept);

    let gone = TrackId::from("7");
    run.page
        .update(cx, |page, cx| page.remove_from_playlist(gone, cx));
    let left = ["side:spotify:spotify", FILE, "side:soundcloud:7"];
    run.until("removed", cx, |run, _| run.rows() == left);
    asked_nothing_foreign(&services);
}

#[gpui::test]
fn a_page_opened_before_the_files_waits_for_them(cx: &mut TestAppContext) {
    let _alone = alone();
    let root = tempfile::tempdir().unwrap();
    let services = [Service::new(MAIN), Service::new(SIDE)];
    let run = Run::start(root.path(), &services, cx);
    run.makes(vec![song(SIDE, "7").into_side(SIDE), song(MAIN, "7")], cx);
    let id = run.opens(cx);
    let songs = [("side:soundcloud:7", true), ("7", true)];
    run.shows("made", &songs, cx);

    drop(run);
    let run = Run::launch(root.path(), &services, cx);
    run.page.update(cx, |page, cx| page.open_playlist(&id, cx));
    let waits = run.page.read_with(cx, |page, _| page.is_loading());
    assert!(waits && run.shown(cx).is_empty());
    run.led_by(MAIN, cx);
    run.shows("opened early", &songs, cx);

    run.switches(false, cx);
    let nothing = tempfile::tempdir().unwrap();
    let run = Run::launch(nothing.path(), &services, cx);
    run.switches(false, cx);
    run.page.update(cx, |page, cx| page.open_playlist(&id, cx));
    run.led_by(MAIN, cx);
    run.until("closed", cx, |run, cx| {
        run.page.read_with(cx, |page, _| page.id().is_none())
    });
}

#[gpui::test]
fn a_change_still_waiting_when_the_main_service_changes_lands_on_the_same_songs(
    cx: &mut TestAppContext,
) {
    let _alone = alone();
    let root = tempfile::tempdir().unwrap();
    let services = [Service::new(MAIN), Service::new(SIDE)];
    let run = Run::start(root.path(), &services, cx);
    let songs = vec![
        song(MAIN, "7"),
        song(SIDE, "7").into_side(SIDE),
        song(MAIN, MAIN),
    ];
    run.makes(songs, cx);
    run.opens(cx);
    run.shows(
        "made",
        &[("7", true), ("side:soundcloud:7", true), (MAIN, true)],
        cx,
    );

    run.page.update(cx, |page, cx| {
        assert!(page.move_track(0, 2, cx));
    });
    run.session
        .update(cx, |session, cx| session.switch(SIDE, cx));
    let moved = [
        "side:soundcloud:7",
        "side:spotify:spotify",
        "side:spotify:7",
    ];
    run.until("moved", cx, |run, _| run.rows() == moved);
    run.led_by(SIDE, cx);
    let shown = [
        ("7", true),
        ("side:spotify:spotify", false),
        ("side:spotify:7", false),
    ];
    run.shows("moved", &shown, cx);

    run.page.update(cx, |page, cx| {
        page.remove_from_playlist(TrackId::from("7"), cx)
    });
    run.session
        .update(cx, |session, cx| session.switch(MAIN, cx));
    let left = ["side:spotify:spotify", "side:spotify:7"];
    run.until("removed", cx, |run, _| run.rows().len() < 3);
    assert_eq!(run.rows(), left);
    run.led_by(MAIN, cx);
    run.shows("removed", &[(MAIN, true), ("7", true)], cx);
    asked_nothing_foreign(&services);
}

#[gpui::test]
fn ten_thousand_songs_are_kept_and_opened_without_asking_a_service(cx: &mut TestAppContext) {
    let _alone = alone();
    let root = tempfile::tempdir().unwrap();
    let services = [Service::new(MAIN), Service::new(SIDE)];
    let run = Run::start(root.path(), &services, cx);
    let songs = (0..10_000).map(|at| match at % 2 {
        0 => song(MAIN, &at.to_string()),
        _ => song(SIDE, &at.to_string()).into_side(SIDE),
    });
    run.makes(songs.collect(), cx);
    run.opens(cx);
    run.until("opened", cx, |run, cx| {
        run.page.read_with(cx, |page, _| page.tracks().len()) == 10_000
    });
    run.session
        .update(cx, |session, cx| session.switch(SIDE, cx));
    run.led_by(SIDE, cx);
    run.until("led by the other service", cx, |run, cx| {
        let shown = run.shown(cx);
        shown.len() == 10_000 && shown[1].0 == "1" && shown[0].0 == "side:spotify:0"
    });
    assert_eq!(run.rows().len(), 10_000);
    asked_nothing_foreign(&services);
}

#[gpui::test]
fn songs_of_every_service_found_in_the_search_are_kept_in_one_playlist(cx: &mut TestAppContext) {
    let _alone = alone();
    let root = tempfile::tempdir().unwrap();
    let services = [MAIN, SIDE, TUBE].map(Service::new);
    let run = Run::start(root.path(), &services, cx);
    let search = cx.new(|cx| {
        let database = Database::at(root.path().join("stations.sqlite"));
        let stations =
            cx.new(|cx| RadioStations::new(run.session.clone(), database, Io::global(cx), cx));
        Search::new(
            run.session.clone(),
            run.library.clone(),
            stations,
            Io::global(cx),
            cx,
        )
        .with_column_previews()
    });
    let mut songs = Vec::new();
    for service in &services {
        let wanted = format!("{} 7", service.slug);
        search.update(cx, |search, cx| search.ask(&wanted, cx));
        let found = |cx: &mut TestAppContext| {
            search.read_with(cx, |search, _| {
                let mut hits = search.hits().iter();
                hits.find_map(|hit| match hit {
                    Hit::Song(track) if track.name == wanted => Some(Track::clone(track)),
                    _ => None,
                })
            })
        };
        run.until(&wanted, cx, |_, cx| found(cx).is_some());
        songs.extend(found(cx));
    }
    let kept = ["side:spotify:7", "side:soundcloud:7", "side:youtube:7"];
    run.makes(songs, cx);
    run.opens(cx);
    let all = [
        ("7", true),
        ("side:soundcloud:7", true),
        ("side:youtube:7", true),
    ];
    run.shows("made", &all, cx);
    assert_eq!(run.rows(), kept);

    run.session
        .update(cx, |session, cx| session.switch(TUBE, cx));
    run.led_by(TUBE, cx);
    let led_by_tube = [
        ("side:spotify:7", false),
        ("side:soundcloud:7", true),
        ("7", true),
    ];
    run.shows("led by another service", &led_by_tube, cx);
    assert_eq!(run.rows(), kept);
}
