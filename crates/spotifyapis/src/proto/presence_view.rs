use anyhow::Result;
use serde::Deserialize;

use super::null_default;
use crate::{Session, http};

const ENDPOINT: &str = "/presence-view/v1/buddylist";

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BuddyList {
    #[serde(deserialize_with = "null_default")]
    pub friends: Vec<Buddy>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Buddy {
    #[serde(deserialize_with = "null_default")]
    pub timestamp: i64,
    #[serde(deserialize_with = "null_default")]
    pub user: BuddyUser,
    #[serde(deserialize_with = "null_default")]
    pub track: BuddyTrack,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BuddyUser {
    #[serde(deserialize_with = "null_default")]
    pub uri: String,
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub image_url: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BuddyTrack {
    #[serde(deserialize_with = "null_default")]
    pub uri: String,
    #[serde(deserialize_with = "null_default")]
    pub name: String,
    #[serde(deserialize_with = "null_default")]
    pub image_url: String,
    #[serde(deserialize_with = "null_default")]
    pub album: Named,
    #[serde(deserialize_with = "null_default")]
    pub artist: Named,
    #[serde(deserialize_with = "null_default")]
    pub context: Named,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Named {
    #[serde(deserialize_with = "null_default")]
    pub uri: String,
    #[serde(deserialize_with = "null_default")]
    pub name: String,
}

impl Session {
    pub async fn buddy_list(&self) -> Result<BuddyList> {
        http::get_json(self, ENDPOINT, reqwest::header::HeaderMap::new()).await
    }
}
