use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use async_trait::async_trait;
use futures::future::BoxFuture;
use serde::{Deserialize, Serialize};

use crate::{
    Album, Fraction, ItemId, MediaKind, PlaybackEvent, PlaybackEvents, Player, Playlist,
    ReleaseType, SavedArtist, SideId, Spectrum, TrackId, Transition, Tuning, connect,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SideListing {
    pub at: SideId,
    pub kind: MediaKind,
    pub name: String,
    pub owner: String,
    pub cover: Option<String>,
    pub count: u32,
    pub year: i32,
    pub release: Option<ReleaseType>,
    pub owned: bool,
}

impl SideListing {
    fn new(slot: &Arc<str>, id: &ItemId, kind: MediaKind, name: String) -> Option<Self> {
        let own = !id.is_local() && !id.as_str().is_empty();
        own.then(|| Self {
            name,
            ..Self::bare(
                SideId {
                    slot: slot.clone(),
                    id: id.as_str().to_owned(),
                },
                kind,
            )
        })
    }

    pub fn bare(at: SideId, kind: MediaKind) -> Self {
        Self {
            at,
            kind,
            name: String::new(),
            owner: String::new(),
            cover: None,
            count: 0,
            year: 0,
            release: None,
            owned: false,
        }
    }

    pub fn album(slot: &Arc<str>, album: Album) -> Option<Self> {
        Some(Self {
            owner: album.artists,
            cover: album.cover_large.or(album.cover),
            count: album.track_count,
            year: album.year,
            release: Some(album.release_type),
            ..Self::new(slot, &album.id, MediaKind::Album, album.name)?
        })
    }

    pub fn playlist(slot: &Arc<str>, playlist: Playlist) -> Option<Self> {
        Some(Self {
            owner: playlist.owner,
            cover: playlist.cover,
            count: playlist.track_count,
            owned: playlist.owned,
            ..Self::new(slot, &playlist.id, MediaKind::Playlist, playlist.name)?
        })
    }

    pub fn artist(slot: &Arc<str>, artist: SavedArtist) -> Option<Self> {
        Some(Self {
            cover: artist.cover,
            ..Self::new(slot, &artist.id, MediaKind::Artist, artist.name)?
        })
    }
}

pub fn beside(
    slot: Arc<str>,
    (player, events): (Box<dyn Player>, Box<dyn PlaybackEvents>),
) -> (Box<dyn Player>, Box<dyn PlaybackEvents>) {
    (
        Box::new(Beside {
            slot: slot.clone(),
            player,
        }),
        Box::new(Heard { slot, events }),
    )
}

struct Beside {
    slot: Arc<str>,
    player: Box<dyn Player>,
}

impl Beside {
    fn native(&self, id: &TrackId) -> Result<TrackId> {
        match id.side() {
            Some(side) if side.slot == self.slot => Ok(TrackId::Provider(side.id.clone())),
            _ => anyhow::bail!("the song does not belong to {}", self.slot),
        }
    }
}

impl Player for Beside {
    fn load(&self, id: &TrackId, at: Duration, seamless: bool) -> Result<()> {
        self.player.load(&self.native(id)?, at, seamless)
    }

    fn load_paused_at(&self, id: &TrackId, at: Duration) -> Result<()> {
        self.player.load_paused_at(&self.native(id)?, at)
    }

    fn preload(&self, id: &TrackId, segue: bool) -> Result<()> {
        self.player.preload(&self.native(id)?, segue)
    }

    fn blend_next(&self, allowed: bool) {
        self.player.blend_next(allowed);
    }

    fn unline(&self) {
        self.player.unline();
    }

    fn within(&self, _: Option<&connect::Collection>) {}

    fn lineup(&self, _: connect::QueueWindow) {}

    fn repeat(&self, mode: connect::Repeat) {
        self.player.repeat(mode);
    }

    fn play(&self) {
        self.player.play();
    }

    fn pause(&self) {
        self.player.pause();
    }

    fn give_way(&self) {
        self.player.give_way();
    }

    fn stop(&self) {
        self.player.stop();
    }

    fn seek(&self, position: Duration) {
        self.player.seek(position);
    }

    fn set_gain(&self, gain: f32) {
        self.player.set_gain(gain);
    }

    fn retune(&self, tuning: Tuning) -> bool {
        self.player.retune(tuning)
    }

    fn transition_at_start(&self) -> Option<Transition> {
        self.player.transition_at_start()
    }

    fn in_jam(&self) -> bool {
        self.player.in_jam()
    }

    fn changes_speed(&self) -> bool {
        self.player.changes_speed()
    }

    fn keeps_device(&self) -> bool {
        self.player.keeps_device()
    }

    fn takes_device_at_start(&self) -> bool {
        self.player.takes_device_at_start()
    }

    fn gathers(&self) -> bool {
        self.player.gathers()
    }

    fn spectrum(&self) -> Option<Spectrum> {
        self.player.spectrum()
    }

    fn download(&self, id: &TrackId, progress: Fraction) -> BoxFuture<'static, Result<()>> {
        match self.native(id) {
            Ok(id) => self.player.download(&id, progress),
            Err(error) => Box::pin(async { Err(error) }),
        }
    }

    fn downloaded(&self, id: &TrackId) -> bool {
        self.native(id).is_ok_and(|id| self.player.downloaded(&id))
    }

    fn plays_offline(&self, id: &TrackId) -> bool {
        self.native(id)
            .is_ok_and(|id| self.player.plays_offline(&id))
    }

    fn discard(&self, id: &TrackId) {
        if let Ok(id) = self.native(id) {
            self.player.discard(&id);
        }
    }

    fn unseal(&self, ids: Vec<TrackId>) -> BoxFuture<'static, ()> {
        let ids = ids.iter().filter_map(|id| self.native(id).ok()).collect();
        self.player.unseal(ids)
    }
}

