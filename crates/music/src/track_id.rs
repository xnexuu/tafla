//! What a track's id names: a song the signed-in provider keeps, a song of another signed-in
//! service, a file of the music folder, or an internet radio station. Inside the app a track id is always this type, and only storage,
//! Sonora Sessions and JSON see its text form.

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::{LOCAL_TRACK_PREFIX, SIDE_TRACK_PREFIX, STATION_PREFIX, stations};

/// The id of a track, read once from its text form. The text of a provider's id is opaque and
/// kept as it came, so only the ids Sonora makes itself carry a prefix to tell them apart.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TrackId {
    /// A song of the signed-in provider, by the provider's own id.
    Provider(String),
    /// A file of the music folder.
    Local(PathBuf),
    /// An internet radio station, by the address its stream plays from.
    Station(String),
    Side(Arc<SideId>),
}

#[derive(
    Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub struct SideId {
    pub slot: Arc<str>,
    pub id: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route<'a> {
    Main,
    Local,
    Side(&'a str),
}

impl SideId {
    pub fn read(text: &str) -> Option<Self> {
        let (slot, id) = read_side(text)?;
        (!slot.is_empty() && !id.is_empty()).then(|| Self {
            slot: slot.into(),
            id: id.to_owned(),
        })
    }
}

impl fmt::Display for SideId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{SIDE_TRACK_PREFIX}{}:{}", self.slot, self.id)
    }
}

/// An empty provider id, which names no song. It is what a stored record without an id reads as.
impl Default for TrackId {
    fn default() -> Self {
        Self::Provider(String::new())
    }
}

impl TrackId {
    /// The id the signed-in provider knows the song by, or `None` for a file, a station or a song
    /// of another service.
    pub fn provider(&self) -> Option<&str> {
        match self {
            Self::Provider(id) => Some(id),
            Self::Local(_) | Self::Station(_) | Self::Side(_) => None,
        }
    }

    /// The provider's own id, or an error for a file or a station, which no provider plays, and
    /// for a song of another service.
    pub fn require_provider(&self) -> anyhow::Result<&str> {
        match self {
            Self::Provider(id) => Ok(id),
            Self::Local(_) | Self::Station(_) => {
                anyhow::bail!("a file or a station is no provider's song")
            }
            Self::Side(side) => anyhow::bail!("the song belongs to {}", side.slot),
        }
    }

    /// The provider's own id, given up by value.
    pub fn into_provider(self) -> Option<String> {
        match self {
            Self::Provider(id) => Some(id),
            Self::Local(_) | Self::Station(_) | Self::Side(_) => None,
        }
    }

    pub fn local(&self) -> Option<&Path> {
        match self {
            Self::Local(path) => Some(path),
            Self::Provider(_) | Self::Station(_) | Self::Side(_) => None,
        }
    }

    /// The address a station's stream plays from.
    pub fn station(&self) -> Option<&str> {
        match self {
            Self::Station(address) => Some(address),
            Self::Provider(_) | Self::Local(_) | Self::Side(_) => None,
        }
    }

    pub fn side(&self) -> Option<&SideId> {
        match self {
            Self::Side(side) => Some(side),
            Self::Provider(_) | Self::Local(_) | Self::Station(_) => None,
        }
    }

    pub fn route(&self) -> Route<'_> {
        match self {
            Self::Provider(_) => Route::Main,
            Self::Local(_) | Self::Station(_) => Route::Local,
            Self::Side(side) => Route::Side(&side.slot),
        }
    }

    pub fn of_main(&self) -> bool {
        self.route() == Route::Main
    }

    pub fn is_local(&self) -> bool {
        matches!(self, Self::Local(_))
    }

    pub fn is_station(&self) -> bool {
        matches!(self, Self::Station(_))
    }

    /// Whether it means nothing to people elsewhere: a file on this disk, or a station only this
    /// listener's network reaches.
    pub fn is_private(&self) -> bool {
        match self {
            Self::Local(_) => true,
            Self::Station(address) => !stations::is_open(address),
            Self::Provider(_) | Self::Side(_) => false,
        }
    }
}

/// The text form storage, Sessions and the provider calls read back with [`TrackId::from`]. It
/// spells a station's address out, so a log names a station some other way.
impl fmt::Display for TrackId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Provider(id) => f.write_str(id),
            Self::Local(path) => write!(f, "{LOCAL_TRACK_PREFIX}{}", path.display()),
            Self::Station(address) => write!(f, "{STATION_PREFIX}{address}"),
            Self::Side(side) => side.fmt(f),
        }
    }
}

/// Compares with the text form without spelling it out, for an id that comes in as text.
impl PartialEq<str> for TrackId {
    fn eq(&self, text: &str) -> bool {
        match self {
            Self::Provider(id) => id == text,
            Self::Local(path) => text
                .strip_prefix(LOCAL_TRACK_PREFIX)
                .is_some_and(|text| path.as_os_str() == text),
            Self::Station(address) => text.strip_prefix(STATION_PREFIX) == Some(address),
            Self::Side(side) => read_side(text) == Some((&*side.slot, side.id.as_str())),
        }
    }
}

