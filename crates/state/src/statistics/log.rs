use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context as _, Result};
use music::{ArtistRef, ItemId, Track, TrackId};
use rusqlite::types::Value;
use rusqlite::{
    Connection, OptionalExtension as _, Transaction, TransactionBehavior, params, params_from_iter,
};
use storage::Database;

use super::ledger::Listen;
use super::meter::{Heard, counts};

const COLUMNS: &str = "scope, provider, track_id, started_at, ended_at, heard_ms, estimated, \
                       name, artists, artist_refs, album, album_id, cover, duration_ms, explicit";
const COLUMN_COUNT: usize = 15;
const ACCOUNTS: &str = "listening-accounts";
const SAME_PLAY_MS: i64 = 5 * 60 * 1_000;
const UNKNOWN_LENGTH_MS: i64 = 3 * 60 * 1_000;

pub(crate) type Row = Vec<Value>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Key {
    pub(super) scope: String,
    pub(super) provider: String,
    pub(super) track_id: String,
    pub(super) started_at: i64,
}

pub(super) enum Write {
    Accounts(Vec<String>),
    Seed {
        scope: String,
        before: i64,
    },
    Begin {
        key: Key,
        track: Box<Track>,
        heard: Heard,
    },
    Heard {
        key: Key,
        heard: Heard,
    },
}

pub(super) struct Listens {
    pub(super) listens: Vec<Listen>,
    pub(super) estimated: Option<i64>,
}

#[derive(Clone)]
pub(super) struct Log {
    database: Database,
}

impl Log {
    pub(super) fn new(database: Database) -> Self {
        Self { database }
    }

    fn open(&self) -> Result<Connection> {
        self.database.open().context("cannot open the listen log")
    }

    pub(super) fn write(&self, writes: Vec<Write>) {
        let mut connection = match self.open() {
            Ok(connection) => connection,
            Err(error) => {
                log::warn!("statistics: {error:#}");
                return;
            }
        };
        for write in writes {
            let written = match write {
                Write::Accounts(scopes) => keep(&connection, &scopes),
                Write::Seed { scope, before } => seed(&mut connection, &scope, before),
                Write::Begin { key, track, heard } => {
                    insert(&connection, &key, &track, &heard, false)
                }
                Write::Heard { key, heard } => update(&connection, &key, &heard),
            };
            if let Err(error) = written {
                log::warn!("statistics: {error:#}");
            }
        }
    }

    pub(super) fn plays(&self, scope: &str, before: i64) -> Result<HashMap<String, u64>> {
        let mut connection = self.open()?;
        seed(&mut connection, scope, before)?;
        let mut query = connection
            .prepare("SELECT track_id, heard_ms, duration_ms FROM listens WHERE scope = ?")
            .context("cannot prepare a count of plays")?;
        let mut rows = query.query(params![scope]).context("cannot count plays")?;
        let mut plays = HashMap::new();
        while let Some(row) = rows.next().context("cannot count a play")? {
            let track_id = row.get_ref(0)?.as_str().context("cannot count a play")?;
            let span = |ms: i64| Duration::from_millis(ms.max(0) as u64);
            if !counts(span(row.get(1)?), span(row.get(2)?)) {
                continue;
            }
            match plays.get_mut(track_id) {
                Some(count) => *count += 1,
                None => {
                    plays.insert(track_id.to_owned(), 1);
                }
            }
        }
        Ok(plays)
    }

    pub(super) fn scopes(&self) -> Result<Vec<String>> {
        let connection = self.open()?;
        if let Some(scopes) = kept(&connection)? {
            return Ok(scopes);
        }
        let mut query = connection
            .prepare("SELECT scope FROM listens GROUP BY scope ORDER BY MAX(started_at) DESC")
            .context("cannot prepare a read of listening accounts")?;
        query
            .query_map([], |row| row.get(0))
            .context("cannot read listening accounts")?
            .collect::<rusqlite::Result<_>>()
            .context("cannot read a listening account")
    }

