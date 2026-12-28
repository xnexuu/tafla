use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Result, anyhow, bail};
use async_trait::async_trait;
use music::challenge::{self, Challenge};
use music::features::{IsrcLookup, PlaylistVisibility};
use music::{
    Album, AlbumCatalogue, AlbumDetail, Artist, ArtistProfile, ArtistRef, Credit, Engagement,
    HomeFeed, Isrc, ItemId, MediaKind, MusicApi, Playlist, PlaylistDetail, SavedArtist, Throttled,
    Track, TrackId, UserProfile,
};
use tokio::sync::Semaphore;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fault {
    Busy,
    Offline,
    SignedOut,
    Refused,
    LostAnswer,
    Silence,
    Challenged,
    Blocked,
}

impl Fault {
    pub fn error(self) -> anyhow::Error {
        match self {
            Self::Busy => anyhow::Error::new(Throttled).context("the shop is slowing down"),
            Self::Offline | Self::LostAnswer | Self::Silence => anyhow!("connection reset"),
            Self::SignedOut => {
                anyhow::Error::new(music::SignInFailure(music::SignInProblem::Credentials))
            }
            Self::Refused => anyhow!("the shop does not take that"),
            Self::Blocked => {
                anyhow::Error::new(music::SignInFailure(music::SignInProblem::Blocked))
                    .context("the shop is closed to this street")
            }
            Self::Challenged => anyhow!("the shop's anti-bot check wants a captcha solved"),
        }
    }
}

#[derive(Default)]
pub struct Shelves {
    pub playlists: Vec<(String, String, Vec<String>)>,
    pub calls: Vec<String>,
    pub faults: HashMap<&'static str, VecDeque<Option<Fault>>>,
    pub bad: Vec<String>,
    pub private: Vec<String>,
}

#[derive(Default)]
pub struct Shop {
    pub songs: Vec<Track>,
    pub listed: Vec<Track>,
    pub shelves: Mutex<Shelves>,
    pub single: bool,
    pub busy_now: AtomicUsize,
    pub busiest: AtomicUsize,
    pub stale: AtomicBool,
    pub gate: Option<Semaphore>,
    pub followed: Vec<SavedArtist>,
    pub feed: HomeFeed,
}

impl Shop {
    pub fn new(songs: Vec<Track>) -> Arc<Self> {
        Arc::new(Self {
            songs,
            ..Self::default()
        })
    }

    pub fn fail(&self, call: &'static str, faults: impl IntoIterator<Item = Option<Fault>>) {
        self.shelves
            .lock()
            .unwrap()
            .faults
            .entry(call)
            .or_default()
            .extend(faults);
    }

    pub fn count(&self, call: &str) -> usize {
        self.shelves
            .lock()
            .unwrap()
            .calls
            .iter()
            .filter(|made| made.starts_with(call))
            .count()
    }

    pub fn holds(&self, playlist: &str) -> Vec<String> {
        self.shelves
            .lock()
            .unwrap()
            .playlists
            .iter()
            .find(|(id, ..)| id == playlist)
            .map(|(.., songs)| songs.clone())
            .unwrap_or_default()
    }

    async fn ask(&self, call: &'static str, about: &str) -> Result<Option<Fault>> {
        let now = self.busy_now.fetch_add(1, Ordering::SeqCst) + 1;
        self.busiest.fetch_max(now, Ordering::SeqCst);
        tokio::task::yield_now().await;
        let fault = {
            let mut shelves = self.shelves.lock().unwrap();
            shelves.calls.push(format!("{call} {about}"));
            shelves
                .faults
                .get_mut(call)
                .and_then(VecDeque::pop_front)
                .flatten()
        };
        self.busy_now.fetch_sub(1, Ordering::SeqCst);
        if let Some(gate) = &self.gate {
            gate.acquire().await?.forget();
        }
        match fault {
            None => Ok(None),
            Some(Fault::Challenged) if challenge::pass(check()).await.is_some() => Ok(None),
            Some(Fault::LostAnswer | Fault::Silence) => Ok(fault),
            Some(fault) => Err(fault.error()),
        }
    }

