//! Track search. It goes out signed out, as every search of this provider does, because YouTube
//! files each signed-in search in the account's search history and the app searches while the
//! query is still being typed.

use std::time::Duration;

use anyhow::{Context as _, Result};
use music::features::SearchRow;
use music::{SignInFailure, SignInProblem, Throttled};
use reqwest::StatusCode;
use serde_json::{Value, json};
use ytmusic::nav::Nav as _;
use ytmusic::{Client, Refused, Track, YtMusic, parse};

use crate::{subscriptions, wire};

/// How long song results wait on the optional video search before going out without it.
const VIDEO_TIMEOUT: Duration = Duration::from_secs(5);
const PAGE_TYPE: &[&str] = &[
    "navigationEndpoint",
    "browseEndpoint",
    "browseEndpointContextSupportedConfigs",
    "browseEndpointContextMusicConfig",
    "pageType",
];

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

pub(crate) async fn others(api: &YtMusic, query: &str) -> Result<Vec<SearchRow>> {
    let ask = api.execute_with("search", Client::Music, json!({ "query": query }), false);
    let answer = tokio::time::timeout(VIDEO_TIMEOUT, ask)
        .await
        .context("the search across every kind took too long")??;
    Ok(rows(&answer))
}

fn rows(answer: &Value) -> Vec<SearchRow> {
    parse::find_renderers(answer, "musicResponsiveListItemRenderer")
        .into_iter()
        .filter_map(|row| {
            if let Some(album) = parse::list_item_album(row) {
                return Some(SearchRow::Album(wire::album(album)));
            }
            if let Some(playlist) = parse::list_item_playlist(row) {
                return Some(SearchRow::Playlist(wire::playlist(playlist, false, false)));
            }
            let page = row.str_at(PAGE_TYPE);
            let artist = page == Some("MUSIC_PAGE_TYPE_ARTIST");
            artist
                .then(|| subscriptions::saved_artist(row))
                .flatten()
                .map(SearchRow::Artist)
        })
        .collect()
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
    fn an_answer_across_every_kind_gives_its_artists_albums_and_playlists() {
        let row = |kind: &str, id: &str, title: &str, told: &[&str]| {
            let runs: Vec<_> = told.iter().map(|text| json!({ "text": text })).collect();
            let column = |runs: Value| json!({ "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": runs } } });
            let context = json!({ "browseEndpointContextMusicConfig": { "pageType": kind } });
            json!({ "itemSectionRenderer": { "contents": [{
                "musicResponsiveListItemRenderer": {
                    "flexColumns": [column(json!([{ "text": title }])), column(json!(runs))],
                    "navigationEndpoint": { "browseEndpoint": {
                        "browseId": id,
                        "browseEndpointContextSupportedConfigs": context,
                    } },
                }
            }] } })
        };
        let answer = json!({ "contents": [
            row("", "", "A song", &["Song", " • ", "Somebody"]),
            row("MUSIC_PAGE_TYPE_ARTIST", "UC1", "Somebody", &["Artist", " • ", "815K monthly audience"]),
            row("MUSIC_PAGE_TYPE_USER_CHANNEL", "UC2", "A listener", &["Profile", " • ", "@listener"]),
            row("MUSIC_PAGE_TYPE_ALBUM", "MPREb_1", "An album", &["Single", " • ", "Somebody", " • ", "2026"]),
            row("MUSIC_PAGE_TYPE_PLAYLIST", "VLPL1", "A list", &["Playlist", " • ", "A curator", " • ", "58 songs"]),
            row("MUSIC_PAGE_TYPE_PODCAST_SHOW_DETAIL_PAGE", "MPSPP1", "A podcast", &["Podcast", " • ", "A host"]),
        ] });
        let read: Vec<_> = rows(&answer)
            .into_iter()
            .map(|row| match row {
                SearchRow::Song(song) => format!("song {}", song.name),
                SearchRow::Artist(it) => format!("artist {} {}", it.id, it.name),
                SearchRow::Album(it) => {
                    format!("album {} {} {} {}", it.id, it.name, it.artists, it.year)
                }
                SearchRow::Playlist(it) => {
                    format!(
                        "playlist {} {} {} {}",
                        it.id, it.name, it.owner, it.track_count
                    )
                }
            })
            .collect();
        assert_eq!(
            read,
            [
                "artist UC1 Somebody",
                "album MPREb_1 An album Somebody 2026",
                "playlist PL1 A list A curator 58",
            ]
        );
    }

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
