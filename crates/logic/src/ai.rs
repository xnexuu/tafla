//! Songs a streaming service marks as made by AI, and how a batch is sifted before it plays.

use std::sync::Arc;
use std::time::Duration;

use music::features::AiMarks;
use music::{Track, TrackId};

/// How long the service may take to say which songs are made by AI. A station waits for the
/// answer before it starts, so a stalled lookup gives up and the music plays unfiltered.
const ASK_TIMEOUT: Duration = Duration::from_secs(30);

/// The ids of those `tracks` that `marks` says are made by AI, failing when the service takes
/// longer than [`ASK_TIMEOUT`] to answer.
pub async fn ask(marks: &dyn AiMarks, tracks: &[Track]) -> anyhow::Result<Vec<TrackId>> {
    tokio::time::timeout(ASK_TIMEOUT, marks.made_by_ai(tracks))
        .await
        .map_err(|_| anyhow::anyhow!("the service took too long to mark songs made by ai"))?
}

/// Leaves out of `tracks` the ones `marks` says are made by AI, for a batch that may start playing
/// before the queue is looked at. Without marks it leaves them all, and so it does when the
/// service cannot answer, since a failed ask is no reason to stop the music.
pub async fn drop_marked(marks: Option<Arc<dyn AiMarks>>, tracks: &mut Vec<Track>) {
    let Some(marks) = marks else {
        return;
    };
    match ask(&*marks, tracks).await {
        Ok(made_by_ai) => {
            tracks.retain(|track| track.id.as_ref().is_none_or(|id| !made_by_ai.contains(id)))
        }
        Err(error) => log::warn!("ai filter: cannot read the service's marks: {error:#}"),
    }
}