    pub(super) fn read(&self, scope: &str, before: i64) -> Result<Listens> {
        let mut connection = self.open()?;
        seed(&mut connection, scope, before)?;

        let mut query = connection
            .prepare(
                "SELECT track_id, started_at, heard_ms, estimated, name, artists, artist_refs,
                        album, album_id, cover, duration_ms, explicit
                 FROM listens
                 WHERE scope = ?
                 ORDER BY started_at DESC",
            )
            .context("cannot prepare a listen log read")?;
        let mut rows = query
            .query(params![scope])
            .context("cannot read the listen log")?;

        let mut songs: HashMap<String, Arc<Track>> = HashMap::new();
        let mut listens = Vec::new();
        let mut estimated = None;
        while let Some(row) = rows.next().context("cannot read a listen")? {
            let track_id = row.get_ref(0)?.as_str().context("cannot read a listen")?;
            let song = match songs.get(track_id) {
                Some(song) => song.clone(),
                None => {
                    let song = Arc::new(song(row).context("cannot decode a listen")?);
                    songs.insert(track_id.to_owned(), song.clone());
                    song
                }
            };
            let started_at: i64 = row.get(1)?;
            let heard: i64 = row.get(2)?;
            if row.get::<_, bool>(3)? && estimated.is_none() {
                estimated = Some(started_at);
            }
            listens.push(Listen {
                song,
                started_at,
                heard: Duration::from_millis(heard.max(0) as u64),
            });
        }
        Ok(Listens { listens, estimated })
    }
}

pub(crate) fn take(
    transaction: &Transaction<'_>,
    scope: &str,
    track_id: &str,
    played_at: i64,
) -> Result<Option<Row>> {
    let found = transaction
        .query_row(
            &format!(
                "SELECT rowid, {COLUMNS} FROM listens
                 WHERE scope = ?1 AND track_id = ?2
                   AND started_at <= ?3 + ?4 AND ended_at >= ?3 - ?4
                 ORDER BY max(started_at - ?3, ?3 - ended_at, 0), abs(started_at - ?3)
                 LIMIT 1"
            ),
            params![scope, track_id, played_at, SAME_PLAY_MS],
            |row| {
                let columns = (1..=COLUMN_COUNT)
                    .map(|column| row.get::<_, Value>(column))
                    .collect::<rusqlite::Result<Row>>()?;
                Ok((row.get::<_, i64>(0)?, columns))
            },
        )
        .optional()
        .context("cannot look for a listen")?;
    let Some((id, row)) = found else {
        return Ok(None);
    };
    transaction
        .execute("DELETE FROM listens WHERE rowid = ?", params![id])
        .context("cannot remove a listen")?;
    Ok(Some(row))
}

pub(crate) fn put(transaction: &Transaction<'_>, row: &Row) -> Result<()> {
    transaction
        .execute(
            &format!(
                "INSERT OR IGNORE INTO listens ({COLUMNS}) VALUES ({})",
                vec!["?"; COLUMN_COUNT].join(", ")
            ),
            params_from_iter(row),
        )
        .context("cannot restore a listen")?;
    Ok(())
}

pub(crate) fn wipe(transaction: &Transaction<'_>, scope: &str, at: i64) -> Result<()> {
    transaction
        .execute(
            "DELETE FROM listens WHERE scope = ? AND started_at < ?",
            params![scope, at],
        )
        .context("cannot clear the listen log")?;
    mark_seeded(transaction, scope, at)
}

fn kept(connection: &Connection) -> Result<Option<Vec<String>>> {
    let kept: Option<String> = connection
        .query_row(
            "SELECT value FROM app_state WHERE key = ?",
            params![ACCOUNTS],
            |row| row.get(0),
        )
        .optional()
        .context("cannot read the listening accounts")?;
    Ok(kept.and_then(|kept| serde_json::from_str(&kept).ok()))
}

fn keep(connection: &Connection, scopes: &[String]) -> Result<()> {
    let mut scopes = scopes.to_vec();
    for former in kept(connection)?.unwrap_or_default() {
        if !scopes.contains(&former) {
            scopes.push(former);
        }
    }
    let encoded = serde_json::to_string(&scopes).context("cannot encode the listening accounts")?;
    connection
        .execute(
            "INSERT INTO app_state (key, value) VALUES (?, ?)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![ACCOUNTS, encoded],
        )
        .context("cannot keep the listening accounts")?;
    Ok(())
}

fn mark_seeded(transaction: &Transaction<'_>, scope: &str, at: i64) -> Result<()> {
    transaction
        .execute(
            "INSERT OR IGNORE INTO listen_seeds (scope, seeded_at) VALUES (?, ?)",
            params![scope, at],
        )
        .context("cannot note that the listen log was seeded")?;
    Ok(())
}

