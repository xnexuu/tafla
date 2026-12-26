mod cache;

use std::ops::{Deref, DerefMut};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anyhow::{Context as _, Result};
use rusqlite::Connection;

pub use cache::Cache;

/// How many finished connections one database keeps open for the next caller. A burst of
/// parallel readers opens more, and the ones past this are closed as they come back.
const IDLE: usize = 4;
/// The page cache of each connection, in KiB, which sqlite takes as a negative `cache_size`.
const CACHE_KIB: i64 = 8 * 1024;
/// How large the write-ahead log may stay once a checkpoint emptied it. One large snapshot
/// grows the log for its write, and this hands the space back afterwards.
const LOG_LIMIT: i64 = 16 * 1024 * 1024;

const SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS app_state (
        key TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );
    CREATE TABLE IF NOT EXISTS plays (
        scope TEXT NOT NULL,
        provider TEXT NOT NULL,
        track_id TEXT NOT NULL,
        played_at INTEGER NOT NULL,
        name TEXT NOT NULL,
        playable INTEGER NOT NULL,
        artists TEXT NOT NULL,
        artist_refs TEXT NOT NULL,
        album TEXT NOT NULL,
        album_id TEXT,
        cover TEXT,
        duration_ms INTEGER NOT NULL,
        explicit INTEGER NOT NULL,
        PRIMARY KEY (scope, provider, track_id, played_at)
    );
    CREATE INDEX IF NOT EXISTS plays_scope_time
        ON plays (scope, played_at DESC);
    CREATE TABLE IF NOT EXISTS forgotten_plays (
        scope TEXT NOT NULL,
        provider TEXT NOT NULL,
        track_id TEXT NOT NULL,
        played_at INTEGER NOT NULL,
        PRIMARY KEY (scope, provider, track_id, played_at)
    );
    CREATE TABLE IF NOT EXISTS play_horizons (
        scope TEXT PRIMARY KEY,
        cleared_at INTEGER NOT NULL
    );
    CREATE TABLE IF NOT EXISTS listens (
        scope TEXT NOT NULL,
        provider TEXT NOT NULL,
        track_id TEXT NOT NULL,
        started_at INTEGER NOT NULL,
        ended_at INTEGER NOT NULL,
        heard_ms INTEGER NOT NULL,
        estimated INTEGER NOT NULL,
        name TEXT NOT NULL,
        artists TEXT NOT NULL,
        artist_refs TEXT NOT NULL,
        album TEXT NOT NULL,
        album_id TEXT,
        cover TEXT,
        duration_ms INTEGER NOT NULL,
        explicit INTEGER NOT NULL,
        PRIMARY KEY (scope, provider, track_id, started_at)
    );
    CREATE INDEX IF NOT EXISTS listens_scope_time
        ON listens (scope, started_at DESC);
    CREATE TABLE IF NOT EXISTS listen_seeds (
        scope TEXT PRIMARY KEY,
        seeded_at INTEGER NOT NULL
    );
    CREATE TABLE IF NOT EXISTS flags (
        key TEXT PRIMARY KEY,
        value INTEGER NOT NULL
    );
    CREATE TABLE IF NOT EXISTS playlists (
        id TEXT PRIMARY KEY,
        name TEXT NOT NULL,
        modified_at INTEGER NOT NULL
    );
    CREATE TABLE IF NOT EXISTS playlist_tracks (
        playlist_id TEXT NOT NULL,
        track_id TEXT NOT NULL,
        position INTEGER NOT NULL,
        PRIMARY KEY (playlist_id, track_id)
    );
    CREATE INDEX IF NOT EXISTS playlist_tracks_order
        ON playlist_tracks (playlist_id, position);
    CREATE TABLE IF NOT EXISTS playlist_covers (
        playlist_id TEXT PRIMARY KEY,
        path TEXT NOT NULL
    );
    CREATE TABLE IF NOT EXISTS playlist_songs (
        track_id TEXT PRIMARY KEY,
        home TEXT,
        name TEXT NOT NULL,
        artists TEXT NOT NULL,
        artist_refs TEXT NOT NULL,
        album TEXT NOT NULL,
        album_id TEXT,
        cover TEXT,
        duration_ms INTEGER NOT NULL,
        explicit INTEGER NOT NULL,
        isrc TEXT,
        seen_at INTEGER NOT NULL,
        gone_at INTEGER
    );
    CREATE TABLE IF NOT EXISTS favorites (
        track_id TEXT PRIMARY KEY,
        added_at INTEGER NOT NULL
    );
    CREATE TABLE IF NOT EXISTS favorite_albums (
        album_id TEXT PRIMARY KEY,
        added_at INTEGER NOT NULL
    );
    CREATE TABLE IF NOT EXISTS favorite_artists (
        artist_id TEXT PRIMARY KEY,
        added_at INTEGER NOT NULL
    );
    CREATE TABLE IF NOT EXISTS downloads (
        provider TEXT NOT NULL,
        track_id TEXT NOT NULL,
        single INTEGER NOT NULL,
        done INTEGER NOT NULL,
        added_at INTEGER NOT NULL,
        PRIMARY KEY (provider, track_id)
    );
    CREATE INDEX IF NOT EXISTS downloads_provider_added
        ON downloads (provider, added_at);
    CREATE TABLE IF NOT EXISTS downloaded_sets (
        provider TEXT NOT NULL,
        kind TEXT NOT NULL,
        set_id TEXT NOT NULL,
        value TEXT NOT NULL,
        added_at INTEGER NOT NULL,
        PRIMARY KEY (provider, kind, set_id)
    );
    CREATE INDEX IF NOT EXISTS downloaded_sets_provider_added
        ON downloaded_sets (provider, added_at);
    CREATE TABLE IF NOT EXISTS scrobble_backlog (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        service TEXT NOT NULL,
        play TEXT NOT NULL
    );
    CREATE INDEX IF NOT EXISTS scrobble_backlog_service
        ON scrobble_backlog (service, id);
    CREATE TABLE IF NOT EXISTS radio_stations (
        id TEXT PRIMARY KEY,
        name TEXT NOT NULL,
        address TEXT NOT NULL,
        homepage TEXT,
        cover TEXT,
        added_at INTEGER NOT NULL
    );
    CREATE TABLE IF NOT EXISTS radio_station_covers (
        station TEXT PRIMARY KEY,
        cover TEXT NOT NULL
    );
    CREATE TABLE IF NOT EXISTS radio_station_order (
        station TEXT PRIMARY KEY,
        position INTEGER NOT NULL
    );";

