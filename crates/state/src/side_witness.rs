use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use anyhow::{Result, bail};
use async_trait::async_trait;
use cli::commands::{PlaybackCommand, PlaylistCommand, QueueCommand, Repeat, Request, Switch};
use cli::wire::{Failure, Reply};
use gpui::{AppContext as _, Entity, TestAppContext};
use music::features::{CollectionRadio, CommentLikes, Comments, Radio, Reposts, Waveforms};
use music::{
    Album, AlbumCatalogue, AlbumDetail, Artist, ArtistProfile, Comment, Contributor, Credit,
    Engagement, Fans, Features, MediaKind, MusicApi, Pages, PlayedFrom, Playlist, PlaylistDetail,
    RadioSeed, Report, SavedArtist, Stream, Track, UserProfile,
};
use storage::Cache;
use tokio::sync::oneshot;
use ui::{Pin, PinKind};

use crate::playback::sides::tests::{Rig, song};
use crate::{
    Control, Io, Library, Origin, PlaybackState, QueuePlacement, QueuePosition, Shuffle, SideStatus,
};

const SIDE: &str = "side:soundcloud:1";
const OTHER: &str = "side:soundcloud:2";
const PATIENCE: usize = 200;

#[derive(Default)]
pub(crate) struct MainWitness(Mutex<Vec<String>>);

impl MainWitness {
    pub(crate) fn features(self: &Arc<Self>) -> Features {
        Features::default()
            .with::<dyn Radio>(self.clone())
            .with::<dyn CollectionRadio>(self.clone())
            .with::<dyn Reposts>(self.clone())
            .with::<dyn Comments>(self.clone())
            .with::<dyn CommentLikes>(self.clone())
            .with::<dyn Waveforms>(self.clone())
    }

    pub(crate) fn heard(&self) -> Vec<String> {
        std::mem::take(&mut *self.0.lock().unwrap())
    }

    fn note(&self, call: &str, about: &str) {
        self.0.lock().unwrap().push(format!("{call} {about}"));
    }

    fn refuse<T>(&self, call: &str, about: &str) -> Result<T> {
        self.note(call, about);
        bail!("the witness only listens")
    }
}