fn seed(connection: &mut Connection, scope: &str, before: i64) -> Result<()> {
    if seeded(connection, scope)? {
        return Ok(());
    }
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .context("cannot start seeding the listen log")?;
    if seeded(&transaction, scope)? {
        return Ok(());
    }
    let first: Option<i64> = transaction
        .query_row(
            "SELECT MIN(started_at) FROM listens WHERE scope = ?",
            params![scope],
            |row| row.get(0),
        )
        .context("cannot read the first listen")?;
    let before = first.map_or(before, |first| first.min(before));

    let plays: Vec<(i64, i64, i64)> = {
        let mut query = transaction
            .prepare(
                "SELECT rowid, played_at, duration_ms FROM plays
                 WHERE scope = ? AND played_at < ?
                 ORDER BY played_at",
            )
            .context("cannot prepare a play history read")?;
        query
            .query_map(params![scope, before], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .context("cannot read the play history")?
            .collect::<rusqlite::Result<_>>()
            .context("cannot decode the play history")?
    };
    for (place, &(id, played_at, length)) in plays.iter().enumerate() {
        let next = plays.get(place + 1).map(|&(_, next, _)| next);
        let heard = estimate(played_at, length, next);
        transaction
            .prepare_cached(
                "INSERT OR IGNORE INTO listens (
                    scope, provider, track_id, started_at, ended_at, heard_ms, estimated,
                    name, artists, artist_refs, album, album_id, cover, duration_ms, explicit
                 )
                 SELECT scope, provider, track_id, played_at, played_at + ?2, ?2, 1,
                        name, artists, artist_refs, album, album_id, cover, duration_ms, explicit
                 FROM plays WHERE rowid = ?1",
            )
            .and_then(|mut statement| statement.execute(params![id, heard]))
            .context("cannot seed the listen log")?;
    }
    mark_seeded(&transaction, scope, before)?;
    transaction
        .commit()
        .context("cannot finish seeding the listen log")
}

fn seeded(connection: &Connection, scope: &str) -> Result<bool> {
    connection
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM listen_seeds WHERE scope = ?)",
            params![scope],
            |row| row.get(0),
        )
        .context("cannot read whether the listen log was seeded")
}

fn estimate(played_at: i64, length: i64, next: Option<i64>) -> i64 {
    let whole = match length > 0 {
        true => length,
        false => UNKNOWN_LENGTH_MS,
    };
    let room = next.map_or(i64::MAX, |next| next.saturating_sub(played_at).max(0));
    whole.min(room)
}