impl From<SideId> for TrackId {
    fn from(side: SideId) -> Self {
        Self::Side(Arc::new(side))
    }
}

impl From<&str> for TrackId {
    fn from(id: &str) -> Self {
        if let Some(address) = id.strip_prefix(STATION_PREFIX) {
            return Self::Station(address.to_owned());
        }
        if let Some(path) = id.strip_prefix(LOCAL_TRACK_PREFIX) {
            return Self::Local(PathBuf::from(path));
        }
        if let Some((slot, id)) = read_side(id) {
            return Self::Side(Arc::new(SideId {
                slot: slot.into(),
                id: id.to_owned(),
            }));
        }
        Self::Provider(id.to_owned())
    }
}

impl From<String> for TrackId {
    fn from(id: String) -> Self {
        let prefixed = [STATION_PREFIX, LOCAL_TRACK_PREFIX, SIDE_TRACK_PREFIX]
            .iter()
            .any(|prefix| id.starts_with(prefix));
        match prefixed {
            true => Self::from(id.as_str()),
            false => Self::Provider(id),
        }
    }
}

impl From<&String> for TrackId {
    fn from(id: &String) -> Self {
        Self::from(id.as_str())
    }
}

impl serde::Serialize for TrackId {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> serde::Deserialize<'de> for TrackId {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer).map(Self::from)
    }
}

fn read_side(text: &str) -> Option<(&str, &str)> {
    let rest = text.strip_prefix(SIDE_TRACK_PREFIX)?;
    Some(rest.split_once(':').unwrap_or((rest, "")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn side(slot: &str, id: &str) -> TrackId {
        TrackId::Side(Arc::new(SideId {
            slot: slot.into(),
            id: id.to_owned(),
        }))
    }

    #[test]
    fn a_side_song_reads_back_from_its_text() {
        for (id, text) in [
            (side("soundcloud", "123"), "side:soundcloud:123"),
            (side("plex-1f", "a:b:c"), "side:plex-1f:a:b:c"),
        ] {
            assert_eq!(id.to_string(), text);
            assert_eq!(TrackId::from(text), id);
            assert_eq!(TrackId::from(text.to_owned()), id);
            assert!(id == *text);
            let json = serde_json::to_string(&id).unwrap();
            assert_eq!(json, format!("\"{text}\""));
            assert_eq!(serde_json::from_str::<TrackId>(&json).unwrap(), id);
        }
        assert!(side("soundcloud", "123") != *"123");
        assert!(side("soundcloud", "123") != *"side:tidal:123");
    }

    #[test]
    fn a_page_of_another_service_reads_back_only_when_whole() {
        for (slot, id) in [("soundcloud", "123"), ("plex-1f", "a:b:c")] {
            let page = SideId {
                slot: slot.into(),
                id: id.to_owned(),
            };
            assert_eq!(SideId::read(&page.to_string()), Some(page));
        }
        for text in ["", "123", "side:", "side:cloud", "side:cloud:", "side::1"] {
            assert_eq!(SideId::read(text), None, "{text}");
        }
    }

    #[test]
    fn a_broken_side_text_is_never_the_main_services_song() {
        for text in ["side:", "side:soundcloud", "side:soundcloud:", "side::123"] {
            let id = TrackId::from(text);
            assert_eq!(id.provider(), None, "{text}");
            assert!(id == *text, "{text}");
            assert_eq!(TrackId::from(id.to_string()), id, "{text}");
        }
    }

    #[test]
    fn a_side_song_is_not_the_main_services() {
        let id = side("soundcloud", "123");
        assert_eq!(id.provider(), None);
        assert!(id.require_provider().is_err());
        assert_eq!(id.side().map(|side| side.id.as_str()), Some("123"));
        assert_eq!(id.route(), Route::Side("soundcloud"));
        assert!(!id.of_main() && !id.is_local() && !id.is_station());
        assert_eq!(crate::ItemId::of_track(&id), None);
        assert_eq!(id.into_provider(), None);
    }

    #[test]
    fn text_without_the_side_prefix_reads_as_before() {
        for text in [
            "",
            "123",
            "4uLU6hMCjMI75M1A2tKUQC",
            "soundcloud:123",
            "sidecar:1",
            "Side:soundcloud:123",
            "local-album:x",
        ] {
            let id = TrackId::from(text);
            assert_eq!(id, TrackId::Provider(text.to_owned()));
            assert_eq!(TrackId::from(text.to_owned()), id);
            assert_eq!((id.to_string().as_str(), id.route()), (text, Route::Main));
        }
        let file = TrackId::from("local:side:a.flac");
        assert_eq!(file, TrackId::Local("side:a.flac".into()));
        assert_eq!(file.route(), Route::Local);
        let station = TrackId::from("station:side:x");
        assert_eq!(station, TrackId::Station("side:x".to_owned()));
        assert_eq!(station.route(), Route::Local);
    }

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn an_id_stays_four_words_wide() {
        assert_eq!(std::mem::size_of::<TrackId>(), 32);
    }
}
