use std::time::Duration;

use gpui::{Context, Entity, Task};

use crate::{AppSettings, Session, SessionState};

const CALM: Duration = Duration::from_secs(4);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Waiting,
    Due,
    Open,
    Over,
}

pub struct News {
    session: Entity<Session>,
    settings: Entity<AppSettings>,
    signing_in: bool,
    stage: Stage,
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
            let up = matches!(this.stage, Stage::Due | Stage::Open);
            if up && settings.read(cx).all_services() {
                this.close(cx);
            }
        })
        .detach();
        let mut news = Self {
            session,
            settings,
            signing_in: false,
            stage: Stage::Waiting,
            wait: None,
        };
        news.look(cx);
        news
    }

    pub fn is_open(&self) -> bool {
        self.stage == Stage::Open
    }

    pub fn is_due(&self) -> bool {
        self.stage == Stage::Due
    }

    pub fn show_once_calm(&mut self, calm: bool, cx: &mut Context<Self>) {
        let signed_in = matches!(self.session.read(cx).state(), SessionState::SignedIn(_));
        if self.is_due() && calm && signed_in {
            self.stage = Stage::Open;
            cx.notify();
        }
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
        self.stage = Stage::Over;
        self.seen(cx);
        cx.notify();
    }

    fn look(&mut self, cx: &mut Context<Self>) {
        if self.stage != Stage::Waiting
            || self.signing_in
            || self.settings.read(cx).told_all_services()
        {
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
        if self.settings.read(cx).all_services() {
            return self.close(cx);
        }
        self.stage = Stage::Due;
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use gpui::{AppContext as _, TestAppContext};

    use super::*;
    use crate::Together;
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

    fn calm(bench: &mut Bench, news: &Entity<News>, calm: bool) {
        news.update(bench.deck.cx, |news, cx| news.show_once_calm(calm, cx));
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
        for _ in 0..3 {
            calm(&mut bench, &first, false);
            assert!(!open(&mut bench, &first), "it waits for a quiet moment");
        }
        assert!(!told(&mut bench), "waiting is not being seen");
        calm(&mut bench, &first, true);
        assert!(open(&mut bench, &first));
        assert!(!told(&mut bench), "it counts once it is drawn");
        first.update(bench.deck.cx, |news, cx| news.seen(cx));
        assert!(open(&mut bench, &first), "it stays until it is answered");
        let second = news(&mut bench);
        calm(&mut bench, &second, true);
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
        calm(&mut bench, &first, true);
        assert!(open(&mut bench, &first));
        first.update(bench.deck.cx, |news, cx| news.close(cx));
        let second = news(&mut bench);
        calm(&mut bench, &second, true);
        assert!(!open(&mut bench, &first) && !open(&mut bench, &second));
        let (_, settings) = bench.deck.owners();
        let on = |settings: &AppSettings, _: &gpui::App| settings.all_services();
        assert!(!bench.deck.cx.read_entity(&settings, on));
    }

    #[gpui::test]
    fn one_service_hears_of_it_too_and_can_add_another(cx: &mut TestAppContext) {
        let mut alone = bench(false, 0, cx);
        let shown = news(&mut alone);
        calm(&mut alone, &shown, true);
        assert!(open(&mut alone, &shown));
        let (session, settings) = alone.deck.owners();
        let together = |session: &Session, _: &gpui::App| session.together();
        let could = |session: &Session, _: &gpui::App| session.could_play_together().len();
        assert_ne!(
            alone.deck.cx.read_entity(&session, together),
            Together::Ready
        );
        assert_eq!(alone.deck.cx.read_entity(&session, could), 3);
        shown.update(alone.deck.cx, |news, cx| news.turn_on(cx));
        let on = |settings: &AppSettings, _: &gpui::App| settings.all_services();
        assert!(alone.deck.cx.read_entity(&settings, on));
        assert!(told(&mut alone));
    }

    #[gpui::test]
    fn whoever_was_told_hears_nothing_again(cx: &mut TestAppContext) {
        let mut bench = bench(true, 2, cx);
        let shown = news(&mut bench);
        calm(&mut bench, &shown, true);
        assert!(!open(&mut bench, &shown));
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
        calm(&mut bench, &news, true);
        assert!(!open(&mut bench, &news));
        assert!(!told(&mut bench));
    }
}
