use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Entity, Pixels, Render, StyleRefinement, ViewElement, WeakEntity,
    Window, div,
};

/// What a part draws, from its page's own state.
type Build<V> = Rc<dyn Fn(&mut V, &mut Window, &mut Context<V>) -> AnyElement>;

/// A piece of a page drawn as a view of its own and laid out cached, so that whatever animates
/// beside it renders the page again without building the piece. It rebuilds when the page
/// notifies, and stands as tall as its content measured the last time it drew. Its content is
/// laid out from the part's unrounded box, so every edge rounds to the same device pixel as it
/// would inline.
pub(crate) struct Part<V: 'static> {
    page: WeakEntity<V>,
    build: Build<V>,
    height: Pixels,
    /// Whether the last two frames the part drew measured the same height. Until they do, the
    /// part is laid out inline at the height its content takes, so a group unfolding on a spring
    /// pushes its neighbours on the frame it grows rather than overlapping them for one.
    held: bool,
    /// Whether the page notified since the part last drew, so it builds again this frame and may
    /// change its height.
    fresh: bool,
}

impl<V: 'static> Part<V> {
    pub(crate) fn new(
        page: &Entity<V>,
        build: impl Fn(&mut V, &mut Window, &mut Context<V>) -> AnyElement + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(page, |part, _, cx| {
            if !ui::scrolling(cx) {
                part.fresh = true;
                cx.notify();
            }
        })
        .detach();
        Self {
            page: page.downgrade(),
            build: Rc::new(build),
            height: Pixels::ZERO,
            held: false,
            fresh: true,
        }
    }

    /// Lays the part out inline the next time it shows, for a page whose width or text size
    /// changed, which changes the part's height before it can measure it.
    pub(crate) fn unsettle(&mut self) {
        self.held = false;
    }

    /// `part` as its page places it: cached at the height it measured, or inline while that
    /// height is not known to hold.
    pub(crate) fn shown(part: &Entity<Self>, cx: &App) -> AnyElement {
        match Self::settled(part, cx) {
            Some(cached) => cached.into_any_element(),
            None => part.clone().into_any_element(),
        }
    }

    pub(crate) fn scrolled(part: &Entity<Self>, cx: &App) -> AnyElement {
        match Self::settled(part, cx) {
            Some(cached) => cached.movable().into_any_element(),
            None => part.clone().into_any_element(),
        }
    }

    fn settled(part: &Entity<Self>, cx: &App) -> Option<ViewElement<Entity<Self>>> {
        let state = part.read(cx);
        (state.held && !state.fresh).then(|| {
            part.clone()
                .cached(StyleRefinement::default().w_full().h(state.height))
        })
    }
}

