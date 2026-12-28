use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use anyhow::{Result, anyhow};
use async_trait::async_trait;
use music::connect::{self, Connect, Pairing};
use music::features::{self, Feature, Features, LikesRead, PublicService, SearchRow, ServiceIds};
use music::kept::{Away, Entry, KeptSong, Seats};
use music::link::Linked;
use music::{
    Album, AlbumCatalogue, AlbumDetail, Artist, ArtistCatalogue, ArtistProfile, Canvas, Comment,
    CoverSize, Credit, Departure, Engagement, Fans, Filed, Follow, FriendActivity, Genre,
    GenreDetail, HomeFeed, ImportedPlaylist, InputSource, Isrc, ItemId, LyricsHit, LyricsProvider,
    LyricsQuery, MediaKind, MusicApi, MusicProvider, OutlineEntry, Pages, Participants, PinOutcome,
    PinTarget, PinTargetKind, PlayedFrom, Playlist, PlaylistDetail, Plays, PromptSink,
    ProviderSession, RadioSeed, RadioStation, Report, SavedArtist, SideId, SignIn, SkipSegment,
    SmartPlaylist, SmartPlaylistUpdate, SmartRules, Station, StationDraft, Stream, Track, TrackId,
    TrackNotes, TrackTags, UserDetail, UserProfile,
};
use tokio::sync::mpsc::UnboundedReceiver;

pub const MAIN: &str = "spotify";
const NAME: &str = "Spotify";

const RELAYED: [&str; 24] = [
    "scan_report",
    "alive",
    "connect",
    "reads_ahead",
    "tracks_by_id",
    "artist_catalogue_with_preview",
    "saved_tracks_paged",
    "saved_collection_paged",
    "all_tracks",
    "all_tracks_paged",
    "recently_played",
    "all_albums",
    "saved_albums_paged",
    "all_albums_paged",
    "all_artists",
    "saved_artists_paged",
    "all_artists_paged",
    "playlist_with_preview",
    "playlist_cover_batch",
    "playlist_memberships",
    "search_all",
    "search_with_preview",
    "suggest",
    "home_paged",
];
const TELLS_NOTHING: [&str; 7] = [
    "name_home_playlists",
    "genre_with_preview",
    "vocabulary",
    "friends_moved",
    "seeds",
    "deals_anew",
    "unasked",
];

#[derive(Clone, Debug)]
pub struct Call {
    pub name: &'static str,
    pub about: String,
}

impl Call {
    pub fn says_something(&self) -> bool {
        self.about
            .split_whitespace()
            .any(|word| word != "None" && word != "|")
    }
}

pub struct Main {
    calls: Mutex<Vec<Call>>,
    link: Arc<Connect>,
    asked: Mutex<UnboundedReceiver<connect::Request>>,
}

impl Main {
    pub fn new() -> Arc<Self> {
        let (link, asked, _) = Connect::new("this device".to_owned());
        Arc::new(Self {
            calls: Mutex::default(),
            link: Arc::new(link),
            asked: Mutex::new(asked),
        })
    }

    pub fn note(&self, name: &'static str, about: &[String]) {
        let about = about.join(" | ");
        self.calls.lock().unwrap().push(Call { name, about });
    }

    pub fn calls(&self) -> Vec<Call> {
        let mut asked = self.asked.lock().unwrap();
        while let Ok(request) = asked.try_recv() {
            match request {
                connect::Request::Publish(state) => self.note("publish", &[format!("{state:?}")]),
                connect::Request::Control(device, command) => {
                    self.note("control", &[device, format!("{command:?}")])
                }
                connect::Request::Jump { track, .. } => self.note("jump", &[format!("{track:?}")]),
                _ => {}
            }
        }
        self.calls.lock().unwrap().clone()
    }

    pub fn forget(&self) {
        self.calls();
        self.calls.lock().unwrap().clear();
    }

