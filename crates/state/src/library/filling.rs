use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use anyhow::Context as _;
use gpui::{App, Context};
use music::features::MixedPlaylists;
use music::kept::Entry;
use music::{MusicApi, SideId, Track, TrackId};

use super::{Addition, Library, Shelf, texts};
use crate::session::{Claim, Reader};
use crate::{Outcome, Session, Target, Toast, Toasts, Unkept};

pub(super) enum Filling {
    Named(Addition),
    Kept(Gathering),
}

pub(super) struct Gathering {
    playlists: Arc<dyn MixedPlaylists>,
    asked: Vec<Asked>,
    readers: Vec<(Arc<str>, Reader)>,
}

enum Asked {
    Held(Entry),
    Song(Claim),
    Album(Claim),
}

pub(super) enum Filled {
    Named(Vec<TrackId>),
    Kept {
        playlists: Arc<dyn MixedPlaylists>,
        entries: Vec<Entry>,
        missed: usize,
    },
}

impl Addition {
    pub fn songs(tracks: Vec<Track>, session: &Session) -> Self {
        let tracks = tracks.into_iter().map(|mut track| {
            track.id = track.id.take().map(|id| session.kept_id(id));
            track
        });
        Self::Songs(tracks.collect())
    }

    pub fn ids(&self, session: &Session) -> Vec<TrackId> {
        match self {
            Self::Tracks(ids) => ids.clone(),
            Self::Songs(songs) => songs
                .iter()
                .filter_map(|song| song.id.clone())
                .map(|id| session.seated_id(id))
                .collect(),
            Self::Album(_) => Vec::new(),
        }
    }

    pub(super) fn leave_out(&mut self, known: &HashSet<TrackId>) {
        match self {
            Self::Tracks(ids) => ids.retain(|id| !known.contains(id)),
            Self::Songs(songs) => {
                songs.retain(|song| !song.id.as_ref().is_some_and(|id| known.contains(id)))
            }
            Self::Album(_) => {}
        }
    }

    fn seated(self, session: &Session) -> Self {
        let Self::Songs(songs) = self else {
            return self;
        };
        let songs = songs.into_iter().map(|mut song| {
            song.id = song.id.take().map(|id| session.seated_id(id));
            song
        });
        Self::Songs(songs.collect())
    }

    fn only_files(&self) -> bool {
        match self {
            Self::Tracks(ids) => ids.iter().all(TrackId::is_local),
            Self::Songs(songs) => songs
                .iter()
                .all(|song| song.id.as_ref().is_some_and(TrackId::is_local)),
            Self::Album(id) => id.is_local(),
        }
    }
}

impl Asked {
    fn waits_for(&self, slot: &str) -> bool {
        match self {
            Self::Held(_) => false,
            Self::Song(claim) | Self::Album(claim) => *claim.slot == *slot,
        }
    }
}

impl Filling {
    pub(super) async fn read(self, client: &Arc<dyn MusicApi>) -> anyhow::Result<Filled> {
        match self {
            Self::Named(addition) => Ok(Filled::Named(addition.resolve(client).await?)),
            Self::Kept(gathering) => gathering.read().await,
        }
    }
}

impl Gathering {
    async fn read(self) -> anyhow::Result<Filled> {
        let Self {
            playlists,
            asked,
            readers,
        } = self;
        let mut clients: HashMap<Arc<str>, Arc<dyn MusicApi>> = HashMap::new();
        for (slot, reader) in readers {
            clients.insert(slot, reader.open().await?);
        }
        let mut entries = Vec::with_capacity(asked.len());
        let mut missed = 0;
        let mut failed: Option<anyhow::Error> = None;
        for ask in asked {
            match ask {
                Asked::Held(entry) => entries.push(entry),
                Asked::Song(claim) => {
                    let facts = owner_of(&clients, &claim)?.track(&claim.id).await;
                    match facts {
                        Ok(facts) => entries.push(claim.keep(facts)),
                        Err(error) => {
                            log::warn!("library: cannot read a song to keep: {error:#}");
                            missed += 1;
                            failed = Some(error);
                        }
                    }
                }
                Asked::Album(album) => {
                    let client = owner_of(&clients, &album)?;
                    let listed = client.album_tracks(&album.id).await?;
                    entries.extend(listed.into_iter().filter_map(|facts| {
                        let id = facts.id.clone()?.into_provider()?;
                        let claim = Claim {
                            slot: album.slot.clone(),
                            id,
                            home: album.home.clone(),
                        };
                        Some(claim.keep(facts))
                    }));
                }
            }
        }
        match failed {
            Some(error) if entries.is_empty() => Err(error),
            _ => Ok(Filled::Kept {
                playlists,
                entries,
                missed,
            }),
        }
    }
}

