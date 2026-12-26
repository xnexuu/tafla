use gpui::{AnyElement, Context, Entity, Pixels, Window};
use router::EqualizerPage;
use ui::Scrollbar;

use super::EqualizerView;

impl EqualizerView {
    pub(crate) fn follow(&mut self, page: Option<EqualizerPage>, cx: &mut Context<Self>) {
        if let Some(page) = page.filter(|page| *page != self.page) {
            self.escape(cx);
            self.page = page;
            if page.parent().is_some() {
                self.scrollbar()
                    .update(cx, |bar, _| bar.place(Pixels::ZERO));
            }
            cx.notify();
        }
        if page == Some(EqualizerPage::Sound) {
            self.settle_view(cx);
        }
        self.set_visible(page.is_some(), cx);
        self.stand_by(cx);
        self.redraw(cx);
    }

    pub(super) fn scrollbar(&self) -> &Entity<Scrollbar> {
        match self.page.parent() {
            None => &self.scrollbar,
            Some(_) => &self.inner_scrollbar,
        }
    }

    pub(super) fn stand_by(&self, cx: &mut Context<Self>) {
        let shown = self.watch.is_some() && self.page == EqualizerPage::Effects;
        self.effects
            .update(cx, |effects, cx| effects.stand_by(shown, cx));
    }

    pub(super) fn trailing(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        match self.page {
            EqualizerPage::Sound => Some(self.toolbar(window, cx)),
            EqualizerPage::Headphones | EqualizerPage::Effects => {
                Some(self.compare_button(window, cx))
            }
            EqualizerPage::Rules => None,
        }
    }
}