    pub fn features(self: &Arc<Self>) -> Features {
        fn all<T: Feature + ?Sized>(features: Features, feature: Arc<T>) -> Features {
            features.with::<T>(feature)
        }
        macro_rules! offer {
            ($features:expr, $($name:ident)*) => {{
                let features = $features;
                $(let features = all::<dyn features::$name>(features, self.clone());)*
                features
            }};
        }
        let features = Features::default().fact(PublicService {
            domain: "spotify.com",
            ids: ServiceIds::Spotify,
        });
        offer!(features,
            Radio CollectionRadio SmartShuffle Stations NewReleases EditorsPicks ShelfPages Pins
            PlaylistCovers PlaylistOrder PlaylistVisibility PlaylistMembers PlaylistInvites
            PlaylistLeaving PlaylistFolders FolderEdits SmartPlaylists RadioStations ServerShares
            EditableLibrary TagEditing FileDeletion PlaylistFiles SkipSegments AiMarks IsrcLookup
            Comments CommentLikes CommentWriting Reposts Waveforms SongPages PlainLists PlainLikes
            PlainSearch MixedSearch PlainPages FriendFeed UserFollows Canvases MixedPlaylists
        )
    }
}

fn done<T: Default>() -> Result<T> {
    Ok(T::default())
}

fn nothing<T>() -> Result<T> {
    Err(anyhow!("the pretend service keeps nothing"))
}

macro_rules! records {
    (
        $($part:ident)::+ {
            $(fn $name:ident($($arg:ident: $kind:ty),* $(,)?) -> $out:ty = $answer:expr;)*
        }
        $($plain:tt)*
    ) => {
        #[async_trait]
        impl $($part)::+ for Main {
            $(async fn $name(&self, $($arg: $kind),*) -> $out {
                self.note(stringify!($name), &[$(format!("{:?}", $arg)),*]);
                $answer
            })*
            $($plain)*
        }
    };
}

