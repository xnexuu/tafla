use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use gpui::{Context, Task};
use music::{CoverOrigin, ItemId};
use tokio::sync::Semaphore;

use super::{Library, LibraryPart, Shelf};
use crate::mosaic;
use crate::snapshot::Kind;

static DRAWS: Semaphore = Semaphore::const_new(2);

#[derive(Default)]
pub(super) struct SongCovers {
    drawing: HashMap<ItemId, Drawing>,
    reading: HashMap<ItemId, Task<()>>,
    beneath: HashMap<ItemId, String>,
    resting: bool,
}

struct Drawing {
    stamp: u32,
    remote: bool,
    plain: Option<String>,
    _live: Arc<()>,
    _task: Task<()>,
}

pub(super) struct Missing {
    id: ItemId,
    stamp: u32,
    covers: Vec<String>,
    plain: Option<String>,
}

impl SongCovers {
    fn draws(&self, id: &ItemId, stamp: u32) -> bool {
        self.drawing
            .get(id)
            .is_some_and(|drawing| drawing.stamp == stamp)
    }

    fn forget(&mut self, id: &ItemId) {
        self.drawing.remove(id);
        self.beneath.remove(id);
    }
}

impl Library {
    pub(super) fn settle_song_covers(&mut self, only: Option<&ItemId>, cx: &mut Context<Self>) {
        for missing in self.adopt_song_covers(only) {
            self.draw_song_cover(missing, cx);
        }
    }

    pub(super) fn adopt_song_covers(&mut self, only: Option<&ItemId>) -> Vec<Missing> {
        let cache = mosaic::cache();
        let mut own = std::mem::take(&mut self.song_covers);
        let mut listed = HashSet::new();
        let mut found = Vec::new();
        let mut missing = Vec::new();
        for (index, row) in self.state(Shelf::Local).playlists().iter().enumerate() {
            if only.is_some_and(|only| row.id != *only) {
                continue;
            }
            let Some(covers) = row.cover_origin.songs() else {
                own.forget(&row.id);
                continue;
            };
            listed.insert(row.id.clone());
            let stamp = mosaic::stamp(covers);
            let kept = cache.cached(&row.id, stamp);
            if kept.is_some() || !own.draws(&row.id, stamp) {
                own.drawing.remove(&row.id);
            }
            let bare = matches!(row.cover_origin, CoverOrigin::Songs(_));
            match (kept, bare) {
                (Some(kept), true) => {
                    if row.cover.as_ref() != Some(&kept) {
                        found.push((index, Some(kept)));
                    }
                }
                (Some(kept), false) => {
                    own.beneath.insert(row.id.clone(), kept);
                }
                (None, true) if !own.draws(&row.id, stamp) => {
                    let shown = row.cover.as_ref().filter(|cover| cache.available(cover));
                    let plain = shown.or_else(|| covers.first()).cloned();
                    if plain != row.cover {
                        found.push((index, plain.clone()));
                    }
                    missing.push(Missing {
                        id: row.id.clone(),
                        stamp,
                        covers: covers.to_vec(),
                        plain,
                    });
                }
                (None, true) => {}
                (None, false) => {
                    own.beneath.remove(&row.id);
                }
            }
        }
        if only.is_none() {
            own.drawing.retain(|id, _| listed.contains(id));
            own.beneath.retain(|id, _| listed.contains(id));
        }
        self.song_covers = own;
        if !found.is_empty()
            && let Some(ready) = self.held_mut(Shelf::Local).ready_mut()
        {
            for (index, cover) in found {
                ready.playlists[index].cover = cover;
            }
        }
        missing
    }

    pub(super) fn follow_song_cover(
        &mut self,
        id: &ItemId,
        cover: Option<String>,
        origin: CoverOrigin,
        cx: &mut Context<Self>,
    ) {
        let changed = self
            .playlist(id)
            .is_some_and(|row| row.cover_origin != origin);
        let before = self
            .playlist(id)
            .filter(|row| matches!(row.cover_origin, CoverOrigin::Songs(_)))
            .and_then(|row| row.cover.clone())
            .filter(|cover| mosaic::drawn(cover));
        self.amend_playlist_quietly(id, |row| {
            row.cover = cover;
            row.cover_origin = origin;
        });
        self.settle_song_covers(Some(id), cx);
        if changed {
            self.keep(Shelf::Local, Kind::Listed, LibraryPart::Playlists, cx);
        }
        if before.is_some() && self.song_covers.drawing.contains_key(id) {
            self.amend_playlist_quietly(id, |row| row.cover = before);
        }
        cx.notify();
    }

