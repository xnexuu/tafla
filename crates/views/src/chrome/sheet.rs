use gpui::{App, Corners, Pixels};

use super::Chrome;

/// The width of the sheet's edge, matching the sidebars' borders.
pub(crate) const SHEET_EDGE: Pixels = gpui::px(1.);

/// The corners a page's own fill takes where it meets the sheet's top corners: the sheet's
/// radius less its edge, so the fill's curve runs along the inside of the edge's.
pub(crate) fn inner_corners(cx: &App) -> Corners<Pixels> {
    let corners = Chrome::sheet_corners(cx);
    Corners {
        top_left: (corners.top_left - SHEET_EDGE).max(Pixels::ZERO),
        top_right: (corners.top_right - SHEET_EDGE).max(Pixels::ZERO),
        ..Corners::default()
    }
}