records! {
    MusicApi {
        fn pairing_code(pairing: &Pairing) -> Result<String> = nothing();
        fn profile() -> Result<UserProfile> = nothing();
        fn user(user_id: &str) -> Result<UserDetail> = nothing();
        fn engagement(track_id: &str) -> Result<Engagement> = nothing();
        fn track_notes(track_id: &str) -> Result<TrackNotes> = nothing();
        fn fans(track_id: &str) -> Result<Option<Fans>> = nothing();
        fn followed_likers(track_id: &str) -> Result<Vec<music::Contributor>> = nothing();
        fn artist(artist_id: &str) -> Result<Artist> = nothing();
        fn artist_releases(artist_id: &str) -> Result<Option<Pages<Album>>> = nothing();
        fn artist_catalogue(artist_id: &str, known: &[Track]) -> Result<ArtistCatalogue> =
            nothing();
        fn artist_tracks(artist_id: &str) -> Result<Vec<Track>> = nothing();
        fn artist_profile(artist_id: &str) -> Result<ArtistProfile> = nothing();
        fn artist_images(ids: Vec<String>) -> Result<HashMap<String, String>> = nothing();
        fn saved_tracks() -> Result<Vec<Track>> = done();
        fn set_track_saved(track_id: &str, saved: bool) -> Result<()> = done();
        fn track(track_id: &str) -> Result<Track> = nothing();
        fn credits(track_id: &str) -> Result<Vec<Credit>> = nothing();
        fn report(track_id: &str, report: Report, position: Duration) -> Result<()> = done();
        fn played(track_id: &str, at: SystemTime) -> Result<()> = done();
        fn report_play(track_id: &str, from: Option<PlayedFrom<'_>>) -> Result<()> = done();
        fn streamed(stream: Stream) -> Result<()> = done();
        fn recently_played_page(from: Option<&str>) -> Result<Plays> = done();
        fn playlists() -> Result<Vec<Playlist>> = done();
        fn playlist_snapshots(ids: Vec<String>) -> Option<Vec<Playlist>> = None;
        fn create_playlist(name: &str) -> Result<String> = Ok("made".to_owned());
        fn rename_playlist(playlist_id: &str, name: &str) -> Result<()> = done();
        fn delete_playlist(playlist_id: &str) -> Result<()> = done();
        fn remove_playlist_from_library(playlist_id: &str) -> Result<()> = done();
        fn add_playlist_to_library(playlist_id: &str) -> Result<()> = done();
        fn add_track_to_playlist(playlist_id: &str, track_id: &str) -> Result<()> = done();
        fn add_tracks_to_playlist(playlist_id: &str, track_ids: &[String]) -> Result<()> = done();
        fn remove_track_from_playlist(playlist_id: &str, track_id: &str) -> Result<()> = done();
        fn remove_tracks_from_playlist(playlist_id: &str, track_ids: &[String]) -> Result<()> =
            done();
        fn saved_albums() -> Result<Vec<Album>> = done();
        fn set_album_saved(album_id: &str, saved: bool) -> Result<()> = done();
        fn saved_artists() -> Result<Vec<SavedArtist>> = done();
        fn set_artist_saved(artist_id: &str, saved: bool) -> Result<()> = done();
        fn album(album_id: &str) -> Result<AlbumDetail> = nothing();
        fn song_album(album_id: &str) -> Result<Option<Album>> = nothing();
        fn album_tracks(album_id: &str) -> Result<Vec<Track>> = nothing();
        fn album_catalogue(album_id: &str, artist_id: Option<&str>) -> Result<AlbumCatalogue> =
            nothing();
        fn playlist(playlist_id: &str) -> Result<PlaylistDetail> = nothing();
        fn playlist_continuation(continuation: &str) -> Result<(Vec<Track>, Option<String>)> =
            nothing();
        fn playlist_tracks(playlist_id: &str) -> Result<Vec<Track>> = nothing();
        fn playlist_covers(playlist_id: &str, wanted: usize) -> Result<Vec<String>> = nothing();
        fn search(query: &str) -> Result<Vec<Track>> = done();
        fn search_albums(query: &str) -> Result<Vec<Album>> = done();
        fn search_playlists(query: &str) -> Result<Vec<Playlist>> = done();
        fn search_artists(query: &str) -> Result<Vec<SavedArtist>> = done();
        fn home() -> Result<HomeFeed> = done();
        fn genres() -> Result<Vec<Genre>> = done();
        fn genre(genre_id: &str) -> Result<GenreDetail> = nothing();
        fn genre_cover(genre_id: &str) -> Result<Option<String>> = nothing();
    }

    fn connect(&self) -> Option<Arc<Connect>> {
        Some(self.link.clone())
    }

    fn cover_at(&self, cover: &str, _: CoverSize) -> Option<String> {
        self.note("cover_at", &[cover.to_owned()]);
        None
    }

    fn cover_original(&self, cover: &str) -> Option<String> {
        self.note("cover_original", &[cover.to_owned()]);
        None
    }

    fn share_url(&self, kind: MediaKind, id: &str) -> Option<String> {
        self.note("share_url", &[format!("{kind:?}"), id.to_owned()]);
        Some(format!("https://open.example/{id}"))
    }
}

records! {
    features::Radio {
        fn track_radio(track_id: &str, from: Option<&str>)
            -> Result<(Vec<Track>, Option<String>)> = nothing();
    }
}

records! {
    features::CollectionRadio {
        fn collection_radio(seed: RadioSeed, id: &str, from: Option<&str>)
            -> Result<(Vec<Track>, Option<String>)> = nothing();
    }

    fn seeds(&self) -> &'static [RadioSeed] {
        &[]
    }
}

records! {
    features::SmartShuffle {
        fn recommendations(playlist_id: &str) -> Result<Vec<Track>> = nothing();
    }
}

records! {
    features::Stations {
        fn station(station_id: &str) -> Result<Station> = nothing();
        fn stretch(station_id: &str, from: Option<&str>)
            -> Result<(Vec<Track>, Option<String>)> = nothing();
    }

    fn share_url(&self, station_id: &str) -> Option<String> {
        self.note("share_url", &[station_id.to_owned()]);
        None
    }
}