struct Heard {
    slot: Arc<str>,
    events: Box<dyn PlaybackEvents>,
}

#[async_trait]
impl PlaybackEvents for Heard {
    async fn next(&mut self) -> Option<PlaybackEvent> {
        loop {
            let event = self.events.next().await?;
            if matches!(event, PlaybackEvent::Commanded(_)) {
                continue;
            }
            return Some(event.retagged(|id| match id {
                TrackId::Provider(id) => TrackId::Side(Arc::new(SideId {
                    slot: self.slot.clone(),
                    id,
                })),
                id @ (TrackId::Local(_) | TrackId::Station(_) | TrackId::Side(_)) => id,
            }));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::sync::Mutex;

    use super::*;
    use crate::{Normalisation, TrackSignal, Unplayable};

    #[derive(Clone, Default)]
    struct Engine(Arc<Mutex<Vec<String>>>);

    impl Engine {
        fn note(&self, call: String) {
            self.0.lock().unwrap().push(call);
        }
    }

    impl Player for Engine {
        fn load(&self, id: &TrackId, _: Duration, seamless: bool) -> Result<()> {
            self.note(format!("load {id} {seamless}"));
            Ok(())
        }

        fn load_paused_at(&self, id: &TrackId, _: Duration) -> Result<()> {
            self.note(format!("hold {id}"));
            Ok(())
        }

        fn preload(&self, id: &TrackId, _: bool) -> Result<()> {
            self.note(format!("preload {id}"));
            Ok(())
        }

        fn within(&self, _: Option<&connect::Collection>) {
            self.note("within".to_owned());
        }

        fn lineup(&self, _: connect::QueueWindow) {
            self.note("lineup".to_owned());
        }

        fn play(&self) {
            self.note("play".to_owned());
        }

        fn pause(&self) {
            self.note("pause".to_owned());
        }

        fn seek(&self, _: Duration) {}

        fn set_gain(&self, _: f32) {}

        fn downloaded(&self, id: &TrackId) -> bool {
            self.note(format!("downloaded {id}"));
            true
        }
    }

    struct Told(VecDeque<PlaybackEvent>);

    #[async_trait]
    impl PlaybackEvents for Told {
        async fn next(&mut self) -> Option<PlaybackEvent> {
            self.0.pop_front()
        }
    }

    fn started(
        events: impl IntoIterator<Item = PlaybackEvent>,
    ) -> (Engine, Box<dyn Player>, Box<dyn PlaybackEvents>) {
        let engine = Engine::default();
        let told = Told(events.into_iter().collect());
        let (player, events) = beside(
            "soundcloud".into(),
            (Box::new(engine.clone()), Box::new(told)),
        );
        (engine, player, events)
    }

    #[test]
    fn a_side_engine_hears_only_its_own_songs_by_their_own_ids() {
        let (engine, player, _) = started([]);
        let own = TrackId::from("side:soundcloud:123");
        player.load(&own, Duration::ZERO, true).unwrap();
        player.load_paused_at(&own, Duration::ZERO).unwrap();
        player.preload(&own, false).unwrap();
        assert!(player.downloaded(&own));
        for other in ["123", "side:tidal:123", "local:a.flac", "station:x"] {
            let other = TrackId::from(other);
            assert!(player.load(&other, Duration::ZERO, false).is_err());
            assert!(player.load_paused_at(&other, Duration::ZERO).is_err());
            assert!(player.preload(&other, false).is_err());
            assert!(!player.downloaded(&other) && !player.plays_offline(&other));
        }
        player.within(None);
        player.lineup(connect::QueueWindow::default());
        player.give_way();
        assert_eq!(
            *engine.0.lock().unwrap(),
            [
                "load 123 true",
                "hold 123",
                "preload 123",
                "downloaded 123",
                "pause"
            ]
        );
    }

    #[test]
    fn every_event_names_the_side_song_and_no_command_gets_through() {
        let id = || Some(TrackId::from("123"));
        let at = Duration::from_secs(3);
        let signal = TrackSignal {
            encoding: None,
            converted: None,
            rate: 44_100,
            channels: 2,
            normalisation: Normalisation::Off,
            direct: false,
        };
        let (_, _, mut events) = started([
            PlaybackEvent::Playing { id: id(), at },
            PlaybackEvent::Commanded(connect::Command::Next),
            PlaybackEvent::Unavailable {
                id: id(),
                cause: Unplayable::Failed,
            },
            PlaybackEvent::OutputChanged {
                heard: Some((TrackId::from("123"), at)),
            },
            PlaybackEvent::Signal {
                id: TrackId::from("123"),
                track: signal,
            },
            PlaybackEvent::Gated,
            PlaybackEvent::Commanded(connect::Command::Play),
        ]);
        let own = TrackId::from("side:soundcloud:123");
        let mut heard = Vec::new();
        while let Some(event) = futures::executor::block_on(events.next()) {
            heard.push(event);
        }
        assert_eq!(heard.len(), 5);
        assert_eq!(heard[0].id(), Some(&own));
        assert_eq!(heard[1].id(), Some(&own));
        assert_eq!(
            heard[2],
            PlaybackEvent::OutputChanged {
                heard: Some((own.clone(), at))
            }
        );
        assert_eq!(heard[3].id(), Some(&own));
        assert_eq!(heard[4], PlaybackEvent::Gated);
    }
}