#[async_trait]
impl MusicApi for MainWitness {
    fn cover_original(&self, cover: &str) -> Option<String> {
        self.note("cover_original", cover);
        None
    }
    fn share_url(&self, _: MediaKind, id: &str) -> Option<String> {
        self.note("share_url", id);
        None
    }
    async fn profile(&self) -> Result<UserProfile> {
        self.refuse("profile", "")
    }
    async fn engagement(&self, id: &str) -> Result<Engagement> {
        self.refuse("engagement", id)
    }
    async fn fans(&self, id: &str) -> Result<Option<Fans>> {
        self.refuse("fans", id)
    }
    async fn followed_likers(&self, id: &str) -> Result<Vec<Contributor>> {
        self.refuse("followed_likers", id)
    }
    async fn artist(&self, id: &str) -> Result<Artist> {
        self.refuse("artist", id)
    }
    async fn artist_profile(&self, id: &str) -> Result<ArtistProfile> {
        self.refuse("artist_profile", id)
    }
    async fn artist_images(&self, ids: Vec<String>) -> Result<HashMap<String, String>> {
        self.refuse("artist_images", &ids.join(" "))
    }
    async fn saved_tracks(&self) -> Result<Vec<Track>> {
        self.refuse("saved_tracks", "")
    }
    async fn set_track_saved(&self, id: &str, _: bool) -> Result<()> {
        self.refuse("set_track_saved", id)
    }
    async fn track(&self, id: &str) -> Result<Track> {
        self.refuse("track", id)
    }
    async fn credits(&self, id: &str) -> Result<Vec<Credit>> {
        self.refuse("credits", id)
    }
    async fn report(&self, id: &str, _: Report, _: Duration) -> Result<()> {
        self.refuse("report", id)
    }
    async fn played(&self, id: &str, _: SystemTime) -> Result<()> {
        self.refuse("played", id)
    }
    async fn report_play(&self, id: &str, _: Option<PlayedFrom<'_>>) -> Result<()> {
        self.refuse("report_play", id)
    }
    async fn streamed(&self, _: Stream) -> Result<()> {
        self.refuse("streamed", "")
    }
    async fn playlists(&self) -> Result<Vec<Playlist>> {
        self.refuse("playlists", "")
    }
    async fn create_playlist(&self, name: &str) -> Result<String> {
        self.refuse("create_playlist", name)
    }
    async fn rename_playlist(&self, id: &str, _: &str) -> Result<()> {
        self.refuse("rename_playlist", id)
    }
    async fn delete_playlist(&self, id: &str) -> Result<()> {
        self.refuse("delete_playlist", id)
    }
    async fn remove_playlist_from_library(&self, id: &str) -> Result<()> {
        self.refuse("remove_playlist_from_library", id)
    }
    async fn add_playlist_to_library(&self, id: &str) -> Result<()> {
        self.refuse("add_playlist_to_library", id)
    }
    async fn add_track_to_playlist(&self, _: &str, id: &str) -> Result<()> {
        self.refuse("add_track_to_playlist", id)
    }
    async fn remove_track_from_playlist(&self, _: &str, id: &str) -> Result<()> {
        self.refuse("remove_track_from_playlist", id)
    }
    async fn saved_albums(&self) -> Result<Vec<Album>> {
        self.refuse("saved_albums", "")
    }
    async fn set_album_saved(&self, id: &str, _: bool) -> Result<()> {
        self.refuse("set_album_saved", id)
    }
    async fn saved_artists(&self) -> Result<Vec<SavedArtist>> {
        self.refuse("saved_artists", "")
    }
    async fn set_artist_saved(&self, id: &str, _: bool) -> Result<()> {
        self.refuse("set_artist_saved", id)
    }
    async fn album(&self, id: &str) -> Result<AlbumDetail> {
        self.refuse("album", id)
    }
    async fn album_tracks(&self, id: &str) -> Result<Vec<Track>> {
        self.refuse("album_tracks", id)
    }
    async fn album_catalogue(&self, id: &str, _: Option<&str>) -> Result<AlbumCatalogue> {
        self.refuse("album_catalogue", id)
    }
    async fn playlist(&self, id: &str) -> Result<PlaylistDetail> {
        self.refuse("playlist", id)
    }
    async fn playlist_tracks(&self, id: &str) -> Result<Vec<Track>> {
        self.refuse("playlist_tracks", id)
    }
    async fn playlist_covers(&self, id: &str, _: usize) -> Result<Vec<String>> {
        self.refuse("playlist_covers", id)
    }
    async fn search(&self, query: &str) -> Result<Vec<Track>> {
        self.refuse("search", query)
    }
}

#[async_trait]
impl Radio for MainWitness {
    async fn track_radio(&self, id: &str, _: Option<&str>) -> Result<(Vec<Track>, Option<String>)> {
        self.refuse("track_radio", id)
    }
}

#[async_trait]
impl CollectionRadio for MainWitness {
    fn seeds(&self) -> &'static [RadioSeed] {
        &[RadioSeed::Album, RadioSeed::Playlist, RadioSeed::Artist]
    }
    async fn collection_radio(
        &self,
        _: RadioSeed,
        id: &str,
        _: Option<&str>,
    ) -> Result<(Vec<Track>, Option<String>)> {
        self.refuse("collection_radio", id)
    }
}

#[async_trait]
impl Reposts for MainWitness {
    async fn reposted_tracks(&self) -> Result<Vec<String>> {
        self.refuse("reposted_tracks", "")
    }
    async fn set_reposted(&self, id: &str, _: bool) -> Result<()> {
        self.refuse("set_reposted", id)
    }
}

#[async_trait]
impl Comments for MainWitness {
    async fn comments(&self, track: &Track) -> Result<Pages<Comment>> {
        self.refuse("comments", &track.name)
    }
}

#[async_trait]
impl CommentLikes for MainWitness {
    async fn set_comment_liked(&self, id: &str, _: &str, _: bool) -> Result<()> {
        self.refuse("set_comment_liked", id)
    }
}