impl Filled {
    pub(super) fn len(&self) -> usize {
        match self {
            Self::Named(ids) => ids.len(),
            Self::Kept { entries, .. } => entries.len(),
        }
    }

    pub(super) fn missed(&self) -> usize {
        match self {
            Self::Named(_) => 0,
            Self::Kept { missed, .. } => *missed,
        }
    }

    pub(super) fn leave_out(&mut self, known: &HashSet<TrackId>) {
        if let Self::Named(ids) = self {
            ids.retain(|id| !known.contains(id));
        }
    }

    pub(super) fn named(self) -> Vec<TrackId> {
        match self {
            Self::Named(ids) => ids,
            Self::Kept { .. } => Vec::new(),
        }
    }

    pub(super) async fn write(
        &self,
        client: &Arc<dyn MusicApi>,
        playlist_id: &str,
    ) -> anyhow::Result<()> {
        match self {
            Self::Named(ids) => {
                client
                    .add_tracks_to_playlist(playlist_id, &texts(ids))
                    .await
            }
            Self::Kept {
                playlists, entries, ..
            } => playlists.keep(playlist_id, entries).await,
        }
    }
}

impl Library {
    pub(super) fn addressed(
        &self,
        addition: Addition,
        shelf: Shelf,
        cx: &mut Context<Self>,
    ) -> Option<Addition> {
        let session = self.session.read(cx);
        let service = session.provider_name().unwrap_or_default();
        let mut addition = addition.seated(session);
        if shelf.local() {
            return Some(addition);
        }
        if let Addition::Songs(songs) = addition {
            let offered = songs.len();
            let ids: Vec<TrackId> = songs
                .into_iter()
                .filter_map(|song| song.id)
                .filter(TrackId::of_main)
                .collect();
            if ids.len() < offered {
                tell_unkept(Unkept::OtherService(service), offered - ids.len(), cx);
                if ids.is_empty() {
                    return None;
                }
            }
            addition = Addition::Tracks(ids);
        }
        let refused = addition
            .tracks_mut()
            .is_some_and(|ids| Self::refuse_sides(ids, cx));
        (!refused).then_some(addition)
    }

    pub(super) fn filling(
        &self,
        addition: Addition,
        shelf: Shelf,
        cx: &mut Context<Self>,
    ) -> Option<Filling> {
        if !shelf.local() || addition.only_files() {
            return Some(Filling::Named(addition));
        }
        let session = self.session.read(cx);
        let playlists = session.mixed_playlists();
        let mut asked = Vec::new();
        let mut slots: Vec<Arc<str>> = Vec::new();
        let mut refused = Vec::new();
        let wanted: Vec<(Option<TrackId>, Option<Track>)> = match addition {
            Addition::Tracks(ids) => ids
                .into_iter()
                .map(|id| {
                    let facts = self.listed_song(&id).cloned();
                    (Some(id), facts)
                })
                .collect(),
            Addition::Songs(songs) => songs
                .into_iter()
                .map(|song| (song.id.clone(), Some(song)))
                .collect(),
            Addition::Album(id) => {
                match session.claim_of_main(id.as_str()) {
                    Ok(claim) => {
                        slots.push(claim.slot.clone());
                        asked.push(Asked::Album(claim));
                    }
                    Err(why) => refused.push(why),
                }
                Vec::new()
            }
        };
        for (id, facts) in wanted {
            let Some(id) = id else {
                refused.push(Unkept::NotASong);
                continue;
            };
            if id.is_local() {
                asked.push(Asked::Held(Entry::File(id.to_string())));
                continue;
            }
            match (session.claim(&id), facts) {
                (Ok(claim), Some(facts)) => asked.push(Asked::Held(claim.keep(facts))),
                (Ok(claim), None) => {
                    if !slots.contains(&claim.slot) {
                        slots.push(claim.slot.clone());
                    }
                    asked.push(Asked::Song(claim));
                }
                (Err(why), _) => refused.push(why),
            }
        }
        let mut readers = Vec::with_capacity(slots.len());
        for slot in slots {
            match session.reader(&slot) {
                Ok(reader) => readers.push((slot, reader)),
                Err(why) => {
                    let before = asked.len();
                    asked.retain(|ask| !ask.waits_for(&slot));
                    refused.extend(std::iter::repeat_n(why, before - asked.len()));
                }
            }
        }
        if let Some(why) = refused.first() {
            tell_unkept(*why, refused.len(), cx);
        }
        if asked.is_empty() {
            return None;
        }
        let Some(playlists) = playlists else {
            log::warn!("library: the playlists kept here take no song of a service");
            Toasts::show(Outcome::Failed, "toast-playlist-failed", cx);
            return None;
        };
        Some(Filling::Kept(Gathering {
            playlists,
            asked,
            readers,
        }))
    }

