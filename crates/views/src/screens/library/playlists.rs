use std::cmp::{Ordering, Reverse};
use ui::{ActiveTheme as _, Filter, FilterChange, FlagAxis, RangeAxis, Unit};

use gpui::prelude::*;
use gpui::{AnyElement, App, Entity, TextAlign};
use i18n::t;
use music::ItemId;
use music::{Playlist, SideListing};
use state::{
    Collection, Folder, Library, LibraryPart, LibraryState, Network, Origin, Playback, Shelf,
    ShelfPick, SidePart, Sonora,
};
use ui::rank::{ESSENTIAL, HANDY, NICE, SPARE};
use ui::{Cell, ColumnSpec, Menu, Pin, PinKind, Sort, TableSource, Width};

use crate::shared::blend::{self, Joined, Reach};
use crate::shared::cards::{folder_pin, holding};
use crate::shared::cells::{
    self, ArtworkCell, DATE, IndexCell, LinkCell, NUMBER, TRAILING, TextCell,
};
use crate::shared::format;
use crate::shared::kept::{self, PlaceMark};
use crate::shared::menus::{Item, ItemMenu};
use crate::shared::pins::Pinned as _;
use crate::shared::text::{folded, holds};

use super::albums::stops;
use super::{Section, services, sort_folded_by};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PlaylistField {
    Index,
    Cover,
    Name,
    Owner,
    TrackCount,
    Modified,
}

const COLUMN: ColumnSpec<PlaylistField> = ColumnSpec::filling(PlaylistField::Index);

const INDEX: ColumnSpec<PlaylistField> = ColumnSpec::numbering(PlaylistField::Index, NUMBER);

const COVER: ColumnSpec<PlaylistField> = ColumnSpec::artwork(PlaylistField::Cover);

const NAME: ColumnSpec<PlaylistField> = ColumnSpec {
    field: PlaylistField::Name,
    key: "name",
    header: "column-name",
    width: Width::Fill(0.55),
    rank: ESSENTIAL,
    ..COLUMN
};

const OWNER: ColumnSpec<PlaylistField> = ColumnSpec {
    field: PlaylistField::Owner,
    key: "owner",
    header: "column-owner",
    width: Width::Fill(0.45),
    rank: NICE,
    ..COLUMN
};

const TRACK_COUNT: ColumnSpec<PlaylistField> = ColumnSpec {
    field: PlaylistField::TrackCount,
    key: "tracks",
    header: "column-tracks",
    align: TextAlign::Right,
    width: Width::Fixed(TRAILING),
    rank: SPARE,
    ..COLUMN
};

const MODIFIED: ColumnSpec<PlaylistField> = ColumnSpec {
    field: PlaylistField::Modified,
    key: "modified",
    header: "column-modified",
    width: Width::Fixed(DATE),
    rank: HANDY,
    ..COLUMN
};

pub(super) const COLUMNS: &[ColumnSpec<PlaylistField>] =
    &[INDEX, COVER, NAME, OWNER, MODIFIED, TRACK_COUNT];

pub(super) struct PlaylistSource {
    library: Entity<Library>,
    playback: Entity<Playback>,
    owned: bool,
    /// The span of track counts the Tracks filter keeps, or every playlist while it is unset.
    tracks_span: Option<(f32, f32)>,
    /// Keep only playlists that were downloaded whole.
    downloaded: bool,
    /// The shelf the Local only or Streaming only filter keeps the playlists to.
    reach: Reach,
    /// The state of the row menu's Move to folder submenu.
    menu: ItemMenu,
}

impl PlaylistSource {
    pub(super) fn shelved(
        library: Entity<Library>,
        playback: Entity<Playback>,
        menu: ItemMenu,
    ) -> Self {
        Self {
            library,
            playback,
            menu,
            owned: false,
            tracks_span: None,
            downloaded: false,
            reach: Reach::default(),
        }
    }

