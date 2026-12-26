use std::collections::HashMap;
use std::time::Duration;

use anyhow::{Context as _, Result, bail, ensure};
use music::kept::KeptSong;
use music::{ArtistRef, ItemId, SideId, Track, TrackId};
use rusqlite::types::ValueRef;
use rusqlite::{Connection, OptionalExtension as _, Params, Row, params};

use super::{Store, begin, stamp, touch};

const SONGS: &str = "side:*";

const ORDER: &str = "SELECT playlist_id, o.track_id, home, name, artists, artist_refs, album,
        album_id, cover, duration_ms, explicit, isrc, seen_at, gone_at
     FROM playlist_tracks o";

const FACTS: &str = "LEFT JOIN playlist_songs s ON s.track_id = o.track_id";

const NO_FACTS: &str = "LEFT JOIN (SELECT NULL AS home, NULL AS name, NULL AS artists,
        NULL AS artist_refs, NULL AS album, NULL AS album_id, NULL AS cover, NULL AS duration_ms,
        NULL AS explicit, NULL AS isrc, NULL AS seen_at, NULL AS gone_at) ON 0";

const WRITE: &str = "INSERT INTO playlist_songs (track_id, home, name, artists, artist_refs, album,
        album_id, cover, duration_ms, explicit, isrc, seen_at)
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
     ON CONFLICT (track_id) DO UPDATE SET
        name = excluded.name,
        artists = excluded.artists,
        artist_refs = CASE
            WHEN ?13 OR artists IS NOT excluded.artists OR NOT json_valid(artist_refs)
            THEN excluded.artist_refs ELSE artist_refs END,
        album = excluded.album,
        album_id = CASE
            WHEN excluded.album_id IS NOT NULL OR album IS NOT excluded.album
            THEN excluded.album_id ELSE album_id END,
        cover = COALESCE(excluded.cover, cover),
        duration_ms = CASE
            WHEN excluded.duration_ms > 0 THEN excluded.duration_ms ELSE duration_ms END,
        explicit = excluded.explicit,
        isrc = COALESCE(excluded.isrc, isrc),
        seen_at = excluded.seen_at,
        gone_at = NULL
     WHERE home IS excluded.home AND ?3 <> ''";

const MARK: &str = "INSERT INTO playlist_songs (track_id, name, artists, artist_refs, album,
        duration_ms, explicit, seen_at, gone_at)
     VALUES (?1, '', '', '[]', '', 0, 0, ?2, ?2)
     ON CONFLICT (track_id) DO UPDATE SET
        seen_at = excluded.seen_at,
        gone_at = COALESCE(gone_at, excluded.gone_at)";

pub struct Placed {
    pub text: String,
    pub song: Option<Box<Song>>,
}

pub struct Song {
    pub id: SideId,
    pub home: Option<String>,
    pub gone: bool,
    pub seen_at: i64,
    pub facts: Track,
}

pub struct Added<'a> {
    text: String,
    song: Option<&'a KeptSong>,
}

impl<'a> Added<'a> {
    pub fn file(text: String) -> Self {
        Self { text, song: None }
    }

    pub fn song(text: String, song: &'a KeptSong) -> Self {
        Self {
            text,
            song: Some(song),
        }
    }
}

impl Store {
    pub fn rows(&self, id: &str) -> Result<Vec<Placed>> {
        let rows = self.placed("WHERE playlist_id = ?1 ORDER BY position", [id])?;
        Ok(rows.into_iter().map(|(_, placed)| placed).collect())
    }

    pub fn every_row(&self) -> Result<HashMap<String, Vec<Placed>>> {
        let mut playlists: HashMap<String, Vec<Placed>> = HashMap::new();
        for (playlist, placed) in self.placed("ORDER BY playlist_id, position", [])? {
            match playlists.get_mut(&playlist) {
                Some(rows) => rows.push(placed),
                None => {
                    playlists.insert(playlist, vec![placed]);
                }
            }
        }
        Ok(playlists)
    }

