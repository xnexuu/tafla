use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use anyhow::{Result, bail};
use async_trait::async_trait;
use gpui::{AppContext as _, TestAppContext};
use music::{
    AlbumDetail, Artist, ArtistProfile, Credit, Features, InputSource, MusicProvider, PinOutcome,
    PinTarget, PromptSink, ProviderSession, SignIn, UserProfile,
};

use super::*;
use crate::AppSettings;

const PATIENCE: Duration = Duration::from_secs(20);
const QUICK: Duration = Duration::from_millis(2);
const SLOW: Duration = Duration::from_millis(60);
const MIX: &str = "mix";
const HELD: [&str; 3] = ["drop mix b", "order other b,a", "song a false"];

#[derive(Default)]
pub(crate) struct Account {
    songs: Vec<Track>,
    playlists: Mutex<Vec<(String, Vec<String>)>>,
    pinned: Mutex<HashSet<String>>,
    nameless: Mutex<HashSet<String>>,
    spoiled: Mutex<HashSet<String>>,
    calls: Mutex<Vec<String>>,
    down: AtomicBool,
    late_lists: AtomicBool,
    late_rows: AtomicBool,
    lost: Mutex<HashSet<String>>,
    reads: AtomicUsize,
    writing: AtomicUsize,
    busiest: AtomicUsize,
}

impl Account {
    pub(crate) fn new(songs: &[&str], playlists: &[(&str, &[&str])]) -> Arc<Self> {
        let songs = songs
            .iter()
            .map(|id| Track {
                id: Some(TrackId::from(*id)),
                name: (*id).to_owned(),
                playable: true,
                ..Track::default()
            })
            .collect();
        let playlists = playlists
            .iter()
            .map(|(id, held)| {
                let held = held.iter().map(|song| (*song).to_owned()).collect();
                ((*id).to_owned(), held)
            })
            .collect();
        Arc::new(Self {
            songs,
            playlists: Mutex::new(playlists),
            ..Self::default()
        })
    }

    pub(crate) fn go_down(&self, down: bool) {
        self.down.store(down, Ordering::SeqCst);
    }

    fn spoil(&self, songs: &[&str]) {
        *self.spoiled.lock().unwrap() = songs.iter().map(|song| (*song).to_owned()).collect();
    }

    fn calls(&self) -> Vec<String> {
        let mut calls = self.calls.lock().unwrap().clone();
        calls.sort();
        calls
    }

    fn holds(&self, playlist: &str) -> Vec<String> {
        let playlists = self.playlists.lock().unwrap();
        let held = playlists.iter().find(|(id, _)| id == playlist);
        held.map(|(_, songs)| songs.clone()).unwrap_or_default()
    }

    fn features(self: &Arc<Self>) -> Features {
        Features::default()
            .with::<dyn PlaylistOrder>(self.clone())
            .with::<dyn Pins>(self.clone())
    }

    async fn until_on_time(late: &AtomicBool) {
        while late.load(Ordering::SeqCst) {
            tokio::time::sleep(QUICK).await;
        }
    }

    fn answered(&self, about: &str) -> Result<()> {
        if self.lost.lock().unwrap().remove(about) {
            bail!("operation timed out");
        }
        Ok(())
    }

    fn read(&self) -> Result<()> {
        if self.down.load(Ordering::SeqCst) {
            bail!("connection refused");
        }
        Ok(())
    }

    async fn write(&self, call: String, about: &str, takes: Duration) -> Result<()> {
        let now = self.writing.fetch_add(1, Ordering::SeqCst) + 1;
        self.busiest.fetch_max(now, Ordering::SeqCst);
        tokio::time::sleep(takes).await;
        self.writing.fetch_sub(1, Ordering::SeqCst);
        self.read()?;
        self.calls.lock().unwrap().push(call);
        if self.spoiled.lock().unwrap().contains(about) {
            bail!("the account does not take that");
        }
        Ok(())
    }

