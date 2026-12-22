//! Where settings put things inside the settings window. The header with the window's title, the
//! search field and the page tabs floats over the top of it, and one content column is centred
//! under it. The header measures itself and every page starts below what it measured, so the
//! header, the pages and the equalizer all work the places out here from the same numbers.

use gpui::prelude::*;
use gpui::{AnyElement, App, Div, Entity, Global, Pixels, SharedString, Window, div, px};
use router::{Destination, SettingsPage};
use ui::{ActiveTheme as _, Button, Label, Room, Scrollbar, Scroller, effects};

use super::window::extent;
use crate::chrome::panel_radius;

/// How wide the content column grows at most.
const COLUMN: Pixels = px(640.);
/// How far past the header the rows keep dissolving, so the handoff under its blur has no hard
/// edge where sharp content comes out of the haze.
const FADE_TAIL: Pixels = px(48.);

/// The places of the settings parts in the settings window.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Layout {
    /// How far the content column and the header keep from the window's sides.
    pub(crate) margin: Pixels,
    /// How wide the content column is.
    pub(crate) width: Pixels,
    /// How wide the header may lay out its tabs, the whole window between its margins.
    pub(crate) span: Pixels,
    /// How tall the header measured last, which is where a page's title starts.
    pub(crate) top: Pixels,
    /// Whether the header has measured itself yet. Until it has, `top` is a guess.
    pub(crate) measured: bool,
}

/// The header's height as it last measured itself.
#[derive(Default)]
struct HeaderHeight(Option<Pixels>);

impl Global for HeaderHeight {}

impl Layout {
    /// The places for the settings window as large as the app gives it. The column is as wide as
    /// the window leaves after the margins, up to `COLUMN`.
    pub(crate) fn of(window: &Window, cx: &App) -> Self {
        let metrics = cx.theme().metrics;
        let pane = extent(window, cx).width;
        let margin = match Room::of(pane) {
            Room::Tight | Room::Snug => metrics.pad * 2.,
            Room::Roomy | Room::Wide | Room::Vast | Room::Grand => metrics.inset,
        };
        let span = (pane - margin * 2.).max(Pixels::ZERO);
        let header = cx.try_global::<HeaderHeight>().and_then(|height| height.0);

        Self {
            margin,
            width: span.min(COLUMN),
            span,
            top: header.unwrap_or(Pixels::ZERO),
            measured: header.is_some(),
        }
    }

    /// The ladder step of the content column, which the pages lay their rows and cards out by.
    pub(crate) fn room(&self) -> Room {
        Room::of(self.width)
    }

    /// Takes the header's measured height. Returns true when it changed, so the caller knows to
    /// redraw the pages that start below it.
    pub(crate) fn set_header(height: Pixels, cx: &mut App) -> bool {
        let next = Some(height);
        if cx.try_global::<HeaderHeight>().map(|header| header.0) == Some(next) {
            return false;
        }
        cx.set_global(HeaderHeight(next));
        true
    }

    /// How far below the top of the scrolling page content stands clear of the fade, which is
    /// where a revealed setting or section is put.
    pub(crate) fn clear(&self) -> Pixels {
        self.top + FADE_TAIL
    }

    /// Uses the original settings treatment across the full header and its tail. The scrolling
    /// region starts at the window's top so the fade stays aligned with the header blur. Along the
    /// foot rows dissolve as well, over the height of the window's corners, which nothing clips
    /// them to.
    pub(crate) fn fade<E: Styled>(&self, element: E, cx: &App) -> E {
        match effects() {
            true => element.fade_edges(self.clear(), panel_radius(cx)),
            false => element,
        }
    }
}

