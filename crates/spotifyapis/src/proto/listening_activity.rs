use anyhow::Result;
use serde::Deserialize;

use super::null_default;
use crate::{Session, http};

const ENDPOINT: &str = "/listening-activity/v1/feed";
const ASKED: &[u8] = br#"{"unused":true,"resultLimit":100}"#;

#[derive(Debug, Deserialize)]
pub struct Feed {
    pub entities: Vec<Entity>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Entity {
    #[serde(alias = "userEntity")]
    pub follow_entity: Option<Listener>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Listener {
    #[serde(deserialize_with = "null_default")]
    pub uri: String,
    pub activity: Option<Activity>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Activity {
    #[serde(deserialize_with = "null_default")]
    pub entity_uri: String,
    #[serde(deserialize_with = "null_default")]
    pub context_uri: String,
    #[serde(deserialize_with = "null_default")]
    pub timestamp: String,
    #[serde(deserialize_with = "null_default")]
    pub is_playing: bool,
}

impl Session {
    pub async fn listening_activity(&self) -> Result<Feed> {
        http::post_json(self, ENDPOINT, ASKED).await
    }
}
