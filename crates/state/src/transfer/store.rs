use anyhow::{Context as _, Result};
use logic::transfer::{Ledger, Plan};
use rusqlite::{OptionalExtension as _, params};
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
}

impl Store {
    pub fn new(database: Database) -> Self {
        Self { database }
    }

    pub fn read(&self) -> Result<Option<(Job, Ledger)>> {
        let Some(job) = self.row(JOB)? else {
            return Ok(None);
        };
        Ok(Some((job, self.row(LEDGER)?.unwrap_or_default())))
    }

    pub fn begin(&self, job: &Job) -> Result<()> {
        let connection = self.database.open()?;
        connection
            .execute("DELETE FROM app_state WHERE key = ?", params![LEDGER])
            .context("cannot reset the playlist copy")?;
        self.put(JOB, job)
    }

    pub fn note(&self, ledger: &Ledger) -> Result<()> {
        self.put(LEDGER, ledger)
    }

    pub fn clear(&self) -> Result<()> {
        self.database
            .open()?
            .execute(
                "DELETE FROM app_state WHERE key IN (?, ?)",
                params![JOB, LEDGER],
            )
            .context("cannot forget the playlist copy")?;
        Ok(())
    }

    fn row<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        let kept: Option<String> = self
            .database
            .open()?
            .query_row(
                "SELECT value FROM app_state WHERE key = ?",
                params![key],
                |row| row.get(0),
            )
            .optional()
            .context("cannot read the playlist copy")?;
        kept.map(|kept| serde_json::from_str(&kept).context("cannot decode the playlist copy"))
            .transpose()
    }

    fn put(&self, key: &str, value: &impl Serialize) -> Result<()> {
        let value = serde_json::to_string(value).context("cannot encode the playlist copy")?;
        self.database
            .open()?
            .execute(
                "INSERT INTO app_state (key, value) VALUES (?, ?)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )
            .context("cannot save the playlist copy")?;
        Ok(())
    }
}
