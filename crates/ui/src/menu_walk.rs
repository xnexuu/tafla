use std::cell::RefCell;
use std::rc::Rc;

use gpui::{App, FocusHandle, Window};

use crate::input::FocusFallback;

#[derive(Clone, Default)]
pub struct MenuWalk {
    rows: Rc<RefCell<Vec<FocusHandle>>>,
    restore: Rc<RefCell<Option<Option<FocusHandle>>>>,
}

impl MenuWalk {
    pub fn reset(&self) {
        self.restore.borrow_mut().take();
    }

    pub(crate) fn hold(&self, count: usize, window: &mut Window, cx: &mut App) -> Vec<FocusHandle> {
        let mut rows = self.rows.borrow_mut();
        while rows.len() < count {
            rows.push(cx.focus_handle());
        }
        if self.restore.borrow().is_none()
            && let Some(first) = rows.first().filter(|_| count > 0).cloned()
        {
            *self.restore.borrow_mut() = Some(window.focused(cx));
            let restore = self.restore.clone();
            window.defer(cx, move |window, cx| {
                if restore.borrow().is_some() {
                    window.focus(&first, cx);
                }
            });
        }
        rows[..count].to_vec()
    }

    pub(crate) fn release(&self, window: &mut Window, cx: &mut App) {
        let Some(restore) = self.restore.borrow_mut().take() else {
            return;
        };
        if self.focused(window).is_none() {
            return;
        }
        match restore {
            Some(focus) => window.focus(&focus, cx),
            None => FocusFallback::release(window, cx),
        }
    }

    pub(crate) fn focused(&self, window: &Window) -> Option<usize> {
        self.rows
            .borrow()
            .iter()
            .position(|row| row.is_focused(window))
    }

    pub(crate) fn step(&self, count: usize, by: isize, window: &mut Window, cx: &mut App) {
        if count == 0 {
            return;
        }
        let next = match self.focused(window) {
            Some(at) => (at as isize + by).rem_euclid(count as isize) as usize,
            None if by > 0 => 0,
            None => count - 1,
        };
        let row = self.rows.borrow().get(next).cloned();
        if let Some(row) = row {
            window.focus(&row, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui::prelude::*;
    use gpui::{Context, KeyBinding, Render, TestAppContext, VisualTestContext, div, point, px};

    use super::*;
    use crate::{MENU_CONTEXT, Menu, MenuItem, Popup, SelectNext, SelectPrevious, Submit};

    type Picked = Rc<RefCell<Vec<&'static str>>>;

    struct Page {
        chip: FocusHandle,
        walk: MenuWalk,
        open: bool,
        picked: Picked,
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let row = |id: &'static str| {
                let picked = self.picked.clone();
                MenuItem::new(id, id).on_click(move |_, _, _| picked.borrow_mut().push(id))
            };
            let menu = Menu::new("menu")
                .item(row("back").disabled())
                .item(row("on"))
                .item(MenuItem::separator("rule"))
                .item(row("out"))
                .walk(&self.walk);
            div()
                .size_full()
                .child(div().h(px(10.)).track_focus(&self.chip))
                .when(self.open, |this| {
                    this.child(
                        Popup::new(point(px(20.), px(80.)), menu).on_close(cx.listener(
                            |this, _, _, cx| {
                                this.open = false;
                                cx.notify();
                            },
                        )),
                    )
                })
        }
    }

    fn page(cx: &mut TestAppContext) -> (gpui::Entity<Page>, Picked, &mut VisualTestContext) {
        cx.update(|cx| {
            cx.set_global(crate::Theme::dark());
            cx.bind_keys([
                KeyBinding::new("down", SelectNext, Some(MENU_CONTEXT)),
                KeyBinding::new("up", SelectPrevious, Some(MENU_CONTEXT)),
                KeyBinding::new("enter", Submit, Some(MENU_CONTEXT)),
            ]);
        });
        let picked = Picked::default();
        let heard = picked.clone();
        let (page, cx) = cx.add_window_view(|_, cx| Page {
            chip: cx.focus_handle(),
            walk: MenuWalk::default(),
            open: false,
            picked: heard,
        });
        cx.update(|window, _| window.activate_window());
        open(&page, cx);
        (page, picked, cx)
    }

    fn open(page: &gpui::Entity<Page>, cx: &mut VisualTestContext) {
        page.update_in(cx, |page, window, cx| {
            window.focus(&page.chip, cx);
            page.walk.reset();
            page.open = true;
            cx.notify();
        });
        cx.run_until_parked();
    }

    fn on_chip(page: &gpui::Entity<Page>, cx: &mut VisualTestContext) -> bool {
        page.update_in(cx, |page, window, _| page.chip.is_focused(window))
    }

    #[gpui::test]
    fn the_keyboard_picks_a_row_and_goes_back_to_where_it_was(cx: &mut TestAppContext) {
        let (page, picked, cx) = page(cx);
        assert!(!on_chip(&page, cx));
        cx.simulate_keystrokes("enter");
        assert_eq!(*picked.borrow(), ["on"]);
        assert!(!page.read_with(cx, |page, _| page.open));
        assert!(on_chip(&page, cx));

        open(&page, cx);
        cx.simulate_keystrokes("down enter");
        assert_eq!(*picked.borrow(), ["on", "out"]);
        open(&page, cx);
        cx.simulate_keystrokes("down down enter");
        open(&page, cx);
        cx.simulate_keystrokes("up enter");
        assert_eq!(*picked.borrow(), ["on", "out", "on", "out"]);
    }

    #[gpui::test]
    fn escape_closes_the_menu_and_hands_the_focus_back(cx: &mut TestAppContext) {
        let (page, picked, cx) = page(cx);
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(!page.read_with(cx, |page, _| page.open));
        assert!(on_chip(&page, cx));
        assert!(picked.borrow().is_empty());
    }
}
