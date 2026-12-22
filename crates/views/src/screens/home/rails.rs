use std::rc::Rc;

use gpui::prelude::*;
use gpui::{AnyElement, App, Entity, Pixels, SharedString, Window, div, px};
use music::{GenreSection, SectionLink};
use router::Destination;
use state::Playback;
use ui::{ActiveTheme as _, Card, Lazy, Skeleton, Text};

use crate::chrome::softened;
use crate::shared::album_grid::CardGrid;
use crate::shared::cards;
use crate::shared::shelves::CardRail;

/// How round the large covers are.
const COVER_RADIUS: Pixels = px(28.);
/// How many shelves stand in while the feed is on its way, how wide their headings are and the
/// space between their covers.
const PENDING: usize = 3;
const HEADING: Pixels = px(140.);
const GAP: Pixels = px(16.);

/// The shelves of the feed as sideways rails of large covers, each built only while it is on
/// screen. They reach past the content by the page inset on either side, where the cards fade.
pub(super) fn rails(
    sections: Rc<Vec<GenreSection>>,
    playback: &Entity<Playback>,
    width: Pixels,
    cx: &App,
) -> Vec<AnyElement> {
    let inset = cx.theme().metrics.inset;

    (0..sections.len())
        .map(|place| {
            let (sections, playback) = (sections.clone(), playback.clone());
            let rail = Lazy::new(("home-rail", place), move |_, _| {
                rail(place, sections, playback, width)
            })
            // another width makes another height, on screen or off it
            .revision(u64::from((width / px(1.)).to_bits()));
            ui::held(("home-row", place), div().mx(-inset).child(rail)).into_any_element()
        })
        .collect()
}

fn rail(
    place: usize,
    sections: Rc<Vec<GenreSection>>,
    playback: Entity<Playback>,
    width: Pixels,
) -> AnyElement {
    let Some(section) = sections.get(place) else {
        return div().into_any_element();
    };
    let title = i18n::translate(&section.title);
    let more = section.more.as_ref().map(destination);
    let count = section.items.len();

    CardRail::new("home-shelf", place, title, width)
        .featured()
        .more(more)
        .cards(count, move |index, _, cx| {
            let item = sections.get(place)?.items.get(index)?;
            Some(
                cards::item_card(("home-item", index), item, &playback, cx)
                    .art_radius(softened(COVER_RADIUS, cx)),
            )
        })
        .into_any_element()
}

/// Skeletons of the shelves, for a feed with nothing to show yet.
pub(super) fn pending(width: Pixels, window: &Window, cx: &App) -> Vec<AnyElement> {
    let theme = *cx.theme();
    // as many covers across as a featured rail shows
    let columns = (CardGrid::layout(width, window, cx).columns * 2 / 3).max(1);
    let card = (width - GAP * (columns - 1) as f32) / columns as f32;

    (0..PENDING)
        .map(|shelf| {
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    Skeleton::new()
                        .w(HEADING)
                        .h(theme.text(Text::Title))
                        .rounded(theme.radius),
                )
                .child(div().flex().gap(GAP).children((0..columns).map(|place| {
                    Card::skeleton(("home-pending", shelf * columns + place)).tile(card)
                })))
                .into_any_element()
        })
        .collect()
}

/// The page a shelf's heading opens.
fn destination(link: &SectionLink) -> Destination {
    match link {
        SectionLink::Releases => Destination::Releases,
        SectionLink::Picks => Destination::Picks,
        SectionLink::Shelf(id) => Destination::Shelf(SharedString::from(id.clone())),
    }
}