    fn placed(&self, which: &str, params: impl Params + Copy) -> Result<Vec<(String, Placed)>> {
        let connection = self.open()?;
        let read = |facts: &str| -> rusqlite::Result<Vec<(String, Placed)>> {
            let mut query = connection.prepare(&format!("{ORDER} {facts} {which}"))?;
            let rows = query.query_map(params, |row| Ok(text(row, 0).zip(placed(row))))?;
            rows.filter_map(rusqlite::Result::transpose).collect()
        };
        read(FACTS)
            .or_else(|error| {
                log::warn!("local: cannot read what is known of the kept songs: {error}");
                read(NO_FACTS)
            })
            .context("cannot read the local playlists")
    }

    pub fn append(&self, id: &str, added: &[Added]) -> Result<()> {
        let mut connection = self.open()?;
        let transaction =
            begin(&mut connection).context("cannot add tracks to a local playlist")?;
        let known: bool = transaction
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM playlists WHERE id = ?1)",
                [id],
                |row| row.get(0),
            )
            .context("cannot find a local playlist")?;
        ensure!(known, "cannot find local playlist {id}");
        let start: i64 = transaction
            .query_row(
                "SELECT COALESCE(MAX(CAST(position AS INTEGER)), -1) + 1
                 FROM playlist_tracks WHERE playlist_id = ?1",
                [id],
                |row| row.get(0),
            )
            .context("cannot place a track in a local playlist")?;
        {
            let mut place = transaction
                .prepare(
                    "INSERT OR IGNORE INTO playlist_tracks (playlist_id, track_id, position)
                     VALUES (?1, ?2, ?3)",
                )
                .context("cannot add a track to a local playlist")?;
            let mut write = transaction
                .prepare(WRITE)
                .context("cannot keep a song in a local playlist")?;
            for (position, added) in (start..).zip(added) {
                if let Some(song) = added.song {
                    make_room(&transaction, &added.text, song.home.as_deref())?;
                    write
                        .execute(facts(&added.text, song)?)
                        .context("cannot keep a song in a local playlist")?;
                }
                place
                    .execute(params![id, added.text, position])
                    .context("cannot add a track to a local playlist")?;
            }
        }
        touch(&transaction, id)?;
        transaction
            .commit()
            .context("cannot add tracks to a local playlist")
    }

    pub fn kept(&self) -> Result<Vec<(String, Option<String>)>> {
        let connection = self.open()?;
        let mut query = connection
            .prepare(
                "SELECT DISTINCT o.track_id, home FROM playlist_tracks o
                 LEFT JOIN playlist_songs s ON s.track_id = o.track_id
                 WHERE o.track_id GLOB ?1",
            )
            .context("cannot read the songs kept in playlists")?;
        let rows = query
            .query_map([SONGS], |row| Ok(text(row, 0).map(|id| (id, text(row, 1)))))
            .context("cannot read the songs kept in playlists")?;
        rows.filter_map(rusqlite::Result::transpose)
            .collect::<rusqlite::Result<Vec<_>>>()
            .context("cannot read the songs kept in playlists")
    }

    pub fn keeps_songs(&self) -> Result<bool> {
        self.open()?
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM playlist_tracks WHERE track_id GLOB ?1)",
                [SONGS],
                |row| row.get(0),
            )
            .context("cannot look for songs kept in playlists")
    }

    pub fn renew(&self, songs: &[(String, &KeptSong)]) -> Result<()> {
        if songs.is_empty() {
            return Ok(());
        }
        let mut connection = self.open()?;
        let transaction = begin(&mut connection).context("cannot renew kept songs")?;
        {
            let mut write = transaction
                .prepare(WRITE)
                .context("cannot renew kept songs")?;
            for (text, song) in songs {
                write
                    .execute(facts(text, song)?)
                    .context("cannot renew kept songs")?;
            }
        }
        transaction.commit().context("cannot renew kept songs")
    }

    pub fn mark_gone(&self, track_ids: &[String], gone: bool) -> Result<()> {
        if track_ids.is_empty() {
            return Ok(());
        }
        let mut connection = self.open()?;
        let transaction = begin(&mut connection).context("cannot mark kept songs")?;
        {
            let mut mark = transaction
                .prepare(match gone {
                    true => MARK,
                    false => {
                        "UPDATE playlist_songs SET gone_at = NULL, seen_at = ?2 WHERE track_id = ?1"
                    }
                })
                .context("cannot mark kept songs")?;
            for id in track_ids {
                mark.execute(params![id, stamp()])
                    .context("cannot mark kept songs")?;
            }
        }
        transaction.commit().context("cannot mark kept songs")
    }

    pub fn sweep(&self) -> Result<usize> {
        self.open()?
            .execute(
                "DELETE FROM playlist_songs
                 WHERE track_id NOT IN (SELECT track_id FROM playlist_tracks)",
                [],
            )
            .context("cannot sweep songs no playlist holds")
    }
}

