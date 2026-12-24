use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;
use gpui::{App, Context, Entity, EventEmitter, Task};
use music::features::UserFollows;
use music::{Follow, Unsure, UserDetail};
use tokio::task::JoinHandle;

use crate::{Io, Outcome, Session, SessionEvent, Shelf, Toast, Toasts, join};

const GATHERING: Duration = Duration::from_millis(400);

pub struct FollowSettled {
    pub(crate) following: bool,
}

enum Landed {
    Settled,
    Owed,
    Unsure(JoinHandle<Result<Follow>>),
}

pub struct Follows {
    session: Entity<Session>,
    io: Io,
    people: HashMap<String, Person>,
}

#[derive(Default)]
struct Person {
    told: Option<Follow>,
    unsure: bool,
    wish: Option<bool>,
    sending: bool,
    settled: Option<Instant>,
    write: Option<Task<()>>,
    read: Option<Task<()>>,
}

impl Person {
    fn following(&self) -> Option<bool> {
        let told = self.told?.known()?;
        Some(self.wish.unwrap_or(told))
    }

    fn owed(&self) -> Option<bool> {
        let told = self.told?.known()?;
        self.wish.filter(|wish| self.unsure || *wish != told)
    }

    fn found(&mut self, follow: Follow) -> bool {
        self.unsure = false;
        self.settled = Some(Instant::now());
        self.told.replace(follow) != Some(follow)
    }
}

fn failure(wish: bool) -> &'static str {
    match wish {
        true => "toast-follow-failed",
        false => "toast-unfollow-failed",
    }
}

impl EventEmitter<FollowSettled> for Follows {}

impl Follows {
    pub fn new(session: Entity<Session>, io: Io, cx: &mut Context<Self>) -> Self {
        cx.subscribe(&session, |this, _, event, cx| match event {
            SessionEvent::SignedIn | SessionEvent::SignedOut => {
                this.people.clear();
                cx.notify();
            }
            SessionEvent::Reconnected | SessionEvent::WentOffline | SessionEvent::LocalChanged => {}
        })
        .detach();
        Self {
            session,
            io,
            people: HashMap::new(),
        }
    }

    pub fn following(&self, id: &str, cx: &App) -> Option<bool> {
        self.feature_for(id, cx)?;
        self.people.get(id)?.following()
    }

    pub fn learning(&self, id: &str) -> bool {
        self.people
            .get(id)
            .is_some_and(|person| person.read.is_some() && person.told != Some(Follow::Unavailable))
    }

    pub fn followers(&self, id: &str, user: &UserDetail, cx: &App) -> Option<u64> {
        let followers = user.followers?;
        Some(match (user.follow.known(), self.following(id, cx)) {
            (Some(false), Some(true)) => followers.saturating_add(1),
            (Some(true), Some(false)) => followers.saturating_sub(1),
            _ => followers,
        })
    }

    pub fn learn(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(feature) = self.feature_for(id, cx) else {
            return;
        };
        let person = self.people.entry(id.to_owned()).or_default();
        if person.read.is_some() || person.sending {
            return;
        }
        let asked = Instant::now();
        let id = id.to_owned();
        person.read = Some(self.io.load(
            {
                let id = id.clone();
                async move { feature.follow_of(&id).await }
            },
            move |this: &mut Self, found, cx| {
                if let Some(person) = this.people.get_mut(&id) {
                    person.read = None;
                }
                match crate::settled(found, cx) {
                    Ok(follow) => this.tell(&id, follow, asked, cx),
                    Err(reason) => {
                        log::warn!("follows: cannot read whether a person is followed: {reason}");
                    }
                }
                cx.notify();
            },
            cx,
        ));
        cx.notify();
    }