#[async_trait]
impl Waveforms for MainWitness {
    async fn waveform(&self, id: &str) -> Result<Option<Vec<f32>>> {
        self.refuse("waveform", id)
    }
}

struct Bench<'a> {
    rig: Rig<'a>,
    main: Arc<MainWitness>,
    library: Entity<Library>,
    control: Entity<Control>,
    _root: tempfile::TempDir,
}

impl<'a> Bench<'a> {
    fn new(songs: &[&str], cx: &'a mut TestAppContext) -> Self {
        cx.executor().allow_parking();
        let mut rig = Rig::new(songs, SideStatus::Live, cx);
        let main = Arc::new(MainWitness::default());
        let (session, _) = rig.deck.owners();
        let playback = rig.deck.playback.clone();
        session.update(rig.deck.cx, |session, _| {
            session.serve("main", main.clone(), main.features());
        });
        let root = tempfile::tempdir().unwrap();
        let cache = Cache::at(root.path().join("cache.sqlite"));
        let cx = &mut *rig.deck.cx;
        let io = cx.update(|cx| Io::global(cx));
        let library = cx.new(|cx| Library::new(session.clone(), io, cache, cx));
        let held = library.clone();
        let control = cx.new(|cx| Control::new(session, playback, held, cx));
        let mut bench = Self {
            rig,
            main,
            library,
            control,
            _root: root,
        };
        bench.settle();
        bench.main.heard();
        bench
    }

