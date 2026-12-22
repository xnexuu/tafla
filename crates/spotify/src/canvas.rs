//! The canvas of a track, the short looping clip or picture Spotify shows behind it.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use anyhow::{Context as _, Result};
use async_trait::async_trait;
use music::features::Canvases as Feature;
use music::{Canvas, CanvasKind};
use spotifyapis::id::track_uri;
use spotifyapis::proto::canvaz::{Canvas as CanvasMessage, CanvasType};

use crate::auth::sign_in_error;
use crate::session::Session;

/// How many tracks' answers are remembered, tracks without a canvas included. Past this a track
/// that comes round again is only asked for again.
const KEPT: usize = 256;

/// Spotify's canvases, each track's answer kept for the rest of the session. A failed read is
/// not kept, so the track is asked for again the next time.
pub struct Canvases {
    session: Session,
    known: Mutex<HashMap<String, Option<Canvas>>>,
}

impl Canvases {
    pub fn new(session: Session) -> Self {
        Self {
            session,
            known: Mutex::new(HashMap::new()),
        }
    }

    fn known(&self) -> MutexGuard<'_, HashMap<String, Option<Canvas>>> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[async_trait]
impl Feature for Canvases {
    async fn canvas(&self, track_id: &str) -> Result<Option<Canvas>> {
        let known = self.known().get(track_id).cloned();
        if let Some(known) = known {
            return Ok(known);
        }
        let answer = self
            .session
            .api()
            .canvases(&track_uri(track_id))
            .await
            .map_err(sign_in_error)
            .context("cannot read the canvas")?;
        let canvas = answer.canvases.into_iter().find_map(canvas_from);
        let mut known = self.known();
        if known.len() >= KEPT {
            let evicted = known.keys().next().cloned();
            if let Some(evicted) = evicted {
                known.remove(&evicted);
            }
        }
        known.insert(track_id.to_owned(), canvas.clone());
        Ok(canvas)
    }
}

/// Reads one canvas, or `None` for a type this build does not know and for an address that is not
/// https.
fn canvas_from(canvas: CanvasMessage) -> Option<Canvas> {
    if !canvas.url.starts_with("https://") {
        return None;
    }
    let kind = match CanvasType::try_from(canvas.r#type).ok()? {
        // An absent type reads as the first one, so a clip is told by its address too.
        CanvasType::Image if canvas.url.ends_with(".mp4") => CanvasKind::Video,
        CanvasType::Image => CanvasKind::Image,
        CanvasType::Gif => CanvasKind::Gif,
        CanvasType::Video | CanvasType::VideoLooping | CanvasType::VideoLoopingRandom => {
            CanvasKind::Video
        }
    };
    Some(Canvas {
        url: canvas.url,
        kind,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canvases_read_their_kind_and_leave_out_what_cannot_be_shown() {
        let read = |url: &str, kind: i32| {
            canvas_from(CanvasMessage {
                url: url.to_owned(),
                r#type: kind,
            })
            .map(|canvas| canvas.kind)
        };
        let clip = "https://canvas.example/a.cnvs.mp4";
        let still = "https://canvas.example/a.jpg";
        for (url, kind, expected) in [
            (clip, 1, Some(CanvasKind::Video)),
            (clip, 2, Some(CanvasKind::Video)),
            (clip, 3, Some(CanvasKind::Video)),
            (clip, 0, Some(CanvasKind::Video)),
            (still, 0, Some(CanvasKind::Image)),
            ("https://canvas.example/a.gif", 4, Some(CanvasKind::Gif)),
            (still, 99, None),
            ("http://canvas.example/a.jpg", 0, None),
            ("", 2, None),
        ] {
            assert_eq!(read(url, kind), expected, "{url} as {kind}");
        }
    }
}
