use std::sync::{Arc, Mutex, PoisonError};

use anyhow::{Context as _, Result};
use logic::transfer::{Ledger, Plan};
use rusqlite::{Connection, OptionalExtension as _, params};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use storage::Database;

const JOB: &str = "playlist-transfer";
const LEDGER: &str = "playlist-transfer-ledger";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Job {
    pub source: String,
    pub target: String,
    pub plan: Plan,
}

#[derive(Clone)]
pub(super) struct Store {
    database: Database,
    connection: Arc<Mutex<Option<Connection>>>,
}

impl Store {
    pub fn new(database: Database) -> Self {
        Self {
            database,
            connection: Arc::default(),
        }
    }

    fn with<T>(&self, work: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let mut kept = self
            .connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let connection = match kept.take() {
            Some(connection) => connection,
            None => self.database.open()?,
        };
        let worked = work(&connection);
        if worked.is_ok() {
            *kept = Some(connection);
        }
        worked
    }

    fn close(&self) {
        *self
            .connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = None;
    }

    pub fn read(&self) -> Result<Option<(Job, Ledger)>> {
        let Some(job) = self.row(JOB)? else {
            self.close();
            return Ok(None);
        };
        Ok(Some((job, self.row(LEDGER)?.unwrap_or_default())))
    }

    pub fn begin(&self, job: &Job) -> Result<()> {
        self.with(|connection| {
            connection
                .execute("DELETE FROM app_state WHERE key = ?", params![LEDGER])
                .context("cannot reset the playlist copy")
        })?;
        self.put(JOB, job)
    }

    pub fn note(&self, ledger: &Ledger) -> Result<()> {
        self.put(LEDGER, ledger)
    }

    pub fn clear(&self) -> Result<()> {
        let cleared = self.with(|connection| {
            connection
                .execute(
                    "DELETE FROM app_state WHERE key IN (?, ?)",
                    params![JOB, LEDGER],
                )
                .context("cannot forget the playlist copy")
        });
        self.close();
        cleared.map(drop)
    }

    fn row<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        let kept: Option<String> = self.with(|connection| {
            connection
                .query_row(
                    "SELECT value FROM app_state WHERE key = ?",
                    params![key],
                    |row| row.get(0),
                )
                .optional()
                .context("cannot read the playlist copy")
        })?;
        kept.map(|kept| serde_json::from_str(&kept).context("cannot decode the playlist copy"))
            .transpose()
    }

    fn put(&self, key: &str, value: &impl Serialize) -> Result<()> {
        let value = serde_json::to_string(value).context("cannot encode the playlist copy")?;
        self.with(|connection| {
            connection
                .execute(
                    "INSERT INTO app_state (key, value) VALUES (?, ?)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    params![key, value],
                )
                .context("cannot save the playlist copy")
        })
        .map(drop)
    }
}