    /// Whether the page badges its local playlists, see `Reach::marks_local`.
    pub(super) fn marks_local(&self, cx: &App) -> bool {
        self.reach.marks_local(self.playlists(cx).mixed()) && !kept::mixing(cx)
    }

    pub(super) fn at(&self, row: usize, cx: &App) -> Option<Playlist> {
        self.playlist(row, cx).cloned()
    }

    /// The folder at `row`, when the row is one.
    pub(super) fn folder_at(&self, row: usize, cx: &App) -> Option<Folder> {
        self.folder(row, cx).cloned()
    }

    /// The playlists of both shelves, the streaming ones first.
    fn playlists<'a>(&self, cx: &'a App) -> Joined<'a, Playlist> {
        blend::joined(self.library.read(cx), LibraryState::playlists)
    }

    /// The top-level folders of both shelves, the streaming ones first. They take the rows after
    /// the playlists, so a playlist keeps its row, and a selection with it, when folders arrive.
    fn tops<'a>(&self, cx: &'a App) -> Joined<'a, ItemId> {
        let library = self.library.read(cx);
        Joined::new(
            library.outline(Shelf::Streaming).top(),
            library.outline(Shelf::Local).top(),
        )
    }

    fn folder<'a>(&self, row: usize, cx: &'a App) -> Option<&'a Folder> {
        let id = self
            .tops(cx)
            .get(row.checked_sub(self.playlists(cx).len())?)?;
        self.library.read(cx).outline(Shelf::of(id)).folder(id)
    }

    fn beside<'a>(&self, cx: &'a App) -> &'a [SideListing] {
        match services::beside(self.library.read(cx), Section::Playlists, cx) {
            true => Sonora::global(cx).side_shelves.read(cx).rows(),
            false => &[],
        }
    }

    pub(super) fn listing<'a>(&self, row: usize, cx: &'a App) -> Option<&'a SideListing> {
        let ahead = self.playlists(cx).len() + self.tops(cx).len();
        self.beside(cx).get(row.checked_sub(ahead)?)
    }

    fn keeps_listing(&self, listing: &SideListing, query: &str, cx: &App) -> bool {
        let sonora = Sonora::global(cx);
        let service = || sonora.session.read(cx).service_name(&listing.at.slot);
        (!self.owned || listing.owned)
            && self.reach.keeps_shelf(Shelf::Streaming)
            && !self.downloaded
            && self.spans(listing.count)
            && (holds(&listing.name, query)
                || holds(&listing.owner, query)
                || service().is_some_and(|name| holds(name, query)))
    }

    fn spans(&self, count: u32) -> bool {
        self.tracks_span
            .is_none_or(|(low, high)| count > 0 && in_span(count as f32, low, high))
    }

    fn picks(&self, row: usize, cx: &App) -> bool {
        let pick = Sonora::global(cx)
            .side_shelves
            .read(cx)
            .pick(SidePart::Lists);
        if let Some(listing) = self.listing(row, cx) {
            return picked(pick, Err(&listing.at.slot));
        }
        let folder = self.folder(row, cx).map(|folder| &folder.id);
        let id = folder.or_else(|| Some(&self.playlist(row, cx)?.id));
        id.is_none_or(|id| picked(pick, Ok(Shelf::of(id))))
    }

    fn listing_cell(
        &self,
        cell: Cell<PlaylistField>,
        listing: &SideListing,
        cx: &App,
    ) -> AnyElement {
        let theme = *cx.theme();
        let muted = theme.muted_foreground;
        match cell.field {
            PlaylistField::Index => {
                let played = listing.clone();
                IndexCell::new(&cell)
                    .playing(self.playback.read(cx).listing_playing(&listing.at))
                    .toggles(&self.playback, move |playback, cx| {
                        playback.play_listing(&played, cx)
                    })
                    .into_any_element()
            }
            PlaylistField::Cover => {
                ArtworkCell::new(&cell, listing.cover.clone()).into_any_element()
            }
            PlaylistField::Name => TextCell::new(&cell, listing.name.clone())
                .text_color(theme.foreground)
                .mark(PlaceMark::slot(cell.row, &listing.at.slot, cx))
                .into_any_element(),
            PlaylistField::Owner => TextCell::new(&cell, listing.owner.clone())
                .text_color(muted)
                .into_any_element(),
            PlaylistField::TrackCount if listing.count > 0 => {
                TextCell::new(&cell, listing.count.to_string())
                    .text_color(muted)
                    .into_any_element()
            }
            PlaylistField::TrackCount | PlaylistField::Modified => cell.frame().into_any_element(),
        }
    }

    fn text<'a>(&self, row: usize, field: PlaylistField, cx: &'a App) -> Option<&'a str> {
        let owner = field == PlaylistField::Owner;
        if let Some(playlist) = self.playlist(row, cx) {
            return Some(match owner {
                true => &playlist.owner,
                false => &playlist.name,
            });
        }
        let listing = self.listing(row, cx)?;
        Some(match owner {
            true => &listing.owner,
            false => &listing.name,
        })
    }

    fn count(&self, row: usize, cx: &App) -> Option<u32> {
        let listed = self.playlist(row, cx).map(|playlist| playlist.track_count);
        listed.or_else(|| Some(self.listing(row, cx)?.count))
    }

    fn playlist<'a>(&self, row: usize, cx: &'a App) -> Option<&'a Playlist> {
        self.playlists(cx).get(row)
    }

    /// Whether `playlist` stays on the page under the filters and the `query`.
    fn keeps(&self, playlist: &Playlist, query: &str, cx: &App) -> bool {
        (!self.owned || playlist.owned)
            && self.reach.keeps(&playlist.id)
            && self.spans(playlist.track_count)
            && (!(self.downloaded || Network::downloads_only(Shelf::of(&playlist.id), cx))
                || downloaded(&playlist.id, cx))
            && (holds(&playlist.name, query) || holds(&playlist.owner, query))
    }

    /// A folder stays while a playlist inside it does, however deep, or while the query names
    /// the folder and either no filter is on or the filters keep something inside. A search then
    /// never hides a match behind a folder whose name it does not mention.
    fn keeps_folder(&self, folder: &Folder, query: &str, cx: &App) -> bool {
        let library = self.library.read(cx);
        let inside: Vec<&Playlist> = library
            .outline(Shelf::of(&folder.id))
            .playlists_in(&folder.id)
            .into_iter()
            .filter_map(|id| library.playlist(id))
            .collect();
        match holds(&folder.name, query) {
            true if !self.filtered(cx) => true,
            true => inside.iter().any(|playlist| self.keeps(playlist, "", cx)),
            false => inside
                .iter()
                .any(|playlist| self.keeps(playlist, query, cx)),
        }
    }

    /// Orders two playlists, by their index among both shelves' playlists, on a column that
    /// is not text.
    fn compare_playlists(&self, field: PlaylistField, a: usize, b: usize, cx: &App) -> Ordering {
        let playlists = self.playlists(cx);
        let text = |index: usize, pick: fn(&Playlist) -> &str| {
            playlists.get(index).map(pick).unwrap_or_default()
        };

        match field {
            PlaylistField::Name => folded(
                text(a, |playlist| &playlist.name),
                text(b, |playlist| &playlist.name),
            ),
            PlaylistField::Owner => folded(
                text(a, |playlist| &playlist.owner),
                text(b, |playlist| &playlist.owner),
            ),
            PlaylistField::TrackCount => playlists
                .get(a)
                .map(|playlist| playlist.track_count)
                .cmp(&playlists.get(b).map(|playlist| playlist.track_count)),
            PlaylistField::Modified => playlists
                .get(a)
                .map(|playlist| playlist.modified_at)
                .cmp(&playlists.get(b).map(|playlist| playlist.modified_at)),
            PlaylistField::Index | PlaylistField::Cover => a.cmp(&b),
        }
    }

    /// A folder's row: its picture, its name and what it holds, and nothing in the columns
    /// only a playlist can answer.
    fn folder_cell(&self, cell: Cell<PlaylistField>, folder: &Folder, cx: &App) -> AnyElement {
        let theme = *cx.theme();
        match cell.field {
            PlaylistField::Cover => {
                let cover = self.library.read(cx).folder_cover(&folder.id);
                ArtworkCell::new(&cell, cover)
                    .fallback(PinKind::Folder.icon())
                    .into_any_element()
            }
            PlaylistField::Name => TextCell::new(&cell, folder.name.clone())
                .text_color(theme.foreground)
                .into_any_element(),
            PlaylistField::Owner => TextCell::new(&cell, holding(folder))
                .text_color(theme.muted_foreground)
                .into_any_element(),
            PlaylistField::Index | PlaylistField::TrackCount | PlaylistField::Modified => {
                cell.frame().into_any_element()
            }
        }
    }

    /// Every track count the playlists have, in order and without repeats. A playlist that
    /// reports no tracks is left out, since most providers report zero when they do not know.
    fn counts(&self, cx: &App) -> Vec<f32> {
        let beside = self.beside(cx).iter().map(|listing| listing.count);
        let own = self.playlists(cx).into_iter();
        let own = own.map(|playlist| playlist.track_count);
        stops(own.chain(beside).map(|count| count as f32))
    }

    /// Whether offline mode keeps every playlist to its downloads, which holds only while there
    /// are no local ones.
    fn downloads_only(&self, cx: &App) -> bool {
        Network::downloads_only(Shelf::Streaming, cx)
            && self
                .library
                .read(cx)
                .state(Shelf::Local)
                .playlists()
                .is_empty()
    }
}