fn make_room(connection: &Connection, text: &str, home: Option<&str>) -> Result<()> {
    let same: Option<bool> = connection
        .query_row(
            "SELECT home IS ?2 FROM playlist_songs WHERE track_id = ?1",
            params![text, home],
            |row| row.get(0),
        )
        .optional()
        .context("cannot look up a kept song")?;
    if same != Some(false) {
        return Ok(());
    }
    let held: bool = connection
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM playlist_tracks WHERE track_id = ?1)",
            [text],
            |row| row.get(0),
        )
        .context("cannot look up a kept song")?;
    if held {
        bail!("a playlist holds another server's song under the same id");
    }
    connection
        .execute("DELETE FROM playlist_songs WHERE track_id = ?1", [text])
        .context("cannot forget a song no playlist holds")?;
    Ok(())
}

fn facts<'a>(text: &'a str, song: &'a KeptSong) -> Result<impl Params + 'a> {
    let track = &song.facts;
    let credits = track.native_credits();
    let refs = serde_json::to_string(&credits).context("cannot write a song's artists")?;
    let seen_at = match track.name.is_empty() {
        true => 0,
        false => stamp(),
    };
    Ok((
        text,
        song.home.as_deref(),
        track.name.as_str(),
        &*track.artists,
        refs,
        &*track.album,
        track.native_album().map(|album| album.as_str().to_owned()),
        track.cover.as_deref(),
        i64::try_from(track.duration.as_millis()).unwrap_or(i64::MAX),
        track.explicit,
        track.meta.isrc.as_deref(),
        seen_at,
        credits.iter().any(|artist| artist.id.is_some()),
    ))
}

fn placed(row: &Row) -> Option<Placed> {
    let text = text(row, 1).or_else(|| {
        log::warn!("local: a playlist row names no track and is left out");
        None
    })?;
    let song = TrackId::from(text.as_str())
        .side()
        .map(|id| Box::new(song(row, id.clone())));
    Some(Placed { text, song })
}

fn song(row: &Row, id: SideId) -> Song {
    let refs: Option<Vec<ArtistRef>> =
        text(row, 5).and_then(|refs| serde_json::from_str(&refs).ok());
    let gone = number(row, 13).is_some();
    let name = text(row, 3).unwrap_or_default();
    let whole = gone || (refs.is_some() && !name.is_empty());
    let mut facts = Track {
        name,
        artists: text(row, 4).unwrap_or_default().into(),
        artist_refs: refs.unwrap_or_default().into(),
        album: text(row, 6).unwrap_or_default().into(),
        album_id: text(row, 7).map(|id| ItemId::read(&id)),
        cover: text(row, 8).map(Into::into),
        duration: number(row, 9)
            .and_then(|millis| u64::try_from(millis).ok())
            .map(Duration::from_millis)
            .unwrap_or_default(),
        explicit: number(row, 10).is_some_and(|explicit| explicit != 0),
        ..Track::default()
    };
    if let Some(isrc) = text(row, 11) {
        facts.meta.edit(|meta| meta.isrc = Some(isrc));
    }
    Song {
        id,
        home: text(row, 2),
        gone,
        seen_at: number(row, 12).filter(|_| whole).unwrap_or_default(),
        facts,
    }
}

pub fn text(row: &Row, at: usize) -> Option<String> {
    match row.get_ref(at) {
        Ok(ValueRef::Text(text)) => Some(String::from_utf8_lossy(text).into_owned()),
        _ => None,
    }
}

pub fn number(row: &Row, at: usize) -> Option<i64> {
    match row.get_ref(at) {
        Ok(ValueRef::Integer(number)) => Some(number),
        _ => None,
    }
}
