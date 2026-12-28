use std::collections::{HashMap, HashSet};
use std::sync::{Arc, PoisonError, RwLock};

use anyhow::{Result, bail, ensure};
use async_trait::async_trait;
use music::features::MixedPlaylists;
use music::kept::{Away, Entry, KeptSong, Seated, Seats};
use music::{SideId, Track, TrackId};

use super::LocalClient;
use crate::store::{Added, Placed, Song};

#[derive(Default)]
pub struct Seating {
    seats: RwLock<Arc<Seats>>,
    marks: RwLock<HashMap<SideId, Mark>>,
}

#[derive(Clone, Default, PartialEq)]
struct Mark {
    home: Option<String>,
    gone: bool,
}

pub enum Shown<'a> {
    File(&'a Track),
    Song(Seated, &'a Song),
}

struct Places {
    seats: Arc<Seats>,
    owned: HashMap<SideId, Vec<String>>,
    homes: HashMap<String, Option<String>>,
}

impl Seating {
    fn seats(&self) -> Arc<Seats> {
        self.seats
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn mark(&self, change: impl FnOnce(&mut HashMap<SideId, Mark>)) {
        change(&mut self.marks.write().unwrap_or_else(PoisonError::into_inner));
    }
}

impl Shown<'_> {
    pub fn id(&self) -> Option<&TrackId> {
        match self {
            Self::File(track) => track.id.as_ref(),
            Self::Song(seated, _) => Some(seated.id()),
        }
    }

    pub fn cover(&self) -> Option<&str> {
        match self {
            Self::File(track) => track.cover.as_deref(),
            Self::Song(_, song) => song.facts.cover.as_deref(),
        }
    }

    fn track(&self) -> Track {
        match self {
            Self::File(track) => (*track).clone(),
            Self::Song(seated, song) => seated.track(song.facts.clone()),
        }
    }
}

impl Places {
    fn new(seats: Arc<Seats>, rows: impl IntoIterator<Item = (String, Option<String>)>) -> Self {
        let mut owned: HashMap<SideId, Vec<String>> = HashMap::new();
        let mut homes = HashMap::new();
        for (text, home) in rows {
            let id = TrackId::from(text.as_str());
            if let Some(owner) = id.side().and_then(|id| owner(&seats, id, home.as_deref())) {
                owned.entry(owner).or_default().push(text.clone());
            }
            homes.insert(text, home);
        }
        Self {
            seats,
            owned,
            homes,
        }
    }

    fn of(&self, song: &KeptSong) -> Vec<String> {
        let id = SideId {
            slot: song.slot.clone(),
            id: song.id.clone(),
        };
        let owned = owner(&self.seats, &id, song.home.as_deref())
            .and_then(|owner| self.owned.get(&owner))
            .cloned();
        let text = song.row().to_string();
        owned
            .or_else(|| (self.homes.get(&text)? == &song.home).then(|| vec![text]))
            .unwrap_or_default()
    }

    fn named(&self, song: &SideId) -> Vec<String> {
        let mut named = self.owned.get(song).cloned().unwrap_or_default();
        let text = TrackId::from(song.clone()).to_string();
        let Some(home) = self.homes.get(&text) else {
            return named;
        };
        if !named.contains(&text) && owner(&self.seats, song, home.as_deref()).is_some() {
            named.push(text);
        }
        named
    }
}

impl LocalClient {
    pub(super) fn shown<'a>(&'a self, rows: &'a [Placed]) -> Vec<(usize, Shown<'a>)> {
        let seats = self.seating.seats();
        let mut files = HashSet::new();
        let mut songs = HashSet::new();
        let mut shown = Vec::with_capacity(rows.len());
        for (at, row) in rows.iter().enumerate() {
            let place = match &row.song {
                Some(song) => {
                    let seated = seats.seat(&song.id, song.home.as_deref(), song.gone);
                    match songs.insert((seated.id().clone(), seated.away().is_some())) {
                        true => Shown::Song(seated, song),
                        false => continue,
                    }
                }
                None => match self.local_track(&row.text) {
                    Some(track) if files.insert(track.id.as_ref()) => Shown::File(track),
                    _ => continue,
                },
            };
            shown.push((at, place));
        }
        shown
    }

    pub(super) fn listed(&self, playlist_id: &str) -> Result<Vec<Track>> {
        let rows = self.store.rows(playlist_id)?;
        let shown = self.shown(&rows);
        self.seating.mark(|marks| {
            for (_, place) in &shown {
                let Shown::Song(seated, song) = place else {
                    continue;
                };
                let Some(id) = seated.id().side() else {
                    continue;
                };
                let mark = Mark {
                    home: song.home.clone(),
                    gone: song.gone,
                };
                match mark == Mark::default() {
                    true => marks.remove(id),
                    false => marks.insert(id.clone(), mark),
                };
            }
        });
        Ok(shown.iter().map(|(_, place)| place.track()).collect())
    }

    pub(super) fn files(&self, track_ids: &[String]) -> Result<Vec<String>> {
        track_ids
            .iter()
            .map(|id| {
                ensure!(
                    TrackId::from(id).is_local(),
                    "cannot keep a song in a local playlist without its account"
                );
                Ok(self.current_id(id))
            })
            .collect()
    }

    pub(super) fn rows_of(&self, playlist_id: &str, track_ids: &[String]) -> Result<Vec<String>> {
        let mut found = Vec::with_capacity(track_ids.len());
        let mut songs = HashSet::new();
        for id in track_ids {
            match TrackId::from(id) {
                TrackId::Local(_) => found.extend(self.aliases(&self.current_id(id), false)),
                song => {
                    songs.insert(song);
                }
            }
        }
        if songs.is_empty() {
            return Ok(found);
        }
        let rows = self.store.rows(playlist_id)?;
        let seats = self.seating.seats();
        let mut named: HashMap<TrackId, Vec<(bool, &str)>> = HashMap::new();
        for row in &rows {
            let Some(song) = &row.song else {
                continue;
            };
            let seated = seats.seat(&song.id, song.home.as_deref(), song.gone);
            if songs.contains(seated.id()) {
                named
                    .entry(seated.id().clone())
                    .or_default()
                    .push((seated.away().is_none(), &row.text));
            }
        }
        for song in &songs {
            let Some(rows) = named.get(song) else {
                bail!("the playlist changed before the song was removed");
            };
            let playable = rows.iter().any(|(playable, _)| *playable);
            found.extend(
                rows.iter()
                    .filter(|(one, _)| *one == playable)
                    .map(|(_, text)| (*text).to_owned()),
            );
        }
        Ok(found)
    }
}

