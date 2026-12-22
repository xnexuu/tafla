//! The customize page, which stands in for the page while the bars are arranged.
//!
//! It holds every item no slot has, as captioned tiles to drag into the title bar, the sidebar
//! or the player bar around it, or to click, which puts the item where it usually stands. An item
//! dragged out of a bar and let go anywhere off the bars leaves its bar.

use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Entity, Render, SharedString, Window, div};
use i18n::t;
use router::{Destination, navigate};
use state::{AppSettings, Item, Slot, Sonora};
use ui::{ActiveTheme as _, Button, Flight, Label, Springs, Text};

use crate::chrome::Chrome;
use crate::chrome::panels::{
    self, Shape, figure, flying, held, landing, landing_spot, lifted, offered, tile_size,
};

/// How many tiles a row of the page holds at most.
const COLUMNS: usize = 5;
/// How far down the page its tiles start, in insets.
const TOP: f32 = 3.;
/// The room between two tiles, as a share of the pad metric.
const GAP: f32 = 1.5;

pub(crate) struct CustomizeView {
    settings: Entity<AppSettings>,
    /// The item a click added last and the slot it went to, which the line under the buttons
    /// names until the arrangement changes some other way.
    added: Option<(Item, Slot)>,
}

impl CustomizeView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        panels::install(cx);
        let settings = Sonora::global(cx).settings.clone();
        cx.observe(&settings, |this, settings, cx| {
            let panels = settings.read(cx).panels();
            this.added = this
                .added
                .filter(|(item, slot)| panels.slot(*slot).contains(item));
            cx.notify();
        })
        .detach();
        let chrome = Chrome::entity(cx);
        cx.observe(&chrome, |_, _, cx| cx.notify()).detach();
        Self {
            settings,
            added: None,
        }
    }

    /// The line that says how items are added, or where the one just clicked went.
    fn hint(&self, cx: &App) -> impl IntoElement {
        let theme = cx.theme();
        let text = match self.added {
            Some((item, slot)) => t!(
                "panels-added",
                name = i18n::lookup(panels::label(item), None).to_string(),
                slot = i18n::lookup(slot.key(), None).to_string()
            ),
            None => t!("panels-hint"),
        };
        Label::new(text)
            .spoken("customize-hint")
            .flex_1()
            .min_w_0()
            .text_size(theme.text(Text::Label))
            .text_color(theme.muted_foreground)
    }

    /// One item waiting on the page, captioned with its name, which a drag takes into the slot
    /// and the place the listener picks and a click puts where it usually stands. It hides while it is held, unless it is the separator,
    /// which the page always offers.
    fn tile(&self, item: Item, index: usize, count: usize, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.theme();
        let name = i18n::lookup(panels::label(item), None);
        let size = tile_size(cx);
        let held = lifted(item, cx) && !item.repeats();
        let lands = landing(item, cx);

        let tile = figure(item, Shape::Tile.pose(size, cx), 1., cx)
            .id(SharedString::from(format!("customize-{}", item.id())))
            .role(Role::Button)
            .aria_label(t!("panels-add", name = name.as_ref()))
            .aria_position_in_set(index + 1)
            .aria_size_of_set(count)
            .hover(|style| style.bg(theme.secondary_hover))
            .cursor_grab()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.added = panels::add(item, cx).map(|slot| (item, slot));
                cx.notify();
            }))
            .when(held, |this| this.invisible());
        let tile = offered(item, size, tile)
            .children(landing_spot(item, Shape::Tile, None, cx))
            .when_some(lands, |this, shown| this.opacity(shown));
        // A held tile leaves its flight behind, so it does not slide while it is away.
        if held {
            return tile.into_any_element();
        }
        Flight::new(
            SharedString::from(format!("customize-flight-{}", item.id())),
            tile,
        )
        .unscaled()
        .follows(lands.is_none())
        .spring(Springs::REORDER)
        .into_any_element()
    }
}

impl Render for CustomizeView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        panels::animate(window, cx);
        let theme = *cx.theme();
        let offers = self.settings.read(cx).panels().unplaced();
        let count = offers.len();
        // The page keeps one width and its buttons one place whatever it holds, and each row
        // centres under them, so taking a tile out only slides the tiles after it into its place.
        // The rows are laid out here rather than wrapped, since a wrap that rounds every tile to
        // device pixels can leave a full row one tile short.
        let gap = theme.metrics.pad * GAP;
        let tile = tile_size(cx).width;
        let room = Chrome::content(window, cx) - theme.metrics.inset * 2.;
        let columns = (((room + gap) / (tile + gap)).floor() as usize).clamp(1, COLUMNS);
        let width = tile * columns as f32 + gap * (columns - 1) as f32;
        let mut tiles = offers
            .into_iter()
            .enumerate()
            .map(|(index, item)| self.tile(item, index, count, cx))
            .peekable();
        let mut rows = Vec::new();
        while tiles.peek().is_some() {
            rows.push(
                div()
                    .flex()
                    .justify_center()
                    .gap(gap)
                    .children(tiles.by_ref().take(columns)),
            );
        }

        // The tiles scroll in a window too small for them, while the held and flying items draw
        // over the whole window from outside the scrolled part.
        let page = div()
            .id("customize")
            .role(Role::Region)
            .aria_label(t!("panels-title"))
            .size_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .items_center()
            .p(theme.metrics.inset)
            .pt(theme.metrics.inset * TOP + Chrome::top(cx))
            .pb(theme.metrics.inset + Chrome::bottom(cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme.metrics.inset)
                    .w(width)
                    .max_w_full()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_end()
                            .gap_2()
                            .child(self.hint(cx))
                            .child(
                                Button::new("customize-restore")
                                    .ghost()
                                    .icon("icons/undo-2.svg")
                                    .label(t!("panels-restore"))
                                    .on_click(|_, _, cx| panels::restore(cx)),
                            )
                            .child(
                                Button::new("customize-done")
                                    .primary()
                                    .label(t!("panels-done"))
                                    .on_click(|_, _, cx| done(cx)),
                            ),
                    )
                    .child(
                        div()
                            .id("customize-offers")
                            .role(Role::List)
                            .aria_label(t!("panels-offers"))
                            .flex()
                            .flex_col()
                            .gap(gap)
                            .children(rows),
                    ),
            );
        div()
            .relative()
            .size_full()
            .child(page)
            .children(flying(window, cx))
            .children(held(window, cx))
            .child(panels::catcher())
    }
}

/// Leaves the customize page for the page it was opened from, or Home when it was the first.
pub(crate) fn done(cx: &mut App) {
    match router::trail(cx).read(cx).can_go_back() {
        true => router::back(cx),
        false => navigate(Destination::Home, cx),
    }
}
