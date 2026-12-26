use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gpui::{App, Context, Entity, Task};
use music::features::SongArrival;
use music::{Arrival, Shape, SideId, Track};

use super::{SidePart, SideShelf, SideShelves};
use crate::library::SideHeart;
use crate::playback::SideLikesRead;
use crate::side_songs::{self, Manner};
use crate::snapshot::{KeptHeart, KeptHearts};
use crate::{Library, Shelf, SideTrouble, Sonora};

pub const LIKES_ROUND: usize = 2_000;
const STEP: usize = 50;
const SWEPT: i64 = 7 * 24 * 60 * 60;
const RECENT: Duration = Duration::from_secs(2 * 60);
const KEEP_AFTER: Duration = Duration::from_secs(1);

pub type Age = (Option<i64>, Reverse<(usize, usize)>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HeartStage {
    Pressed,
    Kept,
    Undone,
    Told,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Row {
    track: Track,
    seen: Option<i64>,
}

impl Row {
    fn id(&self) -> &str {
        native(&self.track)
    }
}

fn native(track: &Track) -> &str {
    let side = track.id.as_ref().and_then(|id| id.side());
    side.map_or("", |side| &side.id)
}

#[derive(Clone)]
struct Taken {
    row: Row,
    at: usize,
    before: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
struct Pass {
    from: Option<String>,
    cursor: usize,
    whole: bool,
    room: usize,
}

#[derive(Default)]
pub(super) struct Hearts {
    rows: Vec<Row>,
    bottom: Option<String>,
    known: bool,
    swept: Option<i64>,
    read_at: Option<Instant>,
    pass: Option<Pass>,
    edits: HashMap<String, (bool, Instant)>,
    undo: HashMap<String, Option<Taken>>,
    pub(super) reading: Option<Task<()>>,
    keeping: Option<Task<()>>,
}

#[derive(Clone, Copy)]
struct Clock {
    now: Instant,
    unix: i64,
}

impl Clock {
    fn of(cx: &App) -> Self {
        let unix = SystemTime::now().duration_since(UNIX_EPOCH);
        Self {
            now: cx.background_executor().now(),
            unix: unix.unwrap_or_default().as_secs() as i64,
        }
    }
}

impl Hearts {
    pub(super) fn due(&self, now: Instant) -> bool {
        self.pass.is_some()
            || self.read_at.is_none_or(|at| now >= at + super::FRESH)
            || self.unfinished()
    }

    fn unfinished(&self) -> bool {
        self.bottom.is_some() && self.rows.len() < LIKES_ROUND
    }

    pub(super) fn has_more(&self) -> bool {
        self.bottom.is_some() && !self.unfinished()
    }

    pub(super) fn age_out(&mut self) {
        self.read_at = None;
        self.swept = None;
        self.pass = None;
    }

    fn begin(&mut self, clock: Clock) {
        let whole = self.swept.is_none_or(|at| clock.unix - at >= SWEPT);
        self.pass = Some(Pass {
            from: None,
            cursor: 0,
            whole,
            room: LIKES_ROUND,
        });
    }

    fn deepen(&mut self, room: usize) {
        self.pass = self.bottom.clone().map(|from| Pass {
            from: Some(from),
            cursor: self.rows.len(),
            whole: true,
            room,
        });
    }

    fn next(&mut self, clock: Clock) -> Option<Option<String>> {
        if self.pass.is_none() {
            match self.read_at.is_none_or(|at| clock.now >= at + super::FRESH) {
                true => self.begin(clock),
                false if self.unfinished() => self.deepen(LIKES_ROUND - self.rows.len()),
                false => {}
            }
        }
        self.pass.as_ref().map(|pass| pass.from.clone())
    }

    fn recently(&self, id: &str, liked: bool, now: Instant) -> bool {
        let waits = self.undo.get(id);
        let edit = self.edits.get(id);
        waits.is_some_and(|taken| taken.is_none() == liked)
            || edit.is_some_and(|(told, at)| *told == liked && now < *at + RECENT)
    }

    fn take_in(&mut self, page: Vec<Track>, next: Option<String>, clock: Clock) {
        let Some(mut pass) = self.pass.take() else {
            return;
        };
        let next = next.filter(|next| Some(next) != pass.from.as_ref());
        let step = page.len().max(STEP);
        let tail = self.rows.split_off(pass.cursor.min(self.rows.len()));
        let mut held: HashSet<String> = self.rows.iter().map(|row| row.id().to_owned()).collect();
        let page: Vec<Track> = page
            .into_iter()
            .filter(|track| !self.recently(native(track), false, clock.now))
            .filter(|track| held.insert(native(track).to_owned()))
            .collect();

        let places: HashMap<&str, usize> = tail
            .iter()
            .enumerate()
            .map(|(at, row)| (row.id(), at))
            .collect();
        let known: Vec<Option<usize>> = page
            .iter()
            .map(|track| places.get(native(track)).copied())
            .collect();
        let reach = known.iter().flatten().max().copied();
        let last_known = known.iter().rposition(Option::is_some);
        let met = known.last().copied().flatten().is_some();
        let above = self.known && !tail.is_empty();

        let mut old: HashMap<String, Row> = HashMap::new();
        let (mut fresh, mut rest) = (Vec::new(), Vec::new());
        let listed: HashSet<&str> = page.iter().map(native).collect();
        for (at, row) in tail.into_iter().enumerate() {
            let gone = next.is_none() || reach.is_some_and(|reach| at <= reach);
            if listed.contains(row.id()) {
                old.insert(row.id().to_owned(), row);
            } else if self.recently(row.id(), true, clock.now) {
                fresh.push(row);
            } else if !gone {
                rest.push(row);
            }
        }
        for (at, mut track) in page.into_iter().enumerate() {
            let new = above && last_known.is_none_or(|last| at < last);
            let seen = match old.remove(native(&track)) {
                Some(row) => {
                    track.added_at = track.added_at.or(row.track.added_at);
                    row.seen
                }
                None => (new && track.added_at.is_none()).then_some(clock.unix),
            };
            fresh.push(Row { track, seen });
        }

        pass.cursor = self.rows.len() + fresh.len();
        pass.room = pass.room.saturating_sub(step);
        self.rows.append(&mut fresh);
        let deepest = rest.is_empty();
        self.rows.append(&mut rest);
        self.known = true;
        if deepest {
            self.bottom.clone_from(&next);
        }
        let done = next.is_none() || (met && !pass.whole) || pass.room == 0;
        if done {
            self.read_at = Some(clock.now);
            if pass.whole {
                self.swept = Some(clock.unix);
            }
            return;
        }
        pass.from = next;
        self.pass = Some(pass);
    }

    fn lose_the_thread(&mut self) {
        if self.pass.take().is_some_and(|pass| pass.from.is_some()) {
            self.swept = None;
            self.read_at = None;
            self.bottom = None;
        }
    }

    fn press(&mut self, mut track: Track, liked: bool, clock: Clock) {
        let id = native(&track).to_owned();
        let place = self.rows.iter().position(|row| row.id() == id);
        self.edits.insert(id.clone(), (liked, clock.now));
        match (liked, place) {
            (true, None) => {
                track.added_at = Some(clock.unix);
                track.meta.edit(|meta| meta.added_by = None);
                self.rows.insert(0, Row { track, seen: None });
                self.shift(0, 1);
                self.undo.insert(id, None);
            }
            (false, Some(at)) => {
                let row = self.rows.remove(at);
                self.shift(at, -1);
                let before = self.rows.get(at).map(|row| row.id().to_owned());
                self.undo.insert(id, Some(Taken { row, at, before }));
            }
            _ => {}
        }
    }

    fn undo(&mut self, id: &str) {
        self.edits.remove(id);
        match self.undo.remove(id) {
            Some(Some(taken)) => {
                let at = Self::put_in(&mut self.rows, taken);
                self.shift(at, 1);
            }
            Some(None) => {
                self.drop_row(id);
            }
            None => {}
        }
    }

    fn drop_row(&mut self, id: &str) -> bool {
        let Some(at) = self.rows.iter().position(|row| row.id() == id) else {
            return false;
        };
        self.rows.remove(at);
        self.shift(at, -1);
        true
    }

    fn keep(&mut self, id: &str, liked: bool, now: Instant) {
        self.undo.remove(id);
        self.edits.retain(|_, (_, at)| now < *at + RECENT);
        self.edits.insert(id.to_owned(), (liked, now));
    }

    fn shift(&mut self, at: usize, by: isize) {
        if let Some(pass) = self.pass.as_mut().filter(|pass| at < pass.cursor) {
            pass.cursor = pass.cursor.saturating_add_signed(by);
        }
    }

    fn ages(&self, service: usize) -> Vec<Age> {
        let own = |row: &Row| row.track.added_at.or(row.seen);
        aged(self.rows.iter().map(own), service)
    }

    pub(super) fn restore(&mut self, kept: KeptHearts, slot: &str) {
        let rows = kept.rows.into_iter();
        self.rows = rows
            .map(|row| Row {
                track: row.track,
                seen: row.seen,
            })
            .filter(|row| {
                let side = row.track.id.as_ref().and_then(|id| id.side());
                side.is_some_and(|side| *side.slot == *slot)
            })
            .collect();
        music::share_text(self.rows.iter_mut().map(|row| &mut row.track));
        self.bottom = kept.bottom;
        self.swept = kept.swept;
        self.known = true;
    }

    fn put_in(rows: &mut Vec<Row>, taken: Taken) -> usize {
        let next = |id: String| rows.iter().position(|row| row.id() == id);
        let next = taken.before.and_then(next);
        let at = next.unwrap_or_else(|| taken.at.min(rows.len()));
        rows.insert(at, taken.row);
        at
    }

    fn kept(&self, owner: String, parting: bool) -> KeptHearts {
        let mut rows = self.rows.clone();
        for taken in self.undo.values().flatten().filter(|_| !parting) {
            Self::put_in(&mut rows, taken.clone());
        }
        let rows = rows.into_iter().map(|row| KeptHeart {
            track: row.track,
            seen: row.seen,
        });
        KeptHearts {
            owner,
            rows: rows.collect(),
            bottom: self.bottom.clone(),
            swept: self.swept,
        }
    }
}

fn aged(newest_first: impl DoubleEndedIterator<Item = Option<i64>>, service: usize) -> Vec<Age> {
    let mut least = None;
    let mut ages: Vec<Option<i64>> = newest_first
        .rev()
        .map(|own| {
            least = least.max(own);
            least
        })
        .collect();
    ages.reverse();
    let ages = ages.into_iter().enumerate();
    ages.map(|(at, age)| (age, Reverse((service, at))))
        .collect()
}

pub fn ages(tracks: &[Track], arrival: Option<Arrival>, service: usize) -> Vec<Age> {
    let own = |track: &Track| track.added_at;
    match arrival {
        Some(Arrival::NewestFirst) => aged(tracks.iter().map(own), service),
        Some(Arrival::OldestFirst) => {
            let mut ages = aged(tracks.iter().rev().map(own), service);
            ages.reverse();
            ages
        }
        None => {
            let tracks = tracks.iter().enumerate();
            tracks
                .map(|(at, track)| (track.added_at, Reverse((service, at))))
                .collect()
        }
    }
}

pub(super) struct Merged {
    main: Arc<Vec<Track>>,
    revision: usize,
    whole: Arc<Vec<Track>>,
}

fn joins(cx: &App) -> Option<(&SideShelves, Option<Arrival>)> {
    let sonora = cx.try_global::<Sonora>()?;
    let shelves = sonora.side_shelves.read(cx);
    let saved = sonora.library.read(cx).shape(Shelf::Streaming) == Shape::Saved;
    if !saved || shelves.liked.is_empty() {
        return None;
    }
    let session = sonora.session.read(cx);
    let arrival = session
        .features_of(Shelf::Streaming)
        .get::<SongArrival>()
        .map(|arrival| arrival.0);
    Some((shelves, arrival))
}

pub fn whole_liked(library: &Library, cx: &App) -> Option<Arc<Vec<Track>>> {
    let main = library.whole_favorites(Shelf::Streaming)?;
    Some(match joins(cx) {
        Some((shelves, arrival)) => shelves.merged(main, arrival),
        None => main,
    })
}

pub(crate) fn with_side_likes(main: Vec<Track>, cx: &App) -> Vec<Track> {
    match joins(cx) {
        Some((shelves, arrival)) => shelves.interleaved(&main, arrival),
        None => main,
    }
}

impl SideShelves {
    pub fn liked(&self) -> &[Track] {
        &self.liked
    }

    pub fn liked_ages(&self) -> &[Age] {
        &self.liked_ages
    }

    pub fn more_likes(&self) -> bool {
        self.shelves.iter().any(|shelf| shelf.hearts.has_more())
    }

    pub fn read_more_likes(&mut self, cx: &mut Context<Self>) {
        let mut slots = Vec::new();
        for shelf in &mut self.shelves {
            if shelf.hearts.has_more() && shelf.hearts.reading.is_none() {
                shelf.hearts.deepen(LIKES_ROUND);
                slots.push(shelf.seat.slot);
            }
        }
        for slot in slots {
            self.read_likes(slot, Manner::Quiet, cx);
        }
    }

    fn interleaved(&self, main: &[Track], arrival: Option<Arrival>) -> Vec<Track> {
        let ours = self.liked.iter().zip(self.liked_ages.iter().copied());
        let main = main.iter().zip(ages(main, arrival, 0));
        let mut rows: Vec<(&Track, Age)> = main.chain(ours).collect();
        rows.sort_by(|(_, a), (_, b)| b.cmp(a));
        rows.into_iter().map(|(track, _)| track.clone()).collect()
    }

    fn merged(&self, main: Arc<Vec<Track>>, arrival: Option<Arrival>) -> Arc<Vec<Track>> {
        let mut kept = self.merged.borrow_mut();
        if let Some(merged) = &*kept
            && Arc::ptr_eq(&merged.main, &main)
            && merged.revision == self.revision
        {
            return merged.whole.clone();
        }
        let whole = Arc::new(self.interleaved(&main, arrival));
        *kept = Some(Merged {
            main,
            revision: self.revision,
            whole: Arc::clone(&whole),
        });
        whole
    }

    pub(crate) fn follow_hearts(&mut self, library: &Entity<Library>, cx: &mut Context<Self>) {
        cx.subscribe(library, |this, _, heart: &SideHeart, cx| {
            this.hear(heart, cx)
        })
        .detach();
        cx.on_app_quit(|this, _| {
            this.write_pressed();
            std::future::ready(())
        })
        .detach();
    }

    fn write_pressed(&mut self) {
        for shelf in &self.shelves {
            let hearts = &shelf.hearts;
            if hearts.known
                && (hearts.keeping.is_some() || !hearts.undo.is_empty())
                && let Some(owner) = shelf.owner.clone()
            {
                let kept = hearts.kept(owner, true);
                self.snapshots.keep_hearts(shelf.seat.slot, &kept);
            }
        }
    }

    fn settle_soon(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.settling, true) {
            return;
        }
        let shelves = cx.weak_entity();
        cx.defer(move |cx| {
            shelves
                .update(cx, |this, cx| {
                    this.settling = false;
                    this.settle(cx);
                })
                .ok();
        });
    }

    fn hear(&mut self, heart: &SideHeart, cx: &mut Context<Self>) {
        let Some(song) = heart.track.id.as_ref().and_then(|id| id.side()) else {
            return;
        };
        let clock = Clock::of(cx);
        let mut shelves = self.shelves.iter_mut();
        let Some(shelf) =
            shelves.find(|shelf| *shelf.seat.slot == *song.slot && shelf.reign == heart.reign)
        else {
            return;
        };
        let (slot, hearts) = (shelf.seat.slot, &mut shelf.hearts);
        match heart.stage {
            HeartStage::Pressed => hearts.press(heart.track.clone(), heart.liked, clock),
            HeartStage::Undone => {
                hearts.undo(&song.id);
                self.keep_hearts(slot, cx);
            }
            HeartStage::Kept => {
                hearts.keep(&song.id, heart.liked, clock.now);
                return self.keep_hearts(slot, cx);
            }
            HeartStage::Told => {
                if !hearts.drop_row(&song.id) {
                    return;
                }
                self.keep_hearts(slot, cx);
            }
        }
        self.settle_soon(cx);
    }

    pub(super) fn read_likes(
        &mut self,
        slot: &'static str,
        manner: Manner,
        cx: &mut Context<Self>,
    ) {
        let session = self.session.clone();
        let Some(shelf) = self.shelves.iter_mut().find(|it| it.seat.slot == slot) else {
            return;
        };
        let reign = shelf.reign;
        shelf.hearts.reading = Some(cx.spawn(async move |this, cx| {
            let mut manner = manner;
            while let Ok(Some(from)) = this.update(cx, |this, cx| this.next_likes(slot, reign, cx))
            {
                let read = side_songs::likes_from(&session, slot, from, manner, reign, cx).await;
                manner = Manner::Quiet;
                this.update(cx, |this, cx| this.land_likes(slot, reign, read, cx))
                    .ok();
            }
        }));
        cx.notify();
    }

    fn held(&mut self, slot: &str, reign: u64) -> Option<&mut SideShelf> {
        let mut shelves = self.shelves.iter_mut();
        shelves.find(|shelf| shelf.seat.slot == slot && shelf.reign == reign)
    }

    fn next_likes(
        &mut self,
        slot: &'static str,
        reign: u64,
        cx: &mut Context<Self>,
    ) -> Option<Option<String>> {
        let clock = Clock::of(cx);
        let shelf = self.held(slot, reign)?;
        let next = match shelf.trouble(SidePart::Likes) {
            Some(_) => None,
            None => shelf.hearts.next(clock),
        };
        if next.is_none() {
            shelf.hearts.reading = None;
            cx.notify();
        }
        next
    }

    fn land_likes(
        &mut self,
        slot: &'static str,
        reign: u64,
        read: Result<(Vec<Track>, Option<String>), SideTrouble>,
        cx: &mut Context<Self>,
    ) {
        let clock = Clock::of(cx);
        let session = self.session.read(cx);
        let ours = session.side_eligible(slot) && session.side_reign(slot) == reign;
        let owner = session.side(slot).map(|live| live.profile.id.clone());
        let Some(shelf) = self.held(slot, reign).filter(|_| ours) else {
            return;
        };
        match read {
            Ok((page, next)) => {
                let page = placed(page, slot);
                let songs = page.iter().filter_map(|track| track.id.as_ref());
                let songs: Vec<SideId> = songs.filter_map(|id| id.side().cloned()).collect();
                shelf.owner = owner;
                shelf.hearts.take_in(page, next, clock);
                cx.emit(SideLikesRead {
                    slot: slot.into(),
                    reign,
                    songs,
                });
                self.keep_hearts(slot, cx);
            }
            Err(trouble) => {
                if trouble == SideTrouble::Unplayable {
                    shelf.hearts.lose_the_thread();
                }
                shelf.fail(SidePart::Likes, trouble, clock.now);
            }
        }
        match self.held {
            true => {
                self.waiting = true;
                cx.notify();
            }
            false => self.settle(cx),
        }
    }

    fn keep_hearts(&mut self, slot: &'static str, cx: &mut Context<Self>) {
        let Some(shelf) = self.shelves.iter_mut().find(|it| it.seat.slot == slot) else {
            return;
        };
        shelf.hearts.keeping = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(KEEP_AFTER).await;
            this.update(cx, |this, _| {
                let mut shelves = this.shelves.iter_mut();
                let shelf = shelves.find(|shelf| shelf.seat.slot == slot);
                let Some(shelf) = shelf.filter(|shelf| shelf.hearts.known) else {
                    return;
                };
                shelf.hearts.keeping = None;
                let Some(owner) = shelf.owner.clone() else {
                    return;
                };
                let kept = shelf.hearts.kept(owner, false);
                let snapshots = this.snapshots.clone();
                drop(
                    this.io
                        .spawn_blocking(move || snapshots.keep_hearts(slot, &kept)),
                );
            })
            .ok();
        }));
    }

    pub(super) fn settle_likes(&mut self) {
        let shelves = || self.shelves.iter().enumerate();
        self.liked = shelves()
            .flat_map(|(_, shelf)| shelf.hearts.rows.iter().map(|row| row.track.clone()))
            .collect();
        self.liked_ages = shelves()
            .flat_map(|(at, shelf)| shelf.hearts.ages(at + 2))
            .collect();
        self.revision += 1;
    }
}

fn placed(tracks: Vec<Track>, slot: &str) -> Vec<Track> {
    let own = |track: &Track| track.provider_id().is_some_and(|id| !id.is_empty());
    let tracks = tracks.into_iter().filter(own);
    tracks.map(|track| track.into_side(slot)).collect()
}

#[cfg(test)]
mod tests;