records! {
    features::NewReleases {
        fn releases_since(artist_ids: &[String], since: jiff::civil::Date, appearances: bool)
            -> Result<Vec<Result<(ArtistCatalogue, bool)>>> = nothing();
    }
}

records! {
    features::EditorsPicks {
        fn editors_picks() -> Result<GenreDetail> = nothing();
    }
}

records! {
    features::ShelfPages {
        fn shelf_page(shelf: &str) -> Result<GenreDetail> = nothing();
    }
}

records! {
    features::Pins {
        fn set_pinned(kind: PinTargetKind, id: &str, pinned: bool) -> Result<PinOutcome> =
            Ok(PinOutcome::Accepted);
        fn pin_targets() -> Result<Vec<PinTarget>> = done();
    }

    fn pins(&self, kind: PinTargetKind, id: &str) -> bool {
        self.note("pins", &[format!("{kind:?}"), id.to_owned()]);
        true
    }
}

records! {
    features::PlaylistCovers {
        fn edit_playlist_appearance(playlist_id: &str, name: Option<&str>, image: Option<&[u8]>)
            -> Result<Option<String>> = nothing();
    }
}

records! {
    features::PlaylistOrder {
        fn reorder_playlist(playlist_id: &str, seen: &[String], wanted: &[String])
            -> Result<()> = done();
    }
}

records! {
    features::MixedPlaylists {
        fn keep(playlist_id: &str, entries: &[Entry]) -> Result<()> = done();
        fn renew(songs: &[KeptSong]) -> Result<()> = done();
        fn mark_gone(songs: &[SideId], gone: bool) -> Result<()> = done();
        fn stale(playlist_id: &str, before: i64, limit: usize) -> Result<Vec<SideId>> = done();
    }

    fn seat(&self, seats: Seats) {
        self.note("seat", &[format!("{seats:?}")]);
    }

    fn mixed(&self) -> bool {
        self.note("mixed", &[]);
        false
    }

    fn away(&self, song: &SideId) -> Option<Away> {
        self.note("away", &[format!("{song:?}")]);
        None
    }
}

records! {
    features::PlaylistVisibility {
        fn set_playlist_public(playlist_id: &str, public: bool) -> Result<()> = done();
    }
}

records! {
    features::PlaylistMembers {
        fn playlist_members(playlist_id: &str) -> Result<Participants> = nothing();
    }
}

records! {
    features::PlaylistInvites {
        fn playlist_invite(playlist_id: &str) -> Result<String> = nothing();
    }
}

records! {
    features::PlaylistLeaving {
        fn leave_playlist(playlist_id: &str) -> Result<Departure> = nothing();
    }
}

records! {
    features::PlaylistFolders {
        fn playlist_outline() -> Result<Vec<OutlineEntry>> = done();
    }
}

records! {
    features::FolderEdits {
        fn create_folder(name: &str, parent: Option<&ItemId>) -> Result<ItemId> = nothing();
        fn rename_folder(folder: &ItemId, name: &str) -> Result<()> = done();
        fn delete_folder(folder: &ItemId) -> Result<()> = done();
        fn move_to_folder(entry: &Filed, folder: Option<&ItemId>) -> Result<()> = done();
    }

    fn files(&self, entry: &Filed) -> bool {
        self.note("files", &[format!("{entry:?}")]);
        true
    }
}

records! {
    features::SmartPlaylists {
        fn smart_playlist(playlist_id: &str) -> Result<SmartPlaylist> = nothing();
        fn create_smart_playlist(name: &str, rules: &SmartRules) -> Result<String> = nothing();
        fn update_smart_playlist(playlist_id: &str, update: SmartPlaylistUpdate)
            -> Result<SmartPlaylist> = nothing();
    }
}

records! {
    features::RadioStations {
        fn radio_stations() -> Result<Vec<RadioStation>> = done();
        fn add_radio_station(draft: &StationDraft) -> Result<()> = done();
        fn edit_radio_station(id: &str, draft: &StationDraft) -> Result<()> = done();
        fn remove_radio_station(id: &str) -> Result<()> = done();
    }
}

