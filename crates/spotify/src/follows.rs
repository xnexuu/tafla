use anyhow::{Context as _, Result};
use async_trait::async_trait;
use music::features::UserFollows;
use music::{Follow, Unsure, escape};
use reqwest::StatusCode;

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
        let said = self
            .session
            .api()
            .set_following(&id, following)
            .await
            .map_err(|error| match sent(&error) {
                true => error.context(Unsure),
                false => sign_in_error(error),
            })
            .context("cannot change whether the listener follows a person")?;
        agree(said, following)
    }

    fn profile_url(&self, user_id: &str) -> String {
        page(user_id)
    }
}

fn sent(error: &anyhow::Error) -> bool {
    match spotifyapis::http_status(error) {
        Some(status) => status.is_server_error() || status == StatusCode::REQUEST_TIMEOUT,
        None => error
            .downcast_ref::<reqwest::Error>()
            .is_some_and(|error| !error.is_connect() && !error.is_builder()),
    }
}

fn agree(said: Option<bool>, following: bool) -> Result<()> {
    match said {
        Some(said) if said != following => Err(anyhow::anyhow!(
            "Spotify accepted the change but answered the opposite"
        ))
        .context(Unsure),
        _ => Ok(()),
    }
}

fn page(user_id: &str) -> String {
    let id = profiles::decoded(profiles::username(user_id));
    format!("https://open.spotify.com/user/{}", escape::component(&id))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answered(status: u16) -> anyhow::Error {
        let response = http::Response::builder().status(status).body("").unwrap();
        let response = reqwest::Response::from(response);
        response.error_for_status().unwrap_err().into()
    }

    #[test]
    fn only_a_refusal_is_certain_to_have_changed_nothing() {
        for status in [400, 401, 403, 404, 429] {
            assert!(!sent(&answered(status)), "{status}");
        }
        for status in [408, 500, 502, 503, 504] {
            assert!(sent(&answered(status)), "{status}");
        }
        assert!(!sent(&anyhow::anyhow!("no bearer")));
    }

    #[tokio::test]
    async fn a_lost_answer_is_not_a_refusal() {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let host = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", host.local_addr().unwrap());
        let drops = async { drop(host.accept().await.unwrap()) };
        let (_, lost) = tokio::join!(drops, client.post(&url).send());
        assert!(sent(&lost.unwrap_err().into()));

        drop(host);
        let unreached = client.post(&url).send().await.unwrap_err();
        assert!(!sent(&unreached.into()));
    }

    #[test]
    fn an_answer_that_contradicts_the_change_leaves_it_unsure() {
        for (said, following) in [(None, true), (Some(true), true), (Some(false), false)] {
            assert!(agree(said, following).is_ok());
        }
        for following in [true, false] {
            let error = agree(Some(!following), following).unwrap_err();
            assert!(error.downcast_ref::<Unsure>().is_some());
        }
    }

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
