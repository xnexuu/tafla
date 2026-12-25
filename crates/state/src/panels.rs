//! What the title bar, the sidebar and the player bar hold, slot by slot.
//!
//! Each bar has one or more [`Slot`]s, and every slot holds an ordered list of [`Item`]s. An item
//! stands in at most one slot, except the separator, which can repeat. An item in no slot waits
//! on the customize page. [`Panels`] is the whole arrangement, which `settings.toml` keeps by id.

use std::collections::BTreeMap;

/// A place in a bar that holds items. The slots of one bar sit at fixed spots, so the title bar
/// keeps one run of items after the sidebar toggle, one in the center and one by the account.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slot {
    /// The title bar's run after the sidebar toggle.
    TitleStart,
    /// The title bar's centered run of items.
    TitleCenter,
    /// The title bar's run before the current page's controls.
    TitleEnd,
    /// The sidebar's rows above the library heading.
    Sidebar,
    /// The sidebar's rows under the library heading.
    Library,
    /// The player bar's buttons before the volume.
    Player,
    /// The player bar's buttons after the volume, at its end, which draw in full ink.
    PlayerEnd,
}

/// How an item draws: its icon alone, or its icon with its name beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Variant {
    Compact,
    Full,
}

/// Something the listener can put in a slot, move between slots or take out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Item {
    Home,
    Search,
    /// The page of what the provider's editors picked as new.
    Picks,
    Releases,
    History,
    Statistics,
    Settings,
    Songs,
    Albums,
    Artists,
    Playlists,
    Radio,
    Transitions,
    Equalizer,
    Back,
    Forward,
    Refresh,
    /// The button that opens the fullscreen player.
    Fullscreen,
    /// The button that opens the always-on-top mini player.
    MiniPlayer,
    Lyrics,
    Queue,
    /// The right panel's list of who listens along in a Sonora Session.
    Members,
    /// The right panel's comments on the song playing.
    Comments,
    Sessions,
    /// The quick search over pages, songs and actions.
    QuickSearch,
    Playing,
    Friends,
    Like,
    Effects,
    Sleep,
    DarkTheme,
    Phone,
    /// A thin rule between two items.
    Separator,
}

/// The whole arrangement: the items of every slot, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Panels {
    slots: [Vec<Item>; Slot::ALL.len()],
}

pub(crate) type StoredPanels = BTreeMap<String, Vec<String>>;

const NEWCOMERS: [Item; 2] = [Item::Statistics, Item::Transitions];
const OFFERED: &str = "offered";

impl Slot {
    pub const ALL: [Self; 7] = [
        Self::TitleStart,
        Self::TitleCenter,
        Self::TitleEnd,
        Self::Sidebar,
        Self::Library,
        Self::Player,
        Self::PlayerEnd,
    ];

    /// The id the slot is stored under, which element ids reuse.
    pub fn id(self) -> &'static str {
        match self {
            Self::TitleStart => "title-start",
            Self::TitleCenter => "title-center",
            Self::TitleEnd => "title-end",
            Self::Sidebar => "sidebar",
            Self::Library => "library",
            Self::Player => "player",
            Self::PlayerEnd => "player-end",
        }
    }

    /// The Fluent key naming the slot for screen readers.
    pub fn key(self) -> &'static str {
        match self {
            Self::TitleStart => "panels-slot-title-start",
            Self::TitleCenter => "panels-slot-title-center",
            Self::TitleEnd => "panels-slot-title-end",
            Self::Sidebar => "panels-slot-sidebar",
            Self::Library => "panels-slot-library",
            Self::Player => "panels-slot-player",
            Self::PlayerEnd => "panels-slot-player-end",
        }
    }

    /// Whether the slot is one of the player bar's.
    pub fn in_player_bar(self) -> bool {
        matches!(self, Self::Player | Self::PlayerEnd)
    }

    /// Whether the slot draws every item in full ink, as bright as the fullscreen button beside
    /// it, rather than muting what has nothing on show.
    pub fn bright(self) -> bool {
        self == Self::PlayerEnd
    }

    /// Whether the slot mutes every item that has nothing on show, those that open nothing to be
    /// on show included, so the bright slot beside it stands out.
    pub fn muted(self) -> bool {
        self == Self::Player
    }

    /// Whether the slot stacks its items in a column rather than a row.
    pub fn stacks(self) -> bool {
        matches!(self, Self::Sidebar | Self::Library)
    }

    /// How the slot draws its items when its bar has the room. The sidebar's rail draws its
    /// slots compact anyway.
    pub fn variant(self) -> Variant {
        match self.stacks() {
            true => Variant::Full,
            false => Variant::Compact,
        }
    }
}

