use anyhow::{Context as _, Result};
use gpui::{App, AppContext as _, Entity, Task};
use music::{picture, stations};
use rusqlite::{OptionalExtension as _, params};
use serde::{Deserialize, Serialize};
use storage::Database;

use crate::listening::Listening;

const RECORD: &str = "shared-by-others";
const KEPT: usize = 500;

#[derive(Clone, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
struct Strangers {
    hosts: Vec<String>,
    stations: Vec<String>,
}

impl Strangers {
    fn met() -> Self {
        let latest = |mut all: Vec<String>| all.split_off(all.len().saturating_sub(KEPT));
        Self {
            hosts: latest(picture::distrusted()),
            stations: latest(stations::shared()),
        }
    }

    fn read(database: &Database) -> Result<Self> {
        let kept: Option<String> = database
            .open()?
            .query_row(
                "SELECT value FROM app_state WHERE key = ?",
                params![RECORD],
                |row| row.get(0),
            )
            .optional()
            .context("cannot read what others shared")?;
        match kept {
            Some(kept) => serde_json::from_str(&kept).context("cannot decode what others shared"),
            None => Ok(Self::default()),
        }
    }

    fn write(&self, database: &Database) -> Result<()> {
        let encoded = serde_json::to_string(self).context("cannot encode what others shared")?;
        database
            .open()?
            .execute(
                "INSERT INTO app_state (key, value) VALUES (?, ?)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![RECORD, encoded],
            )
            .context("cannot save what others shared")?;
        Ok(())
    }
}

pub(crate) fn recall(database: &Database) {
    match Strangers::read(database) {
        Ok(kept) => {
            kept.hosts.into_iter().for_each(picture::distrust_host);
            kept.stations
                .iter()
                .for_each(|address| stations::note_shared(address));
        }
        Err(error) => log::warn!("listening: {error:#}"),
    }
    match logos(database) {
        Ok(logos) => logos.iter().for_each(|logo| trust_logo(logo)),
        Err(error) => log::warn!("radio: cannot read the station logos: {error:#}"),
    }
}

pub(crate) fn trust_logo(logo: &str) {
    if !stations::is_open(logo) {
        picture::trust(logo);
    }
}

fn logos(database: &Database) -> Result<Vec<String>> {
    let connection = database.open()?;
    let mut statement = connection.prepare(
        "SELECT cover FROM radio_stations WHERE cover IS NOT NULL
         UNION SELECT cover FROM radio_station_covers",
    )?;
    let logos = statement
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(logos)
}

pub(crate) fn follow(listening: &Entity<Listening>, database: Database, cx: &mut App) {
    let mut kept = Strangers::met();
    let mut saving: Option<Task<()>> = None;
    cx.observe(listening, move |_, cx| {
        let met = Strangers::met();
        if met == kept {
            return;
        }
        kept = met.clone();
        let (database, before) = (database.clone(), saving.take());
        saving = Some(cx.background_spawn(async move {
            if let Some(before) = before {
                before.await;
            }
            if let Err(error) = met.write(&database) {
                log::warn!("listening: {error:#}");
            }
        }));
    })
    .detach();
}