records! {
    features::ServerShares {
        fn server_share(kind: MediaKind, id: &str) -> Result<String> = nothing();
    }
}

records! {
    features::EditableLibrary {
        fn set_in_library(kind: MediaKind, id: &str, present: bool) -> Result<()> = done();
    }
}

records! {
    features::TagEditing {
        fn track_tags(track_id: &str) -> Result<TrackTags> = nothing();
        fn set_track_tags(track_id: &str, tags: TrackTags, keep_dates: bool) -> Result<()> =
            done();
    }
}

records! {
    features::FileDeletion {
        fn delete_track_file(track_id: &str) -> Result<()> = done();
    }
}

records! {
    features::PlaylistFiles {
        fn import_playlist(path: &Path) -> Result<ImportedPlaylist> = nothing();
        fn export_playlist(playlist_id: &str, path: &Path) -> Result<()> = done();
    }
}

records! {
    features::SkipSegments {
        fn skip_segments(track_id: &str) -> Result<Vec<SkipSegment>> = done();
    }
}

records! {
    features::AiMarks {
        fn made_by_ai(tracks: &[Track]) -> Result<Vec<TrackId>> = done();
    }
}

records! {
    features::IsrcLookup {
        fn by_isrc(isrc: &Isrc) -> Result<Vec<Track>> = done();
    }
}

records! {
    features::Comments {
        fn comments(track: &Track) -> Result<Pages<Comment>> = nothing();
        fn timed_comments(track: &Track) -> Result<Option<Vec<Comment>>> = nothing();
        fn comment_replies(track_id: &str, thread: &str) -> Result<Pages<Comment>> = nothing();
    }
}

records! {
    features::CommentLikes {
        fn set_comment_liked(track_id: &str, comment_id: &str, liked: bool) -> Result<()> =
            done();
    }
}

records! {
    features::CommentWriting {
        fn post_comment(track_id: &str, body: &str, at: Duration, reply_to: Option<&Comment>)
            -> Result<Comment> = done();
        fn delete_comment(track_id: &str, comment_id: &str) -> Result<()> = done();
    }
}

records! {
    features::Reposts {
        fn reposted_tracks() -> Result<Vec<String>> = done();
        fn set_reposted(track_id: &str, reposted: bool) -> Result<()> = done();
    }
}

records! {
    features::Waveforms {
        fn waveform(track_id: &str) -> Result<Option<Vec<f32>>> = done();
    }
}

records! {
    features::SongPages {
        fn song_track(track_id: &str) -> Result<Track> = nothing();
    }
}

records! {
    features::PlainLists {
        fn plain_playlist(playlist_id: &str) -> Result<PlaylistDetail> = nothing();
        fn plain_continuation(continuation: &str) -> Result<(Vec<Track>, Option<String>)> =
            nothing();
    }

    fn liked(&self) -> &'static str {
        self.note("liked", &[]);
        "likes"
    }
}

records! {
    features::PlainLikes {
        fn read_likes(track_id: &str) -> Result<LikesRead> = Ok(LikesRead::Song(false));
        fn set_liked(track_id: &str, liked: bool) -> Result<()> = done();
    }
}

records! {
    features::PlainSearch {
        fn plain_search(query: &str) -> Result<Vec<Track>> = done();
    }
}

records! {
    features::MixedSearch {
        fn mixed_search(query: &str) -> Result<Vec<SearchRow>> = done();
    }
}

records! {
    features::PlainPages {
        fn plain_artist(artist_id: &str) -> Result<Artist> = done();
        fn plain_releases(artist_id: &str) -> Result<ArtistCatalogue> = done();
        fn plain_album(album_id: &str) -> Result<AlbumDetail> = done();
        fn plain_songs(playlist_id: &str) -> Result<PlaylistDetail> = done();
        fn more_songs(continuation: &str) -> Result<(Vec<Track>, Option<String>)> = done();
        fn plain_song(track_id: &str) -> Result<Track> = nothing();
        fn plain_lists() -> Result<Vec<Playlist>> = done();
        fn plain_likes(from: Option<&str>) -> Result<(Vec<Track>, Option<String>)> = done();
    }
}

