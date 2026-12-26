use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::Result;
use async_trait::async_trait;
use logic::transfer::shop::Shop;
use music::features::MixedPlaylists;
use music::kept::{Away, Entry, KeptSong, Seats};
use music::{
    Features, InputSource, MusicProvider, PlaybackConfig, PlaybackEvents, PlaybackFactory, Player,
    PromptSink, ProviderSession, ScanDepth, Shape, SideId, SignIn, UserProfile,
};

#[derive(Default)]
pub struct Drawer {
    pub mixed: AtomicBool,
    pub kept: Mutex<Vec<(String, Vec<Entry>)>>,
    seats: Mutex<Seats>,
}

impl Drawer {
    pub fn main(&self) -> Option<String> {
        let seats = self.seats.lock().unwrap();
        seats.main.as_ref().map(|seat| seat.slot.to_string())
    }

    pub fn rows(&self) -> Vec<Vec<String>> {
        let kept = self.kept.lock().unwrap();
        kept.iter()
            .map(|(_, entries)| {
                let rows = entries.iter().map(|entry| match entry {
                    Entry::File(id) => id.clone(),
                    Entry::Song(song) => song.row().to_string(),
                });
                rows.collect()
            })
            .collect()
    }

    pub fn session(self: &Arc<Self>, playback: Arc<dyn PlaybackFactory>) -> ProviderSession {
        ProviderSession {
            profile: UserProfile {
                id: "files".to_owned(),
                display_name: "Files".to_owned(),
                avatar: None,
            },
            api: Shop::new(Vec::new()),
            playback,
            shape: Shape::Saved,
            authenticated: false,
            features: Features::default().with::<dyn MixedPlaylists>(self.clone()),
        }
    }
}

#[async_trait]
impl MixedPlaylists for Drawer {
    fn seat(&self, seats: Seats) {
        *self.seats.lock().unwrap() = seats;
    }

    fn mixed(&self) -> bool {
        self.mixed.load(Ordering::SeqCst)
    }

    fn away(&self, song: &SideId) -> Option<Away> {
        self.seats.lock().unwrap().seat(song, None, false).away()
    }

    async fn keep(&self, playlist_id: &str, entries: &[Entry]) -> Result<()> {
        let kept = (playlist_id.to_owned(), entries.to_vec());
        self.kept.lock().unwrap().push(kept);
        Ok(())
    }

    async fn renew(&self, _: &[KeptSong]) -> Result<()> {
        Ok(())
    }

    async fn mark_gone(&self, _: &[SideId], _: bool) -> Result<()> {
        Ok(())
    }

    async fn stale(&self, _: &str, _: i64, _: usize) -> Result<Vec<SideId>> {
        Ok(Vec::new())
    }
}

pub struct Silent;

impl PlaybackFactory for Silent {
    fn start(&self, _: PlaybackConfig) -> (Box<dyn Player>, Box<dyn PlaybackEvents>) {
        panic!("nothing plays from the drawer")
    }
}

pub struct Files {
    pub drawer: Arc<Drawer>,
    pub kept_songs: Option<bool>,
}

#[async_trait]
impl MusicProvider for Files {
    fn name(&self) -> &'static str {
        "Files"
    }

    fn slug(&self) -> &'static str {
        "files"
    }

    fn sign_in_options(&self) -> Vec<SignIn> {
        Vec::new()
    }

    fn stored(&self) -> bool {
        false
    }

    fn kept_songs(&self) -> Option<bool> {
        self.kept_songs
    }

    async fn restore(&self) -> Result<Option<ProviderSession>> {
        Ok(None)
    }

    async fn scan(
        &self,
        paths: Vec<PathBuf>,
        _: music::progress::Ticket,
        _: ScanDepth,
    ) -> Result<ProviderSession> {
        assert!(paths.is_empty(), "no folder was set");
        Ok(self.drawer.session(Arc::new(Silent)))
    }

    async fn sign_in(&self, _: SignIn, _: PromptSink, _: InputSource) -> Result<ProviderSession> {
        anyhow::bail!("nothing to sign in to")
    }

    fn sign_out(&self) {}
}
