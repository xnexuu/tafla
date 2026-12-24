use std::time::Duration;

use music::{Track, Transition};

pub(crate) const CROSSFADE_SECONDS: u32 = 6;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TransitionKind {
    #[default]
    Off,
    Crossfade,
    Mix,
}

impl TransitionKind {
    pub const ALL: [Self; 3] = [Self::Off, Self::Crossfade, Self::Mix];

    pub fn id(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Crossfade => "crossfade",
            Self::Mix => "dj-mix",
        }
    }

    pub fn read(id: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|kind| kind.id() == id)
            .unwrap_or_default()
    }

    pub fn over(self, seconds: u32) -> Transition {
        let fade = Duration::from_secs(seconds.into());
        match self {
            Self::Off => Transition::Off,
            Self::Crossfade => Transition::Crossfade(fade),
            Self::Mix => Transition::Mix(fade),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransitionPick {
    Kind(TransitionKind),
    Seconds(u32),
    Apply,
}

pub(crate) fn follows_on_the_album(track: &Track, next: &Track) -> bool {
    let together = match (&track.album_id, &next.album_id) {
        (Some(album), Some(other)) => album == other,
        _ => {
            !track.album.is_empty()
                && track.album == next.album
                && track.album_artist == next.album_artist
        }
    };
    let numbered = track.track_number > 0 && next.track_number > 0;
    let in_order = match track.disc_number == next.disc_number {
        true => next.track_number == track.track_number + 1,
        false => next.disc_number == track.disc_number + 1 && next.track_number == 1,
    };
    together && (!numbered || in_order)
}

#[cfg(test)]
mod tests {
    use music::ItemId;

    use super::*;

    fn song(album: &str, disc: u32, number: u32) -> Track {
        Track {
            album_id: Some(ItemId::provider(album)),
            disc_number: disc,
            track_number: number,
            ..Track::default()
        }
    }

    #[test]
    fn only_the_next_song_of_the_album_follows_on() {
        let third = song("album", 1, 3);
        for (next, follows) in [
            (song("album", 1, 4), true),
            (song("album", 1, 5), false),
            (song("album", 1, 2), false),
            (song("album", 2, 1), true),
            (song("album", 2, 2), false),
            (song("other", 1, 4), false),
            (song("album", 1, 0), true),
        ] {
            assert_eq!(follows_on_the_album(&third, &next), follows, "{next:?}");
        }
        assert!(!follows_on_the_album(&Track::default(), &Track::default()));
    }

    #[test]
    fn a_kind_is_read_back_by_its_name() {
        for kind in TransitionKind::ALL {
            assert_eq!(TransitionKind::read(kind.id()), kind);
        }
        assert_eq!(TransitionKind::read("fade"), TransitionKind::Off);
    }
}
