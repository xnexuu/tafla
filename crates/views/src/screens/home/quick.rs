use std::rc::Rc;

use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{App, ClickEvent, Empty, Entity, FontWeight, MouseDownEvent, Pixels, Window, div, px};
use i18n::t;
use music::GenreItem;
use state::Playback;
use ui::{ActiveTheme as _, Button, Card, Label, Text};

use super::greeting::Greeting;
use crate::chrome::softened;
use crate::shared::cards;
use crate::shared::shelves::PagingClick;
use crate::shared::track_card::ContextHandler;

/// A tile's cover, the room around it and how round the two are.
const COVER: Pixels = px(58.);
const COVER_RADIUS: Pixels = px(16.);
const PAD: Pixels = px(7.);
const RADIUS: Pixels = px(22.);
/// The space between two tiles.
const GAP: Pixels = px(12.);
/// The least a tile narrows to before the row drops one, and the most a row holds.
const LEAST: Pixels = px(210.);
const MOST: usize = 4;
/// The greeting's size as a share of the display size, and how tight its letters stand.
const GREETING: f32 = 1.33;
const TIGHT: f32 = -0.035;

/// How the tiles fill the page: a few to a row, and fewer rows the more a row holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Tiling {
    pub(super) columns: usize,
    pub(super) pages: usize,
    rows: usize,
}

impl Tiling {
    pub(super) fn new(width: Pixels, count: usize) -> Self {
        let columns = (((width + GAP) / (LEAST + GAP)).floor().max(1.) as usize).min(MOST);
        let rows = match columns {
            1 => 4,
            2 => 3,
            _ => 2,
        };
        Self {
            columns,
            pages: count.div_ceil(columns * rows).max(1),
            rows,
        }
    }

    fn slots(self) -> usize {
        self.columns * self.rows
    }
}

/// The top of Home: the greeting for the time of day with the paging arrows at its end, over
/// Quick picks as a page of compact tiles, each a cover beside its title.
#[derive(IntoElement)]
pub(super) struct QuickPicks {
    items: Rc<Vec<GenreItem>>,
    playback: Entity<Playback>,
    width: Pixels,
    page: usize,
    loading: bool,
    on_previous: Option<PagingClick>,
    on_next: Option<PagingClick>,
    on_context_menu: Option<ContextHandler>,
}

impl QuickPicks {
    pub(super) fn new(
        items: Rc<Vec<GenreItem>>,
        playback: Entity<Playback>,
        width: Pixels,
        page: usize,
    ) -> Self {
        Self {
            items,
            playback,
            width,
            page,
            loading: false,
            on_previous: None,
            on_next: None,
            on_context_menu: None,
        }
    }

    /// Stands skeletons in for the tiles while there are none to show yet.
    pub(super) fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    pub(super) fn on_previous(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_previous = Some(Box::new(handler));
        self
    }

    pub(super) fn on_next(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_next = Some(Box::new(handler));
        self
    }

    /// Runs `handler` with the place of the tile a right click lands on.
    pub(super) fn on_context_menu(
        mut self,
        handler: impl Fn(usize, &MouseDownEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_context_menu = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for QuickPicks {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let count = self.items.len();
        let tiling = Tiling::new(self.width, count);
        let page = self.page.min(tiling.pages - 1);
        let first = page * tiling.slots();
        let empty = count == 0;
        let barren = empty && !self.loading;

        let greeting = Label::new(Greeting::now().label())
            .title()
            .heading("home-greeting", 1)
            .flex_shrink(1.)
            .min_w_0()
            .text_size(theme.text(Text::Display) * GREETING)
            .letter_spacing(TIGHT)
            .font_weight(FontWeight::EXTRA_BOLD);
        let arrows = (tiling.pages > 1).then(|| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap_1()
                .child(arrow(false, page == 0, self.on_previous))
                .child(arrow(true, page + 1 >= tiling.pages, self.on_next))
        });

        let tile = |place: usize| {
            let Some(item) = self.items.get(place) else {
                return match empty {
                    true => {
                        shaped(Card::skeleton(("quick-pick-pending", place)), cx).into_any_element()
                    }
                    // a last page short of tiles keeps the height of the others
                    false => div().h(COVER + PAD * 2.).into_any_element(),
                };
            };
            let context = self.on_context_menu.clone();
            shaped(
                cards::item_card(("quick-pick", place), item, &self.playback, cx),
                cx,
            )
            .bg(theme.secondary)
            // the tile names only the pick, and screen readers still hear the rest
            .bare_meta(Empty)
            .aria_position_in_set(place + 1)
            .aria_size_of_set(count)
            .when_some(context, |card, handler| {
                card.menu(move |event, window, cx| handler(place, event, window, cx))
            })
            .into_any_element()
        };
        let rows = (0..tiling.rows).map(|row| {
            div()
                .flex()
                .gap(GAP)
                .children((0..tiling.columns).map(|column| {
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(tile(first + row * tiling.columns + column))
                }))
        });

        div()
            .w_full()
            .flex()
            .flex_col()
            .gap_5()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .child(greeting)
                    .children(arrows),
            )
            .map(|this| match barren {
                true => this.child(
                    Label::new(t!("home-quick-picks-empty"))
                        .vacant()
                        .spoken("quick-picks-vacancy"),
                ),
                false => this.child(
                    div()
                        .id("quick-picks")
                        .role(Role::List)
                        .aria_label(t!("home-quick-picks"))
                        .flex()
                        .flex_col()
                        .gap(GAP)
                        .children(rows),
                ),
            })
    }
}

/// Gives a card the shape of a tile.
fn shaped(card: Card, cx: &App) -> Card {
    card.art(COVER)
        .art_radius(softened(COVER_RADIUS, cx))
        .h(COVER + PAD * 2.)
        .w_full()
        .min_w_0()
        .p(PAD)
        .rounded(softened(RADIUS, cx))
}

fn arrow(forward: bool, disabled: bool, on_click: Option<PagingClick>) -> Button {
    let (id, icon, tooltip) = match forward {
        true => ("quick-picks-next", "icons/chevron-right.svg", "common-next"),
        false => (
            "quick-picks-previous",
            "icons/chevron-left.svg",
            "common-previous",
        ),
    };
    Button::new(id)
        .small()
        .outline()
        .rounded_full()
        .icon(icon)
        .tooltip(tooltip)
        .disabled(disabled)
        .when_some(on_click, Button::on_click)
}

#[cfg(test)]
mod tests {
    use gpui::px;

    use super::Tiling;

    #[test]
    fn a_row_drops_tiles_as_the_page_narrows() {
        assert_eq!(Tiling::new(px(200.), 9).columns, 1);
        assert_eq!(Tiling::new(px(431.), 9).columns, 1);
        assert_eq!(Tiling::new(px(432.), 9).columns, 2);
        assert_eq!(Tiling::new(px(748.), 9).columns, 3);
        assert_eq!(Tiling::new(px(4_000.), 9).columns, 4);
    }

    #[test]
    fn pages_hold_every_pick() {
        assert_eq!(Tiling::new(px(748.), 0).pages, 1);
        assert_eq!(Tiling::new(px(748.), 6).pages, 1);
        assert_eq!(Tiling::new(px(748.), 7).pages, 2);
    }
}
