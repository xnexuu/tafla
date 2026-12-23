use std::cell::RefCell;

use gpui::prelude::*;
use gpui::{AnyElement, App, ElementId, Pixels, SharedString, Window, div, point, px};
use state::Sonora;
use ui::{Artwork, Springs, Sprung};

const TRAVEL: f32 = 0.2;
const SHRINK: f32 = 0.1;
const REST: f32 = 2e-3;
const FADES: f32 = 1.6;

struct Turn {
    cover: Option<SharedString>,
    shown: Option<SharedString>,
    leaving: Option<(SharedString, f32)>,
    turned: Sprung,
}

#[derive(IntoElement)]
pub(crate) struct CoverTurn {
    id: ElementId,
    cover: Option<SharedString>,
    best: Option<SharedString>,
    side: Pixels,
    radius: Option<Pixels>,
    inset: Pixels,
    child: AnyElement,
}

impl CoverTurn {
    pub(crate) fn new(
        id: impl Into<ElementId>,
        cover: Option<impl Into<SharedString>>,
        side: Pixels,
        child: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
            cover: cover.map(Into::into),
            best: None,
            side,
            radius: None,
            inset: Pixels::ZERO,
            child: child.into_any_element(),
        }
    }

    pub(crate) fn best(mut self, best: Option<SharedString>) -> Self {
        self.best = best;
        self
    }

    pub(crate) fn radius(mut self, radius: Option<Pixels>) -> Self {
        self.radius = radius;
        self
    }

    pub(crate) fn inset(mut self, inset: Pixels) -> Self {
        self.inset = inset;
        self
    }
}

impl RenderOnce for CoverTurn {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            cover,
            best,
            side,
            radius,
            inset,
            child,
        } = self;
        let state = window.use_keyed_state(id, cx, |_, _| {
            RefCell::new(Turn {
                cover: cover.clone(),
                shown: None,
                leaving: None,
                turned: Sprung::at(1.),
            })
        });
        let back = Sonora::global(cx).playback.read(cx).went_back();
        let (turned, leaving) = {
            let mut turn = state.read(cx).borrow_mut();
            if turn.cover != cover {
                let old = turn.shown.take().or_else(|| turn.cover.take());
                turn.leaving = old
                    .filter(|_| cover.is_some())
                    .map(|old| (old, if back { -1. } else { 1. }));
                let start = match turn.leaving.is_some() {
                    true => 0.,
                    false => 1.,
                };
                turn.turned.jump(start);
                turn.cover = cover.clone();
            }
            turn.shown = best.or(cover);
            let turned = turn
                .turned
                .follow(1., Springs::COVER_TURN, REST, window, cx)
                .clamp(0., 1.);
            if turn.turned.resting() {
                turn.leaving = None;
            }
            (turned, turn.leaving.clone())
        };
        let way = leaving.as_ref().map_or(1., |(_, way)| *way);
        let moving = leaving.is_some();
        let moved = |layer: gpui::Div, at: f32, seen: f32| {
            layer
                .layer_translate(point(side * (TRAVEL * at * way), px(0.)))
                .layer_scale(1. - SHRINK * at.abs())
                .opacity(seen.clamp(0., 1.))
        };

        div()
            .relative()
            .flex_none()
            .size(side + inset * 2.)
            .children(leaving.map(|(old, _)| {
                moved(
                    div().absolute().top(inset).left(inset).child(
                        Artwork::new(Some(old))
                            .size(side)
                            .when_some(radius, Artwork::corner_radius)
                            .overlay(),
                    ),
                    -turned,
                    1. - turned * FADES,
                )
            }))
            .child(match moving {
                true => moved(
                    div().absolute().inset_0().child(child),
                    1. - turned,
                    turned * FADES,
                ),
                false => div().absolute().inset_0().child(child),
            })
    }
}