impl<V: 'static> Render for Part<V> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.fresh = false;
        let build = self.build.clone();
        let content = self
            .page
            .update(cx, |page, cx| build(page, window, cx))
            .unwrap_or_else(|_| div().into_any_element());
        let part = cx.entity().downgrade();
        div()
            .w_full()
            .child(content)
            .on_children_prepainted(move |bounds, window, cx| {
                let Some(height) = bounds.first().map(|bounds| bounds.size.height) else {
                    return;
                };
                let moved = part
                    .update(cx, |part, _| {
                        part.held = part.height == height;
                        part.height = height;
                        !part.held
                    })
                    .unwrap_or(false);
                // a part whose height moved draws again next frame to see whether it held
                if moved {
                    let part = part.clone();
                    window.on_next_frame(move |_, cx| {
                        part.update(cx, |_, cx| cx.notify()).ok();
                    });
                }
            })
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use gpui::{
        ScrollDelta, ScrollEvent, ScrollHandle, TestAppContext, VisualTestContext, point, px,
    };
    use ui::{Menu, MenuItem, Scrollbar, Scroller};

    use super::*;

    struct Page {
        bar: Entity<Scrollbar>,
        part: Option<Entity<Part<Self>>>,
        drawn: usize,
        built: usize,
    }

    impl Page {
        fn build(&mut self, _: &mut Window, _: &mut Context<Self>) -> AnyElement {
            self.built += 1;
            div().w_full().h(px(300.)).into_any_element()
        }
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.drawn += 1;
            let page = cx.entity();
            let part = self
                .part
                .get_or_insert_with(|| cx.new(|cx| Part::new(&page, Self::build, cx)))
                .clone();
            Scroller::new("page", &self.bar)
                .child(div().h(px(100.)))
                .child(Part::scrolled(&part, cx))
                .child(div().flex_none().h(px(5_000.)))
        }
    }

    #[gpui::test]
    fn a_part_is_built_for_its_page_and_not_for_a_scroll(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_global(ui::Theme::dark()));
        let (page, cx) = cx.add_window_view(|_, cx| {
            let me = cx.entity_id();
            Page {
                bar: cx.new(|_| Scrollbar::new(ScrollHandle::new()).watching(me)),
                part: None,
                drawn: 0,
                built: 0,
            }
        });
        let frames = |cx: &mut VisualTestContext| {
            for _ in 0..20 {
                std::thread::sleep(Duration::from_millis(2));
                cx.update(|window, cx| window.simulate_next_frame(cx));
                cx.run_until_parked();
            }
        };
        let scroll = |cx: &mut VisualTestContext| {
            cx.simulate_event(ScrollEvent {
                position: point(px(50.), px(50.)),
                delta: ScrollDelta::Lines(point(0., -1.)),
                ..Default::default()
            });
            frames(cx);
            page.read_with(cx, |page, cx| {
                (page.drawn, page.built, page.bar.read(cx).offset())
            })
        };
        frames(cx);
        let (drawn, built, from) = scroll(cx);
        let (scrolled, still, to) = scroll(cx);

        assert!(to > from, "stayed at {to:?}");
        assert!(scrolled > drawn + 5, "drew {} frames", scrolled - drawn);
        assert_eq!(still, built);

        page.update(cx, |_, cx| cx.notify());
        frames(cx);
        assert!(page.read_with(cx, |page, _| page.built) > built);
    }

    struct Listing {
        bar: Entity<Scrollbar>,
        part: Option<Entity<Part<Self>>>,
        built: usize,
    }

    impl Listing {
        fn build(&mut self, _: &mut Window, _: &mut Context<Self>) -> AnyElement {
            self.built += 1;
            Menu::new("long")
                .w(px(200.))
                .max_h(px(100.))
                .scrollbar(self.bar.clone())
                .items((0..40_usize).map(|row| MenuItem::new(("row", row), "Row")))
                .into_any_element()
        }
    }

    impl Render for Listing {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let page = cx.entity();
            let part = self
                .part
                .get_or_insert_with(|| cx.new(|cx| Part::new(&page, Self::build, cx)))
                .clone();
            div().size_full().child(Part::shown(&part, cx))
        }
    }

    #[gpui::test]
    fn a_menu_inside_a_part_follows_the_wheel(cx: &mut TestAppContext) {
        cx.update(|cx| {
            cx.set_global(ui::Theme::dark());
            cx.set_reduce_motion(true);
        });
        let (page, cx) = cx.add_window_view(|_, cx| {
            let me = cx.entity_id();
            Listing {
                bar: cx.new(|_| Scrollbar::inset().watching(me)),
                part: None,
                built: 0,
            }
        });
        let frames = |cx: &mut VisualTestContext| {
            for _ in 0..20 {
                std::thread::sleep(Duration::from_millis(2));
                cx.update(|window, cx| window.simulate_next_frame(cx));
                cx.run_until_parked();
            }
        };
        let scroll = |cx: &mut VisualTestContext| {
            cx.simulate_event(ScrollEvent {
                position: point(px(50.), px(50.)),
                delta: ScrollDelta::Lines(point(0., -2.)),
                ..Default::default()
            });
            frames(cx);
            page.read_with(cx, |page, cx| (page.built, page.bar.read(cx).offset()))
        };
        frames(cx);
        let (built, from) = scroll(cx);
        let (again, to) = scroll(cx);

        assert!(to > from, "stayed at {to:?}");
        assert!(again > built + 5, "drew {} frames", again - built);
    }
}
