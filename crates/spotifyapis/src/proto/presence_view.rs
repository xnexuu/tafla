//! What the people the account follows are playing, as the desktop client's Friend Activity
//! lists it.
//!
//! The route and its JSON are read from public descriptions of the client and have not been
//! checked against a live account.

use anyhow::Result;
use serde::Deserialize;

use super::null_default;
use crate::{Session, http};

const ENDPOINT: &str = "/presence-view/v1/buddylist";

/// Everyone the account follows who shares what they play.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BuddyList {
    #[serde(deserialize_with = "null_default")]
    pub friends: Vec<Buddy>,
}

/// One followed listener and the last track they played.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Buddy {
    /// When Spotify last heard of the track, in Unix milliseconds.
    #[serde(deserialize_with = "null_default")]
    pub timestamp: i64,
    #[serde(deserialize_with = "null_default")]
    pub user: BuddyUser,
    #[serde(deserialize_with = "null_default")]
    pub track: BuddyTrack,
}

/// Who is listening.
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

/// The track or episode, with the collection it plays from.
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

/// A Spotify uri and the name shown for it.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Named {
    #[serde(deserialize_with = "null_default")]
    pub uri: String,
    #[serde(deserialize_with = "null_default")]
    pub name: String,
}

impl Session {
    /// Reads what the people the account follows are playing.
    pub async fn buddy_list(&self) -> Result<BuddyList> {
        http::get_json(self, ENDPOINT, reqwest::header::HeaderMap::new()).await
    }
}