#[derive(Clone)]
pub struct Database {
    file: Arc<File>,
}

impl Database {
    pub fn standard() -> Self {
        let data = dirs::data_local_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("tafla");
        Self::at(data.join("state.sqlite"))
    }

    pub fn at(path: PathBuf) -> Self {
        Self {
            file: Arc::new(File::new(path, SCHEMA, None, "app state")),
        }
    }

    /// Opens `state.sqlite` in write-ahead mode with `synchronous=NORMAL`, so a commit appends to
    /// the log without an fsync and readers never wait on a writer. A commit survives the app
    /// crashing, and only a power loss can drop the last few. A file that could not switch to
    /// write-ahead mode keeps full syncs, since its rollback journal is unsafe without them.
    pub fn open(&self) -> Result<Connection> {
        self.file.connect()
    }
}

/// Owns the setup and connection pool for one database file.
/// The first connection creates the directory, attempts to enable WAL and applies the schema.
pub(crate) struct File {
    path: PathBuf,
    schema: &'static str,
    migrate: Option<fn(&Connection) -> Result<()>>,
    /// Names the database in the errors a caller sees.
    what: &'static str,
    renewable: bool,
    /// `None` until a connection prepared the file, then whether it runs in write-ahead mode.
    prepared: Mutex<Option<bool>>,
    /// Connections a [`Pooled`] gave back, ready for the next caller.
    idle: Mutex<Vec<Connection>>,
}

impl File {
    pub(crate) fn new(
        path: PathBuf,
        schema: &'static str,
        migrate: Option<fn(&Connection) -> Result<()>>,
        what: &'static str,
    ) -> Self {
        Self {
            path,
            schema,
            migrate,
            what,
            renewable: false,
            prepared: Mutex::new(None),
            idle: Mutex::new(Vec::new()),
        }
    }

