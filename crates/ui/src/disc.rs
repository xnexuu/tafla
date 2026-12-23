use gpui::prelude::*;
use gpui::{
    App, Div, ElementId, Hsla, Pixels, SharedString, StyleRefinement, Window, div, px, svg,
};

use crate::spinner::Spinner;
use crate::theme::ActiveTheme as _;

const GLYPH: Pixels = px(16.);
const GROUND: f32 = 0.16;
const LARGE: f32 = 1.75;
const LARGE_GLYPH: Pixels = px(26.);

enum Mark {
    Icon(SharedString),
    Busy(ElementId),
}

#[derive(IntoElement)]
pub struct Disc {
    base: Div,
    mark: Mark,
    tint: Option<Hsla>,
    glyph: Option<Pixels>,
    large: bool,
}

impl Disc {
    pub fn new(icon: impl Into<SharedString>) -> Self {
        Self::marked(Mark::Icon(icon.into()))
    }

    pub fn busy(id: impl Into<ElementId>) -> Self {
        Self::marked(Mark::Busy(id.into()))
    }

    fn marked(mark: Mark) -> Self {
        Self {
            base: div(),
            mark,
            tint: None,
            glyph: None,
            large: false,
        }
    }

    pub fn tint(mut self, color: Hsla) -> Self {
        self.tint = Some(color);
        self
    }

    pub fn glyph(mut self, size: Pixels) -> Self {
        self.glyph = Some(size);
        self
    }

    pub fn large(mut self) -> Self {
        self.large = true;
        self
    }
}

impl Styled for Disc {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl RenderOnce for Disc {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            mut base,
            mark,
            tint,
            glyph,
            large,
        } = self;
        let theme = cx.theme();
        let tint = tint.unwrap_or(theme.primary);
        let (size, usual) = match large {
            true => (theme.metrics.control * LARGE, LARGE_GLYPH),
            false => (theme.metrics.control, GLYPH),
        };
        let glyph = glyph.unwrap_or(usual);
        let overrides = std::mem::take(base.style());
        let mut disc = base
            .size(size)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(tint.opacity(GROUND))
            .child(match mark {
                Mark::Icon(icon) => svg()
                    .path(icons::path(icon))
                    .size(glyph)
                    .flex_none()
                    .text_color(tint)
                    .into_any_element(),
                Mark::Busy(id) => Spinner::new(id)
                    .size(glyph)
                    .text_color(tint)
                    .into_any_element(),
            });
        disc.style().refine(&overrides);
        disc
    }
}