impl TableSource for PlaylistSource {
    type Field = PlaylistField;

    fn columns(&self) -> &'static [ColumnSpec<PlaylistField>] {
        COLUMNS
    }

    fn rows(&self, cx: &App) -> usize {
        self.tops(cx).len() + self.playlists(cx).len() + self.beside(cx).len()
    }

    /// A playlist inside a folder is listed on that folder's page instead.
    fn listed(&self, row: usize, cx: &App) -> bool {
        if !self.picks(row, cx) {
            return false;
        }
        self.playlist(row, cx).is_none_or(|playlist| {
            !self
                .library
                .read(cx)
                .outline(Shelf::of(&playlist.id))
                .is_filed(&playlist.id)
        })
    }

    fn leads(&self, row: usize, cx: &App) -> bool {
        self.folder(row, cx).is_some()
    }

    fn numbered(&self, row: usize, cx: &App) -> bool {
        self.folder(row, cx).is_none()
    }

    fn matches(&self, row: usize, query: &str, cx: &App) -> bool {
        if let Some(folder) = self.folder(row, cx) {
            return self.keeps_folder(folder, query, cx);
        }
        if let Some(listing) = self.listing(row, cx) {
            return self.keeps_listing(listing, query, cx);
        }
        self.playlist(row, cx)
            .is_some_and(|playlist| self.keeps(playlist, query, cx))
    }

    /// Only a name sort orders the folders among themselves, since they have no owner, count or
    /// date of their own. The table puts them ahead of the playlists through `leads`.
    fn sort(&self, field: PlaylistField, direction: Sort, rows: &mut [usize], cx: &App) {
        let listed = self.playlists(cx).len();
        let beside = listed + self.tops(cx).len();
        let range = |row: usize| match row {
            row if row < listed => 0,
            row if row >= beside => 1,
            _ => 2,
        };
        rows.sort_by_key(|&row| range(row));
        let (lists, folders) = rows.split_at_mut(rows.partition_point(|&row| range(row) < 2));
        if field == PlaylistField::Name {
            let name = |row: &usize| self.folder(*row, cx).map(|folder| folder.name.as_str());
            sort_folded_by(folders, direction, name);
        }
        match field {
            PlaylistField::Name | PlaylistField::Owner => {
                sort_folded_by(lists, direction, |row| self.text(*row, field, cx))
            }
            PlaylistField::TrackCount => match direction {
                Sort::Ascending => lists.sort_by_key(|&row| self.count(row, cx)),
                Sort::Descending => lists.sort_by_key(|&row| Reverse(self.count(row, cx))),
            },
            _ => {
                let own = lists.partition_point(|&row| row < listed);
                let playlists = &mut lists[..own];
                match direction {
                    Sort::Ascending => {
                        playlists.sort_by(|&a, &b| self.compare_playlists(field, a, b, cx))
                    }
                    Sort::Descending => {
                        playlists.sort_by(|&a, &b| self.compare_playlists(field, b, a, cx))
                    }
                }
            }
        }
    }

    fn filter_axes(&self, cx: &App) -> Vec<Filter> {
        let mut axes = Vec::new();
        let counts = self.counts(cx);
        if let (Some(first), Some(last)) = (counts.first(), counts.last()) {
            let bounds = (*first, *last);
            let value = self.tracks_span.unwrap_or(bounds);
            axes.push(Filter::Range(
                RangeAxis {
                    key: "filter-tracks",
                    label: t!("filter-tracks"),
                    bounds,
                    value,
                    unit: Unit::Plain,
                    values: Some(counts),
                }
                .clamped(),
            ));
        }
        axes.push(Filter::Flag(FlagAxis {
            key: "filter-owned",
            label: t!("filter-owned"),
            on: self.owned,
        }));
        // Offline mode already keeps the shelf to its downloads, so the filter would do nothing.
        let offered = self.downloaded || !Sonora::global(cx).downloads.read(cx).is_empty();
        if offered && !self.downloads_only(cx) {
            axes.push(Filter::Flag(FlagAxis {
                key: "filter-downloaded",
                label: t!("filter-downloaded"),
                on: self.downloaded,
            }));
        }
        axes.extend(self.reach.axes(self.playlists(cx).mixed()));
        axes
    }

    fn filter(&mut self, change: FilterChange, _cx: &App) -> bool {
        if self.reach.filter(&change) {
            return true;
        }
        match change {
            FilterChange::Range("filter-tracks", value) => {
                self.tracks_span = Some(value);
                true
            }
            FilterChange::Flag("filter-owned", value) => {
                self.owned = value;
                true
            }
            FilterChange::Flag("filter-downloaded", value) => {
                self.downloaded = value;
                true
            }
            FilterChange::Reset => {
                self.owned = false;
                self.tracks_span = None;
                self.downloaded = false;
                self.reach = Reach::default();
                true
            }
            _ => false,
        }
    }

    fn filtered(&self, _cx: &App) -> bool {
        self.owned || self.tracks_span.is_some() || self.downloaded || self.reach.active()
    }

    fn playing(&self, row: usize, cx: &App) -> bool {
        if let Some(listing) = self.listing(row, cx) {
            return self
                .playback
                .read(cx)
                .listing_playing(&listing.at)
                .is_some();
        }
        self.playlist(row, cx).is_some_and(|playlist| {
            let origin = Origin::playlist(playlist.id.clone());
            self.playback.read(cx).playing_from(&origin, cx).is_some()
        })
    }

    fn is_loading(&self, cx: &App) -> bool {
        blend::waiting(self.library.read(cx), LibraryPart::Playlists, cx)
    }

    fn pin(&self, row: usize, cx: &App) -> Option<Pin> {
        match self.folder(row, cx) {
            Some(folder) => Some(folder_pin(folder, cx)),
            None => self.playlist(row, cx)?.pin(),
        }
    }

    fn picking(&self) -> bool {
        true
    }

    fn context_menu(&self, rows: &[usize], _visible: &[PlaylistField], cx: &App) -> Option<Menu> {
        let row = *rows.first()?;
        let item = match (self.folder(row, cx), self.listing(row, cx)) {
            (Some(folder), _) => Item::Folder(folder_pin(folder, cx)),
            (None, Some(listing)) => Item::Beside(listing.clone()),
            (None, None) => Item::Playlist(self.at(row, cx)?),
        };
        Some(item.menu(&self.menu, self.playback.clone(), false, cx))
    }

    fn context_menu_will_open(&self, _rows: &[usize], cx: &App) {
        self.menu.reset(cx);
    }

    fn cell(&self, cell: Cell<PlaylistField>, cx: &mut App) -> AnyElement {
        let theme = *cx.theme();
        let muted = theme.muted_foreground;

        if let Some(folder) = self.folder(cell.row, cx) {
            return self.folder_cell(cell, folder, cx);
        }
        if let Some(listing) = self.listing(cell.row, cx) {
            return self.listing_cell(cell, listing, cx);
        }
        let Some(playlist) = self.playlist(cell.row, cx) else {
            return cell.frame().into_any_element();
        };

        if cell.field == PlaylistField::Index {
            return IndexCell::new(&cell)
                .origin(
                    Origin::playlist(playlist.id.clone()).named(playlist.name.clone()),
                    &self.playback,
                    cx,
                )
                .into_any_element();
        }

        match cell.field {
            PlaylistField::Cover => {
                ArtworkCell::new(&cell, playlist.cover.clone()).into_any_element()
            }
            PlaylistField::Name => TextCell::new(&cell, playlist.name.clone())
                .text_color(theme.foreground)
                .local(self.marks_local(cx) && Shelf::of(&playlist.id).local())
                .into_any_element(),
            PlaylistField::Owner => match playlist.owner_id.is_empty() {
                true => TextCell::new(
                    &cell,
                    match playlist.id.is_local() && kept::mixing(cx) {
                        true => t!("kept-owner"),
                        false => playlist.owner.clone().into(),
                    },
                )
                .text_color(muted)
                .into_any_element(),
                false => LinkCell::new(
                    &cell,
                    "playlist-owner",
                    playlist.owner.clone(),
                    cells::account(playlist.owner_id.clone(), Shelf::of(&playlist.id), cx),
                )
                .text_color(muted)
                .into_any_element(),
            },
            PlaylistField::TrackCount => match playlist.track_count == 0 && !playlist.owned {
                true => cell.frame().into_any_element(),
                false => TextCell::new(&cell, format!("{}", playlist.track_count))
                    .text_color(muted)
                    .into_any_element(),
            },
            PlaylistField::Modified => TextCell::new(&cell, format::stamp(playlist.modified_at))
                .text_color(muted)
                .into_any_element(),
            PlaylistField::Index => cell.frame().into_any_element(),
        }
    }
}