impl Item {
    pub const ALL: [Self; 33] = [
        Self::Home,
        Self::Search,
        Self::Picks,
        Self::Releases,
        Self::History,
        Self::Statistics,
        Self::Settings,
        Self::Songs,
        Self::Albums,
        Self::Artists,
        Self::Playlists,
        Self::Radio,
        Self::Transitions,
        Self::Equalizer,
        Self::Back,
        Self::Forward,
        Self::Refresh,
        Self::Fullscreen,
        Self::MiniPlayer,
        Self::Lyrics,
        Self::Queue,
        Self::Members,
        Self::Comments,
        Self::Sessions,
        Self::QuickSearch,
        Self::Playing,
        Self::Friends,
        Self::Like,
        Self::Effects,
        Self::Sleep,
        Self::DarkTheme,
        Self::Phone,
        Self::Separator,
    ];

    /// The id the item is stored under. A sidebar row shares its id with `router::NavEntry`, so
    /// the entries an older Sonora hid carry over. Sonora 0.55 put the mini player button in
    /// every player bar, so its id changed to drop the old `mini-player` from every stored
    /// arrangement once and leave the button on the customize page.
    pub fn id(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Search => "search",
            Self::Picks => "new",
            Self::Releases => "releases",
            Self::History => "history",
            Self::Statistics => "statistics",
            Self::Settings => "settings",
            Self::Songs => "songs",
            Self::Albums => "albums",
            Self::Artists => "artists",
            Self::Playlists => "playlists",
            Self::Radio => "radio",
            Self::Transitions => "transitions",
            Self::Equalizer => "equalizer",
            Self::Back => "back",
            Self::Forward => "forward",
            Self::Refresh => "refresh",
            Self::Fullscreen => "fullscreen",
            Self::MiniPlayer => "mini-player-button",
            Self::Lyrics => "lyrics",
            Self::Queue => "queue",
            Self::Members => "members",
            Self::Comments => "comments",
            Self::Sessions => "sessions",
            Self::QuickSearch => "quick-search",
            Self::Playing => "now-playing",
            Self::Friends => "friends",
            Self::Like => "like",
            Self::Effects => "effects",
            Self::Sleep => "sleep-timer",
            Self::DarkTheme => "dark-theme",
            Self::Phone => "phone-remote",
            Self::Separator => "separator",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|item| item.id() == id)
    }

    /// Whether `slot` can hold the item. Refresh turns with the title bar's own state and the
    /// Sessions picker opens above the player bar, so each keeps to its bar, and the player bar's
    /// rows of equal buttons have no room for a rule.
    pub fn fits(self, slot: Slot) -> bool {
        match self {
            Self::Refresh => matches!(slot, Slot::TitleStart | Slot::TitleCenter | Slot::TitleEnd),
            Self::Sessions => slot.in_player_bar(),
            Self::Separator => !slot.in_player_bar(),
            _ => true,
        }
    }

    /// Whether a slot can hold more than one of the item.
    pub fn repeats(self) -> bool {
        self == Self::Separator
    }

    pub fn usual(self) -> Slot {
        match Panels::default().find(self) {
            Some((slot, _)) => slot,
            None => match self {
                Self::Picks | Self::Releases | Self::Settings | Self::Separator => Slot::Sidebar,
                Self::Members
                | Self::Playing
                | Self::Friends
                | Self::Like
                | Self::Effects
                | Self::Sleep => Slot::Player,
                _ => Slot::TitleEnd,
            },
        }
    }
}