/// The top of a page: the back link to the tab a drill-in opened from, and the title, which is
/// `named` when given and otherwise the name of the tab's first page or the drill-in's own,
/// with `trailing` at its end, as the switch that turns the page's feature on.
fn title(
    destination: &Destination,
    named: Option<SharedString>,
    trailing: Option<AnyElement>,
    cx: &App,
) -> Div {
    let theme = cx.theme();
    let (parent, page) = match destination {
        Destination::Equalizer => (None, "settings-equalizer"),
        Destination::Settings(page) => match page.parent() {
            Some(parent) => (Some(parent), page.key()),
            None => (None, page.tab().lead().unwrap_or(*page).key()),
        },
        _ => (None, "nav-settings"),
    };

    div()
        .flex()
        .flex_col()
        .items_start()
        .children(parent.map(|parent| {
            Button::new("settings-back")
                .ghost()
                .small()
                .icon("icons/chevron-left.svg")
                .label(i18n::lookup(parent.tab().key(), None))
                .tint(theme.muted_foreground)
                .ml(-theme.metrics.pad)
                .on_click(move |_, _, cx| router::up(Destination::Settings(parent), cx))
        }))
        .child(headline(
            named.unwrap_or_else(|| i18n::lookup(page, None)),
            trailing,
            cx,
        ))
}

/// The title a later page of a tab opens on, as large as the tab's own, with `trailing` at its
/// end.
pub(crate) fn section_title(page: SettingsPage, trailing: Option<AnyElement>, cx: &App) -> Div {
    headline(i18n::lookup(page.key(), None), trailing, cx)
}

/// A page's large title, standing as tall as a field, and the top heading screen readers find on
/// the page, with `trailing` at the far end of its line.
fn headline(label: SharedString, trailing: Option<AnyElement>, cx: &App) -> Div {
    div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap_4()
        .h(cx.theme().metrics.field)
        .child(
            Label::new(label.clone())
                .title()
                .heading(SharedString::from(format!("settings-title-{label}")), 1),
        )
        .children(trailing)
}

/// A settings page laid out in its column, centred in the settings window: the title, then the
/// children, scrolling together from just under the floating header, into which they dissolve.
/// The title is the page's own name unless `named` gives another. The page sits out the frames
/// before the header has measured itself, so it never jumps.
#[derive(IntoElement)]
pub(crate) struct SettingsFrame {
    id: &'static str,
    scrollbar: Entity<Scrollbar>,
    destination: Destination,
    named: Option<SharedString>,
    trailing: Option<AnyElement>,
    children: Vec<AnyElement>,
}

impl SettingsFrame {
    pub(crate) fn new(
        id: &'static str,
        scrollbar: &Entity<Scrollbar>,
        destination: Destination,
    ) -> Self {
        Self {
            id,
            scrollbar: scrollbar.clone(),
            destination,
            named: None,
            trailing: None,
            children: Vec::new(),
        }
    }

    /// Titles the page `named` in place of its own name, as while a search shows its results.
    pub(crate) fn named(mut self, named: SharedString) -> Self {
        self.named = Some(named);
        self
    }

    /// Stands `trailing` at the title's end, as the switch that turns the page's feature on.
    pub(crate) fn trailing(mut self, trailing: impl IntoElement) -> Self {
        self.trailing = Some(trailing.into_any_element());
        self
    }
}

impl ParentElement for SettingsFrame {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SettingsFrame {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let layout = Layout::of(window, cx);
        let theme = *cx.theme();
        self.scrollbar.update(cx, |bar, cx| {
            bar.set_track_top(layout.top, cx);
        });
        div()
            .relative()
            .size_full()
            .when(!layout.measured, |page| page.invisible())
            .child(
                layout
                    .fade(
                        Scroller::new(self.id, &self.scrollbar).bar_bottom(panel_radius(cx)),
                        cx,
                    )
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_none()
                            .w(layout.width)
                            .pt(layout.top)
                            .pb(theme.metrics.inset * 2.)
                            .child(
                                title(&self.destination, self.named, self.trailing, cx)
                                    .mb(theme.metrics.inset),
                            )
                            .children(self.children),
                    ),
            )
    }
}
