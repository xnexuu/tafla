use std::collections::HashSet;
use std::sync::Arc;

use music::{Contributor, Track};

#[derive(Clone, Default, PartialEq)]
pub(crate) struct TrackSieve {
    pub duration: Option<(f32, f32)>,
    /// Drop tracks marked explicit.
    pub hide_explicit: bool,
    /// Keep only starred tracks. `keeps` cannot see the library, so the source applies it.
    pub favorites: bool,
    /// Keep only downloaded tracks, which the source applies for the same reason.
    pub downloaded: bool,
    /// Keep only songs the list holds more than once, which the source applies for it alone sees
    /// the whole list.
    pub repeated: bool,
    /// Keep only the tracks this person added.
    pub person: Option<Arc<Contributor>>,
}

impl TrackSieve {
    pub(crate) fn active(&self) -> bool {
        self.duration.is_some()
            || self.hide_explicit
            || self.favorites
            || self.downloaded
            || self.repeated
            || self.person.is_some()
    }

    pub(super) fn keeps(&self, track: &Track) -> bool {
        if self.hide_explicit && track.explicit {
            return false;
        }
        if let Some(person) = &self.person {
            let adder = track.meta.added_by.as_ref();
            if adder.is_none_or(|adder| adder.id != person.id) {
                return false;
            }
        }
        match self.duration {
            Some((low, high)) => {
                let seconds = track.duration.as_secs_f32();
                seconds >= low - 0.5 && seconds <= high + 0.5
            }
            None => true,
        }
    }
}

/// What tells one song from another across its releases: its title and its first artist, whatever
/// their case.
pub(super) fn song(track: &Track) -> (String, String) {
    let artist = match track.artist_refs.first() {
        Some(artist) => artist.name.to_lowercase(),
        None => track.artists.to_lowercase(),
    };
    (track.name.trim().to_lowercase(), artist)
}

/// The songs `tracks` holds more than once.
pub(super) fn repeats<'a>(tracks: impl Iterator<Item = &'a Track>) -> HashSet<(String, String)> {
    let mut seen = HashSet::new();
    let mut twice = HashSet::new();
    for track in tracks {
        let song = song(track);
        if !seen.insert(song.clone()) {
            twice.insert(song);
        }
    }
    twice
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use music::Contributor;

    use super::{TrackSieve, repeats, song};
    use crate::shared::tracks::fixture::track;

    #[test]
    fn duration_bounds_are_inclusive() {
        let sieve = TrackSieve {
            duration: Some((60., 180.)),
            ..TrackSieve::default()
        };

        assert!(sieve.active());
        assert!(sieve.keeps(&track(60, false, true)));
        assert!(sieve.keeps(&track(180, false, true)));
        assert!(sieve.keeps(&track(120, false, true)));
        assert!(!sieve.keeps(&track(59, false, true)));
        assert!(!sieve.keeps(&track(181, false, true)));
    }

    #[test]
    fn a_song_repeats_by_its_title_and_artist() {
        let named = |name: &str, artist: &str| {
            let mut track = track(120, false, true);
            track.name = name.into();
            track.artists = artist.into();
            track.artist_refs = Default::default();
            track
        };
        let tracks = [
            named("Trap Queen", "Fetty Wap"),
            named("trap queen", "Fetty Wap"),
            named("Trap Queen", "Somebody Else"),
            named("Trap Queen - Slowed", "Fetty Wap"),
        ];
        let twice = repeats(tracks.iter());

        assert_eq!(twice.len(), 1);
        assert!(twice.contains(&song(&tracks[0])) && twice.contains(&song(&tracks[1])));
    }

    #[test]
    fn every_axis_must_pass() {
        let sieve = TrackSieve {
            duration: Some((60., 180.)),
            hide_explicit: true,
            ..TrackSieve::default()
        };

        assert!(sieve.keeps(&track(120, false, true)));
        assert!(!sieve.keeps(&track(120, true, true)));
        assert!(!sieve.keeps(&track(400, false, true)));
    }

    #[test]
    fn a_person_is_told_by_their_id_and_not_their_name() {
        let person = |id: &str| {
            Arc::new(Contributor {
                id: id.to_owned(),
                name: "Ann".to_owned(),
                avatar: None,
            })
        };
        let sieve = TrackSieve {
            person: Some(person("ann")),
            ..TrackSieve::default()
        };
        let added = |adder: Option<Arc<Contributor>>| {
            let mut track = track(120, false, true);
            track.meta.edit(|meta| meta.added_by = adder);
            track
        };

        assert!(sieve.active());
        assert!(sieve.keeps(&added(Some(person("ann")))));
        assert!(!sieve.keeps(&added(Some(person("another ann")))));
        assert!(!sieve.keeps(&added(None)));
    }
}