    fn settle(&mut self) {
        for _ in 0..20 {
            self.rig.wait(Duration::from_millis(200));
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn plays(&mut self, id: &str) {
        self.rig.deck.shows(id.into(), PlaybackState::Playing);
    }

    fn untouched(&mut self, action: &str) {
        self.settle();
        assert_eq!(self.main.heard(), [""; 0], "{action}");
    }

    fn ask(&mut self, request: Request) -> Reply {
        let (reply, mut answer) = oneshot::channel();
        self.control.update(self.rig.deck.cx, |control, cx| {
            control.answer(request, reply, cx)
        });
        for _ in 0..PATIENCE {
            if let Ok(answer) = answer.try_recv() {
                return answer;
            }
            self.rig.wait(Duration::from_millis(100));
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("no answer came");
    }
}

fn dragged(id: &str) -> Pin {
    Pin::new(PinKind::Song, id, id)
}

#[gpui::test]
fn the_witness_hears_what_is_asked_about_a_main_song(cx: &mut TestAppContext) {
    let mut bench = Bench::new(&["a", SIDE], cx);
    bench.library.update(bench.rig.deck.cx, |library, cx| {
        library.save_tracks(vec![song("b"), song(SIDE)], true, cx)
    });
    bench.rig.deck.act(|playback, cx| {
        playback.enqueue_pins(&[dragged("c"), dragged(SIDE)], None, cx);
        playback.play_radio(&song("d"), cx);
    });
    bench.settle();
    let mut heard = bench.main.heard();
    heard.sort();
    heard.dedup();
    assert_eq!(heard, ["set_track_saved b", "track c", "track_radio d"]);
}

#[gpui::test]
fn no_playback_action_on_a_side_song_reaches_the_main_service(cx: &mut TestAppContext) {
    type Act = Box<dyn FnMut(&mut crate::Playback, &mut gpui::Context<crate::Playback>)>;
    let side = || song(SIDE);
    let actions: Vec<(&str, Act)> = vec![
        ("play", Box::new(move |it, cx| it.play(&side(), cx))),
        ("preload", Box::new(move |it, _| it.preload(&side()))),
        (
            "play radio",
            Box::new(move |it, cx| it.play_radio(&side(), cx)),
        ),
        ("add", Box::new(move |it, cx| it.enqueue(side(), cx))),
        ("next up", Box::new(move |it, cx| it.play_next(side(), cx))),
        ("at last", Box::new(move |it, cx| it.play_last(side(), cx))),
        (
            "add several",
            Box::new(move |it, cx| {
                let songs = vec![side(), song(OTHER)];
                it.enqueue_tracks(songs, None, QueuePlacement::End, cx)
            }),
        ),
        (
            "drop on the queue",
            Box::new(move |it, cx| it.enqueue_pins(&[dragged(SIDE)], Some(0), cx)),
        ),
        (
            "drop from a list",
            Box::new(move |it, cx| it.enqueue_dropped(&[dragged(OTHER)], &[song(OTHER)], None, cx)),
        ),
        (
            "start",
            Box::new(move |it, cx| it.start(vec![side(), song(OTHER)], 0, None, cx)),
        ),
        (
            "start any",
            Box::new(move |it, cx| it.start_any(vec![side()], None, cx)),
        ),
        (
            "shuffle any",
            Box::new(move |it, cx| it.shuffle_any(vec![side(), song(OTHER)], None, cx)),
        ),
        ("pause", Box::new(|it, cx| it.pause(cx))),
        ("resume", Box::new(|it, cx| it.resume(cx))),
        ("toggle", Box::new(|it, cx| it.toggle_play(cx))),
        (
            "seek",
            Box::new(|it, cx| it.seek(Duration::from_secs(9), cx)),
        ),
        ("skip ahead", Box::new(|it, cx| it.skip(true, cx))),
        ("shuffle", Box::new(|it, cx| it.cycle_shuffle(cx))),
        (
            "smart shuffle",
            Box::new(|it, cx| {
                while it.shown_shuffle_mode(cx) != Shuffle::Off {
                    it.cycle_shuffle(cx);
                }
            }),
        ),
        ("repeat", Box::new(|it, cx| it.cycle_repeat(cx))),
        ("repeat one", Box::new(|it, cx| it.cycle_repeat(cx))),
        ("repeat off", Box::new(|it, cx| it.cycle_repeat(cx))),
        ("radio", Box::new(|it, cx| it.toggle_radio(cx))),
        ("radio again", Box::new(|it, cx| it.toggle_radio(cx))),
        ("clear", Box::new(|it, cx| it.clear_queued(cx))),
        ("next", Box::new(|it, cx| it.next(cx))),
        ("previous", Box::new(|it, cx| it.previous(cx))),
    ];

    let mut bench = Bench::new(&[SIDE, OTHER], cx);
    for (name, mut act) in actions {
        bench.plays(SIDE);
        bench.rig.deck.act(|playback, cx| act(playback, cx));
        bench.untouched(name);
    }
    assert_eq!(Origin::of_pin(&dragged(SIDE)), None);
    assert!(Origin::of_pin(&dragged("a")).is_some());
}

#[gpui::test]
fn no_library_change_of_a_side_song_reaches_the_main_service(cx: &mut TestAppContext) {
    let mut bench = Bench::new(&[SIDE, "a"], cx);
    let library = bench.library.clone();
    library.update(bench.rig.deck.cx, |library, cx| {
        library.toggle(song(SIDE), cx);
        library.save_tracks(vec![song(SIDE), song(OTHER)], true, cx);
        library.save_tracks(vec![song(SIDE)], false, cx);
        library.set_track_in_library(song(SIDE), true, cx);
        assert!(!library.saved(&SIDE.into()));
        assert!(!library.pending(&SIDE.into()));
    });
    bench.untouched("library");
}

#[gpui::test]
fn the_command_line_never_asks_the_main_service_about_a_side_song(cx: &mut TestAppContext) {
    let mut bench = Bench::new(&[SIDE, OTHER], cx);
    bench.plays(SIDE);
    let refused = Reply::Failed(Failure::Unsupported);
    for switch in [
        None,
        Some(Switch::On),
        Some(Switch::Off),
        Some(Switch::Toggle),
    ] {
        assert_eq!(bench.ask(Request::Like(switch)), refused);
    }
    let tracks = || vec!["a".to_owned(), SIDE.to_owned()];
    for command in [
        PlaylistCommand::Create {
            name: "Mix".to_owned(),
            tracks: tracks(),
            local: false,
        },
        PlaylistCommand::AddTracks {
            id: "mix".to_owned(),
            tracks: tracks(),
        },
        PlaylistCommand::RemoveTracks {
            id: "mix".to_owned(),
            tracks: tracks(),
        },
    ] {
        assert_eq!(bench.ask(Request::Playlists(command)), refused);
    }
    bench.untouched("refused commands");

    let uid = |bench: &mut Bench| {
        let playback = bench.rig.deck.playback.clone();
        bench.rig.deck.cx.read_entity(&playback, |playback, cx| {
            playback.queue_uid(QueuePosition::Upcoming(0), cx).unwrap()
        })
    };
    let first = uid(&mut bench);
    for request in [
        Request::Queue(QueueCommand::Snapshot),
        Request::Queue(QueueCommand::Move { uid: first, gap: 0 }),
        Request::Playback(PlaybackCommand::Pause),
        Request::Playback(PlaybackCommand::Play),
        Request::Playback(PlaybackCommand::Seek(50)),
        Request::Playback(PlaybackCommand::Shuffle(Some(Switch::Toggle))),
        Request::Playback(PlaybackCommand::Repeat(Some(Repeat::All))),
        Request::Playback(PlaybackCommand::Next),
        Request::Playback(PlaybackCommand::Previous),
        Request::Queue(QueueCommand::ClearUpcoming),
    ] {
        let name = format!("{request:?}");
        let answer = bench.ask(request);
        assert!(!matches!(answer, Reply::Failed(_)), "{name}: {answer:?}");
        bench.untouched(&name);
    }
}

#[gpui::test]
fn a_side_song_dropped_on_the_queue_is_taken_from_what_is_known(cx: &mut TestAppContext) {
    let mut bench = Bench::new(&["a", SIDE], cx);
    bench.rig.deck.act(|playback, cx| {
        let pins = [dragged(OTHER), dragged(SIDE), dragged("side:soundcloud:3")];
        playback.enqueue_dropped(&pins, &[song(OTHER)], Some(0), cx);
    });
    assert!(bench.rig.toasts().contains(&"side-left-out".to_owned()));
    bench.settle();
    assert_eq!(bench.rig.queue(), ["a", OTHER, SIDE, SIDE]);
    let asked = bench.main.heard();
    assert!(
        asked.iter().all(|call| call == "track_radio a"),
        "{asked:?}"
    );
}

#[gpui::test]
fn a_side_song_says_why_it_cannot_play_with_the_switch_off(cx: &mut TestAppContext) {
    let mut bench = Bench::new(&["a", SIDE], cx);
    let (_, settings) = bench.rig.deck.owners();
    let closed = |bench: &mut Bench| {
        let playback = bench.rig.deck.playback.clone();
        bench.rig.deck.cx.read_entity(&playback, |playback, cx| {
            assert!(!playback.side_closed(&song("a"), cx));
            assert_eq!(playback.sides_refused(&[song("a"), song(SIDE)], cx), None);
            (
                playback.side_closed(&song(SIDE), cx),
                playback.sides_refused(&[song(SIDE)], cx),
            )
        })
    };
    assert_eq!(closed(&mut bench), (false, None));

    settings.update(bench.rig.deck.cx, |settings, cx| {
        settings.set_all_services(false, cx);
        cx.notify();
    });
    bench.settle();
    assert_eq!(closed(&mut bench), (true, Some("side-refused-closed")));

    let told = |bench: &mut Bench| {
        let toasts = bench.rig.toasts();
        let closed = |key: &&String| *key == "side-refused-closed";
        toasts.iter().filter(closed).count()
    };
    let mixed = || vec![song("b"), song(SIDE), song("c")];
    bench
        .rig
        .deck
        .act(|playback, cx| playback.start(mixed(), 0, None, cx));
    assert_eq!(
        (bench.rig.queue(), told(&mut bench)),
        (vec!["b".to_owned(), "c".to_owned()], 0)
    );

    bench
        .rig
        .deck
        .act(|playback, cx| playback.start(mixed(), 1, None, cx));
    assert_eq!(told(&mut bench), 1);
    bench
        .rig
        .deck
        .act(|playback, cx| playback.enqueue(song(SIDE), cx));
    assert_eq!(told(&mut bench), 2);
    assert_eq!(bench.rig.queue(), ["b", "c"]);
    assert_eq!(bench.rig.wakes(), 0);
}
