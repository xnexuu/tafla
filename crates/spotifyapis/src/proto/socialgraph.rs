use anyhow::Result;
use reqwest::Method;
use serde::Deserialize;

use crate::{Session, http};

const FOLLOWING: &str = "/socialgraph/v2/following?format=json";

#[derive(Default, Deserialize)]
#[serde(default)]
struct Reply {
    entities: Vec<Entity>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Entity {
    status: Option<i32>,
    #[serde(alias = "isFollowing")]
    is_following: Option<bool>,
}

impl Session {
    pub async fn set_following(&self, username: &str, following: bool) -> Result<Option<bool>> {
        let (method, body) = change(username, following);
        let answer =
            http::change(self, method, FOLLOWING, http::json_headers(), body.into()).await?;
        Ok(answer.and_then(|answer| state_after(&answer)))
    }
}

fn state_after(answer: &[u8]) -> Option<bool> {
    let Ok(Reply { entities }) = serde_json::from_slice(answer) else {
        log::debug!("spotify: the answer to a follow change is not the expected JSON");
        return None;
    };
    let [person] = entities.as_slice() else {
        log::debug!(
            "spotify: a follow change answered for {} people",
            entities.len()
        );
        return None;
    };
    log::debug!(
        "spotify: a follow change answered with status {:?}, following {:?}",
        person.status,
        person.is_following
    );
    person.is_following
}

fn change(username: &str, following: bool) -> (Method, String) {
    let method = match following {
        true => Method::POST,
        false => Method::DELETE,
    };
    let body = serde_json::json!({ "target_uris": [format!("spotify:user:{username}")] });
    (method, body.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_tells_whether_the_person_is_followed_now() {
        for (answer, said) in [
            (
                r#"{"entities":[{"status":200,"is_following":true}]}"#,
                Some(true),
            ),
            (
                r#"{"entities":[{"status":403,"isFollowing":false}]}"#,
                Some(false),
            ),
            (r#"{"entities":[{"user_uri":"spotify:user:ada"}]}"#, None),
            (r#"{"entities":[]}"#, None),
            ("{}", None),
            ("", None),
            ("[1]", None),
        ] {
            assert_eq!(state_after(answer.as_bytes()), said, "{answer}");
        }
    }

    #[test]
    fn following_and_unfollowing_name_one_person_the_way_spotify_does() {
        assert_eq!(
            change("ada", true),
            (
                Method::POST,
                r#"{"target_uris":["spotify:user:ada"]}"#.to_owned()
            )
        );
        assert_eq!(
            change("zażółć \"x\"", false),
            (
                Method::DELETE,
                r#"{"target_uris":["spotify:user:zażółć \"x\""]}"#.to_owned()
            )
        );
    }
}