records! {
    features::FriendFeed {
        fn friend_activity() -> Result<Vec<FriendActivity>> = done();
    }
}

records! {
    features::UserFollows {
        fn follow_of(user_id: &str) -> Result<Follow> = nothing();
        fn set_following(user_id: &str, following: bool) -> Result<()> = done();
    }

    fn profile_url(&self, user_id: &str) -> String {
        self.note("profile_url", &[user_id.to_owned()]);
        String::new()
    }
}

records! {
    features::Canvases {
        fn canvas(track_id: &str) -> Result<Option<Canvas>> = done();
    }
}

pub struct MainLyrics(pub Arc<Main>);

#[async_trait]
impl LyricsProvider for MainLyrics {
    fn name(&self) -> &'static str {
        NAME
    }

    async fn search(&self, query: &LyricsQuery) -> Result<Vec<LyricsHit>> {
        self.0.note("lyrics", &[format!("{query:?}")]);
        done()
    }
}

pub struct Service {
    pub name: &'static str,
    pub slug: &'static str,
}

impl Service {
    pub fn main() -> Arc<Self> {
        Arc::new(Self {
            name: NAME,
            slug: MAIN,
        })
    }
}

#[async_trait]
impl MusicProvider for Service {
    fn name(&self) -> &'static str {
        self.name
    }

    fn slug(&self) -> &'static str {
        self.slug
    }

    fn listening_to(&self) -> &'static str {
        self.name
    }

    fn plays_beside(&self) -> bool {
        self.slug != MAIN
    }

    fn public_art(&self) -> bool {
        true
    }

    fn link(&self, link: &str) -> Option<Linked> {
        let (kind, id) = link
            .strip_prefix(self.slug)?
            .strip_prefix(':')?
            .split_once(':')?;
        match kind {
            "track" => Some(Linked::Track(id.to_owned())),
            _ => Some(Linked::Artist(id.to_owned())),
        }
    }

    fn sign_in_options(&self) -> Vec<SignIn> {
        Vec::new()
    }

    fn stored(&self) -> bool {
        true
    }

    async fn restore(&self) -> Result<Option<ProviderSession>> {
        std::future::pending().await
    }

    async fn sign_in(&self, _: SignIn, _: PromptSink, _: InputSource) -> Result<ProviderSession> {
        nothing()
    }

    fn sign_out(&self) {}
}

#[test]
fn every_call_of_a_service_is_recorded() {
    let here = include_str!("main_service.rs");
    let api = include_str!("../../../music/src/lib.rs");
    let api = api
        .split_once("pub trait MusicApi")
        .and_then(|(_, rest)| rest.split_once("\n}\n"))
        .map(|(api, _)| api)
        .unwrap();
    let features = include_str!("../../../music/src/features.rs");
    let features = features
        .split("pub trait ")
        .skip(1)
        .filter_map(|rest| rest.split_once("\n}\n"));
    let called = features
        .map(|(body, _)| body)
        .chain([api])
        .flat_map(|body| {
            body.lines()
                .filter_map(|line| {
                    let line = line.strip_prefix("    ")?;
                    let line = line.strip_prefix("async ").unwrap_or(line);
                    line.strip_prefix("fn ")?.split(['(', '<']).next()
                })
                .collect::<Vec<_>>()
        });
    let missed: Vec<_> = called
        .filter(|name| !RELAYED.contains(name) && !TELLS_NOTHING.contains(name))
        .filter(|name| !here.contains(&format!("\n        fn {name}(")))
        .filter(|name| !here.contains(&format!("self.note(\"{name}\"")))
        .collect();
    assert!(missed.is_empty(), "nobody would hear of {missed:?}");
}
