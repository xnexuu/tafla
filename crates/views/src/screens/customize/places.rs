use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{App, FocusHandle, Window};
use state::{Item, Panels, Slot};

use crate::chrome::panels;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Group {
    Pages,
    Library,
    Playback,
    Side,
    Tools,
}

impl Group {
    pub(super) const ALL: [Self; 5] = [
        Self::Pages,
        Self::Library,
        Self::Playback,
        Self::Side,
        Self::Tools,
    ];

    fn of(item: Item) -> Self {
        match item {
            Item::Home
            | Item::Search
            | Item::Picks
            | Item::Releases
            | Item::History
            | Item::Statistics
            | Item::Settings => Self::Pages,
            Item::Songs | Item::Albums | Item::Artists | Item::Playlists | Item::Radio => {
                Self::Library
            }
            Item::Transitions
            | Item::Equalizer
            | Item::Effects
            | Item::Like
            | Item::Sleep
            | Item::Sessions
            | Item::Fullscreen
            | Item::MiniPlayer => Self::Playback,
            Item::Playing
            | Item::Lyrics
            | Item::Queue
            | Item::Members
            | Item::Comments
            | Item::Friends => Self::Side,
            Item::Back
            | Item::Forward
            | Item::Refresh
            | Item::QuickSearch
            | Item::DarkTheme
            | Item::Phone
            | Item::Separator => Self::Tools,
        }
    }

