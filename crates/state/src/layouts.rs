use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value as Json;

use crate::panels::{Item, Panels, StoredPanels};

const LONGEST_NAME: usize = 40;
const DEPTH: usize = 100;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Arrangement(pub(crate) Option<StoredPanels>);

impl Arrangement {
    pub fn panels(&self) -> Panels {
        self.0.as_ref().map(Panels::read).unwrap_or_default()
    }
}

impl From<&Panels> for Arrangement {
    fn from(panels: &Panels) -> Self {
        Self(Some(panels.stored()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Preset {
    Standard,
    Minimal,
    Listening,
    Everything,
}

impl Preset {
    pub const ALL: [Self; 4] = [
        Self::Standard,
        Self::Minimal,
        Self::Listening,
        Self::Everything,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Minimal => "minimal",
            Self::Listening => "listening",
            Self::Everything => "everything",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Standard => "panels-layout-standard",
            Self::Minimal => "panels-layout-minimal",
            Self::Listening => "panels-layout-listening",
            Self::Everything => "panels-layout-everything",
        }
    }

    pub fn panels(self) -> Panels {
        use Item::*;
        match self {
            Self::Standard => Panels::default(),
            Self::Minimal => Panels::of([
                vec![Back, Forward],
                Vec::new(),
                Vec::new(),
                vec![Home, Search],
                vec![Songs, Playlists],
                vec![Queue],
                vec![Fullscreen],
            ]),
            Self::Listening => Panels::of([
                vec![Back, Forward, Refresh],
                Vec::new(),
                Vec::new(),
                vec![Home, Search, History],
                vec![Songs, Albums, Artists, Playlists],
                vec![Lyrics, Queue, Effects, Sleep],
                vec![MiniPlayer, Fullscreen],
            ]),
            Self::Everything => Panels::of([
                vec![Back, Forward, Refresh],
                Vec::new(),
                vec![MiniPlayer, DarkTheme],
                vec![
                    Home, Search, Picks, Releases, History, Statistics, Effects, Settings,
                ],
                vec![Songs, Albums, Artists, Playlists, Radio],
                vec![
                    Sessions,
                    Comments,
                    Lyrics,
                    Queue,
                    Transitions,
                    Equalizer,
                    Sleep,
                ],
                vec![Fullscreen],
            ]),
        }
    }

    pub fn arrangement(self) -> Arrangement {
        match self {
            Self::Standard => Arrangement::default(),
            preset => Arrangement::from(&preset.panels()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedLayout {
    name: String,
    #[serde(deserialize_with = "read_slots")]
    slots: StoredPanels,
}

impl SavedLayout {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn arrangement(&self) -> Arrangement {
        Arrangement(Some(self.slots.clone()))
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Layouts {
    #[serde(deserialize_with = "read_saved")]
    saved: Vec<SavedLayout>,
}

impl Layouts {
    pub(crate) fn all(&self) -> &[SavedLayout] {
        &self.saved
    }

    fn place(&self, name: &str) -> Option<usize> {
        let name = tidy(name)?.to_lowercase();
        self.saved
            .iter()
            .position(|layout| layout.name.to_lowercase() == name)
    }

    pub(crate) fn find(&self, name: &str) -> Option<&SavedLayout> {
        self.saved.get(self.place(name)?)
    }

    pub(crate) fn save(&mut self, name: &str, panels: &Panels) -> bool {
        let Some(tidied) = tidy(name) else {
            return false;
        };
        let layout = SavedLayout {
            name: tidied,
            slots: panels.stored(),
        };
        match self.place(name) {
            Some(place) => self.saved[place] = layout,
            None => self.saved.push(layout),
        }
        true
    }

    pub(crate) fn rename(&mut self, from: &str, to: &str) -> bool {
        let (Some(place), Some(tidied)) = (self.place(from), tidy(to)) else {
            return false;
        };
        if self.place(to).is_some_and(|taken| taken != place) {
            return false;
        }
        self.saved[place].name = tidied;
        true
    }

    pub(crate) fn delete(&mut self, name: &str) -> bool {
        let Some(place) = self.place(name) else {
            return false;
        };
        self.saved.remove(place);
        true
    }
}

#[derive(Clone, Debug)]
pub struct Timeline<T> {
    past: Vec<T>,
    now: T,
    future: Vec<T>,
}

impl<T: Clone + PartialEq> Timeline<T> {
    pub fn new(now: T) -> Self {
        Self {
            past: Vec::new(),
            now,
            future: Vec::new(),
        }
    }

    pub fn note(&mut self, now: T) -> bool {
        if self.now == now {
            return false;
        }
        self.past.push(std::mem::replace(&mut self.now, now));
        if self.past.len() > DEPTH {
            self.past.remove(0);
        }
        self.future.clear();
        true
    }

    pub fn undo(&mut self) -> Option<T> {
        let before = self.past.pop()?;
        self.future
            .push(std::mem::replace(&mut self.now, before.clone()));
        Some(before)
    }

    pub fn redo(&mut self) -> Option<T> {
        let after = self.future.pop()?;
        self.past
            .push(std::mem::replace(&mut self.now, after.clone()));
        Some(after)
    }

    pub fn now(&self) -> &T {
        &self.now
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }
}

fn tidy(name: &str) -> Option<String> {
    let words: Vec<&str> = name.split_whitespace().collect();
    let name: String = words.join(" ").chars().take(LONGEST_NAME).collect();
    let name = name.trim_end();
    (!name.is_empty()).then(|| name.to_owned())
}

fn read_slots<'de, D: Deserializer<'de>>(from: D) -> Result<StoredPanels, D::Error> {
    let slots = BTreeMap::<String, Json>::deserialize(from)?;
    Ok(slots
        .into_iter()
        .filter_map(|(slot, items)| {
            let ids = items
                .as_array()?
                .iter()
                .filter_map(|id| Some(id.as_str()?.to_owned()))
                .collect();
            Some((slot, ids))
        })
        .collect())
}

fn read_saved<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<SavedLayout>, D::Error> {
    let found = Json::deserialize(from)?;
    let mut layouts = Layouts::default();
    for layout in found.as_array().into_iter().flatten() {
        let Ok(mut layout) = serde_json::from_value::<SavedLayout>(layout.clone()) else {
            continue;
        };
        let Some(name) = tidy(&layout.name) else {
            continue;
        };
        if layouts.place(&name).is_none() {
            layout.name = name;
            layouts.saved.push(layout);
        }
    }
    Ok(layouts.saved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panels::Slot;

    #[test]
    fn every_preset_survives_being_stored() {
        for preset in Preset::ALL {
            assert_eq!(preset.arrangement().panels(), preset.panels(), "{preset:?}");
        }
        assert_eq!(Preset::Standard.arrangement(), Arrangement::default());
    }

    #[test]
    fn presets_keep_every_item_where_it_fits_and_once() {
        for preset in Preset::ALL {
            let panels = preset.panels();
            let mut seen = Vec::new();
            for slot in Slot::ALL {
                for item in panels.slot(slot) {
                    assert!(item.fits(slot), "{preset:?} {item:?}");
                    assert!(!seen.contains(item), "{preset:?} {item:?}");
                    seen.push(*item);
                }
            }
        }
    }

    #[test]
    fn changes_are_undone_and_redone_in_order() {
        let mut timeline = Timeline::new(Preset::Standard.arrangement());
        assert!(!timeline.note(Preset::Standard.arrangement()));
        assert!(!timeline.can_undo());
        assert!(timeline.note(Preset::Minimal.arrangement()));
        assert!(timeline.note(Preset::Everything.arrangement()));

        assert_eq!(timeline.undo(), Some(Preset::Minimal.arrangement()));
        assert!(!timeline.note(Preset::Minimal.arrangement()));
        assert_eq!(timeline.undo(), Some(Preset::Standard.arrangement()));
        assert_eq!(timeline.undo(), None);
        assert_eq!(timeline.redo(), Some(Preset::Minimal.arrangement()));

        assert!(timeline.note(Preset::Listening.arrangement()));
        assert!(!timeline.can_redo());
        assert_eq!(timeline.undo(), Some(Preset::Minimal.arrangement()));
    }

    #[test]
    fn a_timeline_forgets_only_its_oldest_steps() {
        let mut timeline = Timeline::new(0);
        for step in 1..=DEPTH + 5 {
            timeline.note(step);
        }
        let mut last = None;
        while let Some(step) = timeline.undo() {
            last = Some(step);
        }
        assert_eq!(last, Some(5));
    }

    #[test]
    fn names_are_tidied_and_stay_unique() {
        let mut layouts = Layouts::default();
        assert!(!layouts.save("   ", &Panels::default()));
        assert!(layouts.save("  Do   pracy ", &Preset::Minimal.panels()));
        assert!(layouts.save("Noc", &Preset::Listening.panels()));
        assert!(layouts.save("do pracy", &Preset::Everything.panels()));
        let names: Vec<&str> = layouts.all().iter().map(SavedLayout::name).collect();
        assert_eq!(names, ["do pracy", "Noc"]);
        let kept = layouts.find("Do pracy").unwrap();
        assert_eq!(kept.arrangement().panels(), Preset::Everything.panels());

        assert!(!layouts.rename("Noc", "DO PRACY"));
        assert!(layouts.rename("Noc", "noc"));
        assert!(!layouts.rename("Rano", "Dzień"));
        assert!(layouts.delete("NOC"));
        assert!(!layouts.delete("NOC"));
        assert_eq!(layouts.all().len(), 1);

        assert!(layouts.save(&"ż".repeat(200), &Panels::default()));
        assert_eq!(layouts.all()[1].name().chars().count(), LONGEST_NAME);
    }
}
