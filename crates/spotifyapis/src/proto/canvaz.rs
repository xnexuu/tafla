use anyhow::Result;

use crate::{Session, http};

const ENDPOINT: &str = "/canvaz-cache/v0/canvases";

#[derive(prost::Message)]
struct CanvasRequest {
    #[prost(message, repeated, tag = "1")]
    pub entities: Vec<CanvasEntity>,
}

#[derive(prost::Message)]
struct CanvasEntity {
    #[prost(string, tag = "1")]
    pub entity_uri: String,
}

#[derive(prost::Message)]
pub struct CanvasResponse {
    #[prost(message, repeated, tag = "1")]
    pub canvases: Vec<Canvas>,
}

#[derive(prost::Message)]
pub struct Canvas {
    #[prost(string, tag = "2")]
    pub url: String,
    #[prost(enumeration = "CanvasType", tag = "4")]
    pub r#type: i32,
}

#[derive(Debug, prost::Enumeration)]
pub enum CanvasType {
    Image = 0,
    Video = 1,
    VideoLooping = 2,
    VideoLoopingRandom = 3,
    Gif = 4,
}

impl Session {
    pub async fn canvases(&self, entity_uri: &str) -> Result<CanvasResponse> {
        let request = CanvasRequest {
            entities: vec![CanvasEntity {
                entity_uri: entity_uri.to_owned(),
            }],
        };
        http::read_rpc(self, ENDPOINT, &request).await
    }
}