impl Default for Panels {
    fn default() -> Self {
        use Item::*;
        Self {
            slots: [
                vec![Back, Forward, Refresh],
                Vec::new(),
                Vec::new(),
                vec![Home, Search, History, Statistics],
                vec![Songs, Albums, Artists, Playlists, Radio],
                vec![Sessions, Comments, Lyrics, Queue, Transitions, Equalizer],
                vec![Fullscreen],
            ],
        }
    }
}

impl Panels {
    pub(crate) fn of(slots: [Vec<Item>; Slot::ALL.len()]) -> Self {
        Self { slots }
    }

    /// The arrangement an older Sonora implies: the default slots without the sidebar rows the
    /// listener hid, with Settings when they added it, and without Sessions when they turned
    /// its button off.
    pub(crate) fn seeded(hidden: &[String], added: &[String], sessions: bool) -> Self {
        let mut panels = Self::default();
        for slot in [Slot::Sidebar, Slot::Library] {
            panels
                .slot_mut(slot)
                .retain(|item| !hidden.iter().any(|id| id == item.id()));
        }
        if added.iter().any(|id| id == Item::Settings.id()) {
            panels.show(Item::Settings);
        }
        if !sessions {
            panels.hide(Item::Sessions);
        }
        panels
    }

    /// Reads a stored arrangement leniently. An unknown id, an item in a slot that cannot hold it
    /// and a second copy of an item that cannot repeat are all dropped. An arrangement stored
    /// before the player bar had an end slot kept a fullscreen button there that no slot named,
    /// so the button moves into that slot. One stored before a newcomer existed gains it.
    pub(crate) fn read(stored: &StoredPanels) -> Self {
        let mut panels = Self {
            slots: Default::default(),
        };
        for slot in Slot::ALL {
            let Some(ids) = stored.get(slot.id()) else {
                continue;
            };
            for item in ids.iter().filter_map(|id| Item::from_id(id)) {
                if item.fits(slot) && (item.repeats() || panels.find(item).is_none()) {
                    panels.slot_mut(slot).push(item);
                }
            }
        }
        if !stored.contains_key(Slot::PlayerEnd.id()) {
            panels.hide(Item::Fullscreen);
            panels.slot_mut(Slot::PlayerEnd).push(Item::Fullscreen);
        }
        let offered = stored.get(OFFERED);
        for item in NEWCOMERS {
            if !offered.is_some_and(|ids| ids.iter().any(|id| id == item.id())) {
                panels.welcome(item);
            }
        }
        panels
    }

    pub(crate) fn stored(&self) -> StoredPanels {
        Slot::ALL
            .into_iter()
            .map(|slot| {
                let ids = self.slot(slot).iter().map(|item| item.id().to_owned());
                (slot.id().to_owned(), ids.collect())
            })
            .chain([(
                OFFERED.to_owned(),
                NEWCOMERS.map(|item| item.id().to_owned()).to_vec(),
            )])
            .collect()
    }

    pub fn slot(&self, slot: Slot) -> &[Item] {
        &self.slots[slot as usize]
    }

    fn slot_mut(&mut self, slot: Slot) -> &mut Vec<Item> {
        &mut self.slots[slot as usize]
    }

    /// The slot and place of an item that cannot repeat, `None` while it waits on the
    /// customize page.
    pub fn find(&self, item: Item) -> Option<(Slot, usize)> {
        Slot::ALL.into_iter().find_map(|slot| {
            let index = self.slot(slot).iter().position(|held| *held == item)?;
            Some((slot, index))
        })
    }

    pub fn holds(&self, item: Item) -> bool {
        self.find(item).is_some()
    }