#[async_trait]
impl MixedPlaylists for LocalClient {
    fn seat(&self, seats: Seats) {
        *self
            .seating
            .seats
            .write()
            .unwrap_or_else(PoisonError::into_inner) = Arc::new(seats);
    }

    fn mixed(&self) -> bool {
        self.store.keeps_songs().unwrap_or_else(|error| {
            log::warn!("local: {error:#}");
            true
        })
    }

    fn away(&self, song: &SideId) -> Option<Away> {
        let seats = self.seating.seats();
        let marks = self
            .seating
            .marks
            .read()
            .unwrap_or_else(PoisonError::into_inner);
        let (home, gone) = match marks.get(song) {
            Some(mark) => (mark.home.as_deref(), mark.gone),
            None => {
                let mut known = seats.main.iter().chain(&seats.sides).chain(&seats.known);
                let seat = known.find(|seat| seat.slot == song.slot);
                (seat.and_then(|seat| seat.home.as_deref()), false)
            }
        };
        seats.seat(song, home, gone).away()
    }

    async fn keep(&self, playlist_id: &str, entries: &[Entry]) -> Result<()> {
        let rows = self.store.rows(playlist_id)?;
        let songs = rows
            .into_iter()
            .filter_map(|row| Some((row.text, row.song?.home)));
        let places = Places::new(self.seating.seats(), songs);
        let mut added = Vec::with_capacity(entries.len());
        for entry in entries {
            match entry {
                Entry::File(id) => {
                    let ids = self.files(std::slice::from_ref(id))?;
                    added.extend(ids.into_iter().map(Added::file));
                }
                Entry::Song(song) => {
                    ensure!(
                        !song.slot.is_empty() && !song.id.is_empty(),
                        "cannot keep a song in a local playlist without its account"
                    );
                    let held = places.of(song).into_iter().next();
                    let text = held.unwrap_or_else(|| song.row().to_string());
                    added.push(Added::song(text, song));
                }
            }
        }
        self.store.append(playlist_id, &added)
    }