    fn change(&self, playlist: &str, change: impl FnOnce(&mut Vec<String>)) {
        let mut playlists = self.playlists.lock().unwrap();
        let held = playlists.iter_mut().find(|(id, _)| id == playlist);
        change(&mut held.expect("a playlist that exists").1);
    }
}

fn no<T>() -> Result<T> {
    bail!("the account does not do that")
}

#[async_trait]
impl MusicApi for Account {
    fn share_url(&self, _: MediaKind, _: &str) -> Option<String> {
        None
    }
    async fn profile(&self) -> Result<UserProfile> {
        no()
    }
    async fn artist(&self, _: &str) -> Result<Artist> {
        no()
    }
    async fn artist_profile(&self, _: &str) -> Result<ArtistProfile> {
        no()
    }
    async fn artist_images(&self, _: Vec<String>) -> Result<HashMap<String, String>> {
        no()
    }
    async fn saved_tracks(&self) -> Result<Vec<Track>> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        self.read()?;
        Ok(self.songs.clone())
    }
    async fn set_track_saved(&self, track: &str, saved: bool) -> Result<()> {
        self.write(format!("song {track} {saved}"), track, QUICK)
            .await
    }
    async fn track(&self, _: &str) -> Result<Track> {
        no()
    }
    async fn credits(&self, _: &str) -> Result<Vec<Credit>> {
        no()
    }
    async fn playlists(&self) -> Result<Vec<Playlist>> {
        Self::until_on_time(&self.late_lists).await;
        self.read()?;
        let playlists = self.playlists.lock().unwrap();
        Ok(playlists
            .iter()
            .map(|(id, songs)| Playlist {
                id: ItemId::provider(id),
                name: id.clone(),
                owned: true,
                track_count: songs.len() as u32,
                ..Playlist::default()
            })
            .collect())
    }
    async fn create_playlist(&self, name: &str) -> Result<String> {
        self.write(format!("create {name}"), name, QUICK).await?;
        let made = (name.to_owned(), Vec::new());
        self.playlists.lock().unwrap().push(made);
        Ok(name.to_owned())
    }
    async fn rename_playlist(&self, _: &str, _: &str) -> Result<()> {
        no()
    }
    async fn delete_playlist(&self, _: &str) -> Result<()> {
        no()
    }
    async fn remove_playlist_from_library(&self, _: &str) -> Result<()> {
        no()
    }
    async fn add_playlist_to_library(&self, _: &str) -> Result<()> {
        no()
    }
    async fn add_track_to_playlist(&self, playlist: &str, track: &str) -> Result<()> {
        self.write(format!("add {playlist} {track}"), track, QUICK)
            .await?;
        self.change(playlist, |songs| songs.push(track.to_owned()));
        self.answered(track)
    }
    async fn remove_track_from_playlist(&self, playlist: &str, track: &str) -> Result<()> {
        self.write(format!("drop {playlist} {track}"), track, QUICK)
            .await?;
        self.answered(&format!("drop {track}"))?;
        self.change(playlist, |songs| songs.retain(|song| song != track));
        Ok(())
    }
    async fn saved_albums(&self) -> Result<Vec<Album>> {
        self.read()?;
        Ok(Vec::new())
    }
    async fn set_album_saved(&self, album: &str, saved: bool) -> Result<()> {
        self.write(format!("album {album} {saved}"), album, QUICK)
            .await
    }
    async fn saved_artists(&self) -> Result<Vec<SavedArtist>> {
        self.read()?;
        Ok(Vec::new())
    }
    async fn set_artist_saved(&self, artist: &str, saved: bool) -> Result<()> {
        self.write(format!("artist {artist} {saved}"), artist, QUICK)
            .await
    }
    async fn album(&self, _: &str) -> Result<AlbumDetail> {
        no()
    }
    async fn album_tracks(&self, _: &str) -> Result<Vec<Track>> {
        no()
    }
    async fn playlist(&self, id: &str) -> Result<PlaylistDetail> {
        let tracks = self.playlist_tracks(id).await?;
        let mut listed = self.playlists().await?.into_iter();
        let playlist = listed.find(|playlist| playlist.id.as_str() == id);
        Ok(PlaylistDetail {
            playlist: playlist.unwrap_or_default(),
            tracks,
            continuation: None,
        })
    }
    async fn playlist_tracks(&self, playlist: &str) -> Result<Vec<Track>> {
        Self::until_on_time(&self.late_rows).await;
        self.read()?;
        let held = self.holds(playlist).into_iter();
        Ok(held
            .map(|id| Track {
                id: Some(TrackId::from(id.as_str())),
                name: id,
                playable: true,
                ..Track::default()
            })
            .collect())
    }
    async fn playlist_covers(&self, _: &str, _: usize) -> Result<Vec<String>> {
        no()
    }
    async fn search(&self, _: &str) -> Result<Vec<Track>> {
        no()
    }
}