    pub(crate) fn renewable(mut self) -> Self {
        self.renewable = true;
        self
    }

    /// A new connection of its own, set up for this file. The first one this process opens
    /// prepares the file, and any other caller waits for that to finish.
    pub(crate) fn connect(&self) -> Result<Connection> {
        let mut prepared = self.prepared.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(ahead) = *prepared {
            drop(prepared);
            let connection = self.open()?;
            configure(&connection, ahead, self.what)?;
            return Ok(connection);
        }
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("cannot create the {} directory", self.what))?;
        }
        let mut connection = self.open()?;
        if self.renewable && damaged(&connection) {
            log::warn!("storage: {} was damaged and starts anew", self.what);
            drop(connection);
            self.discard()?;
            connection = self.open()?;
        }
        // The journal mode is stored in the file, so switching once per process is enough. A
        // switch that fails leaves the rollback journal in place.
        let ahead = match connection
            .pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get::<_, String>(0))
        {
            Ok(mode) if mode.eq_ignore_ascii_case("wal") => true,
            Ok(mode) => {
                log::warn!("storage: {} stays in {mode} journal mode", self.what);
                false
            }
            Err(error) => {
                log::warn!("storage: cannot switch {} to WAL: {error}", self.what);
                false
            }
        };
        connection
            .execute_batch(self.schema)
            .with_context(|| format!("cannot prepare {}", self.what))?;
        if let Some(migrate) = self.migrate {
            migrate(&connection).with_context(|| format!("cannot migrate {}", self.what))?;
        }
        configure(&connection, ahead, self.what)?;
        *prepared = Some(ahead);
        Ok(connection)
    }

    /// A connection from the pool, or a new one when every pooled connection is lent out, so
    /// readers on several threads never queue behind one another.
    pub(crate) fn pooled(self: &Arc<Self>) -> Result<Pooled> {
        let idle = self
            .idle
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop();
        let connection = match idle {
            Some(connection) => connection,
            None => self.connect()?,
        };
        Ok(Pooled {
            connection: Some(connection),
            file: self.clone(),
        })
    }

    fn discard(&self) -> Result<()> {
        for suffix in ["", "-wal", "-shm"] {
            let mut path = self.path.clone().into_os_string();
            path.push(suffix);
            match std::fs::remove_file(path) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                    return Err(error).with_context(|| format!("cannot renew {}", self.what));
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn open(&self) -> Result<Connection> {
        let connection =
            Connection::open(&self.path).with_context(|| format!("cannot open {}", self.what))?;
        connection
            .busy_timeout(Duration::from_secs(5))
            .with_context(|| format!("cannot configure {}", self.what))?;
        Ok(connection)
    }
}

/// A borrowed connection that sheds cached SQLite pages before returning to the pool.
/// A connection left inside a transaction is closed.
pub struct Pooled {
    connection: Option<Connection>,
    file: Arc<File>,
}

impl Deref for Pooled {
    type Target = Connection;

    fn deref(&self) -> &Connection {
        self.connection.as_ref().expect("a lent connection")
    }
}

impl DerefMut for Pooled {
    fn deref_mut(&mut self) -> &mut Connection {
        self.connection.as_mut().expect("a lent connection")
    }
}

impl Drop for Pooled {
    fn drop(&mut self) {
        let Some(connection) = self.connection.take() else {
            return;
        };
        if !connection.is_autocommit() {
            return;
        }
        if connection.release_memory().is_err() {
            return;
        }
        let mut idle = self
            .file
            .idle
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if idle.len() < IDLE {
            idle.push(connection);
        }
    }
}

fn damaged(connection: &Connection) -> bool {
    let checked = connection.query_row("PRAGMA quick_check(1)", [], |row| row.get::<_, String>(0));
    match checked {
        Ok(verdict) => verdict != "ok",
        Err(error) => matches!(
            error.sqlite_error_code(),
            Some(rusqlite::ErrorCode::DatabaseCorrupt | rusqlite::ErrorCode::NotADatabase)
        ),
    }
}

/// Sets the per-connection limits and keeps temporary tables and sorts in memory.
/// WAL uses normal sync and caps the size of the log after a checkpoint.
fn configure(connection: &Connection, ahead: bool, what: &str) -> Result<()> {
    let configured = (|| {
        if ahead {
            connection.pragma_update(None, "synchronous", "NORMAL")?;
            connection.pragma_update(None, "journal_size_limit", LOG_LIMIT)?;
        }
        connection.pragma_update(None, "temp_store", "MEMORY")?;
        connection.pragma_update(None, "cache_size", -CACHE_KIB)
    })();
    configured.with_context(|| format!("cannot configure {what}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let folder =
                std::env::temp_dir().join(format!("tafla-storage-{name}-{}", std::process::id()));
            std::fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).ok();
        }
    }

    fn ruin(path: &std::path::Path) {
        let mut bytes = std::fs::read(path).unwrap();
        let from = bytes.len().min(4096);
        bytes[from..].fill(0x5a);
        std::fs::write(path, bytes).unwrap();
        for suffix in ["-wal", "-shm"] {
            let mut beside = path.to_path_buf().into_os_string();
            beside.push(suffix);
            std::fs::remove_file(beside).ok();
        }
    }

    #[test]
    fn a_damaged_cache_starts_anew_and_a_whole_one_is_kept() {
        let folder = Folder::new("cache");
        let path = folder.0.join("cache.sqlite");
        Cache::at(path.clone()).write("key", "kept", 1).unwrap();
        let read = |cache: &Cache| cache.read("key", str::to_owned).unwrap();
        assert_eq!(read(&Cache::at(path.clone())).as_deref(), Some("kept"));

        ruin(&path);
        let renewed = Cache::at(path);
        assert_eq!(read(&renewed), None);
        renewed.write("key", "again", 2).unwrap();
        assert_eq!(read(&renewed).as_deref(), Some("again"));
    }

    #[test]
    fn trimming_drops_the_oldest_and_spares_what_is_named() {
        let folder = Folder::new("trim");
        let cache = Cache::at(folder.0.join("cache.sqlite"));
        for key in [
            "a/x/1", "a/x/2", "b/x/1", "a/x/3", "a/songs", "a/x/4", "a/x/5",
        ] {
            cache.write(key, "kept", 1).unwrap();
        }
        let spared = ["a/x/1".to_owned()].into();
        cache.trim("a/x/", &spared, 2).unwrap();
        let left = |key: &str| cache.read(key, |_| ()).unwrap().is_some();
        for key in ["a/x/1", "b/x/1", "a/songs", "a/x/4", "a/x/5"] {
            assert!(left(key), "{key}");
        }
        assert!(!left("a/x/2") && !left("a/x/3"));
    }

    #[test]
    fn a_damaged_state_is_never_thrown_away() {
        let folder = Folder::new("state");
        let path = folder.0.join("state.sqlite");
        drop(Database::at(path.clone()).open().unwrap());
        ruin(&path);
        let before = std::fs::read(&path).unwrap().len();
        Database::at(path.clone()).open().ok();
        assert!(std::fs::read(&path).unwrap().len() >= before);
    }

    #[test]
    fn the_tables_an_older_tafla_keeps_playlists_in_stay_as_it_made_them() {
        let folder = Folder::new("playlists");
        let connection = Database::at(folder.0.join("state.sqlite")).open().unwrap();
        for (name, made) in [
            (
                "playlists",
                "CREATE TABLE playlists ( id TEXT PRIMARY KEY, name TEXT NOT NULL, \
                 modified_at INTEGER NOT NULL )",
            ),
            (
                "playlist_tracks",
                "CREATE TABLE playlist_tracks ( playlist_id TEXT NOT NULL, track_id TEXT NOT NULL, \
                 position INTEGER NOT NULL, PRIMARY KEY (playlist_id, track_id) )",
            ),
            (
                "playlist_tracks_order",
                "CREATE INDEX playlist_tracks_order ON playlist_tracks (playlist_id, position)",
            ),
            (
                "playlist_covers",
                "CREATE TABLE playlist_covers ( playlist_id TEXT PRIMARY KEY, path TEXT NOT NULL )",
            ),
        ] {
            let sql: String = connection
                .query_row(
                    "SELECT sql FROM sqlite_master WHERE name = ?1",
                    [name],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(sql.split_whitespace().collect::<Vec<_>>().join(" "), made);
        }
    }
}
