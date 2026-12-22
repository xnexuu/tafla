//! What floats over the top of a page in the capsule style: the capsule that navigates, with a
//! round button for search beside it, and under it the row that holds the library's tabs and the
//! tools of the page on show. The title bar lays them out between its own corner buttons.

use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{AnyView, App, MouseButton, Pixels, Window, div, px};
use i18n::t;
use input::OpenSearch;
use router::{Destination, LibraryTab, navigate};
use state::Item;
use ui::{ActiveTheme as _, Button, Glass as _, Room, TabBar};

use crate::chrome::{Chrome, panels, softened};

/// How far the capsule keeps from the window's top edge.
pub(super) const TOP: Pixels = px(20.);
/// The room inside the capsule around its segments.
const PAD: Pixels = px(5.);
/// The space between the capsule and the search button beside it.
const GAP: Pixels = px(10.);
/// The padding at either end of a segment that shows its name, and the space after its icon.
const SEGMENT_PAD: Pixels = px(20.);
const SEGMENT_GAP: Pixels = px(9.);
/// The space between the capsule and the row under it, and the room inside that row's own glass
/// around its controls.
const SHELF_GAP: Pixels = px(12.);
const SHELF_PAD: Pixels = px(4.);
/// The pages the library's tabs open, in order. One with nothing to show leaves the row.
const TABS: [Item; 7] = [
    Item::Playlists,
    Item::Albums,
    Item::Artists,
    Item::Songs,
    Item::Radio,
    Item::History,
    Item::Statistics,
];

/// The parts of the app the capsule leads to. The fullscreen player is a shell of its own, so its
/// segment is never the one lit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Home,
    Playing,
    Library,
    Search,
}

impl Part {
    /// The segments of the capsule. Search has a button of its own beside them.
    const SEGMENTS: [Self; 3] = [Self::Home, Self::Playing, Self::Library];

    /// The part `page` belongs to, if any.
    fn of(page: &Destination) -> Option<Self> {
        match page {
            Destination::Home => Some(Self::Home),
            Destination::Library(_)
            | Destination::Album(_)
            | Destination::Playlist(_)
            | Destination::Folder(_)
            | Destination::Artist(_)
            | Destination::Radio
            | Destination::History
            | Destination::Statistics => Some(Self::Library),
            Destination::Search
            | Destination::Genre(_)
            | Destination::Picks
            | Destination::Shelf(_) => Some(Self::Search),
            Destination::Fullscreen => Some(Self::Playing),
            Destination::Releases
            | Destination::Song(_)
            | Destination::User(_)
            | Destination::Settings(_)
            | Destination::Equalizer
            | Destination::Customize => None,
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::Home => "capsule-home",
            Self::Playing => "capsule-now-playing",
            Self::Library => "capsule-library",
            Self::Search => "capsule-search",
        }
    }

    /// The Fluent key naming the part, which is its element id but for search, named as it is
    /// everywhere else.
    fn key(self) -> &'static str {
        match self {
            Self::Search => "nav-search",
            part => part.id(),
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Self::Home => "icons/house.svg",
            Self::Playing => "icons/radio.svg",
            Self::Library => "icons/music.svg",
            Self::Search => "icons/search.svg",
        }
    }
}

/// The capsule and the search button beside it. `library` is the tab its library segment opens,
/// the one last on show.
#[derive(IntoElement)]
pub(super) struct Capsule {
    library: LibraryTab,
}

impl Capsule {
    pub(super) fn new(library: LibraryTab) -> Self {
        Self { library }
    }
}

