use gpui::App;
use music::{Album, Playlist, SavedArtist, Station, Track, TrackId};
use state::{Hit, Leaving, Origin, Sonora, Whence};
use ui::{DragOrigin, Pin, PinKind};

use crate::shared::beside::is_side_pin;

pub(crate) trait Pinned {
    fn pin(&self) -> Option<Pin>;
}

impl Pinned for Track {
    /// A song's pin, or a station's for a radio station.
    fn pin(&self) -> Option<Pin> {
        carried(self).filter(|_| !self.is_side())
    }
}

pub(crate) fn carried(track: &Track) -> Option<Pin> {
    let id = track.id.as_ref()?;
    if id.is_station() {
        return state::station_pin(track);
    }

    Some(
        Pin::new(PinKind::Song, id.to_string(), track.name.clone())
            .cover(track.cover.as_deref().map(str::to_owned)),
    )
}

impl Pinned for Album {
    fn pin(&self) -> Option<Pin> {
        let cover = self.cover_large.clone().or_else(|| self.cover.clone());

        Some(Pin::new(PinKind::Album, self.id.to_string(), self.name.clone()).cover(cover))
    }
}

impl Pinned for Playlist {
    fn pin(&self) -> Option<Pin> {
        Some(
            Pin::new(PinKind::Playlist, self.id.to_string(), self.name.clone())
                .cover(self.cover.clone()),
        )
    }
}

impl Pinned for SavedArtist {
    fn pin(&self) -> Option<Pin> {
        Some(
            Pin::new(PinKind::Artist, self.id.to_string(), self.name.clone())
                .cover(self.cover.clone()),
        )
    }
}

impl Pinned for Station {
    fn pin(&self) -> Option<Pin> {
        Some(
            Pin::new(PinKind::Station, self.id.to_string(), self.name.clone())
                .cover(self.cover.clone()),
        )
    }
}

impl Pinned for Hit {
    fn pin(&self) -> Option<Pin> {
        let (kind, id, name, cover) = match self {
            Self::Song(_) | Self::Set(_) if self.is_side() => return None,
            Self::Song(track) => return track.pin(),
            Self::Radio(station) => return state::station_pin(&station.track()),
            Self::Station(station) => return station.pin(),
            Self::Set(_) => return None,
            Self::Artist(artist) => (
                PinKind::Artist,
                artist.id.clone()?,
                artist.name.clone(),
                artist.cover.clone(),
            ),
            Self::Album(album) => (
                PinKind::Album,
                album.id.clone(),
                album.name.clone(),
                album.cover.clone(),
            ),
            Self::Playlist(playlist) => (
                PinKind::Playlist,
                playlist.id.clone(),
                playlist.name.clone(),
                playlist.cover.clone(),
            ),
        };

        Some(Pin::new(kind, id.to_string(), name).cover(cover))
    }
}

pub(crate) fn dropped_sides(pins: &[Pin], cx: &App) -> Vec<Track> {
    let wanted: Vec<TrackId> = pins
        .iter()
        .filter(|pin| is_side_pin(pin))
        .map(state::pinned_track)
        .collect();
    if wanted.is_empty() {
        return Vec::new();
    }
    let history = Sonora::global(cx).history.read(cx);
    history
        .tracks()
        .iter()
        .filter(|track| track.id.as_ref().is_some_and(|id| wanted.contains(id)))
        .cloned()
        .collect()
}

/// The drag tag for a song picked up from `origin`: what a move takes it out of, the favorites
/// or a playlist, else `None`.
pub(crate) fn origin_tag(origin: &Origin) -> Option<DragOrigin> {
    let leaving = match origin.whence {
        Whence::Saved => Leaving::Liked,
        Whence::Playlist => Leaving::Playlist(origin.id.clone()),
        _ => return None,
    };
    Some(DragOrigin::new(leaving))
}

/// What a song dragged with `tag` leaves when it moves, as `origin_tag` put it.
pub(crate) fn leaving(tag: &DragOrigin) -> Option<Leaving> {
    tag.get::<Leaving>().cloned()
}
