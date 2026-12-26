use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use gpui::{App, Context, Entity, EventEmitter, Task};
use music::features::LikesRead;
use music::{Shape, SideId, Track, TrackId};
use tokio::sync::oneshot;

use super::{Family, Gone, HeldAccount, HeldBack, Library, Removed, Shelf, Subject, finish_save};
use crate::playback::SideLikesRead;
use crate::side_shelves::HeartStage;
use crate::side_songs::{self, Manner};
use crate::snapshot::KeptLikes;
use crate::{Outcome, Playback, PlaybackState, SideShelves, SideTrouble, Target, Toast, Toasts};

const FRESH: Duration = Duration::from_secs(60 * 60);
const MISSED: Duration = Duration::from_secs(10 * 60);
const RECENT: Duration = Duration::from_secs(2 * 60);
const LISTENED: Duration = Duration::from_secs(3);
const KEEP_AFTER: Duration = Duration::from_secs(1);

pub(crate) struct SideHeart {
    pub track: Track,
    pub liked: bool,
    pub reign: u64,
    pub stage: HeartStage,
}

impl EventEmitter<SideHeart> for Library {}

#[derive(Default)]
pub(super) struct Beside {
    accounts: HashMap<&'static str, Account>,
    reigns: HashMap<&'static str, u64>,
    explained: HashSet<&'static str>,
    playing: Option<TrackId>,
    listening: Option<Task<()>>,
    unchecked: Option<Press>,
}

#[derive(Default)]
struct Account {
    reign: u64,
    owner: Option<String>,
    liked: HashSet<String>,
    whole: bool,
    listed: Option<Instant>,
    asked: HashMap<String, Instant>,
    missed: Option<Instant>,
    edits: HashMap<String, (bool, Instant)>,
    pressed: HashMap<String, Before>,
    requests: HashMap<TrackId, Task<()>>,
    reading: Option<Task<()>>,
    _restoring: Option<Task<()>>,
    keeping: Option<Task<()>>,
}

struct Before {
    liked: bool,
    edit: Option<(bool, Instant)>,
}

struct Press {
    track: Track,
    song: SideId,
    liked: bool,
    manner: Manner,
}

impl Account {
    fn mark(&mut self, id: &str, liked: bool) {
        match liked {
            true => self.liked.insert(id.to_owned()),
            false => self.liked.remove(id),
        };
    }

    fn set(&mut self, id: &str, liked: bool, now: Instant) {
        self.mark(id, liked);
        self.edits.insert(id.to_owned(), (liked, now));
    }

    fn press(&mut self, id: &str, liked: bool, now: Instant) {
        let before = Before {
            liked: self.liked.contains(id),
            edit: self.edits.get(id).copied(),
        };
        self.pressed.insert(id.to_owned(), before);
        self.set(id, liked, now);
    }

    fn put_back(&mut self, id: &str) {
        let Some(before) = self.pressed.remove(id) else {
            return;
        };
        self.mark(id, before.liked);
        match before.edit {
            Some(edit) => self.edits.insert(id.to_owned(), edit),
            None => self.edits.remove(id),
        };
    }

    fn knows(&self, id: &str) -> bool {
        self.whole
            || self.liked.contains(id)
            || self.asked.contains_key(id)
            || self.edits.contains_key(id)
    }

    fn fresh(&self, id: &str, now: Instant) -> bool {
        let within = |at: Option<&Instant>, long| at.is_some_and(|at| now < *at + long);
        within(self.listed.as_ref(), FRESH)
            || within(self.asked.get(id), FRESH)
            || within(self.missed.as_ref(), MISSED)
    }

    fn doubt(&mut self, id: &str) {
        self.asked.remove(id);
        self.edits.remove(id);
        self.listed = None;
        self.whole = false;
    }

