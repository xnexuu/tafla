use futures::StreamExt as _;
use futures::stream;
use music::{SongRef, Track};

use super::place::Place;
use super::problem::{Halt, Problem};
use crate::matching::{Candidate, Marks, Verdict, merge, queries, weigh};

const PICKS: usize = 8;
const REFUSED_IN_A_ROW: usize = 4;

pub async fn look(
    songs: Vec<(usize, SongRef)>,
    place: &Place,
    source_marks: bool,
    tell: impl Fn(usize, Option<Vec<Candidate>>),
) -> Result<(), Halt> {
    let mut answers = stream::iter(songs)
        .map(|(row, song)| async move { (row, find(&song, place, source_marks).await) })
        .buffered(place.pace.rhythm.lanes.max(1));
    let mut refused = 0;
    while let Some((row, answer)) = answers.next().await {
        match answer {
            Ok(picks) => {
                refused = 0;
                tell(row, Some(picks));
            }
            Err(halt) if halt.problem == Problem::Refused && refused + 1 < REFUSED_IN_A_ROW => {
                log::warn!("transfer: cannot look a song up: {halt}");
                refused += 1;
                tell(row, None);
            }
            Err(halt) => return Err(halt),
        }
    }
    Ok(())
}

pub async fn find(
    song: &SongRef,
    place: &Place,
    source_marks: bool,
) -> Result<Vec<Candidate>, Halt> {
    let marks = Marks {
        source: source_marks,
        target: place.marks_explicit,
    };
    let mut picks = Vec::new();
    if let (Some(code), Some(lookup)) = (&song.isrc, &place.isrc) {
        match place.pace.read(|| lookup.by_isrc(code)).await {
            Ok(found) => picks = weigh(song, found, true, marks),
            Err(halt) if halt.problem == Problem::Refused => {
                log::debug!("transfer: cannot look an isrc up: {halt}");
            }
            Err(halt) => return Err(halt),
        }
    }
    let mut problem = None;
    let mut answered = false;
    for (at, query) in queries(song).iter().enumerate() {
        if best(&picks) == Verdict::Sure || (at > 1 && best(&picks) == Verdict::Unsure) {
            break;
        }
        match place.pace.read(|| place.api.search(query)).await {
            Ok(found) => {
                answered = true;
                picks = merge(picks, weigh(song, found, false, marks));
            }
            Err(halt) if halt.problem == Problem::Refused => problem = Some(halt),
            Err(halt) => return Err(halt),
        }
    }
    match problem {
        Some(halt) if !answered && picks.is_empty() => Err(halt),
        _ => {
            picks.truncate(PICKS);
            Ok(picks)
        }
    }
}

pub async fn seek(
    song: Option<&SongRef>,
    query: &str,
    place: &Place,
    source_marks: bool,
) -> Result<Vec<Candidate>, Halt> {
    let marks = Marks {
        source: source_marks,
        target: place.marks_explicit,
    };
    let found: Vec<Track> = place.pace.read(|| place.api.search(query)).await?;
    let unknown = SongRef {
        title: query.to_owned(),
        artists: Vec::new(),
        album: String::new(),
        duration: std::time::Duration::ZERO,
        isrc: None,
        explicit: false,
    };
    let mut picks = weigh(song.unwrap_or(&unknown), found, false, marks);
    picks.truncate(PICKS);
    Ok(picks)
}

fn best(picks: &[Candidate]) -> Verdict {
    picks
        .first()
        .map_or(Verdict::Unlike, |candidate| candidate.verdict)
}