fn picked(pick: ShelfPick, place: Result<Shelf, &str>) -> bool {
    match (pick, place) {
        (ShelfPick::All, _) => true,
        (ShelfPick::Main, Ok(shelf)) => !shelf.local(),
        (ShelfPick::Local, Ok(shelf)) => shelf.local(),
        (ShelfPick::Side(slot), Err(own)) => slot == own,
        _ => false,
    }
}

fn in_span(count: f32, low: f32, high: f32) -> bool {
    count >= low - 0.5 && count <= high + 0.5
}

/// Whether a playlist was downloaded whole, or is on its way.
fn downloaded(id: &ItemId, cx: &App) -> bool {
    Sonora::global(cx)
        .downloads
        .read(cx)
        .set(Collection::Playlist, id)
        .is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_service_chip_lists_only_what_is_of_that_service() {
        let places = [
            Ok(Shelf::Streaming),
            Ok(Shelf::Local),
            Err("soundcloud"),
            Err("youtube"),
        ];
        for (pick, shown) in [
            (ShelfPick::All, [true; 4]),
            (ShelfPick::Main, [true, false, false, false]),
            (ShelfPick::Local, [false, true, false, false]),
            (ShelfPick::Side("youtube"), [false, false, false, true]),
        ] {
            assert_eq!(places.map(|place| picked(pick, place)), shown, "{pick:?}");
        }
    }
}
