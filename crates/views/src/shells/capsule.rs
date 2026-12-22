//! The workspace in the capsule style: the page from edge to edge of the window, the player bar
//! as a pill floating over its foot, and the right sidebar's panel as a sheet of glass over its
//! side. The capsule that navigates over its top belongs to the title bar, which the root lays
//! over this shell.

use gpui::prelude::*;
use gpui::{Context, Pixels, Window, div};
use ui::ActiveTheme as _;

use crate::chrome::{Chrome, PlayerBar, foot_radius};
use crate::shells::workspace::Workspace;

impl Workspace {
    /// Draws the shell as the capsule. It publishes the page's room the way the panels do, with
    /// no sidebar beside the page, so every page packs itself for the whole window.
    pub(super) fn capsule(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        if !cx.has_active_drag() {
            self.sidebar_right
                .update(cx, |sidebar, cx| sidebar.settle(cx));
        }
        let (target, slides) = {
            let sidebar = self.sidebar_right.read(cx);
            (sidebar.occupied_width(window, cx), sidebar.slides())
        };
        let shown = self.right_slide.follow(target, slides, window, cx);
        self.sidebar_right
            .update(cx, |sidebar, cx| sidebar.present(shown, target, cx));

        let none = (Pixels::ZERO, Pixels::ZERO);
        Chrome::publish(none, none, Pixels::ZERO, cx);
        let floating = PlayerBar::floating(window, cx);
        let bar = PlayerBar::height(window, cx);
        // The page runs on under the pill to the window's foot. A window too narrow for the pill
        // has a bar along its foot, and the page stops above that.
        let bottom = match floating {
            true => bar,
            false => Pixels::ZERO,
        };
        Chrome::set_bottom(bottom, cx);
        let viewport = window.viewport_size().width;
        let island = self.island((Pixels::ZERO, viewport), false, window, cx);
        Chrome::set_island_clear(island.is_some(), cx);

        // The sheet stands on the gutter off the window's foot, or on the pill where the window
        // is too narrow for the two side by side.
        let gutter = cx.theme().metrics.gutter;
        let under = island.is_some_and(|(left, width)| left + width > viewport - target);
        let foot = match under {
            true => bar - gutter,
            false => Pixels::ZERO,
        };
        let sheet = (shown > Pixels::ZERO).then(|| self.right_panel(shown, cx));
        let cue = self.cue();
        let page = self.page(false, Pixels::ZERO, window, cx);

        self.frame()
            .bg(cx.theme().background)
            .rounded_b(foot_radius(window, cx))
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .on_scroll({
                        let cue = cue.clone();
                        move |event, window, cx| {
                            cue.update(cx, |cue, cx| cue.follow(event, window, cx));
                        }
                    })
                    .child(page)
                    .child(cue)
                    .children(sheet.map(|sheet| {
                        div()
                            .absolute()
                            .top(Chrome::top(cx) + gutter)
                            .bottom(foot)
                            .right_0()
                            .occlude()
                            .child(sheet)
                    })),
            )
            .child(self.bar(island, window, cx))
            .child(self.notice())
    }
}
