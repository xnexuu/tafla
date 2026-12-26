use std::sync::Arc;

use crate::{SideId, Track, TrackId, credentials};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seat {
    pub slot: Arc<str>,
    pub home: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seats {
    pub main: Option<Seat>,
    pub sides: Vec<Seat>,
    pub known: Vec<Seat>,
    pub services: Vec<Arc<str>>,
    pub mixing: bool,
    pub offline: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Seated {
    Main(TrackId),
    Side(TrackId),
    Away(TrackId, Away),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Away {
    SwitchOff,
    SignedOut,
    MainOnly,
    Offline,
    OtherServer,
    Unknown,
    Gone,
    Unreadable,
}

#[derive(Clone, Debug, PartialEq)]
pub struct KeptSong {
    pub slot: Arc<str>,
    pub id: String,
    pub home: Option<String>,
    pub facts: Track,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    File(String),
    Song(Box<KeptSong>),
}

impl Seats {
    pub fn seat(&self, kept: &SideId, home: Option<&str>, gone: bool) -> Seated {
        match self.account(kept, home, gone) {
            Ok(seat) if self.leads(seat) => Seated::Main(TrackId::Provider(kept.id.clone())),
            Ok(seat) => Seated::Side(TrackId::from(SideId {
                slot: seat.slot.clone(),
                id: kept.id.clone(),
            })),
            Err(away) => Seated::Away(TrackId::from(kept.clone()), away),
        }
    }

    fn account(&self, kept: &SideId, home: Option<&str>, gone: bool) -> Result<&Seat, Away> {
        if kept.slot.is_empty() || kept.id.is_empty() {
            return Err(Away::Unreadable);
        }
        if gone {
            return Err(Away::Gone);
        }
        let kind = credentials::kind(&kept.slot);
        if !self.services.iter().any(|service| **service == *kind) {
            return Err(Away::Unknown);
        }
        if self.main.is_none() {
            return Err(Away::SignedOut);
        }
        let mut stored = self.main.iter().chain(&self.sides).chain(&self.known);
        let seat = match stored.clone().find(|seat| seat.slot == kept.slot) {
            Some(seat) if seat.home.as_deref() == home => seat,
            Some(_) => return Err(Away::OtherServer),
            None => stored
                .find(|seat| credentials::kind(&seat.slot) == kind && seat.home.as_deref() == home)
                .ok_or(Away::SignedOut)?,
        };
        if self.leads(seat) {
            return Ok(seat);
        }
        if !self.mixing {
            return Err(Away::SwitchOff);
        }
        if self.offline {
            return Err(Away::Offline);
        }
        match self.sides.contains(seat) {
            true => Ok(seat),
            false => Err(Away::MainOnly),
        }
    }

    fn leads(&self, seat: &Seat) -> bool {
        self.main.as_ref() == Some(seat)
    }
}

impl Seated {
    pub fn id(&self) -> &TrackId {
        match self {
            Self::Main(id) | Self::Side(id) | Self::Away(id, _) => id,
        }
    }

    pub fn away(&self) -> Option<Away> {
        match self {
            Self::Main(_) | Self::Side(_) => None,
            Self::Away(_, away) => Some(*away),
        }
    }

    pub fn track(&self, facts: Track) -> Track {
        let track = Track {
            id: Some(self.id().clone()),
            playable: self.away().is_none(),
            ..facts
        };
        match self.id().side() {
            Some(side) => track.into_side(&side.slot),
            None => track,
        }
    }
}

impl KeptSong {
    pub fn row(&self) -> TrackId {
        TrackId::from(SideId {
            slot: self.slot.clone(),
            id: self.id.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ArtistRef, ItemId};

    fn seat(slot: &str, home: Option<&str>) -> Seat {
        Seat {
            slot: slot.into(),
            home: home.map(str::to_owned),
        }
    }

    fn seats() -> Seats {
        let main = seat("one", None);
        let sides = vec![seat("two", None), seat("three-1f", Some("https://a"))];
        let alone = seat("four", None);
        Seats {
            known: [vec![main.clone()], sides.clone(), vec![alone]].concat(),
            main: Some(main),
            sides,
            services: ["one", "two", "three", "four", "five"]
                .map(Arc::from)
                .into(),
            mixing: true,
            offline: false,
        }
    }

    fn led_by(slot: &str) -> Seats {
        let all = seats();
        let main = all.known.iter().find(|seat| &*seat.slot == slot).cloned();
        let sides = all.known.iter().filter(|seat| &*seat.slot != slot);
        Seats {
            sides: sides.cloned().collect(),
            main,
            ..all
        }
    }

    fn read(seats: &Seats, text: &str, home: Option<&str>) -> Seated {
        seats.seat(TrackId::from(text).side().unwrap(), home, false)
    }

    fn away(text: &str, why: Away) -> Seated {
        Seated::Away(text.into(), why)
    }

    #[test]
    fn a_kept_song_reads_as_its_account_stands_now() {
        let here = seats();
        for (text, home, seated) in [
            ("side:one:7", None, Seated::Main("7".into())),
            ("side:two:7", None, Seated::Side("side:two:7".into())),
            (
                "side:three-1f:7",
                Some("https://a"),
                Seated::Side("side:three-1f:7".into()),
            ),
            ("side:four:7", None, away("side:four:7", Away::MainOnly)),
            ("side:five:7", None, away("side:five:7", Away::SignedOut)),
            ("side:six:7", None, away("side:six:7", Away::Unknown)),
            (
                "side:three-1f:7",
                Some("https://b"),
                away("side:three-1f:7", Away::OtherServer),
            ),
            (
                "side:three-1f:7",
                None,
                away("side:three-1f:7", Away::OtherServer),
            ),
        ] {
            assert_eq!(read(&here, text, home), seated, "{text} at {home:?}");
        }
        let two = TrackId::from("side:two:7");
        assert_eq!(
            here.seat(two.side().unwrap(), None, true),
            away("side:two:7", Away::Gone)
        );
    }

    #[test]
    fn only_the_main_account_reads_a_song_with_the_switch_off_or_no_connection() {
        let off = Seats {
            mixing: false,
            ..seats()
        };
        let offline = Seats {
            offline: true,
            ..seats()
        };
        for (seats, why) in [(off, Away::SwitchOff), (offline, Away::Offline)] {
            assert_eq!(
                read(&seats, "side:one:7", None),
                Seated::Main("7".into()),
                "{why:?}"
            );
            for text in ["side:two:7", "side:four:7"] {
                assert_eq!(read(&seats, text, None), away(text, why));
            }
        }
        let files_only = Seats {
            main: None,
            ..seats()
        };
        for text in ["side:one:7", "side:two:7"] {
            let seated = read(&files_only, text, None);
            assert_eq!(seated, away(text, Away::SignedOut));
        }
    }

    #[test]
    fn a_song_is_the_main_ones_only_under_the_account_it_was_kept_from() {
        for main in ["one", "two", "four"] {
            let seats = led_by(main);
            for slot in ["one", "two", "three-1f", "four", "five", "six"] {
                let text = format!("side:{slot}:7");
                let home = (slot == "three-1f").then_some("https://a");
                let seated = read(&seats, &text, home);
                assert_eq!(matches!(seated, Seated::Main(_)), slot == main, "{text}");
                assert_eq!(seated.id().provider().is_some(), slot == main, "{text}");
            }
        }
    }

    #[test]
    fn a_song_of_an_account_signed_out_goes_to_another_account_of_the_same_home() {
        let here = seats();
        assert_eq!(
            read(&here, "side:two-9a:7", None),
            Seated::Side("side:two:7".into())
        );
        assert_eq!(read(&here, "side:one-9a:7", None), Seated::Main("7".into()));
        assert_eq!(
            read(&here, "side:three:7", Some("https://a")),
            Seated::Side("side:three-1f:7".into())
        );
        assert_eq!(
            read(&here, "side:three:7", Some("https://b")),
            away("side:three:7", Away::SignedOut)
        );
        assert_eq!(
            read(&here, "side:four-9a:7", None),
            away("side:four-9a:7", Away::MainOnly)
        );
    }

    #[test]
    fn a_broken_row_plays_nowhere_and_keeps_its_text() {
        for text in ["side:", "side:one", "side:one:", "side::7"] {
            let seated = read(&seats(), text, None);
            assert_eq!(seated.away(), Some(Away::Unreadable), "{text}");
            assert!(*seated.id() == *text, "{text}");
        }
    }

    #[test]
    fn only_a_song_of_the_main_account_keeps_ids_it_can_be_asked_about() {
        let facts = Track {
            name: "Song".to_owned(),
            album_id: Some(ItemId::provider("album")),
            artist_refs: Arc::from([ArtistRef {
                id: Some(ItemId::provider("artist")),
                name: "Someone".to_owned(),
                ..ArtistRef::default()
            }]),
            ..Track::default()
        };
        for (text, playable, asked) in [
            ("side:one:7", true, true),
            ("side:two:7", true, false),
            ("side:four:7", false, false),
        ] {
            let seated = read(&seats(), text, None);
            let track = seated.track(facts.clone());
            assert_eq!(track.id.as_ref(), Some(seated.id()));
            assert_eq!(track.playable, playable, "{text}");
            assert_eq!(track.album_id.is_some(), asked, "{text}");
            assert_eq!(track.artist_refs[0].id.is_some(), asked, "{text}");
            assert_eq!(
                (&*track.name, &*track.artist_refs[0].name),
                ("Song", "Someone")
            );
        }
    }

    #[test]
    fn a_kept_song_is_stored_under_its_account_whoever_is_main() {
        let song = KeptSong {
            slot: "one".into(),
            id: "7".to_owned(),
            home: None,
            facts: Track::default(),
        };
        assert_eq!(song.row().to_string(), "side:one:7");
    }
}
