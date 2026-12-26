use gpui::SharedString;
use i18n::t;
use music::kept::Away;
use music::{Track, TrackId, credentials};

use super::Session;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Absent {
    pub away: Away,
    pub name: Option<&'static str>,
    pub count: usize,
}

impl Absent {
    pub fn key(self) -> &'static str {
        match self.away {
            Away::SwitchOff => "kept-away-switch-off",
            Away::SignedOut => "kept-away-signed-out",
            Away::MainOnly => "kept-away-main-only",
            Away::Offline => "kept-away-offline",
            Away::OtherServer => "kept-away-other-server",
            Away::Gone => "kept-away-gone",
            Away::Unknown => "kept-away-unknown",
            Away::Unreadable => "kept-away-unreadable",
        }
    }

    pub fn song_key(self) -> &'static str {
        match self.away {
            Away::SwitchOff => "kept-why-switch-off",
            Away::SignedOut => "kept-why-signed-out",
            Away::MainOnly => "kept-why-main-only",
            Away::Offline => "kept-why-offline",
            Away::OtherServer => "kept-why-other-server",
            Away::Gone => "kept-why-gone",
            Away::Unknown => "kept-why-unknown",
            Away::Unreadable => "kept-why-unreadable",
        }
    }

    fn named(away: Away) -> bool {
        matches!(away, Away::SignedOut | Away::MainOnly)
    }
}

impl Session {
    pub fn absent(&self, track: &Track) -> Option<Absent> {
        let id = track.id.as_ref().filter(|_| !track.playable)?;
        let slot = &id.side()?.slot;
        let away = match self.away(id)? {
            Away::SwitchOff if !self.may_play_beside(slot) => Away::MainOnly,
            away => away,
        };
        Some(Absent {
            away,
            name: self.service_at(slot),
            count: 1,
        })
    }

    pub fn absences<'a>(&self, tracks: impl IntoIterator<Item = &'a Track>) -> Vec<Absent> {
        let mut found: Vec<Absent> = Vec::new();
        for absent in tracks.into_iter().filter_map(|track| self.absent(track)) {
            let name = absent.name.filter(|_| Absent::named(absent.away));
            let known = found
                .iter_mut()
                .find(|known| known.away == absent.away && known.name == name);
            match known {
                Some(known) => known.count += 1,
                None => found.push(Absent { name, ..absent }),
            }
        }
        found
    }

    pub fn unnamed(&self, track: &Track) -> Option<SharedString> {
        let id = track.id.as_ref().filter(|_| track.name.is_empty())?;
        let service = match id {
            TrackId::Provider(_) => self.provider_name(),
            TrackId::Side(side) => self.service_at(&side.slot),
            TrackId::Local(_) | TrackId::Station(_) => return None,
        };
        Some(match service {
            Some(name) => t!("kept-unnamed", name = name),
            None => t!("kept-unnamed-unknown"),
        })
    }

    pub fn service_at(&self, slot: &str) -> Option<&'static str> {
        self.service_name(slot).or_else(|| {
            let kind = credentials::kind(slot);
            self.providers
                .iter()
                .find(|provider| provider.kind() == kind)
                .map(|provider| provider.name())
        })
    }

    fn may_play_beside(&self, slot: &str) -> bool {
        let kind = credentials::kind(slot);
        self.seats
            .known
            .iter()
            .any(|seat| credentials::kind(&seat.slot) == kind && self.side_stored(&seat.slot))
    }
}