fn insert(
    connection: &Connection,
    key: &Key,
    track: &Track,
    heard: &Heard,
    estimated: bool,
) -> Result<()> {
    let artist_refs =
        serde_json::to_string(&track.artist_refs).context("cannot encode a listen's artists")?;
    connection
        .prepare_cached(
            "INSERT OR IGNORE INTO listens (
                scope, provider, track_id, started_at, ended_at, heard_ms, estimated,
                name, artists, artist_refs, album, album_id, cover, duration_ms, explicit
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .and_then(|mut statement| {
            statement.execute(params![
                key.scope,
                key.provider,
                key.track_id,
                key.started_at,
                heard.ended_at,
                millis(heard.heard),
                estimated,
                track.name,
                track.artists,
                artist_refs,
                track.album,
                track.album_id.as_ref().map(ItemId::as_str),
                track.cover,
                millis(track.duration),
                track.explicit,
            ])
        })
        .context("cannot save a listen")?;
    Ok(())
}

fn update(connection: &Connection, key: &Key, heard: &Heard) -> Result<()> {
    connection
        .prepare_cached(
            "UPDATE listens SET heard_ms = ?3, ended_at = ?4
             WHERE scope = ?1 AND started_at = ?2",
        )
        .and_then(|mut statement| {
            statement.execute(params![
                key.scope,
                key.started_at,
                millis(heard.heard),
                heard.ended_at,
            ])
        })
        .context("cannot save how long a listen lasted")?;
    Ok(())
}

fn song(row: &rusqlite::Row<'_>) -> rusqlite::Result<Track> {
    let artist_refs: Arc<[ArtistRef]> =
        serde_json::from_str(row.get_ref(6)?.as_str()?).unwrap_or_default();
    let duration: i64 = row.get(10)?;
    Ok(Track {
        id: Some(TrackId::from(row.get::<_, String>(0)?)),
        name: row.get(4)?,
        playable: true,
        artists: row.get(5)?,
        artist_refs,
        album: row.get(7)?,
        album_id: row.get::<_, Option<String>>(8)?.map(|id| ItemId::read(&id)),
        cover: row.get(9)?,
        duration: Duration::from_millis(duration.max(0) as u64),
        explicit: row.get(11)?,
        ..Default::default()
    })
}

fn millis(duration: Duration) -> i64 {
    i64::try_from(duration.as_millis()).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCOPE: &str = "spotify:me";
    const MINUTE: i64 = 60_000;

    struct Home {
        log: Log,
        _folder: tempfile::TempDir,
    }

    impl Home {
        fn new() -> Self {
            let folder = tempfile::tempdir().unwrap();
            let database = Database::at(folder.path().join("state.sqlite"));
            Self {
                log: Log::new(database),
                _folder: folder,
            }
        }

        fn played(&self, id: &str, at: i64, length: i64) {
            self.log
                .open()
                .unwrap()
                .execute(
                    "INSERT INTO plays VALUES (?, 'spotify', ?, ?, ?, 1, 'A', '[]', '', NULL, NULL, ?, 0)",
                    params![SCOPE, id, at, id, length],
                )
                .unwrap();
        }

        fn heard(&self, id: &str, at: i64, seconds: u64) {
            let heard = heard(id, at, seconds);
            self.log.write(vec![Write::Begin {
                key: key(id, at),
                track: Box::new(track(id)),
                heard,
            }]);
        }

        fn listens(&self, before: i64) -> Vec<(String, i64, u64)> {
            let mut listens: Vec<_> = self
                .log
                .read(SCOPE, before)
                .unwrap()
                .listens
                .into_iter()
                .map(|listen| {
                    (
                        listen.song.name.clone(),
                        listen.started_at,
                        listen.heard.as_secs(),
                    )
                })
                .collect();
            listens.reverse();
            listens
        }
    }

    fn key(id: &str, at: i64) -> Key {
        Key {
            scope: SCOPE.to_owned(),
            provider: "spotify".to_owned(),
            track_id: id.to_owned(),
            started_at: at,
        }
    }

    fn heard(id: &str, at: i64, seconds: u64) -> Heard {
        Heard {
            id: TrackId::Provider(id.to_owned()),
            started_at: at,
            ended_at: at + seconds as i64 * 1_000,
            heard: Duration::from_secs(seconds),
        }
    }

    fn track(id: &str) -> Track {
        Track {
            id: Some(TrackId::Provider(id.to_owned())),
            name: id.to_owned(),
            duration: Duration::from_secs(180),
            ..Default::default()
        }
    }

    #[test]
    fn a_play_nobody_timed_lasts_until_the_next_one() {
        assert_eq!(estimate(0, 3 * MINUTE, None), 3 * MINUTE);
        assert_eq!(estimate(0, 3 * MINUTE, Some(10 * MINUTE)), 3 * MINUTE);
        assert_eq!(estimate(0, 3 * MINUTE, Some(MINUTE)), MINUTE);
        assert_eq!(estimate(0, 0, Some(MINUTE)), MINUTE);
        assert_eq!(estimate(0, 0, None), UNKNOWN_LENGTH_MS);
    }

    #[test]
    fn the_history_seeds_the_log_once() {
        let home = Home::new();
        home.played("a", 0, 3 * MINUTE);
        home.played("b", MINUTE, 3 * MINUTE);
        home.played("c", 60 * MINUTE, 3 * MINUTE);

        let seeded = [("a".to_owned(), 0, 60), ("b".to_owned(), MINUTE, 180)];
        assert_eq!(home.listens(30 * MINUTE), seeded);
        assert_eq!(
            home.log.read(SCOPE, 30 * MINUTE).unwrap().estimated,
            Some(MINUTE)
        );

        home.played("d", 20 * MINUTE, 3 * MINUTE);
        assert_eq!(home.listens(i64::MAX), seeded);
        home.log.write(vec![Write::Seed {
            scope: SCOPE.to_owned(),
            before: i64::MAX,
        }]);
        assert_eq!(home.listens(i64::MAX), seeded);
    }

    #[test]
    fn seeding_late_does_not_count_what_was_heard_twice() {
        let home = Home::new();
        home.played("a", 0, 3 * MINUTE);
        home.played("b", 10 * MINUTE, 3 * MINUTE);
        home.heard("b", 10 * MINUTE, 100);
        assert_eq!(
            home.listens(i64::MAX),
            [("a".to_owned(), 0, 180), ("b".to_owned(), 10 * MINUTE, 100)]
        );
    }

    #[test]
    fn removing_a_play_takes_its_own_listen_and_undo_brings_it_back() {
        let home = Home::new();
        for at in [0, 2 * MINUTE, 4 * MINUTE] {
            home.heard("a", at, 119);
        }
        let mut connection = home.log.open().unwrap();
        let transaction = connection.transaction().unwrap();
        let row = take(&transaction, SCOPE, "a", 2 * MINUTE + 40)
            .unwrap()
            .unwrap();
        transaction.commit().unwrap();
        let left = [("a".to_owned(), 0, 119), ("a".to_owned(), 4 * MINUTE, 119)];
        assert_eq!(home.listens(0), left);

        home.log.write(vec![Write::Heard {
            key: key("a", 2 * MINUTE),
            heard: heard("a", 2 * MINUTE, 150),
        }]);
        assert_eq!(home.listens(0), left);

        let transaction = connection.transaction().unwrap();
        put(&transaction, &row).unwrap();
        transaction.commit().unwrap();
        assert_eq!(home.listens(0).len(), 3);
        let transaction = connection.transaction().unwrap();
        assert!(
            take(&transaction, SCOPE, "a", 60 * MINUTE)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn a_listen_goes_on_when_the_file_of_its_song_is_moved_meanwhile() {
        let home = Home::new();
        home.heard("old", MINUTE, 10);
        home.log
            .open()
            .unwrap()
            .execute("UPDATE listens SET track_id = 'new'", [])
            .unwrap();
        home.log.write(vec![Write::Heard {
            key: key("old", MINUTE),
            heard: heard("old", MINUTE, 40),
        }]);
        let plays = home.log.plays(SCOPE, 0).unwrap();
        assert_eq!((plays.get("old"), plays.get("new")), (None, Some(&1)));
    }

    #[test]
    fn clearing_empties_the_log_for_good() {
        let home = Home::new();
        home.heard("a", 0, 119);
        home.played("b", MINUTE, 3 * MINUTE);
        let mut connection = home.log.open().unwrap();
        let transaction = connection.transaction().unwrap();
        wipe(&transaction, SCOPE, 10 * MINUTE).unwrap();
        transaction.commit().unwrap();

        home.log.write(vec![Write::Heard {
            key: key("a", 0),
            heard: heard("a", 0, 150),
        }]);
        assert!(home.listens(i64::MAX).is_empty());
        home.heard("c", 10 * MINUTE, 40);
        assert_eq!(home.listens(i64::MAX).len(), 1);
    }

    #[test]
    fn the_account_last_signed_in_comes_first_even_without_listens() {
        let home = Home::new();
        home.heard("a", MINUTE, 60);
        assert_eq!(home.log.scopes().unwrap(), [SCOPE]);
        home.log
            .write(vec![Write::Accounts(vec![SCOPE.to_owned()])]);
        home.log
            .write(vec![Write::Accounts(vec!["spotify:new".to_owned()])]);
        assert_eq!(home.log.scopes().unwrap(), ["spotify:new", SCOPE]);
    }

    #[test]
    fn plays_are_counted_per_song_without_skips() {
        let home = Home::new();
        home.heard("a", MINUTE, 60);
        home.heard("a", 10 * MINUTE, 60);
        home.heard("a", 20 * MINUTE, 2);
        home.heard("b", 30 * MINUTE, 60);
        let plays = home.log.plays(SCOPE, 0).unwrap();
        assert_eq!((plays.get("a"), plays.get("b")), (Some(&2), Some(&1)));
        assert_eq!(plays.len(), 2);
        assert!(home.log.plays("spotify:other", 0).unwrap().is_empty());
    }

    #[test]
    #[ignore = "prints how long a log of 100,000 listens takes to read and add up"]
    fn a_long_log_is_read_quickly() {
        const LISTENS: i64 = 100_000;
        let home = Home::new();
        let mut connection = home.log.open().unwrap();
        let transaction = connection.transaction().unwrap();
        for place in 0..LISTENS {
            let id = format!("song {}", (place * place + place * 7) % 8_000);
            let at = place * 20 * MINUTE;
            let track = Track {
                artists: "artist".into(),
                artist_refs: vec![ArtistRef {
                    name: format!("artist {}", place % 1_500),
                    id: Some(ItemId::provider(format!("artist {}", place % 1_500))),
                    ..Default::default()
                }]
                .into(),
                ..track(&id)
            };
            insert(
                &transaction,
                &key(&id, at),
                &track,
                &heard(&id, at, 150),
                false,
            )
            .unwrap();
        }
        transaction.commit().unwrap();

        let started = std::time::Instant::now();
        let found = home.log.read(SCOPE, i64::MAX).unwrap();
        println!("read: {:?}", started.elapsed());
        assert_eq!(found.listens.len(), LISTENS as usize);
    }
}