    async fn renew(&self, songs: &[KeptSong]) -> Result<()> {
        let places = Places::new(self.seating.seats(), self.store.kept()?);
        let renewed: Vec<(String, &KeptSong)> = songs
            .iter()
            .filter(|song| !song.facts.name.is_empty())
            .flat_map(|song| places.of(song).into_iter().map(move |text| (text, song)))
            .collect();
        self.store.renew(&renewed)?;
        self.seating.mark(|marks| {
            for (text, _) in &renewed {
                noted(marks, text, None, false);
            }
        });
        Ok(())
    }

    async fn mark_gone(&self, songs: &[SideId], gone: bool) -> Result<()> {
        let places = Places::new(self.seating.seats(), self.store.kept()?);
        let marked: Vec<String> = songs.iter().flat_map(|song| places.named(song)).collect();
        self.store.mark_gone(&marked, gone)?;
        self.seating.mark(|marks| {
            for text in &marked {
                noted(marks, text, places.homes.get(text), gone);
            }
        });
        Ok(())
    }

    async fn stale(&self, playlist_id: &str, before: i64, limit: usize) -> Result<Vec<SideId>> {
        let seats = self.seating.seats();
        let mut stale: Vec<(i64, SideId)> = self
            .store
            .rows(playlist_id)?
            .into_iter()
            .filter_map(|row| row.song)
            .filter(|song| song.seen_at < before)
            .filter_map(|song| {
                let owner = owner(&seats, &song.id, song.home.as_deref())?;
                Some((song.seen_at, owner))
            })
            .collect();
        stale.sort_by_key(|(seen_at, _)| *seen_at);
        let mut seen = HashSet::new();
        Ok(stale
            .into_iter()
            .map(|(_, song)| song)
            .filter(|song| seen.insert(song.clone()))
            .take(limit)
            .collect())
    }
}

fn noted(marks: &mut HashMap<SideId, Mark>, text: &str, home: Option<&Option<String>>, gone: bool) {
    let id = TrackId::from(text);
    let Some(id) = id.side() else {
        return;
    };
    match (marks.get_mut(id), gone) {
        (Some(mark), _) => mark.gone = gone,
        (None, true) => {
            let home = home.cloned().flatten();
            marks.insert(id.clone(), Mark { home, gone });
        }
        (None, false) => {}
    }
}

