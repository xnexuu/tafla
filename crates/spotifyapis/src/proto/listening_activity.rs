use anyhow::Result;
use serde::{Deserialize, Serialize};

use super::null_default;
use crate::{Session, http};

pub const TOPIC: &str = "hm://listening-activity";
const ENDPOINT: &str = "/listening-activity/v1/feed";
const SUBSCRIBE: &str = "/listening-activity/v1/subscribe";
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

#[derive(Serialize)]
struct Subscribe<'a> {
    subscriptions: Vec<Subscription<'a>>,
}

#[derive(Serialize)]
struct Subscription<'a> {
    username: &'a str,
    pusher: Pusher<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Pusher<'a> {
    connection_id: &'a str,
}

fn subscribe<'a>(connection_id: &'a str, usernames: &'a [String]) -> Subscribe<'a> {
    Subscribe {
        subscriptions: usernames
            .iter()
            .map(|username| Subscription {
                username,
                pusher: Pusher { connection_id },
            })
            .collect(),
    }
}

impl Session {
    pub async fn follow_listening(&self, connection_id: &str, usernames: &[String]) -> Result<()> {
        http::send_json(self, SUBSCRIBE, &subscribe(connection_id, usernames)).await
    }

    pub async fn listening_activity(&self) -> Result<Feed> {
        http::post_json(self, ENDPOINT, ASKED).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_friend_is_followed_on_this_connection() {
        let friends = ["ada".to_owned(), "bo".to_owned()];
        assert_eq!(
            serde_json::to_string(&subscribe("c1", &friends)).unwrap(),
            r#"{"subscriptions":[{"username":"ada","pusher":{"connectionId":"c1"}},{"username":"bo","pusher":{"connectionId":"c1"}}]}"#
        );
    }
}