#[async_trait]
impl PlaylistOrder for Account {
    async fn reorder_playlist(
        &self,
        playlist: &str,
        _: &[String],
        wanted: &[String],
    ) -> Result<()> {
        let call = format!("order {playlist} {}", wanted.join(","));
        self.write(call, playlist, QUICK).await
    }
}

#[async_trait]
impl Pins for Account {
    async fn set_pinned(&self, _: PinTargetKind, id: &str, pinned: bool) -> Result<PinOutcome> {
        let takes = match pinned {
            true => QUICK,
            false => SLOW,
        };
        self.write(format!("pin {id} {pinned}"), id, takes).await?;
        let mut held = self.pinned.lock().unwrap();
        match pinned {
            true => held.insert(id.to_owned()),
            false => held.remove(id),
        };
        Ok(PinOutcome::Updated)
    }

    async fn pin_targets(&self) -> Result<Vec<PinTarget>> {
        self.read()?;
        let pinned = self.pinned.lock().unwrap();
        let nameless = self.nameless.lock().unwrap();
        Ok(pinned
            .iter()
            .map(|id| PinTarget {
                id: ItemId::provider(id),
                name: match nameless.contains(id) {
                    true => String::new(),
                    false => id.clone(),
                },
                subtitle: String::new(),
                cover: None,
                kind: PinTargetKind::Album,
                pinned: true,
            })
            .collect())
    }

    fn pins(&self, _: PinTargetKind, _: &str) -> bool {
        true
    }
}

struct Service {
    slug: &'static str,
    stored: AtomicBool,
}

impl Service {
    fn new(slug: &'static str, stored: bool) -> Arc<Self> {
        Arc::new(Self {
            slug,
            stored: AtomicBool::new(stored),
        })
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

    fn sign_in_options(&self) -> Vec<SignIn> {
        Vec::new()
    }

    fn stored(&self) -> bool {
        self.stored.load(Ordering::SeqCst)
    }

    async fn restore(&self) -> Result<Option<ProviderSession>> {
        std::future::pending().await
    }

    async fn sign_in(&self, _: SignIn, _: PromptSink, _: InputSource) -> Result<ProviderSession> {
        bail!("nothing to sign in to")
    }

    fn sign_out(&self) {
        self.stored.store(false, Ordering::SeqCst);
    }
}

pub(crate) struct Stand {
    pub(crate) session: Entity<Session>,
    pub(crate) library: Entity<Library>,
    pub(crate) io: Io,
    settings: Entity<AppSettings>,
    cache: storage::Cache,
    _root: tempfile::TempDir,
}

impl Stand {
    pub(crate) fn new(account: &Arc<Account>, cx: &mut TestAppContext) -> Self {
        rustls::crypto::ring::default_provider()
            .install_default()
            .ok();
        cx.executor().allow_parking();
        let root = tempfile::tempdir().unwrap();
        let io = Io::new().unwrap();
        cx.update(|cx| cx.set_global(io.clone()));
        let settings = cx.new(|_| AppSettings::scratch(root.path()));
        let providers: Vec<Arc<dyn MusicProvider>> =
            vec![Service::new("one", true), Service::new("two", true)];
        let files = Service::new("files", false);
        let session = cx.new(|cx| Session::new(providers, files, settings.clone(), io.clone(), cx));
        session.update(cx, |session, _| {
            session.serve("one", account.clone(), account.features())
        });
        let cache = storage::Cache::at(root.path().join("cache.sqlite"));
        let library = cx.new(|cx| Library::new(session.clone(), io.clone(), cache.clone(), cx));
        let stand = Self {
            session,
            library,
            io,
            settings,
            cache,
            _root: root,
        };
        stand.refresh(cx);
        stand
    }