    async fn lost(fault: Option<Fault>) -> Result<()> {
        match fault {
            None => Ok(()),
            Some(Fault::Silence) => std::future::pending().await,
            Some(fault) => Err(fault.error()),
        }
    }
}

fn check() -> Challenge {
    Challenge {
        url: "https://check.example".to_owned(),
        landing: "check.example".to_owned(),
        domain: "check.example".to_owned(),
        proof: "passed".to_owned(),
        script: None,
        agent: None,
        provider: "Shop",
    }
}

fn no<T>() -> Result<T> {
    bail!("the shop does not do that")
}

#[async_trait]
impl MusicApi for Shop {
    fn alive(&self) -> bool {
        !self.stale.load(Ordering::SeqCst)
    }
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
        self.ask("likes", "").await?;
        Ok(self.songs.clone())
    }
    async fn set_track_saved(&self, id: &str, saved: bool) -> Result<()> {
        let fault = self.ask("like", &format!("{id} {saved}")).await?;
        Self::lost(fault).await
    }
    async fn track(&self, id: &str) -> Result<Track> {
        self.ask("track", id).await?;
        let song = self.songs.iter().find(|song| song.has_id(id));
        song.cloned()
            .ok_or_else(|| anyhow!("the shop does not sell {id}"))
    }
    async fn credits(&self, _: &str) -> Result<Vec<Credit>> {
        no()
    }
    async fn engagement(&self, _: &str) -> Result<Engagement> {
        no()
    }
    async fn playlists(&self) -> Result<Vec<Playlist>> {
        self.ask("list", "").await?;
        let shelves = self.shelves.lock().unwrap();
        Ok(shelves
            .playlists
            .iter()
            .map(|(id, name, _)| Playlist {
                id: ItemId::read(id),
                name: name.clone(),
                owned: true,
                ..Playlist::default()
            })
            .collect())
    }
    async fn create_playlist(&self, name: &str) -> Result<String> {
        let fault = self.ask("create", name).await?;
        let id = {
            let mut shelves = self.shelves.lock().unwrap();
            let id = format!("made-{}", shelves.playlists.len());
            shelves
                .playlists
                .push((id.clone(), name.to_owned(), Vec::new()));
            id
        };
        Self::lost(fault).await?;
        Ok(id)
    }
    async fn rename_playlist(&self, _: &str, _: &str) -> Result<()> {
        panic!("a transfer renames nothing")
    }
    async fn delete_playlist(&self, _: &str) -> Result<()> {
        panic!("a transfer deletes nothing")
    }
    async fn remove_playlist_from_library(&self, _: &str) -> Result<()> {
        panic!("a transfer removes nothing")
    }
    async fn add_playlist_to_library(&self, _: &str) -> Result<()> {
        no()
    }
    async fn add_track_to_playlist(&self, playlist: &str, track: &str) -> Result<()> {
        self.add_tracks_to_playlist(playlist, &[track.to_owned()])
            .await
    }
    async fn add_tracks_to_playlist(&self, playlist: &str, tracks: &[String]) -> Result<()> {
        let fault = self
            .ask("add", &format!("{playlist} {}", tracks.len()))
            .await?;
        {
            let mut shelves = self.shelves.lock().unwrap();
            if tracks.iter().any(|track| shelves.bad.contains(track)) {
                bail!("the shop does not sell that any more");
            }
            let single = self.single;
            let (.., held) = shelves
                .playlists
                .iter_mut()
                .find(|(id, ..)| id == playlist)
                .expect("a playlist that exists");
            for track in tracks {
                if !(single && held.contains(track)) {
                    held.push(track.clone());
                }
            }
        }
        Self::lost(fault).await
    }
    async fn remove_track_from_playlist(&self, _: &str, _: &str) -> Result<()> {
        panic!("a transfer removes nothing")
    }
    async fn saved_albums(&self) -> Result<Vec<Album>> {
        match self.followed.is_empty() {
            true => no(),
            false => Ok(Vec::new()),
        }
    }
    async fn home(&self) -> Result<HomeFeed> {
        self.ask("home", "").await?;
        Ok(self.feed.clone())
    }
    async fn set_album_saved(&self, _: &str, _: bool) -> Result<()> {
        no()
    }
    async fn saved_artists(&self) -> Result<Vec<SavedArtist>> {
        match self.followed.is_empty() {
            true => no(),
            false => Ok(self.followed.clone()),
        }
    }
    async fn set_artist_saved(&self, _: &str, _: bool) -> Result<()> {
        no()
    }
    async fn album(&self, _: &str) -> Result<AlbumDetail> {
        no()
    }
    async fn album_tracks(&self, _: &str) -> Result<Vec<Track>> {
        no()
    }
    async fn album_catalogue(&self, _: &str, _: Option<&str>) -> Result<AlbumCatalogue> {
        no()
    }
    async fn playlist(&self, id: &str) -> Result<PlaylistDetail> {
        let tracks = self.playlist_tracks(id).await?;
        let playlist = self.playlists().await?;
        let playlist = playlist.into_iter().find(|listed| listed.id.as_str() == id);
        Ok(PlaylistDetail {
            playlist: playlist.unwrap_or_default(),
            tracks,
            continuation: None,
        })
    }
    async fn playlist_tracks(&self, playlist: &str) -> Result<Vec<Track>> {
        self.ask("read", playlist).await?;
        if !self.listed.is_empty() {
            return Ok(self.listed.clone());
        }
        Ok(self
            .holds(playlist)
            .into_iter()
            .map(|id| Track {
                id: Some(TrackId::Provider(id)),
                ..Track::default()
            })
            .collect())
    }
    async fn playlist_covers(&self, _: &str, _: usize) -> Result<Vec<String>> {
        no()
    }
    async fn search(&self, query: &str) -> Result<Vec<Track>> {
        self.ask("search", query).await?;
        let query = query.to_lowercase();
        Ok(self
            .songs
            .iter()
            .filter(|song| {
                let title = music::bare_title(&song.name).to_lowercase();
                query.ends_with(&title) || query.contains(&format!("{title} "))
            })
            .cloned()
            .collect())
    }
}

