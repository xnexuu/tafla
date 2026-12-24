use gpui::accesskit::{Role, Toggled};
use gpui::prelude::*;
use gpui::{
    App, ClickEvent, Div, ElementId, Hsla, Interactivity, MouseButton, Pixels, SharedString,
    Stateful, StyleRefinement, Window, div, px, transparent_black,
};

use crate::theme::ActiveTheme as _;
use crate::tooltip::{Perch, Tipped as _};

pub const CONTROL_CONTEXT: &str = "Control";

const RING: Pixels = px(2.);
const GAP: Pixels = px(2.);
const SCALE: f32 = 0.85;

type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct Swatch {
    base: Stateful<Div>,
    color: Hsla,
    name: SharedString,
    chosen: bool,
    on_click: Option<Click>,
}

impl Swatch {
    #[track_caller]
    pub fn new(id: impl Into<ElementId>, color: Hsla, name: impl Into<SharedString>) -> Self {
        Self {
            base: div().id(id.into()),
            color,
            name: name.into(),
            chosen: false,
            on_click: None,
        }
    }

    pub fn chosen(mut self, chosen: bool) -> Self {
        self.chosen = chosen;
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl Styled for Swatch {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl InteractiveElement for Swatch {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl StatefulInteractiveElement for Swatch {}

impl RenderOnce for Swatch {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            mut base,
            color,
            name,
            chosen,
            on_click,
        } = self;
        let theme = *cx.theme();
        let overrides = std::mem::take(base.style());
        let side = (theme.metrics.control_small * SCALE).round();
        let ring = match chosen {
            true => theme.foreground,
            false => transparent_black(),
        };

        let mut swatch = base
            .role(Role::RadioButton)
            .aria_label(name.clone())
            .aria_toggled(Toggled::from(chosen))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(side + (RING + GAP) * 2.)
            .rounded_full()
            .border_2()
            .border_color(ring)
            .child(
                div()
                    .size(side)
                    .rounded_full()
                    .border_1()
                    .border_color(theme.border)
                    .bg(color),
            )
            .tip_label(name, Perch::Above)
            .when_some(on_click, |this, handler| {
                this.cursor_pointer()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |event, window, cx| handler(event, window, cx))
            });
        swatch.style().refine(&overrides);
        swatch
    }
}