    fn refresh(&self, cx: &mut TestAppContext) {
        self.act(cx, |library, cx| library.refresh(Shelf::Streaming, cx));
        self.settles(cx);
    }

    fn settles(&self, cx: &mut TestAppContext) {
        self.until(cx, "the library is read", |library| {
            library.held(Shelf::Streaming).awaited.is_empty()
                && !library.held(Shelf::Streaming).loading()
                && library.reading.is_empty()
                && library.relisting.is_none()
        });
    }

    fn act<T>(
        &self,
        cx: &mut TestAppContext,
        act: impl FnOnce(&mut Library, &mut Context<Library>) -> T,
    ) -> T {
        self.library.update(cx, act)
    }

    fn until(&self, cx: &mut TestAppContext, what: &str, met: impl Fn(&Library) -> bool) {
        let library = self.library.clone();
        waits(cx, what, |cx| {
            library.read_with(cx, |library, _| met(library))
        });
    }

    fn sees<T>(&self, cx: &TestAppContext, look: impl FnOnce(&Library) -> T) -> T {
        self.library.read_with(cx, |library, _| look(library))
    }

    fn songs(&self, cx: &TestAppContext) -> usize {
        self.sees(cx, |library| library.state(Shelf::Streaming).tracks().len())
    }

    fn keeps(&self, key: &str) -> bool {
        self.cache.read(key, |_| ()).unwrap().is_some()
    }
}

pub(crate) fn waits(
    cx: &mut TestAppContext,
    what: &str,
    mut met: impl FnMut(&mut TestAppContext) -> bool,
) {
    let since = Instant::now();
    loop {
        cx.run_until_parked();
        if met(cx) {
            return;
        }
        assert!(since.elapsed() < PATIENCE, "it never happened: {what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn toasts(cx: &mut TestAppContext) -> Vec<(String, Option<usize>)> {
    let toasts = cx.update(Toasts::entity);
    toasts.read_with(cx, |toasts, _| {
        toasts
            .shown()
            .iter()
            .map(|toast| (toast.key.to_string(), toast.count))
            .collect()
    })
}

fn ids(names: &[&str]) -> Vec<TrackId> {
    names.iter().map(|name| TrackId::from(*name)).collect()
}

fn mix() -> ItemId {
    ItemId::provider(MIX)
}

fn hold_three_changes(stand: &Stand, account: &Account, cx: &mut TestAppContext) {
    stand.act(cx, |library, cx| {
        let song = library.state(Shelf::Streaming).tracks()[0].clone();
        library.toggle(song, cx);
        library.remove_from_playlist(mix(), TrackId::from("b"), cx);
        let other = ItemId::provider("other");
        library.reorder_playlist(other, ids(&["a", "b"]), ids(&["b", "a"]), cx);
    });
    cx.run_until_parked();
    assert!(account.calls().is_empty(), "{:?}", account.calls());
}

#[gpui::test]
fn changes_an_undo_could_still_take_back_are_sent_on_quitting(cx: &mut TestAppContext) {
    let account = Account::new(&["a", "b"], &[(MIX, &["a", "b"]), ("other", &["a", "b"])]);
    let stand = Stand::new(&account, cx);
    hold_three_changes(&stand, &account, cx);
    cx.quit();
    assert_eq!(account.calls(), HELD);
}

#[gpui::test]
fn favorites_still_waiting_their_turn_are_sent_on_quitting(cx: &mut TestAppContext) {
    let account = Account::new(&[], &[]);
    let stand = Stand::new(&account, cx);
    let songs = (0..20)
        .map(|at| Track {
            id: Some(TrackId::from(format!("s{at}"))),
            playable: true,
            ..Track::default()
        })
        .collect();
    stand.act(cx, |library, cx| library.save_tracks(songs, true, cx));
    cx.run_until_parked();
    cx.quit();
    assert_eq!(account.calls().len(), 20);
}

#[gpui::test]
fn changes_an_undo_could_still_take_back_are_sent_on_signing_out(cx: &mut TestAppContext) {
    let account = Account::new(&["a", "b"], &[(MIX, &["a", "b"]), ("other", &["a", "b"])]);
    let stand = Stand::new(&account, cx);
    hold_three_changes(&stand, &account, cx);
    stand
        .session
        .update(cx, |session, cx| session.switch("two", cx));
    waits(cx, "the account hears of all three", |_| {
        account.calls().len() == HELD.len()
    });
    assert_eq!(account.calls(), HELD);
    assert!(toasts(cx).is_empty());
}

#[gpui::test]
fn only_the_account_signed_out_of_loses_its_kept_library(cx: &mut TestAppContext) {
    let account = Account::new(&["a"], &[]);
    let stand = Stand::new(&account, cx);
    for key in ["one/songs", "one/albums", "two/songs"] {
        stand.cache.write(key, "{}", 1).unwrap();
    }

    stand
        .session
        .update(cx, |session, cx| session.switch("two", cx));
    cx.run_until_parked();
    assert!(stand.sees(cx, |library| library.forgetting.is_none()));
    assert!(stand.keeps("one/songs") && stand.keeps("two/songs"));

    stand.session.update(cx, |session, cx| session.sign_out(cx));
    waits(cx, "the second account's library is dropped", |_| {
        !stand.keeps("two/songs")
    });
    assert!(stand.keeps("one/songs") && stand.keeps("one/albums"));

    stand
        .session
        .update(cx, |session, cx| session.forget("one", cx));
    waits(cx, "the first account's library is dropped", |_| {
        !stand.keeps("one/songs") && !stand.keeps("one/albums")
    });
}

#[gpui::test]
fn an_account_switched_to_offline_shows_what_was_kept(cx: &mut TestAppContext) {
    let account = Account::new(&["a", "b"], &[]);
    let stand = Stand::new(&account, cx);
    let kept = Account::new(&["x", "y", "z"], &[]);
    let part = LibraryPart::Tracks;
    Snapshots::new(stand.cache.clone()).keep("two", Kind::Listed, part, Shape::Saved, &kept.songs);

    stand
        .settings
        .update(cx, |settings, cx| settings.set_offline_mode(true, cx));
    stand
        .session
        .update(cx, |session, cx| session.switch("two", cx));
    waits(cx, "the kept songs show", |cx| stand.songs(cx) == 3);

    stand.act(cx, |library, cx| {
        let song = library.state(Shelf::Streaming).tracks()[0].clone();
        library.toggle(song, cx);
    });
    assert_eq!(toasts(cx), [("toast-library-offline".to_owned(), None)]);
    assert_eq!(stand.songs(cx), 3);
}

#[gpui::test]
fn a_heart_pressed_while_the_account_signs_in_says_so(cx: &mut TestAppContext) {
    let account = Account::new(&["a"], &[]);
    let stand = Stand::new(&account, cx);
    let song = account.songs[0].clone();
    stand
        .session
        .update(cx, |session, cx| session.switch("two", cx));
    stand.act(cx, |library, cx| {
        library.save_tracks(vec![song.clone()], true, cx);
        library.toggle(song, cx);
    });
    assert_eq!(toasts(cx), [("toast-library-not-ready".to_owned(), None)]);
}

#[gpui::test]
fn a_refresh_that_fails_keeps_the_rows_and_is_made_up_for_later(cx: &mut TestAppContext) {
    let account = Account::new(&["a", "b"], &[(MIX, &["a"])]);
    let stand = Stand::new(&account, cx);
    let network = {
        let (session, settings, io) = (
            stand.session.clone(),
            stand.settings.clone(),
            stand.io.clone(),
        );
        cx.new(|cx| Network::new(session, settings, io, cx))
    };
    stand.act(cx, |library, cx| library.follow_network(&network, cx));
    let reads = || account.reads.load(Ordering::SeqCst);
    let failed = |library: &Library| library.part_failed(Shelf::Streaming, LibraryPart::Tracks);

    account.go_down(true);
    stand.refresh(cx);
    assert!(stand.sees(cx, failed));
    assert_eq!(stand.songs(cx), 2);
    assert!(stand.sees(cx, |library| library.playlist(&mix()).is_some()));

    account.go_down(false);
    network.update(cx, |_, cx| cx.emit(Reconnected));
    stand.settles(cx);
    assert!(!stand.sees(cx, failed));
    assert_eq!(stand.songs(cx), 2);

    account.go_down(true);
    stand.refresh(cx);
    let before = reads();
    network.update(cx, |_, cx| cx.emit(Reconnected));
    stand.settles(cx);
    network.update(cx, |_, cx| cx.emit(Reconnected));
    stand.settles(cx);
    assert_eq!(reads(), before + 1, "a part that keeps failing is let be");
}

#[test]
fn a_shelf_fails_as_a_whole_only_with_nothing_left_to_show() {
    let failing = |tracks: Vec<Track>| {
        let mut state = LibraryState::Ready(Ready {
            tracks: tracks.into(),
            ..Ready::default()
        });
        let mut awaited = FATAL.to_vec();
        for part in [
            Landed::Tracks(Err(anyhow::anyhow!("timed out"))),
            Landed::Playlists(Err(anyhow::anyhow!("timed out"))),
            Landed::Albums(Err(anyhow::anyhow!("timed out"))),
        ] {
            place(&mut state, &mut awaited, part, &FATAL);
        }
        state
    };
    assert!(matches!(failing(Vec::new()), LibraryState::Failed(_)));
    let kept = failing(vec![Track::default()]);
    assert_eq!(kept.tracks().len(), 1);
    assert_eq!(kept.ready().unwrap().problems.len(), FATAL.len());
}

#[gpui::test]
fn a_large_clean_up_goes_out_a_few_at_a_time_and_fails_in_one_toast(cx: &mut TestAppContext) {
    let names: Vec<String> = (0..30).map(|at| format!("s{at}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let account = Account::new(&names, &[]);
    let stand = Stand::new(&account, cx);
    account.spoil(&["s3", "s8", "s21"]);
    stand.act(cx, |library, cx| {
        let songs = library.state(Shelf::Streaming).tracks().to_vec();
        library.save_tracks(songs, false, cx);
    });
    cx.run_until_parked();
    assert_eq!(stand.songs(cx), 0);
    assert_eq!(
        toasts(cx),
        [("toast-favorite-songs-removed".to_owned(), Some(30))]
    );

    cx.executor().advance_clock(Duration::from_secs(5));
    stand.until(cx, "every song is answered", |library| {
        library.pending.is_empty()
    });
    assert_eq!(account.calls().len(), 30);
    assert!(account.busiest.load(Ordering::SeqCst) <= 4);
    assert_eq!(stand.songs(cx), 3);
    assert_eq!(
        toasts(cx),
        [("toast-library-removes-failed".to_owned(), Some(3))]
    );
}

fn add_missing(stand: &Stand, songs: &[&str], cx: &mut TestAppContext) {
    start_adding(stand, songs, cx);
    stand.until(cx, "the songs are added", |library| {
        !library.playlist_busy()
    });
}

fn start_adding(stand: &Stand, songs: &[&str], cx: &mut TestAppContext) {
    stand.act(cx, |library, cx| {
        let missing = ids(songs)
            .into_iter()
            .filter(|id| !library.holds(&mix(), id).unwrap_or(false))
            .collect();
        library.add_tracks_to_playlist(mix(), Addition::Tracks(missing), cx);
    });
}

#[gpui::test]
fn a_second_try_adds_only_the_songs_the_first_one_left_out(cx: &mut TestAppContext) {
    let account = Account::new(&[], &[(MIX, &[])]);
    let stand = Stand::new(&account, cx);
    account.spoil(&["b"]);
    add_missing(&stand, &["a", "b", "c"], cx);
    assert_eq!(account.holds(MIX), ["a"]);
    assert_eq!(toasts(cx), [("toast-playlist-failed".to_owned(), None)]);

    account.spoil(&[]);
    add_missing(&stand, &["a", "b", "c"], cx);
    assert_eq!(account.holds(MIX), ["a", "b", "c"]);
}

#[gpui::test]
fn a_second_try_while_the_playlist_is_read_again_adds_no_song_twice(cx: &mut TestAppContext) {
    let account = Account::new(&[], &[(MIX, &[])]);
    let stand = Stand::new(&account, cx);
    account.spoil(&["b"]);
    account.late_lists.store(true, Ordering::SeqCst);
    add_missing(&stand, &["a", "b", "c"], cx);
    let known = |library: &Library| library.holds(&mix(), &"a".into());
    stand.until(cx, "the rows are read", |library| {
        known(library) == Some(true)
    });
    account.late_rows.store(true, Ordering::SeqCst);
    account.late_lists.store(false, Ordering::SeqCst);
    stand.until(cx, "the list counts one more song", |library| {
        known(library).is_none()
    });

    account.spoil(&[]);
    start_adding(&stand, &["a", "b", "c"], cx);
    account.late_rows.store(false, Ordering::SeqCst);
    stand.until(cx, "the songs are added", |library| {
        !library.playlist_busy()
    });
    assert_eq!(account.holds(MIX), ["a", "b", "c"]);
}

#[gpui::test]
fn a_song_that_went_in_without_an_answer_is_not_added_again(cx: &mut TestAppContext) {
    let account = Account::new(&[], &[(MIX, &["x"])]);
    let stand = Stand::new(&account, cx);
    account.lost.lock().unwrap().insert("a".to_owned());
    add_missing(&stand, &["a"], cx);
    assert_eq!(toasts(cx), [("toast-playlist-failed".to_owned(), None)]);

    for _ in 0..2 {
        add_missing(&stand, &["a"], cx);
        assert_eq!(account.holds(MIX), ["x", "a"]);
        let told = toasts(cx).pop();
        assert_eq!(told, Some(("toast-track-held".to_owned(), None)));
    }
}

#[gpui::test]
fn a_known_song_can_still_be_added_again_on_purpose(cx: &mut TestAppContext) {
    let account = Account::new(&[], &[(MIX, &["a"])]);
    let stand = Stand::new(&account, cx);
    account.spoil(&["b"]);
    add_missing(&stand, &["b"], cx);
    stand.act(cx, |library, cx| {
        library.add_to_playlist(mix(), "a".into(), cx)
    });
    stand.until(cx, "the song is added", |library| !library.playlist_busy());
    assert_eq!(account.holds(MIX), ["a", "a"]);
}

#[gpui::test]
fn a_move_that_stopped_half_way_adds_no_second_copy(cx: &mut TestAppContext) {
    let account = Account::new(&[], &[(MIX, &[]), ("other", &["a"])]);
    let stand = Stand::new(&account, cx);
    account.lost.lock().unwrap().insert("drop a".to_owned());
    for left in [&["a"][..], &[]] {
        stand.act(cx, |library, cx| {
            let other = ItemId::provider("other");
            library.move_to_playlist(mix(), "a".into(), Leaving::Playlist(other), cx);
        });
        stand.until(cx, "the move ends", |library| !library.playlist_busy());
        assert_eq!(account.holds(MIX), ["a"]);
        assert_eq!(account.holds("other"), left);
    }
}

#[gpui::test]
fn a_new_playlist_shows_even_when_not_every_song_went_in(cx: &mut TestAppContext) {
    let account = Account::new(&[], &[]);
    let stand = Stand::new(&account, cx);
    account.spoil(&["b"]);
    stand.act(cx, |library, cx| {
        let songs = Addition::Tracks(ids(&["a", "b", "c"]));
        library.create_playlist(MIX.to_owned(), songs, Shelf::Streaming, cx);
    });
    stand.until(cx, "the playlist is made", |library| {
        !library.playlist_busy()
    });
    let listed = stand.sees(cx, |library| {
        library
            .playlist(&mix())
            .map(|playlist| playlist.track_count)
    });
    assert_eq!(listed, Some(1));
    assert_eq!(
        toasts(cx),
        [("toast-playlist-created-partly".to_owned(), None)]
    );

    account.spoil(&[]);
    add_missing(&stand, &["a", "b", "c"], cx);
    assert_eq!(account.holds(MIX), ["a", "b", "c"]);
}

#[gpui::test]
fn a_pin_the_service_cannot_name_is_not_taken_over_and_leaves_no_ghost(cx: &mut TestAppContext) {
    let account = Account::new(&[], &[]);
    let of = |ids: &[&str]| -> Vec<String> { ids.iter().map(|id| (*id).to_owned()).collect() };
    let listed = of(&["named", "gone", "ghost", "kept"]);
    account.pinned.lock().unwrap().extend(listed);
    let nameless = of(&["gone", "ghost", "kept"]);
    account.nameless.lock().unwrap().extend(nameless);
    let stand = Stand::new(&account, cx);
    stand.settings.update(cx, |settings, cx| {
        for (id, title) in [("ghost", "ghost"), ("kept", "Kept")] {
            let pin = ui::Pin::new(ui::PinKind::Album, id, title);
            settings.pin("one", pin, None, &["one"], cx);
        }
    });
    let (settings, library) = (stand.settings.clone(), stand.library.clone());
    let session = stand.session.clone();
    let pins = cx.new(|cx| crate::pins::Pins::new(settings, library, session, cx));
    stand.until(cx, "the pins are read", |library| {
        library.pin_targets().is_some_and(|pins| pins.len() == 4)
    });
    stand.act(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    let mut shown: Vec<String> = pins.read_with(cx, |pins, cx| {
        let entries = pins.entries(cx);
        entries.iter().map(|pin| pin.title.clone()).collect()
    });
    shown.sort();
    assert_eq!(shown, ["Kept", "named"]);
}

#[gpui::test]
fn a_pin_put_back_at_once_is_written_after_the_unpin(cx: &mut TestAppContext) {
    let account = Account::new(&[], &[]);
    account.pinned.lock().unwrap().insert("album".to_owned());
    let stand = Stand::new(&account, cx);
    stand.until(cx, "the pins are read", |library| {
        library.pin_targets().is_some_and(|pins| pins.len() == 1)
    });
    let pin = |pinned: bool, cx: &mut TestAppContext| {
        stand.act(cx, |library, cx| {
            let (kind, album) = (PinTargetKind::Album, ItemId::provider("album"));
            library.set_pinned(kind, album, pinned, |kept, _| assert!(kept), cx);
        });
    };
    pin(false, cx);
    waits(cx, "the unpin is on its way", |_| {
        account.writing.load(Ordering::SeqCst) == 1 || !account.calls().is_empty()
    });
    pin(true, cx);
    stand.until(cx, "both changes are answered", |library| {
        !library.pin_pending()
    });
    let calls = account.calls.lock().unwrap().clone();
    assert_eq!(calls, ["pin album false", "pin album true"]);
    assert!(stand.sees(cx, |library| {
        library.pin_targets().is_some_and(|pins| pins.len() == 1)
    }));
}