#[async_trait]
impl IsrcLookup for Shop {
    async fn by_isrc(&self, isrc: &Isrc) -> Result<Vec<Track>> {
        self.ask("isrc", isrc.as_str()).await?;
        Ok(self
            .songs
            .iter()
            .filter(|song| song.meta.isrc.as_deref() == Some(isrc.as_str()))
            .cloned()
            .collect())
    }
}

#[async_trait]
impl PlaylistVisibility for Shop {
    async fn set_playlist_public(&self, playlist: &str, public: bool) -> Result<()> {
        assert!(!public);
        self.ask("hide", playlist).await?;
        self.shelves
            .lock()
            .unwrap()
            .private
            .push(playlist.to_owned());
        Ok(())
    }
}

pub fn track(id: &str, title: &str, artist: &str, secs: u64) -> Track {
    Track {
        id: Some(TrackId::Provider(id.into())),
        name: title.into(),
        artist_refs: vec![ArtistRef {
            name: artist.into(),
            ..ArtistRef::default()
        }]
        .into(),
        duration: Duration::from_secs(secs),
        playable: true,
        ..Track::default()
    }
}

pub fn numbered(prefix: &str, count: usize) -> Vec<Track> {
    (0..count)
        .map(|at| {
            track(
                &format!("{prefix}{at}"),
                &format!("Song number{at}"),
                "Artist",
                200,
            )
        })
        .collect()
}