impl RenderOnce for Capsule {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let side = theme.metrics.title_control;
        let outer = side + PAD * 2.;
        let shown = Part::of(&router::trail(cx).read(cx).page());
        // A narrow window has no room for the names between the corner buttons.
        let room = Chrome::window_room(window);
        let named = room.fits(Room::Vast);
        let library = self.library;
        let segment = |part: Part, radius: Pixels| {
            let on = shown == Some(part);
            Button::new(part.id())
                .ghost()
                .icon(part.icon())
                .tint(match on {
                    true => theme.highlight(),
                    false => theme.foreground,
                })
                .lit(on, theme.sidebar_accent)
                .rounded(softened(radius, cx))
                .when(on, |button| button.aria_selected(true))
                .on_click(move |_, window, cx| match part {
                    Part::Home => navigate(Destination::Home, cx),
                    Part::Playing => navigate(Destination::Fullscreen, cx),
                    Part::Library => navigate(Destination::Library(library), cx),
                    Part::Search => window.dispatch_action(Box::new(OpenSearch), cx),
                })
        };
        // The narrowest has none for the player either, which the player bar opens as well.
        let segments = Part::SEGMENTS
            .into_iter()
            .filter(|part| *part != Part::Playing || room.fits(Room::Roomy));
        let segments = segments.map(|part| {
            let button = segment(part, side / 2.).h(side);
            match named {
                true => button
                    .label(i18n::lookup(part.key(), None))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .gap(SEGMENT_GAP)
                    .px(SEGMENT_PAD),
                false => button.tooltip(part.key()).w(side).px_0(),
            }
        });

        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(GAP)
            // A press on the capsule never moves the window, as one beside it does.
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .id("capsule")
                    .role(Role::Navigation)
                    .aria_label(t!("capsule-title"))
                    .flex()
                    .items_center()
                    .h(outer)
                    .rounded(softened(outer / 2., cx))
                    .float_surface(cx)
                    // the hairline is drawn inside the capsule's own height
                    .p(PAD - px(1.))
                    .children(segments),
            )
            .child(
                segment(Part::Search, outer / 2.)
                    .tooltip(Part::Search.key())
                    .size(outer)
                    .px_0()
                    .float_surface(cx),
            )
    }
}

/// The library's tabs as one segmented control, or `None` on a page that is none of them.
pub(super) fn library_tabs(window: &Window, cx: &App) -> Option<TabBar> {
    let chosen = tab_shown(cx)?;
    let tabs = TABS
        .into_iter()
        .filter(|item| panels::present(*item, window, cx));
    let tabs: Vec<_> = tabs
        .map(|item| (item, i18n::lookup(panels::label(item), None)))
        .collect();
    let place = tabs.iter().position(|(item, _)| *item == chosen);
    let side = window.viewport_size().width / 2.;
    Some(
        TabBar::segmented("library-tabs", tabs, chosen, |item, _, cx| {
            if let Some(page) = panels::route(*item) {
                navigate(page, cx);
            }
        })
        .name(t!("capsule-library"))
        .reveal(place)
        .items_center()
        .h(shelf(cx))
        .max_w(side)
        .rounded(softened(shelf(cx) / 2., cx))
        .float_surface(cx),
    )
}

/// The tab of the page on show, which stays lit while settings stand over it.
fn tab_shown(cx: &App) -> Option<Item> {
    let page = router::trail(cx).read(cx).page();
    TABS.into_iter()
        .find(|item| panels::route(*item).as_ref() == Some(&page))
}

/// Stands the tools of the page on show on a pane of glass of their own.
pub(super) fn tools(content: AnyView, cx: &App) -> impl IntoElement {
    let height = shelf(cx);
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(height)
        .px(SHELF_PAD)
        .rounded(softened(height / 2., cx))
        .float_surface(cx)
        .occlude()
        .child(content)
}

/// How tall the glass of the row under the capsule stands.
fn shelf(cx: &App) -> Pixels {
    cx.theme().metrics.control + SHELF_PAD * 2.
}

/// Whether the row under the capsule holds anything: the library's tabs, or the page's `tools`.
pub(super) fn shelved(tools: bool, cx: &App) -> bool {
    tools || tab_shown(cx).is_some()
}

/// How tall the band stands that holds the capsule, the corner buttons and the grip that moves
/// the window.
pub(super) fn band(cx: &App) -> Pixels {
    TOP + cx.theme().metrics.title_control + PAD * 2.
}

/// How far down the page everything floating over its top reaches, `shelved` with the row under
/// the capsule.
pub(super) fn reach(shelved: bool, cx: &App) -> Pixels {
    match shelved {
        true => band(cx) + SHELF_GAP + shelf(cx),
        false => band(cx),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_of_the_library_keeps_its_segment_lit() {
        for tab in [
            LibraryTab::Songs,
            LibraryTab::Albums,
            LibraryTab::Artists,
            LibraryTab::Playlists,
        ] {
            assert_eq!(Part::of(&Destination::Library(tab)), Some(Part::Library));
        }
        assert_eq!(
            Part::of(&Destination::Playlist("p".into())),
            Some(Part::Library)
        );
        assert_eq!(Part::of(&Destination::Customize), None);
    }
}