    /// Puts `item` into `slot` before the item at `gap`, the slot's length being its end. `from`
    /// is where a dragged item came from, which it leaves. An item that cannot repeat leaves
    /// whichever slot held it. Answers whether anything changed.
    pub fn place(
        &mut self,
        item: Item,
        from: Option<(Slot, usize)>,
        slot: Slot,
        gap: usize,
    ) -> bool {
        if !item.fits(slot) {
            return false;
        }
        let mut gap = gap.min(self.slot(slot).len());
        let from = from
            .filter(|(slot, index)| self.slot(*slot).get(*index) == Some(&item))
            .or_else(|| (!item.repeats()).then(|| self.find(item)).flatten());
        if let Some((left, index)) = from {
            if left == slot && (gap == index || gap == index + 1) {
                return false;
            }
            self.slot_mut(left).remove(index);
            if left == slot && gap > index {
                gap -= 1;
            }
        }
        self.slot_mut(slot).insert(gap, item);
        true
    }

    /// Takes the item at `index` out of `slot`. Answers whether there was one.
    pub fn remove(&mut self, slot: Slot, index: usize) -> bool {
        if index >= self.slot(slot).len() {
            return false;
        }
        self.slot_mut(slot).remove(index);
        true
    }

    /// Puts an item that is in no slot back where it usually stands: its default slot, after the
    /// items that come before it there. Answers the slot, or `None` when it was placed already.
    pub fn show(&mut self, item: Item) -> Option<Slot> {
        let slot = item.usual();
        self.show_in(item, slot).then_some(slot)
    }

    fn welcome(&mut self, item: Item) {
        let beside = match item {
            Item::Transitions if !self.holds(item) => self.find(Item::Equalizer),
            _ => None,
        };
        match beside {
            Some((slot, index)) => self.slot_mut(slot).insert(index, item),
            None => _ = self.show(item),
        }
    }

    pub fn show_in(&mut self, item: Item, slot: Slot) -> bool {
        if !item.fits(slot) || (!item.repeats() && self.holds(item)) {
            return false;
        }
        let at = match item.repeats() {
            true => self.slot(slot).len(),
            false => self.usual_place(item, slot),
        };
        self.slot_mut(slot).insert(at, item);
        true
    }

    pub fn shift(&mut self, slot: Slot, index: usize, by: isize) -> Option<usize> {
        let to = index.checked_add_signed(by)?;
        let items = self.slot_mut(slot);
        if index >= items.len() || to >= items.len() {
            return None;
        }
        let item = items.remove(index);
        items.insert(to, item);
        Some(to)
    }

    pub fn transfer(&mut self, slot: Slot, index: usize, to: Slot) -> Option<usize> {
        let item = *self.slot(slot).get(index)?;
        if slot == to || !item.fits(to) {
            return None;
        }
        self.slot_mut(slot).remove(index);
        self.slot_mut(to).push(item);
        Some(self.slot(to).len() - 1)
    }

    /// Takes every copy of `item` out of the slots.
    pub fn hide(&mut self, item: Item) {
        for slot in Slot::ALL {
            self.slot_mut(slot).retain(|held| *held != item);
        }
    }

