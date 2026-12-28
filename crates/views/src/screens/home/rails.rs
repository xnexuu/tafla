use std::rc::Rc;

use gpui::prelude::*;
use gpui::{AnyElement, App, Entity, Pixels, SharedString, Window, div, px};
use music::{GenreSection, SectionLink};
use router::Destination;
use state::{Playback, is_played};
use ui::{ActiveTheme as _, Card, Lazy, Skeleton, Text};

use super::HomeView;
use crate::chrome::softened;
use crate::shared::album_grid::CardGrid;
use crate::shared::cards;
use crate::shared::part::Part;
use crate::shared::shelves::CardRail;

const COVER_RADIUS: Pixels = px(28.);
const PENDING: usize = 3;
const HEADING: Pixels = px(140.);
const GAP: Pixels = px(16.);

pub(super) fn rails(parts: &[Entity<Part<HomeView>>], width: Pixels, cx: &App) -> Vec<AnyElement> {
    let inset = cx.theme().metrics.inset;

    parts
        .iter()
        .enumerate()
        .map(|(place, part)| {
            let part = part.clone();
            let rail = Lazy::new(("home-rail", place), move |_, cx| Part::scrolled(&part, cx))
                .revision(u64::from((width / px(1.)).to_bits()));
            ui::held(("home-row", place), div().mx(-inset).child(rail)).into_any_element()
        })
        .collect()
}

pub(super) fn rail(
    place: usize,
    sections: Rc<Vec<GenreSection>>,
    playback: Entity<Playback>,
    width: Pixels,
) -> AnyElement {
    let Some(section) = sections.get(place) else {
        return div().into_any_element();
    };
    let title = i18n::translate(&section.title);
    let more = destination(section);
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

pub(super) fn pending(width: Pixels, window: &Window, cx: &App) -> Vec<AnyElement> {
    let theme = *cx.theme();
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

/// The page a shelf's heading opens. The shelf of what was played lately opens the history, whether
/// Tafla made it or the provider did.
fn destination(section: &GenreSection) -> Option<Destination> {
    if is_played(section) {
        return Some(Destination::History);
    }
    section.more.as_ref().map(|link| match link {
        SectionLink::Releases => Destination::Releases,
        SectionLink::Picks => Destination::Picks,
        SectionLink::Shelf(id) => Destination::Shelf(SharedString::from(id.clone())),
    })
}