    pub(super) fn reread_song_cover(&mut self, id: &ItemId, cx: &mut Context<Self>) {
        if !id.is_local() {
            return;
        }
        let Some(client) = self.session.read(cx).client_of(Shelf::Local) else {
            return;
        };
        let (asked, changed) = (id.clone(), id.clone());
        let task = self.io.load(
            async move { Ok(client.playlist(asked.as_str()).await?.playlist) },
            move |this, read, cx| {
                this.song_covers.reading.remove(&changed);
                match read {
                    Ok(row) => this.follow_song_cover(&changed, row.cover, row.cover_origin, cx),
                    Err(error) => {
                        log::warn!("library: cannot read the changed local playlist: {error:#}")
                    }
                }
            },
            cx,
        );
        self.song_covers.reading.insert(id.clone(), task);
    }

    pub(super) fn rest_song_covers(&mut self, resting: bool, cx: &mut Context<Self>) {
        self.song_covers.resting = resting;
        if !resting {
            return;
        }
        let resting: Vec<ItemId> = self
            .song_covers
            .drawing
            .iter()
            .filter(|(_, drawing)| drawing.remote)
            .map(|(id, _)| id.clone())
            .collect();
        for id in &resting {
            if let Some(drawing) = self.song_covers.drawing.remove(id) {
                self.fall_back(id, drawing.plain);
            }
        }
        if !resting.is_empty() {
            cx.notify();
        }
    }

    pub fn draw_beneath(&mut self, id: &ItemId, cx: &mut Context<Self>) {
        if self.song_covers.beneath.contains_key(id) {
            return;
        }
        let Some(row) = self.playlist(id) else {
            return;
        };
        let CoverOrigin::OwnOverSongs(covers) = &row.cover_origin else {
            return;
        };
        let missing = Missing {
            id: id.clone(),
            stamp: mosaic::stamp(covers),
            covers: covers.clone(),
            plain: covers.first().cloned(),
        };
        if !self.song_covers.draws(id, missing.stamp) {
            self.draw_song_cover(missing, cx);
        }
    }

    pub fn beneath(&self, id: &ItemId) -> Option<&str> {
        self.song_covers.beneath.get(id).map(String::as_str)
    }

    fn draw_song_cover(&mut self, missing: Missing, cx: &mut Context<Self>) {
        let Missing {
            id,
            stamp,
            covers,
            plain,
        } = missing;
        let remote = covers.iter().any(|cover| !mosaic::on_disk(cover));
        if remote && self.song_covers.resting {
            return;
        }
        let live = Arc::new(());
        let wanted = Arc::downgrade(&live);
        let http = cx.http_client();
        let (asked, drawn_for) = (id.clone(), id.clone());
        let task = self.io.load(
            async move {
                let _turn = DRAWS.acquire().await?;
                let wanted = move || wanted.strong_count() > 0;
                mosaic::build_while(http, asked.as_str(), stamp, covers, wanted).await
            },
            move |this, drawn, cx| {
                let Some(drawing) = this.song_covers.drawing.remove(&drawn_for) else {
                    return;
                };
                match drawn {
                    Ok(cover) => {
                        let row = this.playlist(&drawn_for);
                        if let Some(before) = row.and_then(|row| row.cover.as_deref()) {
                            ui::cover_follows(&cover, before, cx);
                        }
                        this.show_song_cover(&drawn_for, cover);
                    }
                    Err(error) => {
                        log::warn!("library: cannot draw the cover of a playlist: {error:#}");
                        this.fall_back(&drawn_for, drawing.plain);
                    }
                }
                cx.notify();
            },
            cx,
        );
        let drawing = Drawing {
            stamp,
            remote,
            plain,
            _live: live,
            _task: task,
        };
        self.song_covers.drawing.insert(id, drawing);
    }

    fn show_song_cover(&mut self, id: &ItemId, cover: String) {
        match self.playlist(id).map(|row| &row.cover_origin) {
            Some(CoverOrigin::Songs(_)) => {
                self.amend_playlist_quietly(id, |row| row.cover = Some(cover));
            }
            Some(CoverOrigin::OwnOverSongs(_)) => {
                self.song_covers.beneath.insert(id.clone(), cover);
            }
            _ => {}
        }
    }

    fn fall_back(&mut self, id: &ItemId, plain: Option<String>) {
        let row = self.playlist(id);
        if row.is_some_and(|row| {
            matches!(row.cover_origin, CoverOrigin::Songs(_)) && row.cover != plain
        }) {
            self.amend_playlist_quietly(id, |row| row.cover = plain);
        }
    }
}

#[cfg(test)]
mod tests;
