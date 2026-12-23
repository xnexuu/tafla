use gpui::prelude::*;
use gpui::{Context, Pixels, Window, div};
use ui::ActiveTheme as _;

use crate::chrome::{Chrome, PlayerBar, foot_radius};
use crate::shared::shell_swap::panel_shows_cover;
use crate::shells::workspace::Workspace;

impl Workspace {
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

        if shown == Pixels::ZERO {
            panel_shows_cover(false, cx);
        }
        let none = (Pixels::ZERO, Pixels::ZERO);
        Chrome::publish(none, none, Pixels::ZERO, cx);
        let floating = PlayerBar::floating(window, cx);
        let bar = PlayerBar::height(window, cx);
        let bottom = match floating {
            true => bar,
            false => Pixels::ZERO,
        };
        Chrome::set_bottom(bottom, cx);
        let viewport = window.viewport_size().width;
        let island = self.island((Pixels::ZERO, viewport), false, window, cx);
        Chrome::set_island_clear(island.is_some(), cx);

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
            .rounded(foot_radius(window, cx))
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
            .children(self.apple())
            .child(self.bar(island, window, cx))
            .child(self.question())
            .child(self.notice())
    }
}
