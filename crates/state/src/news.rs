use std::time::Duration;

use gpui::{Context, Entity, Task};

use crate::{AppSettings, Session, SessionState, Together};

const CALM: Duration = Duration::from_secs(4);

pub struct News {
    session: Entity<Session>,
    settings: Entity<AppSettings>,
    signing_in: bool,
    open: bool,
    wait: Option<Task<()>>,
}

impl News {
    pub(crate) fn new(
        session: Entity<Session>,
        settings: Entity<AppSettings>,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&session, |this, _, cx| this.look(cx)).detach();
        cx.observe(&settings, |this, settings, cx| {
            if this.open && settings.read(cx).all_services() {
                this.close(cx);
            }
        })
        .detach();
        let mut news = Self {
            session,
            settings,
            signing_in: false,
            open: false,
            wait: None,
        };
        news.look(cx);
        news
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn seen(&mut self, cx: &mut Context<Self>) {
        self.settings
            .update(cx, |settings, cx| settings.tell_all_services(cx));
    }

    pub fn turn_on(&mut self, cx: &mut Context<Self>) {
        self.settings
            .update(cx, |settings, cx| settings.set_all_services(true, cx));
        self.close(cx);
    }

    pub fn close(&mut self, cx: &mut Context<Self>) {
        self.open = false;
        self.seen(cx);
        cx.notify();
    }

    fn look(&mut self, cx: &mut Context<Self>) {
        if self.open || self.signing_in || self.settings.read(cx).told_all_services() {
            return;
        }
        let state = self.session.read(cx).state();
        self.signing_in = matches!(state, SessionState::Authorizing(_));
        if !matches!(state, SessionState::SignedIn(_)) {
            self.wait = None;
            return;
        }
        if self.wait.is_none() {
            self.wait = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(CALM).await;
                this.update(cx, |this, cx| this.decide(cx)).ok();
            }));
        }
    }

    fn decide(&mut self, cx: &mut Context<Self>) {
        let settings = self.settings.read(cx);
        let wanted = settings.announcements() && !settings.all_services();
        match wanted && self.session.read(cx).together() == Together::Ready {
            true => self.open = true,
            false => self.seen(cx),
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use gpui::{AppContext as _, TestAppContext};

    use super::*;
    use crate::search::beside::tests::{Bench, ONE, TWO, stocked};

    fn bench(told: bool, sides: usize, cx: &mut TestAppContext) -> Bench<'_> {
        let mut bench = Bench::with(["m", "o", "t"].map(|name| stocked(name, &[])), cx);
        let (session, settings) = bench.deck.owners();
        session.update(bench.deck.cx, |session, cx| {
            for slot in [ONE, TWO].into_iter().skip(sides) {
                session.lose_side(slot, cx);
            }
        });
        settings.update(bench.deck.cx, |settings, cx| {
            settings.set_all_services(false, cx);
            settings.forget_told(told);
        });
        bench
    }

    fn news(bench: &mut Bench) -> Entity<News> {
        let (session, settings) = bench.deck.owners();
        let news = bench
            .deck
            .cx
            .new(|cx| News::new(session.clone(), settings.clone(), cx));
        bench.deck.wait(CALM);
        news
    }

    fn open(bench: &mut Bench, news: &Entity<News>) -> bool {
        bench.deck.cx.read_entity(news, |news, _| news.is_open())
    }

    fn told(bench: &mut Bench) -> bool {
        let (_, settings) = bench.deck.owners();
        let told = |settings: &AppSettings, _: &gpui::App| settings.told_all_services();
        bench.deck.cx.read_entity(&settings, told)
    }

    #[gpui::test]
    fn the_card_comes_once_and_turning_it_on_is_the_switch(cx: &mut TestAppContext) {
        let mut bench = bench(false, 2, cx);
        let first = news(&mut bench);
        assert!(open(&mut bench, &first));
        first.update(bench.deck.cx, |news, cx| news.seen(cx));
        assert!(open(&mut bench, &first), "it stays until it is answered");
        let second = news(&mut bench);
        assert!(!open(&mut bench, &second), "once drawn it never returns");

        first.update(bench.deck.cx, |news, cx| news.turn_on(cx));
        assert!(!open(&mut bench, &first));
        let (_, settings) = bench.deck.owners();
        let on = |settings: &AppSettings, _: &gpui::App| settings.all_services();
        assert!(bench.deck.cx.read_entity(&settings, on));
    }

    #[gpui::test]
    fn not_now_leaves_the_switch_off_for_good(cx: &mut TestAppContext) {
        let mut bench = bench(false, 1, cx);
        let first = news(&mut bench);
        assert!(open(&mut bench, &first));
        first.update(bench.deck.cx, |news, cx| news.close(cx));
        let second = news(&mut bench);
        assert!(!open(&mut bench, &first) && !open(&mut bench, &second));
        let (_, settings) = bench.deck.owners();
        let on = |settings: &AppSettings, _: &gpui::App| settings.all_services();
        assert!(!bench.deck.cx.read_entity(&settings, on));
    }

    #[gpui::test]
    fn one_service_or_a_new_installation_sees_no_card(cx: &mut TestAppContext) {
        let mut alone = bench(false, 0, cx);
        let shown = news(&mut alone);
        assert!(!open(&mut alone, &shown));
        assert!(told(&mut alone), "a second account later brings no card");

        let mut new = bench(true, 2, alone.deck.cx);
        let shown = news(&mut new);
        assert!(!open(&mut new, &shown));
    }

    #[gpui::test]
    fn a_sign_in_puts_the_card_off_until_the_next_start(cx: &mut TestAppContext) {
        let mut bench = bench(false, 2, cx);
        let (session, settings) = bench.deck.owners();
        let news = bench
            .deck
            .cx
            .new(|cx| News::new(session.clone(), settings.clone(), cx));
        session.update(bench.deck.cx, |session, cx| {
            session.sign_in(TWO, music::SignIn::Default, cx)
        });
        bench.deck.cx.run_until_parked();
        session.update(bench.deck.cx, |session, cx| session.cancel_sign_in(cx));
        bench.deck.wait(CALM * 2);
        assert!(!open(&mut bench, &news));
        assert!(!told(&mut bench));
    }
}