    fn learn(&mut self, asked: &str, read: LikesRead, now: Instant) {
        self.missed = None;
        for (id, before) in &mut self.pressed {
            let told = match &read {
                LikesRead::Song(liked) => (id == asked).then_some(*liked),
                LikesRead::All(ids) => Some(ids.contains(id)),
                LikesRead::Newest(ids) => ids.contains(id).then_some(true),
            };
            if let Some(liked) = told {
                *before = Before { liked, edit: None };
            }
        }
        match read {
            LikesRead::Song(liked) => {
                self.mark(asked, liked);
                self.asked.insert(asked.to_owned(), now);
            }
            LikesRead::All(ids) => {
                self.liked = ids.into_iter().collect();
                self.whole = true;
                self.listed = Some(now);
            }
            LikesRead::Newest(ids) => {
                self.liked.extend(ids);
                self.whole = false;
                self.listed = Some(now);
            }
        }
        self.edits.retain(|_, (_, at)| now < *at + RECENT);
        for (id, (liked, _)) in &self.edits {
            match liked {
                true => self.liked.insert(id.clone()),
                false => self.liked.remove(id),
            };
        }
    }
}

impl Beside {
    pub(super) fn holds(&self, song: &SideId) -> bool {
        self.accounts
            .get(&*song.slot)
            .is_some_and(|account| account.liked.contains(&song.id))
    }

    pub(super) fn asks(&self, id: &TrackId) -> bool {
        id.side()
            .and_then(|song| self.accounts.get(&*song.slot))
            .is_some_and(|account| account.requests.contains_key(id))
    }

    fn account(&mut self, slot: &str) -> Option<&mut Account> {
        self.accounts.get_mut(slot)
    }
}

impl Library {
    pub fn follow(&mut self, playback: &Entity<Playback>, cx: &mut Context<Self>) {
        cx.observe(playback, |this, playback, cx| this.listen(&playback, cx))
            .detach();
        cx.subscribe(playback, |this, _, read: &SideLikesRead, cx| {
            this.learn_likes(read, cx)
        })
        .detach();
    }

    pub(crate) fn learn_from(&mut self, shelves: &Entity<SideShelves>, cx: &mut Context<Self>) {
        cx.subscribe(shelves, |this, _, read: &SideLikesRead, cx| {
            this.learn_likes(read, cx)
        })
        .detach();
    }

    pub fn takes_heart(&self, id: &TrackId, cx: &App) -> bool {
        match id {
            TrackId::Provider(_) | TrackId::Local(_) => true,
            TrackId::Station(_) => false,
            TrackId::Side(song) => {
                self.beside.accounts.contains_key(&*song.slot)
                    && self.session.read(cx).side_held(&song.slot)
            }
        }
    }

    pub fn knows_heart(&self, id: &TrackId) -> bool {
        id.side().is_none_or(|song| {
            let account = self.beside.accounts.get(&*song.slot);
            account.is_some_and(|account| account.knows(&song.id))
        })
    }

    pub(super) fn tend_beside(&mut self, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        let seats: Vec<_> = session
            .side_slots()
            .map(|slot| {
                let owner = session.side(slot).map(|live| live.profile.id.clone());
                let reign = session.paces.reign(slot);
                (slot, session.side_held(slot), reign, owner)
            })
            .collect();
        for (slot, held, reign, owner) in seats {
            let seen = self.beside.reigns.insert(slot, reign).unwrap_or_default();
            let known = self.beside.accounts.get(slot);
            let known = known.and_then(|account| account.owner.as_ref());
            let another = known.zip(owner.as_ref()).is_some_and(|(a, b)| a != b);
            if seen != reign || another {
                self.drop_beside(slot, cx);
                let snapshots = self.snapshots.clone();
                drop(self.io.spawn_blocking(move || snapshots.forget_likes(slot)));
            } else if !held {
                self.drop_beside(slot, cx);
            }
            if !held {
                continue;
            }
            if !self.beside.accounts.contains_key(slot) {
                let restoring = (seen == reign && !another).then(|| self.recall_likes(slot, cx));
                let account = Account {
                    reign,
                    _restoring: restoring,
                    ..Account::default()
                };
                self.beside.accounts.insert(slot, account);
                cx.notify();
            }
            if let Some(account) = self.beside.account(slot)
                && account.owner.is_none()
            {
                account.owner = owner;
            }
        }
    }