fn owner(seats: &Seats, song: &SideId, home: Option<&str>) -> Option<SideId> {
    match seats.seat(song, home, false) {
        Seated::Side(TrackId::Side(id)) => Some(SideId::clone(&id)),
        Seated::Main(TrackId::Provider(id)) => Some(SideId {
            slot: seats.main.as_ref()?.slot.clone(),
            id,
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::time::Duration;

    use music::features::{PlaylistFiles, PlaylistOrder};
    use music::kept::Seat;
    use music::{ArtistRef, ItemId, MusicApi, ScanReport, order};
    use storage::{Cache, Database};

    use super::*;
    use crate::index::Index;
    use crate::scan::Scanned;

    const SERVER: &str = "https://a";

    fn client(folder: &Path, files: &[&str]) -> LocalClient {
        let tracks = files
            .iter()
            .map(|id| Track {
                id: Some(TrackId::from(*id)),
                name: (*id).to_owned(),
                playable: true,
                ..Track::default()
            })
            .collect();
        let scanned = Scanned {
            tracks,
            albums: vec![],
            portraits: HashMap::new(),
            banners: HashMap::new(),
            artists: vec![],
            report: ScanReport::default(),
        };
        let index = Index::new(Cache::at(folder.join("cache.sqlite")));
        LocalClient::new(scanned, database(folder), index)
    }

    fn database(folder: &Path) -> Database {
        Database::at(folder.join("state.sqlite"))
    }

    fn run(folder: &Path, sql: &str) {
        database(folder).open().unwrap().execute_batch(sql).unwrap();
    }

    fn seat(slot: &str) -> Seat {
        Seat {
            slot: slot.into(),
            home: slot.starts_with("three").then(|| SERVER.to_owned()),
        }
    }

    fn led_by(main: &str, sides: &[&str]) -> Seats {
        Seats {
            main: Some(seat(main)),
            sides: sides.iter().map(|slot| seat(slot)).collect(),
            known: vec![],
            services: ["one", "two", "three"].map(Arc::from).into(),
            mixing: true,
            offline: false,
        }
    }

    fn song(slot: &str, id: &str) -> KeptSong {
        KeptSong {
            slot: slot.into(),
            id: id.to_owned(),
            home: seat(slot).home,
            facts: Track {
                id: Some(TrackId::from(id)),
                name: format!("Song {id}"),
                artists: "Someone".into(),
                artist_refs: [ArtistRef {
                    id: Some(ItemId::provider("artist")),
                    name: "Someone".to_owned(),
                    ..ArtistRef::default()
                }]
                .into(),
                album: "Album".into(),
                album_id: Some(ItemId::provider("album")),
                cover: Some(format!("https://art/{id}").into()),
                duration: Duration::from_secs(200),
                ..Track::default()
            },
        }
    }

    fn entry(slot: &str, id: &str) -> Entry {
        Entry::Song(Box::new(song(slot, id)))
    }

    fn file(id: &str) -> Entry {
        Entry::File(id.to_owned())
    }

    fn side(slot: &str, id: &str) -> SideId {
        SideId {
            slot: slot.into(),
            id: id.to_owned(),
        }
    }

    fn owned(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| (*id).to_owned()).collect()
    }

    async fn ids(client: &LocalClient, playlist: &str) -> Vec<String> {
        let tracks = client.playlist_tracks(playlist).await.unwrap();
        tracks
            .into_iter()
            .map(|track| track.id.unwrap().to_string())
            .collect()
    }

    async fn mix(client: &LocalClient) -> String {
        let playlist = client.create_playlist("Mix").await.unwrap();
        let entries = [
            file("local:a"),
            entry("one", "7"),
            file("local:lost"),
            entry("two", "7"),
            file("local:b"),
            entry("three", "9"),
        ];
        client.keep(&playlist, &entries).await.unwrap();
        playlist
    }

    #[tokio::test]
    async fn a_playlist_lists_files_and_songs_of_every_service_in_one_order() {
        let folder = tempfile::tempdir().unwrap();
        let client = client(folder.path(), &["local:a", "local:b"]);
        assert!(!client.mixed());
        client.seat(led_by("one", &["two"]));
        let playlist = mix(&client).await;
        assert!(client.mixed());

        let detail = client.playlist(&playlist).await.unwrap();
        let read: Vec<_> = detail
            .tracks
            .iter()
            .map(|track| (track.id.clone().unwrap().to_string(), track.playable))
            .collect();
        assert_eq!(
            read,
            [
                ("local:a", true),
                ("7", true),
                ("side:two:7", true),
                ("local:b", true),
                ("side:three:9", false),
            ]
            .map(|(id, playable)| (id.to_owned(), playable))
        );
        assert_eq!(detail.tracks[1].name, "Song 7");
        assert_eq!(detail.tracks[1].album_id, Some(ItemId::provider("album")));
        assert_eq!(detail.tracks[2].album_id, None);
        assert_eq!(client.away(&side("two", "7")), None);
        assert_eq!(client.away(&side("three", "9")), Some(Away::SignedOut));

        let listed = client.playlists().await.unwrap();
        assert_eq!(listed[0].track_count, 5);
        assert_eq!(listed[0].cover.as_deref(), Some("https://art/7"));

        let written = folder.path().join("mix.m3u");
        client.export_playlist(&playlist, &written).await.unwrap();
        let written = std::fs::read_to_string(written).unwrap();
        assert!(!written.contains("Song"), "{written}");
    }

    #[tokio::test]
    async fn songs_out_of_reach_still_give_their_covers_in_the_order_of_the_playlist() {
        let folder = tempfile::tempdir().unwrap();
        let client = client(folder.path(), &["local:a"]);
        client.seat(led_by("one", &["two"]));
        let playlist = client.create_playlist("Mix").await.unwrap();
        let entries = [
            file("local:a"),
            entry("one", "1"),
            entry("two", "2"),
            entry("three", "3"),
            entry("two", "4"),
            entry("one", "5"),
        ];
        client.keep(&playlist, &entries).await.unwrap();
        let drawn = |ids: [&str; 4]| {
            music::CoverOrigin::Songs(ids.map(|id| format!("https://art/{id}")).to_vec())
        };
        let read = async || client.playlists().await.unwrap().remove(0).cover_origin;
        assert_eq!(read().await, drawn(["1", "2", "3", "4"]));
        client.seat(Seats {
            mixing: false,
            sides: vec![],
            ..led_by("one", &[])
        });
        assert_eq!(read().await, drawn(["1", "2", "3", "4"]));

        let seen = ids(&client, &playlist).await;
        let mut wanted = seen.clone();
        order::move_item(&mut wanted, 5, 1);
        client
            .reorder_playlist(&playlist, &seen, &wanted)
            .await
            .unwrap();
        assert_eq!(read().await, drawn(["5", "1", "2", "3"]));
        let page = client.playlist(&playlist).await.unwrap().playlist;
        assert_eq!(page.cover_origin, read().await);
        assert_eq!(page.cover.as_deref(), Some("https://art/5"));
    }

    #[tokio::test]
    async fn a_song_of_the_former_main_service_is_never_read_as_the_new_ones() {
        let folder = tempfile::tempdir().unwrap();
        let client = client(folder.path(), &["local:a", "local:b"]);
        client.seat(led_by("one", &["two", "three"]));
        let playlist = mix(&client).await;
        client.seat(led_by("two", &["one"]));
        assert_eq!(
            ids(&client, &playlist).await,
            ["local:a", "side:one:7", "7", "local:b", "side:three:9"]
        );
        client.seat(Seats {
            mixing: false,
            ..led_by("three", &["one", "two"])
        });
        assert_eq!(
            ids(&client, &playlist).await,
            ["local:a", "side:one:7", "side:two:7", "local:b", "9"]
        );
        assert_eq!(client.away(&side("one", "7")), Some(Away::SwitchOff));
    }

    #[tokio::test]
    async fn a_song_named_without_its_account_is_refused_and_nothing_is_written() {
        let folder = tempfile::tempdir().unwrap();
        let client = client(folder.path(), &["local:a", "local:b"]);
        client.seat(led_by("one", &["two"]));
        let playlist = client.create_playlist("Mix").await.unwrap();
        for text in ["7", "side:two:7", "station:http://radio", ""] {
            let added = owned(&["local:a", text]);
            let answer = client.add_tracks_to_playlist(&playlist, &added).await;
            assert!(answer.is_err(), "{text}");
            assert!(client.add_track_to_playlist(&playlist, text).await.is_err());
            assert!(client.keep(&playlist, &[file(text)]).await.is_err());
        }
        assert!(client.keep("gone", &[entry("one", "7")]).await.is_err());
        assert!(client.store.every_row().unwrap().is_empty());
        assert!(!client.mixed());
    }

    #[tokio::test]
    async fn a_removed_or_moved_song_is_found_among_the_rows_the_playlist_has() {
        let folder = tempfile::tempdir().unwrap();
        let client = client(folder.path(), &["local:a", "local:b"]);
        client.seat(led_by("one", &["two"]));
        let playlist = mix(&client).await;

        let seen = ids(&client, &playlist).await;
        let mut wanted = seen.clone();
        order::move_item(&mut wanted, 4, 0);
        order::move_item(&mut wanted, 2, 4);
        client
            .reorder_playlist(&playlist, &seen, &wanted)
            .await
            .unwrap();
        assert_eq!(ids(&client, &playlist).await, wanted);
        let before = client.store.tracks(&playlist).unwrap();
        assert_eq!(before.len(), 6);

        for unknown in ["8", "side:one:7", "side:two:8"] {
            let asked = owned(&["local:a", unknown]);
            let answer = client.remove_tracks_from_playlist(&playlist, &asked).await;
            assert!(answer.is_err(), "{unknown}");
        }
        assert!(
            client
                .reorder_playlist(&playlist, &seen, &wanted)
                .await
                .is_err()
        );
        assert_eq!(client.store.tracks(&playlist).unwrap(), before);

        client
            .remove_track_from_playlist(&playlist, "7")
            .await
            .unwrap();
        client
            .remove_tracks_from_playlist(&playlist, &owned(&["side:three:9", "local:a"]))
            .await
            .unwrap();
        let mut left = client.store.tracks(&playlist).unwrap();
        left.sort();
        assert_eq!(left, ["local:b", "local:lost", "side:two:7"]);
    }

    #[tokio::test]
    async fn a_song_read_through_another_account_stays_one_row() {
        let folder = tempfile::tempdir().unwrap();
        let client = client(folder.path(), &[]);
        client.seat(led_by("one", &["two-9a"]));
        let playlist = client.create_playlist("Mix").await.unwrap();
        let first = [entry("one", "1"), entry("two-9a", "7")];
        client.keep(&playlist, &first).await.unwrap();

        client.seat(led_by("two", &["one"]));
        assert_eq!(ids(&client, &playlist).await, ["side:one:1", "7"]);
        client
            .keep(&playlist, &[entry("two", "7"), entry("two", "8")])
            .await
            .unwrap();
        assert_eq!(
            client.store.tracks(&playlist).unwrap(),
            ["side:one:1", "side:two-9a:7", "side:two:8"]
        );
        let all = client.stale(&playlist, i64::MAX, 9).await.unwrap();
        assert_eq!(all, [side("one", "1"), side("two", "7"), side("two", "8")]);

        let mut fresher = song("two", "7");
        fresher.facts.name = "Renamed".to_owned();
        client.renew(&[fresher, song("two", "404")]).await.unwrap();
        let tracks = client.playlist_tracks(&playlist).await.unwrap();
        assert_eq!(tracks[1].name, "Renamed");
        assert_eq!(client.store.kept().unwrap().len(), 3);

        client.seat(led_by("two", &["one", "two-9a"]));
        client.keep(&playlist, &[entry("two", "7")]).await.unwrap();
        client.seat(led_by("one", &["two"]));
        assert_eq!(
            ids(&client, &playlist).await,
            ["1", "side:two:7", "side:two:8"]
        );
        client
            .remove_track_from_playlist(&playlist, "side:two:7")
            .await
            .unwrap();
        assert_eq!(
            client.store.tracks(&playlist).unwrap(),
            ["side:one:1", "side:two:8"]
        );
    }

    #[tokio::test]
    async fn a_song_its_service_dropped_keeps_its_place_until_it_is_back() {
        let folder = tempfile::tempdir().unwrap();
        let client = client(folder.path(), &["local:a", "local:b"]);
        client.seat(led_by("one", &["two"]));
        let playlist = mix(&client).await;
        client.mark_gone(&[side("one", "7")], true).await.unwrap();
        let tracks = client.playlist_tracks(&playlist).await.unwrap();
        assert!(tracks[1].has_id("side:one:7") && !tracks[1].playable);
        assert_eq!(tracks[1].name, "Song 7");
        assert_eq!(client.away(&side("one", "7")), Some(Away::Gone));
        let asked = client.stale(&playlist, i64::MAX, 9).await.unwrap();
        assert!(asked.contains(&side("one", "7")));
        assert!(!asked.contains(&side("three", "9")));

        client.renew(&[song("one", "7")]).await.unwrap();
        assert_eq!(client.away(&side("one", "7")), None);
        assert_eq!(ids(&client, &playlist).await[1], "7");
    }

    #[tokio::test]
    async fn facts_without_ids_do_not_erase_the_ids_already_known() {
        let folder = tempfile::tempdir().unwrap();
        let client = client(folder.path(), &[]);
        client.seat(led_by("one", &["two"]));
        let playlist = client.create_playlist("Mix").await.unwrap();
        client.keep(&playlist, &[entry("one", "7")]).await.unwrap();
        let mut seen_beside = song("one", "7");
        seen_beside.facts = seen_beside.facts.into_side("one");
        seen_beside.facts.cover = None;
        let blank = KeptSong {
            facts: Track::default(),
            ..song("one", "7")
        };
        for song in [seen_beside, blank] {
            let entries = [Entry::Song(Box::new(song))];
            client.keep(&playlist, &entries).await.unwrap();
            let track = client.playlist_tracks(&playlist).await.unwrap().remove(0);
            assert_eq!(track.name, "Song 7");
            assert_eq!(track.album_id, Some(ItemId::provider("album")));
            assert_eq!(track.artist_refs[0].id, Some(ItemId::provider("artist")));
            assert!(track.cover.is_some());
        }
    }

    #[tokio::test]
    async fn another_servers_song_never_takes_the_place_of_one_with_the_same_id() {
        let folder = tempfile::tempdir().unwrap();
        let client = client(folder.path(), &["local:a"]);
        client.seat(led_by("one", &["three"]));
        let playlist = client.create_playlist("Mix").await.unwrap();
        client
            .keep(&playlist, &[entry("three", "9")])
            .await
            .unwrap();

        let elsewhere = Seat {
            slot: "three".into(),
            home: Some("https://b".to_owned()),
        };
        client.seat(Seats {
            sides: vec![elsewhere.clone()],
            ..led_by("one", &[])
        });
        let mut other = song("three", "9");
        other.home = elsewhere.home;
        other.facts.name = "Another song".to_owned();
        let entries = [file("local:a"), Entry::Song(Box::new(other.clone()))];
        assert!(client.keep(&playlist, &entries).await.is_err());
        client.renew(std::slice::from_ref(&other)).await.unwrap();
        client.mark_gone(&[side("three", "9")], true).await.unwrap();

        let tracks = client.playlist_tracks(&playlist).await.unwrap();
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].name, "Song 9");
        assert_eq!(client.away(&side("three", "9")), Some(Away::OtherServer));

        client
            .remove_track_from_playlist(&playlist, "side:three:9")
            .await
            .unwrap();
        client.keep(&playlist, &entries).await.unwrap();
        let tracks = client.playlist_tracks(&playlist).await.unwrap();
        assert_eq!(tracks[1].name, "Another song");
        assert!(tracks[1].playable);
    }

    #[tokio::test]
    async fn a_damaged_row_takes_no_other_with_it() {
        let folder = tempfile::tempdir().unwrap();
        let client = client(folder.path(), &["local:a", "local:b"]);
        client.seat(led_by("one", &["two", "three"]));
        let playlist = mix(&client).await;
        run(
            folder.path(),
            &format!(
                "DELETE FROM playlist_songs WHERE track_id = 'side:one:7';
                 UPDATE playlist_songs SET artist_refs = 'no json', duration_ms = 'long',
                    cover = x'00ff' WHERE track_id = 'side:two:7';
                 INSERT INTO playlist_songs VALUES
                    ('side:one:orphan', NULL, 'Orphan', '', '[]', '', NULL, NULL, 0, 0, NULL, 0, NULL);
                 INSERT INTO playlist_tracks VALUES
                    ('{playlist}', 'side:', 10), ('{playlist}', 'side:one', 11),
                    ('{playlist}', 'side:one:', 12), ('{playlist}', 'side::7', 13),
                    ('{playlist}', x'ff00', 14), ('{playlist}', 'side:six:1', 'nowhere'),
                    (x'01', x'02', x'03');
                 INSERT INTO playlists VALUES (x'aa', x'bb', x'cc'), ('local-playlist:2', x'bb', 'x');"
            ),
        );
        client.store.sweep().unwrap();
        let listed = client.playlists().await.unwrap();
        assert_eq!(listed.len(), 2);

        let tracks = client.playlist_tracks(&playlist).await.unwrap();
        let read: Vec<_> = tracks
            .iter()
            .map(|track| (track.id.clone().unwrap().to_string(), track.name.as_str()))
            .collect();
        assert_eq!(
            read,
            [
                ("local:a", "local:a"),
                ("7", ""),
                ("side:two:7", "Song 7"),
                ("local:b", "local:b"),
                ("side:three:9", "Song 9"),
                ("side::", ""),
                ("side:one:", ""),
                ("side::7", ""),
                ("side:six:1", ""),
            ]
            .map(|(id, name)| (id.to_owned(), name))
        );
        assert_eq!(&*tracks[2].artists, "Someone");
        assert_eq!(
            client.stale(&playlist, 1, 9).await.unwrap(),
            [side("one", "7"), side("two", "7")]
        );
        client
            .renew(&[song("one", "7"), song("two", "7")])
            .await
            .unwrap();
        assert!(client.stale(&playlist, 1, 9).await.unwrap().is_empty());

        let broken = owned(&["side::", "side:one:", "side::7", "side:six:1"]);
        client
            .remove_tracks_from_playlist(&playlist, &broken)
            .await
            .unwrap();
        client.keep(&playlist, &[entry("one", "8")]).await.unwrap();
        assert_eq!(
            ids(&client, &playlist).await,
            ["local:a", "7", "side:two:7", "local:b", "side:three:9", "8"]
        );

        run(folder.path(), "DROP TABLE playlist_songs");
        assert_eq!(ids(&client, &playlist).await.len(), 6);
        assert_eq!(client.playlists().await.unwrap().len(), 2);
    }

    #[tokio::test]
    async fn the_statements_of_1_15_0_leave_every_song_in_place() {
        let folder = tempfile::tempdir().unwrap();
        let client = client(folder.path(), &["local:a", "local:b", "local:c"]);
        client.seat(led_by("one", &["two", "three"]));
        let playlist = mix(&client).await;
        let dropped = client.create_playlist("Dropped").await.unwrap();
        client.keep(&dropped, &[entry("one", "5")]).await.unwrap();

        let connection = database(folder.path()).open().unwrap();
        let start: i64 = connection
            .query_row(
                "SELECT COALESCE(MAX(position), -1) + 1 FROM playlist_tracks WHERE playlist_id = ?",
                [&playlist],
                |row| row.get(0),
            )
            .unwrap();
        connection
            .execute(
                "INSERT OR IGNORE INTO playlist_tracks (playlist_id, track_id, position)
                 VALUES (?, ?, ?)",
                (&playlist, "local:c", start),
            )
            .unwrap();
        let order = [
            "local:b",
            "local:a",
            "side:one:7",
            "local:lost",
            "side:two:7",
            "side:three:9",
            "local:c",
        ];
        for (position, id) in order.iter().enumerate() {
            connection
                .execute(
                    "UPDATE playlist_tracks SET position = ? WHERE playlist_id = ? AND track_id = ?",
                    (position as i64, &playlist, id),
                )
                .unwrap();
        }
        for sql in [
            "DELETE FROM playlist_tracks WHERE playlist_id = ?",
            "DELETE FROM playlists WHERE id = ?",
        ] {
            connection.execute(sql, [&dropped]).unwrap();
        }
        connection
            .execute(
                "DELETE FROM playlist_tracks WHERE playlist_id = ? AND track_id = ?",
                (&playlist, "local:a"),
            )
            .unwrap();

        assert_eq!(client.store.sweep().unwrap(), 1);
        assert_eq!(
            ids(&client, &playlist).await,
            ["local:b", "7", "side:two:7", "side:three:9", "local:c"]
        );
        let tracks = client.playlist_tracks(&playlist).await.unwrap();
        assert!(tracks.iter().all(|track| !track.name.is_empty()));
    }

    #[tokio::test]
    async fn ten_thousand_songs_stay_small_and_are_read_together() {
        let folder = tempfile::tempdir().unwrap();
        let files: Vec<String> = (0..1_000).map(|at| format!("local:{at}")).collect();
        let names: Vec<&str> = files.iter().map(String::as_str).collect();
        let client = client(folder.path(), &names);
        client.seat(led_by("one", &["two"]));
        for at in 0..99 {
            let playlist = client.create_playlist(&format!("List {at}")).await.unwrap();
            let added = &files[at * 10..at * 10 + 10];
            client
                .add_tracks_to_playlist(&playlist, added)
                .await
                .unwrap();
        }
        let playlist = client.create_playlist("Large").await.unwrap();
        let entries: Vec<Entry> = (0..10_000)
            .map(|at| match at % 10 {
                0 => file(&files[at / 10]),
                1..5 => entry("two", &format!("4uLU6hMCjMI75M1A{at:06}")),
                _ => entry("one", &format!("4uLU6hMCjMI75M1A{at:06}")),
            })
            .collect();
        client.keep(&playlist, &entries).await.unwrap();
        let seen = ids(&client, &playlist).await;
        assert_eq!(seen.len(), 10_000);
        assert_eq!(client.playlists().await.unwrap().len(), 100);
        let mut wanted = seen.clone();
        order::move_item(&mut wanted, 9_999, 0);
        client
            .reorder_playlist(&playlist, &seen, &wanted)
            .await
            .unwrap();
        client
            .remove_track_from_playlist(&playlist, &wanted[5])
            .await
            .unwrap();
        assert_eq!(ids(&client, &playlist).await[0], wanted[0]);
        let stale = client.stale(&playlist, i64::MAX, 50).await.unwrap();
        assert_eq!(stale.len(), 50);

        let connection = database(folder.path()).open().unwrap();
        let bytes: i64 = connection
            .query_row(
                "SELECT page_count * page_size FROM pragma_page_count, pragma_page_size",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(bytes < 8 * 1024 * 1024, "{bytes}");
    }
}