    /// Where `item` goes in `slot`: after the last of the items that come before it in the
    /// default arrangement of the slot, or for an item the slot leaves out by default, in the
    /// order the customize page gives them.
    fn usual_place(&self, item: Item, slot: Slot) -> usize {
        let standard = Self::default();
        let order = match standard.slot(slot).contains(&item) {
            true => standard.slot(slot),
            false => &Item::ALL,
        };
        let rank = |item: Item| order.iter().position(|known| *known == item);
        let Some(own) = rank(item) else {
            return self.slot(slot).len();
        };
        self.slot(slot)
            .iter()
            .rposition(|held| rank(*held).is_some_and(|known| known < own))
            .map_or(0, |index| index + 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stored(slots: &[(Slot, &[Item])]) -> StoredPanels {
        slots
            .iter()
            .map(|(slot, items)| {
                let ids = items.iter().map(|item| item.id().to_owned()).collect();
                (slot.id().to_owned(), ids)
            })
            .collect()
    }

    #[test]
    fn older_arrangement_keeps_the_bar_fullscreen_button() {
        let older = stored(&[
            (Slot::TitleEnd, &[Item::Fullscreen]),
            (Slot::Player, &[Item::Lyrics]),
        ]);
        let panels = Panels::read(&older);
        assert_eq!(panels.slot(Slot::PlayerEnd), [Item::Fullscreen]);
        assert!(panels.slot(Slot::TitleEnd).is_empty());
    }

    #[test]
    fn mini_player_button_stored_by_0_55_is_dropped() {
        let released = BTreeMap::from([(
            Slot::PlayerEnd.id().to_owned(),
            vec!["mini-player".to_owned(), Item::Fullscreen.id().to_owned()],
        )]);
        let panels = Panels::read(&released);
        assert!(!panels.holds(Item::MiniPlayer));
        assert_eq!(panels.slot(Slot::PlayerEnd), [Item::Fullscreen]);
    }

    #[test]
    fn an_item_added_back_stands_where_the_default_arrangement_has_it() {
        let mut panels = Panels::default();
        for item in [Item::Equalizer, Item::Lyrics, Item::Sessions] {
            panels.hide(item);
            assert_eq!(panels.show(item), Some(Slot::Player));
            assert_eq!(panels, Panels::default());
        }
    }

    #[test]
    fn a_stored_arrangement_does_not_gain_the_equalizer() {
        let kept = stored(&[(Slot::Player, &[Item::Lyrics, Item::Queue])]);
        assert!(!Panels::read(&kept).holds(Item::Equalizer));
    }

    #[test]
    fn a_stored_arrangement_gains_the_statistics_once() {
        let older = stored(&[(Slot::Sidebar, &[Item::History, Item::Settings])]);
        let mut panels = Panels::read(&older);
        assert_eq!(
            panels.slot(Slot::Sidebar),
            [Item::History, Item::Statistics, Item::Settings]
        );

        panels.hide(Item::Statistics);
        assert!(!Panels::read(&panels.stored()).holds(Item::Statistics));
    }

    #[test]
    fn a_new_arrangement_has_the_transitions_before_the_equalizer() {
        assert_eq!(
            Panels::default().slot(Slot::Player)[4..],
            [Item::Transitions, Item::Equalizer]
        );
    }

    #[test]
    fn a_stored_arrangement_gains_the_transitions_beside_its_equalizer_once() {
        let older = BTreeMap::from([
            (
                Slot::TitleEnd.id().to_owned(),
                vec!["refresh".to_owned(), "equalizer".to_owned()],
            ),
            (Slot::Player.id().to_owned(), vec!["queue".to_owned()]),
            (
                Slot::PlayerEnd.id().to_owned(),
                vec!["fullscreen".to_owned()],
            ),
            (OFFERED.to_owned(), vec!["statistics".to_owned()]),
        ]);
        let mut panels = Panels::read(&older);
        assert_eq!(
            panels.slot(Slot::TitleEnd),
            [Item::Refresh, Item::Transitions, Item::Equalizer]
        );
        assert_eq!(panels.slot(Slot::Player), [Item::Queue]);
        assert!(!panels.holds(Item::Statistics));
        assert_eq!(Panels::read(&panels.stored()), panels);

        panels.hide(Item::Transitions);
        assert!(!Panels::read(&panels.stored()).holds(Item::Transitions));
    }

    #[test]
    fn a_stored_arrangement_without_the_equalizer_gains_the_transitions_in_the_player_bar() {
        let older = stored(&[
            (Slot::Player, &[Item::Lyrics, Item::Queue]),
            (Slot::PlayerEnd, &[Item::Fullscreen]),
        ]);
        let panels = Panels::read(&older);
        assert_eq!(
            panels.slot(Slot::Player),
            [Item::Lyrics, Item::Queue, Item::Transitions]
        );
    }

    #[test]
    fn stored_ids_never_change() {
        let ids: Vec<&str> = Item::ALL.into_iter().map(Item::id).collect();
        assert_eq!(
            ids.join(" "),
            "home search new releases history statistics settings songs albums artists playlists \
             radio transitions equalizer back forward refresh fullscreen mini-player-button lyrics queue \
             members comments sessions quick-search now-playing friends like effects sleep-timer \
             dark-theme phone-remote separator"
        );
        for item in Item::ALL {
            assert_eq!(Item::from_id(item.id()), Some(item));
            assert!(item.fits(item.usual()), "{item:?}");
        }
    }

    #[test]
    fn newer_items_wait_until_they_are_added() {
        let kept = stored(&[
            (Slot::Player, &[Item::Lyrics, Item::Queue]),
            (Slot::PlayerEnd, &[Item::Fullscreen]),
            (Slot::Sidebar, &[Item::Home, Item::Statistics]),
        ]);
        for panels in [Panels::default(), Panels::read(&kept)] {
            for item in [
                Item::Playing,
                Item::Friends,
                Item::Like,
                Item::Effects,
                Item::Sleep,
                Item::DarkTheme,
                Item::Phone,
            ] {
                assert!(!panels.holds(item), "{item:?}");
            }
        }
    }

    #[test]
    fn unknown_items_are_skipped_and_the_rest_keeps_its_order() {
        let mut newer = stored(&[(Slot::Player, &[Item::Lyrics, Item::Queue])]);
        newer
            .get_mut(Slot::Player.id())
            .unwrap()
            .insert(1, "teleport".to_owned());
        newer.insert("ceiling".to_owned(), vec!["lamp".to_owned()]);
        assert_eq!(
            Panels::read(&newer).slot(Slot::Player),
            [Item::Lyrics, Item::Queue, Item::Transitions]
        );
    }

    #[test]
    fn items_move_within_a_slot_and_between_slots_without_a_drag() {
        let mut panels = Panels::default();
        assert_eq!(panels.shift(Slot::TitleStart, 0, -1), None);
        assert_eq!(panels.shift(Slot::TitleStart, 2, 1), None);
        assert_eq!(panels.shift(Slot::TitleStart, 9, -1), None);
        assert_eq!(panels.shift(Slot::TitleStart, 0, 1), Some(1));
        assert_eq!(
            panels.slot(Slot::TitleStart),
            [Item::Forward, Item::Back, Item::Refresh]
        );

        assert_eq!(panels.transfer(Slot::TitleStart, 2, Slot::Player), None);
        assert_eq!(
            panels.transfer(Slot::TitleStart, 2, Slot::TitleEnd),
            Some(0)
        );
        assert_eq!(panels.transfer(Slot::Player, 3, Slot::PlayerEnd), Some(1));
        assert_eq!(
            panels.slot(Slot::PlayerEnd),
            [Item::Fullscreen, Item::Queue]
        );
        assert_eq!(panels.transfer(Slot::Player, 0, Slot::Player), None);
        assert!(panels.remove(Slot::PlayerEnd, 1));
        assert!(!panels.holds(Item::Queue));
        assert!(panels.show_in(Item::Queue, Slot::TitleEnd));
        assert!(!panels.show_in(Item::Queue, Slot::Player));
        assert!(!panels.show_in(Item::Separator, Slot::Player));
        assert!(panels.show_in(Item::Separator, Slot::TitleEnd));
        assert_eq!(
            panels.slot(Slot::TitleEnd),
            [Item::Refresh, Item::Queue, Item::Separator]
        );
    }

    #[test]
    fn emptied_end_slot_stays_empty() {
        let emptied = stored(&[(Slot::Player, &[Item::Lyrics]), (Slot::PlayerEnd, &[])]);
        let panels = Panels::read(&emptied);
        assert!(panels.slot(Slot::PlayerEnd).is_empty());
        assert!(!panels.holds(Item::Fullscreen));
    }
}