    pub(super) fn toggle_beside(
        &mut self,
        track: Track,
        announce: bool,
        completion: Option<oneshot::Sender<bool>>,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = track.id.clone() else {
            return finish_save(completion, false);
        };
        if self.take_back(&id, cx) {
            return finish_save(completion, true);
        }
        let liked = !self.saved(&id);
        self.like_beside(track, liked, announce, completion, cx);
    }

    pub(super) fn save_beside(&mut self, tracks: Vec<Track>, liked: bool, cx: &mut Context<Self>) {
        for track in tracks {
            let Some(id) = track.id.clone() else {
                continue;
            };
            if (liked && self.take_back(&id, cx)) || self.saved(&id) == liked {
                continue;
            }
            self.like_beside(track, liked, true, None, cx);
        }
    }

    pub(super) fn take_back(&mut self, id: &TrackId, cx: &mut Context<Self>) -> bool {
        let key = Subject::Track(id.clone());
        let taken = self.release(Family::SavedTracks, &key, false);
        if taken {
            self.withdraw(Family::SavedTracks, &HashSet::from([key]), cx);
        }
        taken
    }

    pub(super) fn like_beside(
        &mut self,
        track: Track,
        liked: bool,
        announce: bool,
        completion: Option<oneshot::Sender<bool>>,
        cx: &mut Context<Self>,
    ) {
        let press = track.id.as_ref().and_then(|id| id.side().cloned());
        let press = press.map(|song| Press {
            track,
            song,
            liked,
            manner: Manner::Pressed,
        });
        match press {
            Some(press) => self.press_beside(press, announce, completion, cx),
            None => finish_save(completion, false),
        }
    }

    fn press_beside(
        &mut self,
        press: Press,
        announce: bool,
        completion: Option<oneshot::Sender<bool>>,
        cx: &mut Context<Self>,
    ) {
        let id = TrackId::from(press.song.clone());
        if !self.takes_heart(&id, cx) || self.beside.asks(&id) {
            return finish_save(completion, false);
        }
        let now = cx.background_executor().now();
        let paces = &self.session.read(cx).paces;
        let resting = paces.resting(&press.song.slot, now);
        if let Some(trouble) = resting.filter(|_| press.manner != Manner::Checked) {
            self.tell_refused(press, trouble, cx);
            return finish_save(completion, false);
        }
        let wait = (announce && !press.liked).then(|| {
            let (go, wait) = oneshot::channel();
            let key = (Family::SavedTracks, Subject::Track(id.clone()));
            let account =
                HeldAccount::Beside(side_songs::unlike_now(self.session.read(cx), &press.song));
            self.held_back.insert(key, HeldBack { go, account });
            let sweep = self.gather(Family::SavedTracks, cx);
            self.answer(sweep, Some(Gone::SavedTrack(press.track.clone())), cx);
            wait
        });
        let Some(account) = self.beside.account(&press.song.slot) else {
            return finish_save(completion, false);
        };
        let reign = account.reign;
        account.press(&press.song.id, press.liked, now);
        cx.emit(SideHeart {
            track: press.track.clone(),
            liked: press.liked,
            reign,
            stage: HeartStage::Pressed,
        });
        let session = self.session.clone();
        let asked = id.clone();
        let task = cx.spawn(async move |this, cx| {
            let go = match wait {
                Some(wait) => wait.await.unwrap_or(false),
                None => true,
            };
            let answer = match go {
                true => {
                    let song = press.song.clone();
                    let sent =
                        side_songs::like(&session, song, press.liked, reign, press.manner, cx);
                    Some(sent.await)
                }
                false => None,
            };
            this.update(cx, |this, cx| {
                let succeeded = matches!(answer, Some(Ok(())));
                this.answered_beside(press, &asked, answer, cx);
                finish_save(completion, succeeded);
                this.schedule_notify(cx);
            })
            .ok();
        });
        if let Some(account) = id.side().and_then(|song| self.beside.account(&song.slot)) {
            account.requests.insert(id, task);
        }
        cx.notify();
    }