    pub(super) fn follow_seats(&mut self, cx: &App) {
        let main = self.session.read(cx).seats().main.as_ref();
        let main = main.map(|seat| seat.slot.clone());
        if main == self.main {
            return;
        }
        let former = std::mem::replace(&mut self.main, main);
        let (former, main) = (former.as_deref(), self.main.as_deref());
        let held = self
            .held_rows
            .iter_mut()
            .filter(|held| held.playlist.is_local())
            .flat_map(|held| held.rows.iter_mut());
        let moved = self
            .reorders
            .iter_mut()
            .filter(|(playlist, _)| playlist.is_local())
            .flat_map(|(_, order)| order.base.iter_mut().chain(order.wanted.iter_mut()));
        for id in held.chain(moved) {
            reseat(id, former, main);
        }
    }

    fn listed_song(&self, id: &TrackId) -> Option<&Track> {
        if !id.of_main() {
            return None;
        }
        self.held(Shelf::Streaming).ready()?.tracks.find(id)
    }
}

pub(super) fn tell_unkept(why: Unkept, count: usize, cx: &mut App) {
    log::info!("library: left {count} songs out of a playlist: {why:?}");
    let mut toast = Toast::new(Outcome::Failed, why.key()).count(count);
    if let Some(name) = why.name() {
        toast = toast.name(name);
    }
    if let Unkept::SignedOut(_) = why {
        toast = toast.open("toast-sign-in", Target::ProviderSettings);
    }
    Toasts::post(toast, cx);
}

fn owner_of<'a>(
    clients: &'a HashMap<Arc<str>, Arc<dyn MusicApi>>,
    claim: &Claim,
) -> anyhow::Result<&'a Arc<dyn MusicApi>> {
    clients
        .get(&claim.slot)
        .context("no account reads this song")
}

fn reseat(id: &mut TrackId, former: Option<&str>, main: Option<&str>) {
    let named = match (&*id, former) {
        (TrackId::Provider(native), Some(former)) => SideId {
            slot: former.into(),
            id: native.clone(),
        },
        (TrackId::Side(side), _) => SideId::clone(side),
        _ => return,
    };
    *id = match main == Some(&*named.slot) {
        true => TrackId::Provider(named.id),
        false => TrackId::from(named),
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_waiting_row_keeps_its_account_when_another_leads() {
        let cases = [
            ("7", Some("one"), Some("two"), "side:one:7"),
            ("7", Some("one"), None, "side:one:7"),
            ("7", Some("one"), Some("one"), "7"),
            ("side:two:7", Some("one"), Some("two"), "7"),
            ("side:three:7", Some("one"), Some("two"), "side:three:7"),
            ("local:/a.mp3", Some("one"), Some("two"), "local:/a.mp3"),
        ];
        for (row, former, main, expected) in cases {
            let mut id = TrackId::from(row);
            reseat(&mut id, former, main);
            assert_eq!(id, TrackId::from(expected), "{row} under {main:?}");
        }
    }
}
