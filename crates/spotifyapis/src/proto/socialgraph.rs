use anyhow::Result;
use reqwest::Method;

use crate::{Session, http};

const FOLLOWING: &str = "/socialgraph/v2/following?format=json";

impl Session {
    pub async fn set_following(&self, username: &str, following: bool) -> Result<()> {
        let (method, body) = change(username, following);
        http::send(self, method, FOLLOWING, http::json_headers(), body.into())
            .await
            .map(drop)
    }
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