    pub(super) fn id(self) -> &'static str {
        match self {
            Self::Pages => "pages",
            Self::Library => "library",
            Self::Playback => "playback",
            Self::Side => "side",
            Self::Tools => "tools",
        }
    }

    pub(super) fn key(self) -> &'static str {
        match self {
            Self::Pages => "panels-group-pages",
            Self::Library => "sidebar-library",
            Self::Playback => "panels-group-playback",
            Self::Side => "panels-group-side",
            Self::Tools => "panels-group-tools",
        }
    }

    pub(super) fn items(self) -> Vec<Item> {
        Item::ALL
            .into_iter()
            .filter(|item| Self::of(*item) == self)
            .collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Zone {
    Bar(Slot),
    Group(Group),
}

impl Zone {
    pub(super) fn count(self, panels: &Panels) -> usize {
        match self {
            Self::Bar(slot) => panels.slot(slot).len(),
            Self::Group(group) => group.items().len(),
        }
    }

    pub(super) fn standing(self, index: usize, panels: &Panels) -> Option<(Slot, usize)> {
        match self {
            Self::Bar(slot) => (index < panels.slot(slot).len()).then_some((slot, index)),
            Self::Group(group) => {
                let item = *group.items().get(index)?;
                panels.find(item).filter(|_| !item.repeats())
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Walk {
    Back,
    On,
    Up,
    Down,
    First,
    Last,
}

pub(super) fn walked(
    (zone, index): (Zone, usize),
    walk: Walk,
    columns: usize,
    panels: &Panels,
) -> Option<(Zone, usize)> {
    let last = zone.count(panels).checked_sub(1)?;
    let index = index.min(last);
    let within = match (walk, zone) {
        (Walk::Back, _) => index.checked_sub(1),
        (Walk::On, _) => (index < last).then_some(index + 1),
        (Walk::First, _) => Some(0),
        (Walk::Last, _) => Some(last),
        (Walk::Up, Zone::Group(_)) => index.checked_sub(columns),
        (Walk::Down, Zone::Group(_)) if index / columns < last / columns => {
            Some((index + columns).min(last))
        }
        (Walk::Up | Walk::Down, _) => None,
    };
    if within.is_some() {
        return within.map(|index| (zone, index));
    }
    let (zones, by) = match walk {
        Walk::Up => (siblings(zone, panels), -1),
        Walk::Down => (siblings(zone, panels), 1),
        _ => return None,
    };
    let at = zones.iter().position(|sibling| *sibling == zone)?;
    let next = *zones.get(at.checked_add_signed(by)?)?;
    let end = next.count(panels) - 1;
    let landed = match (next, walk) {
        (Zone::Group(_), Walk::Up) => {
            let row = end / columns * columns;
            (row + index % columns).min(end)
        }
        (Zone::Group(_), _) => (index % columns).min(end),
        (Zone::Bar(_), _) => index.min(end),
    };
    Some((next, landed))
}

fn siblings(zone: Zone, panels: &Panels) -> Vec<Zone> {
    let zones: Vec<Zone> = match zone {
        Zone::Bar(_) => Slot::ALL.into_iter().map(Zone::Bar).collect(),
        Zone::Group(_) => Group::ALL.into_iter().map(Zone::Group).collect(),
    };
    zones
        .into_iter()
        .filter(|zone| zone.count(panels) > 0)
        .collect()
}

pub(super) fn seen(held: &Panels, panelled: bool) -> Panels {
    let mut seen = held.clone();
    for slot in Slot::ALL {
        for index in (0..held.slot(slot).len()).rev() {
            if panels::elsewhere(held.slot(slot)[index], slot, panelled) {
                seen.remove(slot, index);
            }
        }
    }
    seen
}

pub(super) fn visible(held: &Panels, slot: Slot, panelled: bool) -> Vec<(usize, Item)> {
    let items = held.slot(slot).iter().copied().enumerate();
    items
        .filter(|(_, item)| !panels::elsewhere(*item, slot, panelled))
        .collect()
}

pub(super) fn held_at(held: &Panels, slot: Slot, seen: usize, panelled: bool) -> Option<usize> {
    visible(held, slot, panelled)
        .get(seen)
        .map(|(index, _)| *index)
}

pub(super) fn seen_at(held: &Panels, slot: Slot, index: usize, panelled: bool) -> usize {
    let items = visible(held, slot, panelled);
    items.iter().take_while(|(at, _)| *at < index).count()
}

pub(super) fn after_removal(slot: Slot, index: usize, panels: &Panels) -> Option<(Slot, usize)> {
    if let Some(last) = panels.slot(slot).len().checked_sub(1) {
        return Some((slot, index.min(last)));
    }
    let at = Slot::ALL.iter().position(|other| *other == slot)?;
    let filled = |slot: &&Slot| !panels.slot(**slot).is_empty();
    let before = Slot::ALL[..at].iter().rev().find(filled);
    let near = before.or_else(|| Slot::ALL[at + 1..].iter().find(filled))?;
    Some((*near, panels.slot(*near).len() - 1))
}

pub(super) fn next_bar(item: Item, slot: Slot, by: isize, shown: &[Slot]) -> Option<Slot> {
    let bars: Vec<Slot> = shown
        .iter()
        .copied()
        .filter(|bar| *bar == slot || item.fits(*bar))
        .collect();
    let at = bars.iter().position(|bar| *bar == slot)?;
    bars.get(at.checked_add_signed(by)?).copied()
}

#[derive(Default)]
pub(super) struct Places {
    handles: HashMap<(Zone, usize), FocusHandle>,
    cursors: HashMap<Zone, usize>,
    cards: Vec<FocusHandle>,
    seen: Rc<Cell<bool>>,
    last: Option<FocusHandle>,
}

impl Places {
    pub(super) fn card(&mut self, index: usize, cx: &App) -> FocusHandle {
        while self.cards.len() <= index {
            self.cards.push(cx.focus_handle());
        }
        self.cards[index].clone().tab_index(0).tab_stop(true)
    }

    pub(super) fn seen(&self) -> Rc<Cell<bool>> {
        self.seen.clone()
    }

    fn own(&mut self, zone: Zone, index: usize, cx: &App) -> FocusHandle {
        self.handles
            .entry((zone, index))
            .or_insert_with(|| cx.focus_handle())
            .clone()
    }

    pub(super) fn handle(
        &mut self,
        zone: Zone,
        (index, count): (usize, usize),
        cx: &App,
    ) -> FocusHandle {
        let cursor = self.cursors.get(&zone).copied().unwrap_or_default();
        let stop = cursor.min(count.saturating_sub(1)) == index;
        self.own(zone, index, cx).tab_index(0).tab_stop(stop)
    }

    pub(super) fn focused(&self, window: &Window) -> Option<(Zone, usize)> {
        self.handles
            .iter()
            .find(|(_, handle)| handle.is_focused(window))
            .map(|(place, _)| *place)
    }

    pub(super) fn follow(&mut self, window: &Window, cx: &App) {
        let now = window.focused(cx);
        if self.last != now {
            self.last = now;
            self.seen.set(false);
        }
        if let Some((zone, index)) = self.focused(window) {
            self.cursors.insert(zone, index);
        }
    }

    pub(super) fn go(&mut self, (zone, index): (Zone, usize), window: &mut Window, cx: &mut App) {
        self.cursors.insert(zone, index);
        let handle = self.own(zone, index, cx);
        window.focus(&handle, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_item_stands_in_one_group() {
        let mut found: Vec<Item> = Group::ALL.into_iter().flat_map(Group::items).collect();
        assert_eq!(found.len(), Item::ALL.len());
        found.dedup();
        assert_eq!(found.len(), Item::ALL.len());
    }

    #[test]
    fn arrows_walk_a_bar_and_skip_the_empty_ones() {
        let panels = Panels::default();
        let walk = |from, walk| walked(from, walk, 2, &panels);
        let start = Zone::Bar(Slot::TitleStart);
        let sidebar = Zone::Bar(Slot::Sidebar);
        assert_eq!(walk((start, 0), Walk::Back), None);
        assert_eq!(walk((start, 0), Walk::On), Some((start, 1)));
        assert_eq!(walk((start, 2), Walk::On), None);
        assert_eq!(walk((start, 1), Walk::Last), Some((start, 2)));
        assert_eq!(walk((start, 2), Walk::Down), Some((sidebar, 2)));
        assert_eq!(walk((sidebar, 3), Walk::Up), Some((start, 2)));
        assert_eq!(walk((start, 2), Walk::Up), None);
        assert_eq!(walk((Zone::Bar(Slot::PlayerEnd), 0), Walk::Down), None);
        assert_eq!(walk((Zone::Bar(Slot::TitleEnd), 0), Walk::On), None);
    }

    #[test]
    fn arrows_walk_the_groups_row_by_row() {
        let panels = Panels::default();
        let walk = |from, walk| walked(from, walk, 3, &panels);
        let pages = Zone::Group(Group::Pages);
        let library = Zone::Group(Group::Library);
        assert_eq!(walk((pages, 1), Walk::Down), Some((pages, 4)));
        assert_eq!(walk((pages, 5), Walk::Down), Some((pages, 6)));
        assert_eq!(walk((pages, 6), Walk::Down), Some((library, 0)));
        assert_eq!(walk((library, 1), Walk::Up), Some((pages, 6)));
        assert_eq!(walk((pages, 4), Walk::Up), Some((pages, 1)));
        assert_eq!(walk((pages, 1), Walk::Up), None);
    }

    #[test]
    fn the_cursor_stays_near_what_was_removed() {
        let mut panels = Panels::default();
        panels.remove(Slot::TitleStart, 2);
        assert_eq!(
            after_removal(Slot::TitleStart, 2, &panels),
            Some((Slot::TitleStart, 1))
        );
        panels.remove(Slot::PlayerEnd, 0);
        assert_eq!(
            after_removal(Slot::PlayerEnd, 0, &panels),
            Some((Slot::Player, 5))
        );
    }

    #[test]
    fn an_item_steps_only_through_bars_that_take_it() {
        let step = |item, slot, by| next_bar(item, slot, by, &Slot::ALL);
        assert_eq!(
            step(Item::Refresh, Slot::TitleStart, 1),
            Some(Slot::TitleCenter)
        );
        assert_eq!(step(Item::Refresh, Slot::TitleEnd, 1), None);
        assert_eq!(step(Item::Queue, Slot::Player, -1), Some(Slot::Library));
        assert_eq!(step(Item::Separator, Slot::Library, 1), None);
        let capsule = [Slot::TitleStart, Slot::TitleEnd, Slot::Player];
        assert_eq!(
            next_bar(Item::Queue, Slot::Player, -1, &capsule),
            Some(Slot::TitleEnd)
        );
    }

    #[test]
    fn home_and_search_are_not_shown_in_the_sidebar_and_stay_stored() {
        let held = Panels::default();
        let before = held.clone();
        let shown = seen(&held, true);
        assert_eq!(shown.slot(Slot::Sidebar), [Item::History, Item::Statistics]);
        assert_eq!(shown.find(Item::Home), None);
        assert_eq!(shown.find(Item::Search), None);
        assert!(held == before);
        assert_eq!(
            seen(&held, false).slot(Slot::Sidebar),
            held.slot(Slot::Sidebar)
        );
    }

    #[test]
    fn the_editor_shows_in_the_sidebar_what_the_menu_holds() {
        let mut held = Panels::default();
        assert!(held.transfer(Slot::Library, 0, Slot::Sidebar).is_some());
        let shown = seen(&held, true);
        for slot in [Slot::Sidebar, Slot::Library] {
            let menu: Vec<Item> = held
                .slot(slot)
                .iter()
                .copied()
                .filter(|item| !panels::elsewhere(*item, slot, true))
                .collect();
            assert_eq!(shown.slot(slot), menu);
        }
    }

    #[test]
    fn places_in_the_sidebar_skip_what_is_not_shown() {
        let held = Panels::default();
        assert_eq!(held_at(&held, Slot::Sidebar, 0, true), Some(2));
        assert_eq!(held_at(&held, Slot::Sidebar, 2, true), None);
        assert_eq!(seen_at(&held, Slot::Sidebar, 3, true), 1);
        assert_eq!(held_at(&held, Slot::Sidebar, 0, false), Some(0));
    }

    #[test]
    fn a_group_with_nothing_to_show_takes_a_drop() {
        let mut held = Panels::default();
        assert!(held.remove(Slot::Sidebar, 3));
        assert!(held.remove(Slot::Sidebar, 2));
        assert!(seen(&held, true).slot(Slot::Sidebar).is_empty());
        let end = held.slot(Slot::Sidebar).len();
        assert!(held.place(Item::Queue, None, Slot::Sidebar, end));
        assert_eq!(seen(&held, true).slot(Slot::Sidebar), [Item::Queue]);
        assert_eq!(held.find(Item::Home), Some((Slot::Sidebar, 0)));
    }

    #[test]
    fn a_tile_knows_where_its_item_stands() {
        let panels = Panels::default();
        let pages = Zone::Group(Group::Pages);
        assert_eq!(pages.standing(0, &panels), Some((Slot::Sidebar, 0)));
        assert_eq!(pages.standing(2, &panels), None);
        assert_eq!(pages.standing(99, &panels), None);
        let bar = Zone::Bar(Slot::Player);
        assert_eq!(bar.standing(5, &panels), Some((Slot::Player, 5)));
        assert_eq!(bar.standing(6, &panels), None);
    }
}
