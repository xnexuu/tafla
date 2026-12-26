//! Track search. It goes out signed out, as every search of this provider does, because YouTube
//! files each signed-in search in the account's search history and the app searches while the
//! query is still being typed.

use std::time::Duration;

use anyhow::Result;
use music::{SignInFailure, SignInProblem, Throttled};
use reqwest::StatusCode;
use serde_json::json;
use ytmusic::nav::Nav as _;
use ytmusic::{Client, Refused, Track, YtMusic, parse};

/// How long song results wait on the optional video search before going out without it.
const VIDEO_TIMEOUT: Duration = Duration::from_secs(5);

/// Songs first, then music videos, since YouTube Music indexes both and a video may be the only
/// upload of a track. A failed or slow video search leaves the songs standing.
pub async fn tracks(api: &YtMusic, query: &str) -> Result<Vec<Track>> {
    let (songs, videos) = tokio::join!(
        api.search_songs_with(query, false),
        tokio::time::timeout(VIDEO_TIMEOUT, videos(api, query)),
    );
    let mut tracks = songs?;
    for video in videos.ok().and_then(Result::ok).unwrap_or_default() {
        if !tracks.iter().any(|track| track.video_id == video.video_id) {
            tracks.push(video);
        }
    }
    Ok(tracks)
}

pub async fn songs(api: &YtMusic, query: &str) -> Result<Vec<Track>> {
    api.search_songs_with(query, false)
        .await
        .map_err(turned_away)
}

pub(crate) fn turned_away(error: anyhow::Error) -> anyhow::Error {
    match error.downcast_ref::<Refused>() {
        Some(Refused(StatusCode::FORBIDDEN)) => {
            error.context(SignInFailure(SignInProblem::Blocked))
        }
        Some(Refused(StatusCode::TOO_MANY_REQUESTS)) => error.context(Throttled),
        _ => error,
    }
}

async fn videos(api: &YtMusic, query: &str) -> Result<Vec<Track>> {
    let response = api
        .execute_with(
            "search",
            Client::Music,
            json!({ "query": query, "params": ytmusic::search::VIDEOS }),
            false,
        )
        .await?;
    Ok(parse::find_renderers(&response, "musicShelfRenderer")
        .into_iter()
        .flat_map(|shelf| shelf.items(&["contents"]))
        .filter_map(parse::list_item_track)
        .filter(|track| track.video_id.is_some())
        .collect())
}

#[cfg(test)]
mod tests {
    use music::trouble;
    use ytmusic::client::read_answer;

    use super::*;

    #[test]
    fn a_network_google_turns_away_reads_as_blocked_or_busy_and_never_as_lost() {
        let sorry = "<html><head><title>Sorry...</title></head></html>";
        let captcha = r#"<form action="https://www.google.com/sorry/index">"#;
        let denied = r#"{"error":{"message":"The caller does not have permission"}}"#;
        let spent = r#"{"error":{"message":"Resource has been exhausted"}}"#;
        let (forbidden, many) = (StatusCode::FORBIDDEN, StatusCode::TOO_MANY_REQUESTS);
        for (status, body, blocked) in [
            (forbidden, sorry, true),
            (many, sorry, true),
            (many, captcha, true),
            (forbidden, denied, true),
            (forbidden, "<html>", true),
            (many, spent, false),
            (many, "<html>", false),
        ] {
            let error = turned_away(read_answer("search", status, body.as_bytes()).unwrap_err());
            let reason = format!("{error:#}");
            assert_eq!(trouble::blocked(&reason), blocked, "{reason}");
            assert!(blocked || error.is::<Throttled>(), "{reason}");
            assert!(!trouble::offline(&reason), "{reason}");
        }
        let gone = read_answer("search", StatusCode::NOT_FOUND, b"{}").unwrap_err();
        let gone = format!("{:#}", turned_away(gone));
        assert!(!trouble::blocked(&gone) && !trouble::busy(&gone));
        assert!(read_answer("search", StatusCode::OK, b"{}").is_ok());
    }
}
