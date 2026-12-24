use anyhow::{Context as _, Result};
use async_trait::async_trait;
use music::features::UserFollows;
use music::{Follow, escape};

use crate::auth::sign_in_error;
use crate::profiles;
use crate::session::Session;

pub struct Follows {
    session: Session,
}

impl Follows {
    pub fn new(session: Session) -> Self {
        Self { session }
    }
}

#[async_trait]
impl UserFollows for Follows {
    async fn follow_of(&self, user_id: &str) -> Result<Follow> {
        profiles::follow_of(&self.session, user_id).await
    }

    async fn set_following(&self, user_id: &str, following: bool) -> Result<()> {
        let id = profiles::decoded(profiles::username(user_id));
        self.session
            .api()
            .set_following(&id, following)
            .await
            .map_err(sign_in_error)
            .context("cannot change whether the listener follows a person")
    }

    fn profile_url(&self, user_id: &str) -> String {
        page(user_id)
    }
}

fn page(user_id: &str) -> String {
    let id = profiles::decoded(profiles::username(user_id));
    format!("https://open.spotify.com/user/{}", escape::component(&id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_profile_opens_in_spotify_whichever_way_its_name_is_written() {
        for id in ["zażółć", "za%C5%BC%C3%B3%C5%82%C4%87"] {
            assert_eq!(
                page(id),
                "https://open.spotify.com/user/za%C5%BC%C3%B3%C5%82%C4%87"
            );
        }
        assert_eq!(page("a/b"), "https://open.spotify.com/user/a%2Fb");
    }
}
