use gpui::prelude::*;
use gpui::{App, ClickEvent, Div, ElementId, Pixels, StyleRefinement, Window, div};

use crate::button::Button;
use crate::glass::{Glass as _, blurring};
use crate::linger::Linger;
use crate::motion::Fading as _;
use crate::theme::ActiveTheme as _;

type Press = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// Which way a row that is out of sight lies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toward {
    Above,
    Below,
}

impl Toward {
    /// Where a row whose middle is at `center` lies from the stretch between `top` and `bottom`
    /// that is in sight, all in the same coordinates, or `None` while it is in sight.
    pub fn of(center: Pixels, top: Pixels, bottom: Pixels) -> Option<Self> {
        if center < top {
            return Some(Self::Above);
        }
        (center > bottom).then_some(Self::Below)
    }

    fn icon(self) -> &'static str {
        match self {
            Self::Above => "icons/chevron-up.svg",
            Self::Below => "icons/chevron-down.svg",
        }
    }
}

/// The small round button that floats over a long list while the track playing is out of sight,
/// with an arrow towards it. It fades in and out. It places itself absolutely, and the caller
/// says where with `right` and `bottom`.
#[derive(IntoElement)]
pub struct WayBack {
    base: Div,
    id: ElementId,
    toward: Toward,
    press: Press,
}

impl WayBack {
    pub fn new(
        id: impl Into<ElementId>,
        toward: Toward,
        press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            base: div(),
            id: id.into(),
            toward,
            press: Box::new(press),
        }
    }
}

impl Styled for WayBack {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl RenderOnce for WayBack {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            mut base,
            id,
            toward,
            press,
        } = self;
        let theme = *cx.theme();
        let overrides = std::mem::take(base.style());
        let button = Button::new("way-back")
            .ghost()
            .icon(toward.icon())
            .tint(theme.primary)
            .tooltip_above("queue-return-playing")
            .size(theme.metrics.control)
            .px_0()
            .rounded_full()
            .border_1()
            .border_color(theme.border)
            .shadow_md()
            .map(|button| match blurring(cx) {
                true => button.glass(cx),
                false => button.bg(theme.popover),
            })
            .on_click(press);

        let mut spot = base
            .absolute()
            .flex()
            .flex_none()
            .block_mouse_except_scroll()
            .child(button);
        spot.style().refine(&overrides);
        Linger::new(id, spot.fading("way-back-fade")).fading()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::px;

    #[test]
    fn a_row_under_whatever_covers_the_edges_counts_as_out_of_sight() {
        // 600 px of region scrolled to 1000, a head over the first 40 and a bar over the last 100
        let (top, bottom) = (px(1040.), px(1500.));
        assert_eq!(Toward::of(px(1020.), top, bottom), Some(Toward::Above));
        assert_eq!(Toward::of(px(1040.), top, bottom), None);
        assert_eq!(Toward::of(px(1300.), top, bottom), None);
        assert_eq!(Toward::of(px(1550.), top, bottom), Some(Toward::Below));
    }
}