    fn answered_beside(
        &mut self,
        press: Press,
        id: &TrackId,
        answer: Option<Result<(), SideTrouble>>,
        cx: &mut Context<Self>,
    ) {
        let now = cx.background_executor().now();
        let Some(account) = self.beside.account(&press.song.slot) else {
            return;
        };
        account.requests.remove(id);
        cx.emit(SideHeart {
            track: press.track.clone(),
            liked: press.liked,
            reign: account.reign,
            stage: match answer {
                Some(Ok(())) => HeartStage::Kept,
                Some(Err(_)) | None => HeartStage::Undone,
            },
        });
        let song = &press.song.id;
        match answer {
            Some(Ok(())) => {
                account.pressed.remove(song);
                account.set(song, press.liked, now);
                if press.liked {
                    self.explain_beside(&press.song.slot, cx);
                }
                self.keep_likes(&press.song.slot, cx);
            }
            None => account.put_back(song),
            Some(Err(trouble)) => {
                account.put_back(song);
                if trouble == SideTrouble::Unreachable {
                    account.doubt(song);
                }
                self.tell_refused(press, trouble, cx);
            }
        }
    }

    fn explain_beside(&mut self, slot: &str, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        let Some((slot, name)) = session.side_slots().find_map(|known| {
            let name = session.service_at(known)?;
            (known == slot).then_some((known, name))
        }) else {
            return;
        };
        if self.beside.explained.insert(slot) {
            let toast = Toast::new(Outcome::Done, "side-liked").name(name);
            let toast = match self.shape(Shelf::Streaming) {
                Shape::Saved => toast
                    .note("side-liked-note")
                    .open("side-liked-open", Target::Liked),
                Shape::Catalog(_) => toast.note("side-liked-note-there"),
            };
            Toasts::post(toast, cx);
        }
    }

    fn tell_refused(&mut self, press: Press, trouble: SideTrouble, cx: &mut Context<Self>) {
        let session = self.session.read(cx);
        let name = session.service_at(&press.song.slot).unwrap_or_default();
        let key = match press.liked {
            true => "side-like-failed",
            false => "side-unlike-failed",
        };
        let toast = Toast::new(Outcome::Failed, key).name(name);
        let toast = match trouble {
            SideTrouble::Unplayable => toast,
            trouble => toast.note(trouble.key()),
        };
        let toast = match trouble {
            SideTrouble::Lapsed => toast.open("toast-sign-in", Target::ProviderSettings),
            SideTrouble::Checked => {
                self.beside.unchecked = Some(Press {
                    manner: Manner::Checked,
                    ..press
                });
                let library = cx.weak_entity();
                toast.action("side-like-check", move |cx| {
                    library
                        .update(cx, |this, cx| {
                            if let Some(press) = this.beside.unchecked.take() {
                                this.press_beside(press, false, None, cx);
                            }
                        })
                        .ok();
                })
            }
            _ => toast,
        };
        Toasts::post(toast, cx);
    }

    pub(super) fn services_beside(&self, gone: &[Removed], cx: &App) -> Option<String> {
        let session = self.session.read(cx);
        let mut names: Vec<&str> = Vec::new();
        for removed in gone {
            let name = session.service_at(removed.gone.beside()?)?;
            if !names.contains(&name) {
                names.push(name);
            }
        }
        Some(names.join(", "))
    }

    fn drop_beside(&mut self, slot: &str, cx: &mut Context<Self>) {
        let Some(account) = self.beside.accounts.remove(slot) else {
            return;
        };
        let unchecked = &mut self.beside.unchecked;
        unchecked.take_if(|press| *press.song.slot == *slot);
        let waiting: HashSet<Subject> = account
            .requests
            .into_keys()
            .map(Subject::Track)
            .filter(|key| self.release(Family::SavedTracks, key, false))
            .collect();
        if !waiting.is_empty() {
            self.withdraw(Family::SavedTracks, &waiting, cx);
        }
        cx.notify();
    }

