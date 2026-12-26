use std::time::Duration;

use gpui::prelude::*;
use gpui::{App, Context, Entity, Render, Task, Window, div};
use i18n::t;
use router::{Destination, SettingsPage, navigate};
use state::{News, Sonora, Together};
use ui::{ActiveTheme as _, Button, Disc, Modal, ModalFocus};

use crate::chrome::question::clear;
use crate::shared::marks::ProviderMark;
use crate::shared::overlay::Overlay;
use crate::shared::together::blocked;

const BEAT: Duration = Duration::from_secs(1);
const SHOWN: usize = 4;

pub(crate) struct NewsDialog {
    news: Entity<News>,
    focus: ModalFocus,
    watching: Option<Task<()>>,
}

impl NewsDialog {
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        let news = Sonora::global(cx).news.clone();
        cx.observe(&news, |_, _, cx| cx.notify()).detach();
        Self {
            news,
            focus: ModalFocus::new(cx),
            watching: None,
        }
    }

    pub(crate) fn watch(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.watching.is_some() || !self.news.read(cx).is_due() {
            return;
        }
        self.watching = Some(cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(BEAT).await;
                let waiting = this.update_in(cx, |this, window, cx| {
                    let clear = clear(window, cx) && !Sonora::global(cx).usage.read(cx).asking();
                    this.news
                        .update(cx, |news, cx| news.show_once_calm(clear, cx));
                    let waiting = this.news.read(cx).is_due();
                    if !waiting {
                        this.watching = None;
                    }
                    waiting
                });
                if !matches!(waiting, Ok(true)) {
                    return;
                }
            }
        }));
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.release(window, cx);
        self.news.update(cx, |news, cx| news.close(cx));
    }

    fn turn_on(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.release(window, cx);
        self.news.update(cx, |news, cx| news.turn_on(cx));
        if Sonora::global(cx).session.read(cx).together() != Together::Ready {
            navigate(Destination::Settings(SettingsPage::Accounts), cx);
        }
    }

    fn marks(&self, cx: &App) -> impl IntoElement {
        let theme = cx.theme();
        let session = Sonora::global(cx).session.read(cx);
        let slots = match session.together() {
            Together::Ready => session.playable_together(),
            _ => session.could_play_together(),
        };
        div()
            .flex()
            .items_center()
            .justify_center()
            .gap(theme.metrics.pad)
            .children(slots.into_iter().take(SHOWN).map(|slot| {
                let mark = ProviderMark::of(slot);
                Disc::new(mark.logo()).tint(mark.brand(cx)).large()
            }))
    }
}

impl Overlay for NewsDialog {
    fn open(&self, _: &Window, cx: &App) -> bool {
        self.news.read(cx).is_open()
    }
}

impl Render for NewsDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.news.read(cx).is_open() {
            self.focus.leave(window, cx);
            return div().into_any_element();
        }
        self.focus.enter(window, cx);
        if window.is_visible() {
            let news = self.news.clone();
            cx.defer(move |cx| news.update(cx, |news, cx| news.seen(cx)));
        }

        let session = Sonora::global(cx).session.read(cx);
        let detail = match blocked(session.together(), true, &session.side_services()) {
            Some(first) => format!("{}\n\n{first}", t!("news-all-services")).into(),
            None => t!("news-all-services"),
        };

        Modal::new("news-all-services", t!("news-all-services-title"))
            .hero(self.marks(cx))
            .detail(detail)
            .focus(self.focus.handle())
            .action(
                Button::new("news-turn-on")
                    .primary()
                    .label(t!("kept-turn-on"))
                    .on_click(cx.listener(|this, _, window, cx| this.turn_on(window, cx))),
            )
            .action(
                Button::new("news-not-now")
                    .ghost()
                    .label(t!("common-not-now"))
                    .on_click(cx.listener(|this, _, window, cx| this.close(window, cx))),
            )
            .on_dismiss(cx.listener(|this, _, window, cx| this.close(window, cx)))
            .on_submit(cx.listener(|this, _, window, cx| this.turn_on(window, cx)))
            .into_any_element()
    }
}
