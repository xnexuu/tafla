//! Canvases, the short looping clips and pictures Spotify shows behind a playing track.
//!
//! The route and its messages are read from public descriptions of the client and have not been
//! checked against a live account.

use anyhow::Result;

use crate::{Session, http};

const ENDPOINT: &str = "/canvaz-cache/v0/canvases";

/// The entities to read canvases for.
#[derive(prost::Message)]
struct CanvasRequest {
    #[prost(message, repeated, tag = "1")]
    pub entities: Vec<CanvasEntity>,
}

#[derive(prost::Message)]
struct CanvasEntity {
    #[prost(string, tag = "1")]
    pub entity_uri: String,
    // #[prost(string, tag = "2")]
    // pub etag: String,
}

/// The canvases Spotify has, with nothing for an entity that has none.
#[derive(prost::Message)]
pub struct CanvasResponse {
    #[prost(message, repeated, tag = "1")]
    pub canvases: Vec<Canvas>,
    // #[prost(int64, tag = "2")]
    // pub ttl_in_seconds: i64,
}

/// One canvas and the CDN address it is served from.
#[derive(prost::Message)]
pub struct Canvas {
    // #[prost(string, tag = "1")]
    // pub id: String,
    #[prost(string, tag = "2")]
    pub url: String,
    // #[prost(string, tag = "3")]
    // pub file_id: String,
    #[prost(enumeration = "CanvasType", tag = "4")]
    pub r#type: i32,
    // #[prost(string, tag = "5")]
    // pub entity_uri: String,
    // #[prost(message, optional, tag = "6")]
    // pub artist: Option<Artist>,
    // #[prost(bool, tag = "7")]
    // pub explicit: bool,
    // #[prost(string, tag = "8")]
    // pub uploaded_by: String,
    // #[prost(string, tag = "9")]
    // pub etag: String,
    // #[prost(string, tag = "11")]
    // pub canvas_uri: String,
}

/// What a canvas's address serves.
#[derive(Debug, prost::Enumeration)]
pub enum CanvasType {
    Image = 0,
    Video = 1,
    VideoLooping = 2,
    VideoLoopingRandom = 3,
    Gif = 4,
}

impl Session {
    /// Reads the canvas of one entity, such as a track, by its uri.
    pub async fn canvases(&self, entity_uri: &str) -> Result<CanvasResponse> {
        let request = CanvasRequest {
            entities: vec![CanvasEntity {
                entity_uri: entity_uri.to_owned(),
            }],
        };
        http::read_rpc(self, ENDPOINT, &request).await
    }
}