    fn listen(&mut self, playback: &Entity<Playback>, cx: &mut Context<Self>) {
        let playback = playback.read(cx);
        let playing = match playback.state() {
            PlaybackState::Playing => playback.track().and_then(|track| track.id.as_ref()),
            _ => None,
        };
        let playing = playing.filter(|id| id.side().is_some());
        if playing == self.beside.playing.as_ref() {
            return;
        }
        self.beside.playing = playing.cloned();
        self.beside.listening = playing.and_then(|id| id.side().cloned()).map(|song| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(LISTENED).await;
                this.update(cx, |this, cx| this.ask_beside(song, cx)).ok();
            })
        });
    }

    fn ask_beside(&mut self, song: SideId, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let session = self.session.read(cx);
        let ready =
            session.side(&song.slot).is_some() && session.paces.resting(&song.slot, now).is_none();
        let Some(account) = self.beside.account(&song.slot) else {
            return;
        };
        if !ready || account.fresh(&song.id, now) {
            return;
        }
        let session = self.session.clone();
        let reign = account.reign;
        account.reading = Some(cx.spawn(async move |this, cx| {
            let read = side_songs::read_likes(&session, song.clone(), reign, cx).await;
            this.update(cx, |this, cx| {
                let now = cx.background_executor().now();
                let Some(account) = this.beside.account(&song.slot) else {
                    return;
                };
                match read {
                    Ok(read) => {
                        account.learn(&song.id, read, now);
                        if account.knows(&song.id) && !account.liked.contains(&song.id) {
                            let track = Track {
                                id: Some(TrackId::from(song.clone())),
                                ..Track::default()
                            };
                            cx.emit(SideHeart {
                                track,
                                liked: false,
                                reign,
                                stage: HeartStage::Told,
                            });
                        }
                        this.keep_likes(&song.slot, cx);
                        cx.notify();
                    }
                    Err(_) => account.missed = Some(now),
                }
            })
            .ok();
        }));
    }

    fn learn_likes(&mut self, read: &SideLikesRead, cx: &mut Context<Self>) {
        let Some(account) = self.beside.account(&read.slot) else {
            return;
        };
        if account.reign != read.reign {
            return;
        }
        let now = cx.background_executor().now();
        for song in &read.songs {
            let taken_back = account
                .edits
                .get(&song.id)
                .is_some_and(|(liked, at)| !liked && now < *at + RECENT);
            if *song.slot == *read.slot && !taken_back {
                account.liked.insert(song.id.clone());
            }
        }
        self.keep_likes(&read.slot, cx);
        cx.notify();
    }

    fn recall_likes(&self, slot: &'static str, cx: &mut Context<Self>) -> Task<()> {
        let snapshots = self.snapshots.clone();
        let read = self.io.spawn_blocking(move || snapshots.likes(slot));
        cx.spawn(async move |this, cx| {
            let Some(kept) = read.await.ok().flatten() else {
                return;
            };
            this.update(cx, |this, cx| {
                let Some(account) = this.beside.account(slot) else {
                    return;
                };
                let other = account.owner.as_ref().is_some_and(|it| *it != kept.owner);
                if other || account.whole {
                    return;
                }
                account.owner = Some(kept.owner);
                let edited = &account.edits;
                let kept = kept.liked.into_iter();
                let kept: Vec<_> = kept.filter(|id| !edited.contains_key(id)).collect();
                account.liked.extend(kept);
                this.tend_beside(cx);
                cx.notify();
            })
            .ok();
        })
    }

    fn keep_likes(&mut self, slot: &str, cx: &mut Context<Self>) {
        let named = self.session.read(cx).side_slots().find(|it| *it == slot);
        let Some((slot, account)) = named.zip(self.beside.account(slot)) else {
            return;
        };
        account.keeping = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(KEEP_AFTER).await;
            this.update(cx, |this, _| {
                let Some(account) = this.beside.account(slot) else {
                    return;
                };
                let Some(owner) = account.owner.clone() else {
                    return;
                };
                let liked: Vec<String> = account.liked.iter().cloned().collect();
                let snapshots = this.snapshots.clone();
                drop(this.io.spawn_blocking(move || {
                    snapshots.keep_likes(slot, KeptLikes { owner, liked })
                }));
            })
            .ok();
        }));
    }
}

#[cfg(test)]
mod tests;
