use std::cell::RefCell;

use gpui::prelude::*;
use gpui::{App, ElementId, Hsla, Pixels, SharedString, Transformation, Window, div, size, svg};

use crate::motion::{Springs, Sprung};

const SMALL: f32 = 0.4;
const REST: f32 = 1e-3;

struct Swap {
    icon: SharedString,
    pop: Sprung,
    leaving: Option<(SharedString, Sprung)>,
}

#[derive(IntoElement)]
pub struct IconSwap {
    id: ElementId,
    icon: SharedString,
    side: Pixels,
    color: Hsla,
}

impl IconSwap {
    pub fn new(
        id: impl Into<ElementId>,
        icon: impl Into<SharedString>,
        side: Pixels,
        color: Hsla,
    ) -> Self {
        Self {
            id: id.into(),
            icon: icon.into(),
            side,
            color,
        }
    }
}

impl RenderOnce for IconSwap {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            icon,
            side,
            color,
        } = self;
        let state = window.use_keyed_state(id, cx, |_, _| {
            RefCell::new(Swap {
                icon: icon.clone(),
                pop: Sprung::at(1.),
                leaving: None,
            })
        });
        let (pop, leaving) = {
            let mut swap = state.read(cx).borrow_mut();
            if swap.icon != icon {
                let old = std::mem::replace(&mut swap.icon, icon.clone());
                swap.pop.jump(0.);
                swap.leaving = Some((old, Sprung::at(1.)));
            }
            let pop = swap.pop.follow(1., Springs::LIVELY, REST, window, cx);
            let leaving = swap.leaving.as_mut().map(|(old, left)| {
                let left = left.follow(0., Springs::SWAP_OUT, REST, window, cx);
                (old.clone(), left)
            });
            let leaving = leaving.filter(|(_, left)| *left > 0.);
            if leaving.is_none() {
                swap.leaving = None;
            }
            (pop, leaving)
        };
        let drawn = |icon: SharedString, presence: f32| {
            let scale = SMALL + (1. - SMALL) * presence;
            svg()
                .path(icons::path(icon))
                .flex_none()
                .size(side)
                .text_color(color.opacity(presence.clamp(0., 1.)))
                .with_transformation(Transformation::scale(size(scale, scale)))
        };

        div()
            .relative()
            .flex_none()
            .size(side)
            .child(drawn(icon, pop))
            .children(leaving.map(|(old, left)| drawn(old, left).absolute().top_0().left_0()))
    }
}