    pub(crate) fn tell(
        &mut self,
        id: &str,
        follow: Follow,
        asked: Instant,
        cx: &mut Context<Self>,
    ) {
        let person = self.people.entry(id.to_owned()).or_default();
        let outdated = person.settled.is_some_and(|settled| settled > asked);
        if person.sending || outdated {
            return;
        }
        person.told = Some(follow);
        person.unsure = false;
        if person.owed().is_none() {
            person.wish = None;
        }
        cx.notify();
    }

    pub fn set(&mut self, id: &str, name: &str, following: bool, cx: &mut Context<Self>) {
        if self.following(id, cx).is_none() {
            return;
        }
        let Some(person) = self.people.get_mut(id) else {
            return;
        };
        person.wish = Some(following);
        if !person.sending {
            match person.owed() {
                Some(_) => {
                    person.write = Some(Self::write(id.to_owned(), name.to_owned(), cx));
                }
                None => {
                    person.write = None;
                    person.wish = None;
                }
            }
        }
        cx.notify();
    }

    fn write(id: String, name: String, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(GATHERING).await;
                let Ok(Some((wish, sent))) = this.update(cx, |this, cx| this.send(&id, cx)) else {
                    return;
                };
                let done = join(sent).await;
                let landed = this.update(cx, |this, cx| this.land(&id, &name, wish, done, cx));
                let owed = match landed {
                    Ok(Landed::Unsure(read)) => {
                        let found = join(read).await;
                        this.update(cx, |this, cx| this.check(&id, &name, wish, found, cx))
                            .unwrap_or(false)
                    }
                    Ok(Landed::Owed) => true,
                    Ok(Landed::Settled) | Err(_) => false,
                };
                if !owed {
                    return;
                }
            }
        })
    }

    fn send(&mut self, id: &str, cx: &mut Context<Self>) -> Option<(bool, JoinHandle<Result<()>>)> {
        let feature = self.feature_for(id, cx)?;
        let person = self.people.get_mut(id)?;
        let wish = person.owed()?;
        person.sending = true;
        let id = id.to_owned();
        let sent = self
            .io
            .spawn(async move { feature.set_following(&id, wish).await });
        Some((wish, sent))
    }

    fn land(
        &mut self,
        id: &str,
        name: &str,
        wish: bool,
        done: Result<()>,
        cx: &mut Context<Self>,
    ) -> Landed {
        let lost = done
            .as_ref()
            .is_err_and(|error| error.downcast_ref::<Unsure>().is_some());
        let done = crate::settled(done, cx);
        let feature = self.feature_for(id, cx);
        let Some(person) = self.people.get_mut(id) else {
            return Landed::Settled;
        };
        match done {
            Ok(()) => {
                if person.found(Follow::of(wish)) {
                    cx.emit(FollowSettled { following: wish });
                }
            }
            Err(reason) => {
                log::warn!("follows: cannot change whether a person is followed: {reason}");
                if lost {
                    person.unsure = true;
                    person.settled = Some(Instant::now());
                }
                if person.wish == Some(wish) {
                    if let Some(feature) = feature.filter(|_| person.unsure) {
                        let id = id.to_owned();
                        let read = self.io.spawn(async move { feature.follow_of(&id).await });
                        return Landed::Unsure(read);
                    }
                    person.wish = None;
                    self.report(id, name, failure(wish), cx);
                }
            }
        }
        match self.rest(id, cx) {
            true => Landed::Owed,
            false => Landed::Settled,
        }
    }

    fn check(
        &mut self,
        id: &str,
        name: &str,
        wish: bool,
        found: Result<Follow>,
        cx: &mut Context<Self>,
    ) -> bool {
        let found = crate::settled(found, cx);
        let Some(person) = self.people.get_mut(id) else {
            return false;
        };
        let problem = match found {
            Ok(follow) => {
                if let Some(following) = follow.known().filter(|_| person.found(follow)) {
                    cx.emit(FollowSettled { following });
                }
                (follow != Follow::of(wish)).then(|| failure(wish))
            }
            Err(reason) => {
                log::warn!("follows: cannot read whether a change went through: {reason}");
                Some("toast-follow-unsure")
            }
        };
        if person.wish == Some(wish) {
            person.wish = None;
            if let Some(problem) = problem {
                self.report(id, name, problem, cx);
            }
        }
        self.rest(id, cx)
    }

    fn rest(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        let Some(person) = self.people.get_mut(id) else {
            return false;
        };
        person.sending = false;
        let owed = person.owed().is_some();
        if !owed {
            person.wish = None;
        }
        cx.notify();
        owed
    }

    fn report(&self, id: &str, name: &str, problem: &'static str, cx: &mut Context<Self>) {
        let mut toast = Toast::new(Outcome::Failed, problem).name(name.to_owned());
        if let Some(feature) = self.feature_for(id, cx) {
            toast = toast.visit("toast-follow-elsewhere", feature.profile_url(id));
        }
        Toasts::post(toast, cx);
    }

    fn feature_for(&self, id: &str, cx: &App) -> Option<Arc<dyn UserFollows>> {
        let session = self.session.read(cx);
        if session.own_id() == Some(id) {
            return None;
        }
        session
            .features_of(Shelf::Streaming)
            .get::<dyn UserFollows>()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::{BTreeSet, VecDeque};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};

    use gpui::{AppContext as _, TestAppContext};
    use music::features::FriendFeed;
    use music::{Contributor, Features, FriendActivity, Track, TrackId, UserProfile};
    use tokio::sync::Semaphore;

    use super::*;
    use crate::playback::tests::Deck;

    const PATIENCE: Duration = Duration::from_secs(10);
    pub(crate) const ME: &str = "me";

    #[derive(Clone, Copy)]
    enum Answer {
        Done,
        Refused,
        Lost { applied: bool },
    }

    pub(crate) struct Account {
        followed: Mutex<BTreeSet<String>>,
        closed: bool,
        answers: Mutex<VecDeque<Answer>>,
        unreadable: AtomicBool,
        asked: Mutex<Vec<(String, bool)>>,
        gate: Semaphore,
    }

    impl Account {
        pub(crate) fn new(followed: &[&str]) -> Arc<Self> {
            Arc::new(Self {
                followed: Mutex::new(followed.iter().map(|&id| id.to_owned()).collect()),
                closed: false,
                answers: Mutex::default(),
                unreadable: AtomicBool::new(false),
                asked: Mutex::default(),
                gate: Semaphore::new(Semaphore::MAX_PERMITS),
            })
        }

        fn closed() -> Arc<Self> {
            Arc::new(Self {
                closed: true,
                ..Arc::into_inner(Self::new(&[])).unwrap()
            })
        }

        fn slow() -> Arc<Self> {
            Arc::new(Self {
                gate: Semaphore::new(0),
                ..Arc::into_inner(Self::new(&[])).unwrap()
            })
        }

        fn answers(&self, answers: &[Answer]) {
            self.answers.lock().unwrap().extend(answers);
        }

        fn unreadable(&self, unreadable: bool) {
            self.unreadable.store(unreadable, Ordering::Relaxed);
        }

        pub(crate) fn features(self: &Arc<Self>) -> Features {
            Features::default()
                .with::<dyn UserFollows>(self.clone())
                .with::<dyn FriendFeed>(self.clone())
        }

        fn asked(&self) -> Vec<(String, bool)> {
            self.asked.lock().unwrap().clone()
        }
    }

    #[async_trait::async_trait]
    impl UserFollows for Account {
        async fn follow_of(&self, user_id: &str) -> Result<Follow> {
            anyhow::ensure!(!self.unreadable.load(Ordering::Relaxed), "timed out");
            if self.closed {
                return Ok(Follow::Unavailable);
            }
            Ok(Follow::of(self.followed.lock().unwrap().contains(user_id)))
        }

        async fn set_following(&self, user_id: &str, following: bool) -> Result<()> {
            self.asked
                .lock()
                .unwrap()
                .push((user_id.to_owned(), following));
            self.gate.acquire().await?.forget();
            let answer = self.answers.lock().unwrap().pop_front();
            let answer = answer.unwrap_or(Answer::Done);
            if matches!(answer, Answer::Done | Answer::Lost { applied: true }) {
                let mut followed = self.followed.lock().unwrap();
                match following {
                    true => followed.insert(user_id.to_owned()),
                    false => followed.remove(user_id),
                };
            }
            match answer {
                Answer::Done => Ok(()),
                Answer::Refused => Err(anyhow::anyhow!("403 Forbidden")),
                Answer::Lost { .. } => Err(anyhow::anyhow!("timed out").context(Unsure)),
            }
        }

        fn profile_url(&self, user_id: &str) -> String {
            format!("https://service.example/user/{user_id}")
        }
    }

    #[async_trait::async_trait]
    impl FriendFeed for Account {
        async fn friend_activity(&self) -> Result<Vec<FriendActivity>> {
            let followed = self.followed.lock().unwrap();
            Ok(followed
                .iter()
                .map(|id| FriendActivity {
                    who: Contributor::unnamed(id.as_str()),
                    track: Track {
                        id: Some(TrackId::Provider("song".to_owned())),
                        ..Track::default()
                    },
                    ..FriendActivity::default()
                })
                .collect())
        }
    }

    pub(crate) struct Listener<'a> {
        pub(crate) deck: Deck<'a>,
        pub(crate) follows: Entity<Follows>,
    }

    impl<'a> Listener<'a> {
        pub(crate) fn new(features: Features, cx: &'a mut TestAppContext) -> Self {
            cx.executor().allow_parking();
            let mut deck = Deck::new(false, &["a"], cx);
            let (session, _) = deck.owners();
            let profile = UserProfile {
                id: ME.to_owned(),
                ..UserProfile::default()
            };
            session.update(deck.cx, |session, _| {
                session.sign_in_as(Some(profile), features)
            });
            let io = deck.cx.update(|cx| cx.global::<Io>().clone());
            let follows = deck.cx.new(|cx| Follows::new(session, io, cx));
            Self { deck, follows }
        }

        pub(crate) fn learns(&mut self, id: &str) {
            self.follows
                .update(self.deck.cx, |follows, cx| follows.learn(id, cx));
            self.until("the answer to come", |follows| {
                follows.people.values().all(|person| person.read.is_none())
            });
        }

        pub(crate) fn clicks(&mut self, id: &str) {
            let following = self.follows(id).unwrap_or(false);
            self.wants(id, !following);
        }

        fn wants(&mut self, id: &str, following: bool) {
            self.follows.update(self.deck.cx, |follows, cx| {
                follows.set(id, "Ada", following, cx)
            });
        }

        fn learning(&mut self, id: &str) -> bool {
            self.deck
                .cx
                .read_entity(&self.follows, |follows, _| follows.learning(id))
        }

        fn follows(&mut self, id: &str) -> Option<bool> {
            self.deck
                .cx
                .read_entity(&self.follows, |follows, cx| follows.following(id, cx))
        }

        fn passes(&mut self, time: Duration) {
            self.deck.cx.executor().advance_clock(time);
            self.deck.cx.run_until_parked();
        }

        pub(crate) fn settles(&mut self) {
            self.passes(GATHERING);
            self.until("the change to land", |follows| {
                let quiet = |person: &Person| !person.sending && person.owed().is_none();
                follows.people.values().all(quiet)
            });
        }

        fn until(&mut self, what: &str, done: impl Fn(&Follows) -> bool) {
            let follows = self.follows.clone();
            self.waits(what, |cx| {
                cx.read_entity(&follows, |follows, _| done(follows))
            });
        }

        pub(crate) fn waits(
            &mut self,
            what: &str,
            mut done: impl FnMut(&mut TestAppContext) -> bool,
        ) {
            let since = Instant::now();
            loop {
                self.deck.cx.run_until_parked();
                if done(self.deck.cx) {
                    return;
                }
                assert!(since.elapsed() < PATIENCE, "waited too long for {what}");
                std::thread::sleep(Duration::from_millis(1));
            }
        }

        fn toasts(&mut self) -> Vec<(String, Option<String>)> {
            let toasts = self.deck.cx.update(Toasts::entity);
            self.deck.cx.read_entity(&toasts, |toasts, _| {
                toasts
                    .shown()
                    .iter()
                    .map(|toast| {
                        let link = toast.action.as_ref().and_then(|action| action.url.clone());
                        (toast.key.to_string(), link.map(String::from))
                    })
                    .collect()
            })
        }
    }

    fn change(id: &str, following: bool) -> (String, bool) {
        (id.to_owned(), following)
    }

    #[gpui::test]
    fn a_click_follows_and_another_unfollows(cx: &mut TestAppContext) {
        let account = Account::new(&[]);
        let mut listener = Listener::new(account.features(), cx);
        assert_eq!(listener.follows("ada"), None);
        listener.clicks("ada");
        listener.settles();
        assert!(
            account.asked().is_empty(),
            "nobody knows yet if she is followed"
        );

        listener.learns("ada");
        assert_eq!(listener.follows("ada"), Some(false));
        assert!(account.asked().is_empty());

        listener.clicks("ada");
        assert_eq!(listener.follows("ada"), Some(true));
        listener.settles();
        assert_eq!(account.asked(), [change("ada", true)]);
        assert_eq!(listener.follows("ada"), Some(true));

        listener.clicks("ada");
        assert_eq!(listener.follows("ada"), Some(false));
        listener.settles();
        assert_eq!(account.asked(), [change("ada", true), change("ada", false)]);
        assert_eq!(listener.follows("ada"), Some(false));
        assert!(listener.toasts().is_empty());
    }

    #[gpui::test]
    fn a_refusal_puts_the_button_back_and_says_so(cx: &mut TestAppContext) {
        let account = Account::new(&["bo"]);
        account.answers(&[Answer::Refused, Answer::Refused]);
        let mut listener = Listener::new(account.features(), cx);
        for id in ["ada", "bo"] {
            listener.learns(id);
        }
        let link = |id: &str| Some(format!("https://service.example/user/{id}"));

        listener.clicks("ada");
        assert_eq!(listener.follows("ada"), Some(true));
        listener.settles();
        assert_eq!(listener.follows("ada"), Some(false));
        listener.clicks("bo");
        listener.settles();
        assert_eq!(listener.follows("bo"), Some(true));
        assert_eq!(
            listener.toasts(),
            [
                ("toast-follow-failed".to_owned(), link("ada")),
                ("toast-unfollow-failed".to_owned(), link("bo")),
            ]
        );
        assert_eq!(account.asked().len(), 2, "a refusal is never sent again");

        listener.clicks("ada");
        listener.settles();
        assert_eq!(listener.follows("ada"), Some(true));
    }

    #[gpui::test]
    fn quick_clicks_send_only_the_last_wish(cx: &mut TestAppContext) {
        let account = Account::new(&[]);
        let mut listener = Listener::new(account.features(), cx);
        listener.learns("ada");

        for _ in 0..2 {
            listener.clicks("ada");
        }
        listener.settles();
        assert!(account.asked().is_empty());
        assert_eq!(listener.follows("ada"), Some(false));

        for _ in 0..5 {
            listener.clicks("ada");
            listener.passes(GATHERING / 2);
        }
        listener.settles();
        assert_eq!(account.asked(), [change("ada", true)]);
        assert_eq!(listener.follows("ada"), Some(true));
    }

    #[gpui::test]
    fn clicks_while_a_change_is_on_its_way_wait_for_it(cx: &mut TestAppContext) {
        let account = Account::slow();
        let mut listener = Listener::new(account.features(), cx);
        listener.learns("ada");
        let sends = |listener: &mut Listener, count: usize| {
            listener.passes(GATHERING);
            let account = account.clone();
            listener.waits("the request", |_| account.asked().len() == count);
        };

        listener.clicks("ada");
        sends(&mut listener, 1);
        listener.clicks("ada");
        listener.clicks("ada");
        listener.passes(GATHERING);
        assert_eq!(account.asked().len(), 1);
        account.gate.add_permits(1);
        listener.settles();
        assert_eq!(account.asked(), [change("ada", true)]);
        assert_eq!(listener.follows("ada"), Some(true));

        listener.clicks("ada");
        sends(&mut listener, 2);
        listener.clicks("ada");
        assert_eq!(listener.follows("ada"), Some(true));
        account.gate.add_permits(1);
        listener.until("the first of two changes", |follows| {
            follows.people.values().all(|person| !person.sending)
        });
        sends(&mut listener, 3);
        account.gate.add_permits(1);
        listener.settles();
        assert_eq!(
            account.asked(),
            [
                change("ada", true),
                change("ada", false),
                change("ada", true)
            ]
        );
        assert_eq!(listener.follows("ada"), Some(true));

        account.answers(&[Answer::Refused]);
        listener.clicks("ada");
        sends(&mut listener, 4);
        listener.clicks("ada");
        account.gate.add_permits(1);
        listener.settles();
        assert_eq!(listener.follows("ada"), Some(true));
        assert!(
            listener.toasts().is_empty(),
            "nothing the listener wants failed"
        );
    }

    #[gpui::test]
    fn a_lost_answer_is_looked_up_before_anything_is_said(cx: &mut TestAppContext) {
        let account = Account::new(&["bo"]);
        account.answers(&[
            Answer::Lost { applied: true },
            Answer::Lost { applied: true },
            Answer::Lost { applied: false },
        ]);
        let mut listener = Listener::new(account.features(), cx);
        for (id, following) in [("ada", true), ("bo", false)] {
            listener.learns(id);
            listener.clicks(id);
            listener.settles();
            assert_eq!(listener.follows(id), Some(following));
        }
        assert!(listener.toasts().is_empty());

        listener.clicks("bo");
        listener.settles();
        assert_eq!(listener.follows("bo"), Some(false));
        let shown = listener.toasts();
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].0, "toast-follow-failed");
        assert_eq!(account.asked().len(), 3, "a lost change is not sent again");
    }

    #[gpui::test]
    fn a_change_nobody_can_look_up_is_called_unsure(cx: &mut TestAppContext) {
        let account = Account::new(&[]);
        account.answers(&[Answer::Lost { applied: true }]);
        let mut listener = Listener::new(account.features(), cx);
        listener.learns("ada");
        account.unreadable(true);
        listener.clicks("ada");
        listener.settles();
        assert_eq!(listener.follows("ada"), Some(false));
        let shown = listener.toasts();
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].0, "toast-follow-unsure");

        for _ in 0..2 {
            listener.clicks("ada");
        }
        listener.settles();
        assert_eq!(account.asked(), [change("ada", true), change("ada", false)]);
        assert!(!account.followed.lock().unwrap().contains("ada"));
    }

    #[gpui::test]
    fn the_last_click_is_sent_even_when_the_first_answer_was_lost(cx: &mut TestAppContext) {
        let account = Account::slow();
        account.answers(&[Answer::Lost { applied: true }]);
        let mut listener = Listener::new(account.features(), cx);
        listener.learns("ada");
        listener.clicks("ada");
        listener.passes(GATHERING);
        listener.waits("the request", |_| account.asked().len() == 1);
        listener.clicks("ada");
        account.gate.add_permits(2);
        listener.until("the first of two changes", |follows| {
            follows.people.values().all(|person| !person.sending)
        });
        listener.settles();
        assert_eq!(account.asked(), [change("ada", true), change("ada", false)]);
        assert!(account.followed.lock().unwrap().is_empty());
        assert_eq!(listener.follows("ada"), Some(false));
        assert!(listener.toasts().is_empty());
    }

    #[gpui::test]
    fn a_click_does_what_its_label_said_when_the_answer_moves_it(cx: &mut TestAppContext) {
        let account = Account::new(&[]);
        let mut listener = Listener::new(account.features(), cx);
        listener.learns("ada");
        assert_eq!(listener.follows("ada"), Some(false));
        account.followed.lock().unwrap().insert("ada".to_owned());

        listener
            .follows
            .update(listener.deck.cx, |follows, cx| follows.learn("ada", cx));
        assert!(listener.learning("ada"), "a known state is checked again");
        listener.until("the answer to come", |follows| !follows.learning("ada"));
        listener.wants("ada", true);
        listener.settles();
        assert!(account.asked().is_empty());
        assert_eq!(listener.follows("ada"), Some(true));
    }

    #[gpui::test]
    fn nobody_follows_themselves_or_who_cannot_be_followed(cx: &mut TestAppContext) {
        let account = Account::closed();
        let mut listener = Listener::new(account.features(), cx);
        for id in [ME, "ada"] {
            listener.learns(id);
            listener.clicks(id);
            assert_eq!(listener.follows(id), None);
            listener.settles();
        }
        listener.follows.update(listener.deck.cx, |follows, cx| {
            follows.tell(ME, Follow::No, Instant::now(), cx)
        });
        listener.clicks(ME);
        assert_eq!(listener.follows(ME), None);
        listener.settles();
        assert!(account.asked().is_empty());
    }

    #[gpui::test]
    fn other_services_offer_nobody_to_follow(cx: &mut TestAppContext) {
        let mut listener = Listener::new(Features::default(), cx);
        listener.learns("ada");
        listener.follows.update(listener.deck.cx, |follows, cx| {
            follows.tell("ada", Follow::No, Instant::now(), cx)
        });
        listener.clicks("ada");
        assert_eq!(listener.follows("ada"), None);
        listener.settles();
        assert!(listener.toasts().is_empty());
    }

    #[gpui::test]
    fn spotify_has_the_last_word_unless_it_answers_about_the_past(cx: &mut TestAppContext) {
        let account = Account::new(&[]);
        let mut listener = Listener::new(account.features(), cx);
        let before = Instant::now();
        listener.learns("ada");
        listener.clicks("ada");
        listener.settles();
        let tell = |listener: &mut Listener, asked| {
            listener.follows.update(listener.deck.cx, |follows, cx| {
                follows.tell("ada", Follow::No, asked, cx)
            });
        };

        tell(&mut listener, before);
        assert_eq!(listener.follows("ada"), Some(true));
        std::thread::sleep(Duration::from_millis(1));
        tell(&mut listener, Instant::now());
        assert_eq!(listener.follows("ada"), Some(false));
    }

    #[gpui::test]
    fn the_follower_count_moves_with_the_click(cx: &mut TestAppContext) {
        let account = Account::new(&["bo"]);
        let mut listener = Listener::new(account.features(), cx);
        let count = |listener: &mut Listener, id: &str, follow| {
            let user = UserDetail {
                followers: Some(10),
                follow,
                ..UserDetail::default()
            };
            let follows = listener.follows.clone();
            listener
                .deck
                .cx
                .read_entity(&follows, |follows, cx| follows.followers(id, &user, cx))
        };
        for (id, follow, moved) in [("ada", Follow::No, 11), ("bo", Follow::Yes, 9)] {
            listener.learns(id);
            assert_eq!(count(&mut listener, id, follow), Some(10));
            listener.clicks(id);
            assert_eq!(count(&mut listener, id, follow), Some(moved));
        }
    }
}
