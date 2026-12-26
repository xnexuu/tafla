use std::rc::Rc;

use gpui::prelude::*;
use gpui::{App, Pixels, SharedString, div, px};
use i18n::t;
use music::{ItemId, Playlist, Route, Track, TrackId};
use state::{Addition, Shelf, Sonora, Unkept};
use ui::{ActiveTheme as _, Label, Menu, MenuItem, Text};

use super::{ItemMenu, SUBMENU_HEIGHT};
use crate::shared::kept;
use crate::shared::marks::ProviderMark;
use crate::shared::playlist_editor::{Edit, PlaylistEditor};
use crate::shared::text::holds;

const GROUPS_WIDTH: Pixels = px(272.);

pub(super) struct Picked {
    ids: Vec<Option<TrackId>>,
    songs: Rc<Addition>,
}

struct Group {
    shelf: Shelf,
    addition: Rc<Addition>,
    left_out: usize,
    title: SharedString,
    detail: SharedString,
    icon: &'static str,
    new: SharedString,
}

impl ItemMenu {
    pub(super) fn picked_songs(&self, tracks: &[Track], cx: &App) -> Option<Rc<Addition>> {
        let ids = || tracks.iter().map(|track| &track.id);
        if let Some(picked) = &*self.picked.borrow()
            && picked.ids.iter().eq(ids())
        {
            return Some(picked.songs.clone());
        }
        let songs = Rc::new(kept::addition(tracks, cx)?);
        *self.picked.borrow_mut() = Some(Picked {
            ids: ids().cloned().collect(),
            songs: songs.clone(),
        });
        Some(songs)
    }

    pub(super) fn album_rows(&self, album: &ItemId, cx: &App) -> Menu {
        let addition = Addition::Album(album.clone());
        let shelf = Shelf::of(album);
        match kept::mixing(cx) {
            true => {
                let addition = Rc::new(addition);
                let service = (!shelf.local()).then(|| (addition.clone(), 0));
                self.grouped_rows(service, addition, cx)
            }
            false => self.playlist_rows(addition, shelf, Vec::new(), 0, cx),
        }
    }

    pub(super) fn song_rows(
        &self,
        tracks: &[Track],
        own: &[TrackId],
        shelf: Shelf,
        left_out: usize,
        cx: &App,
    ) -> Option<Menu> {
        let own = || Addition::Tracks(own.to_vec());
        let named = |addition: &Addition| !addition.is_empty();
        let Some(songs) = self.picked_songs(tracks, cx) else {
            let own = Some(own()).filter(named)?;
            return Some(self.playlist_rows(own, shelf, Vec::new(), left_out, cx));
        };
        let service = (!shelf.local())
            .then(own)
            .filter(named)
            .map(|own| (Rc::new(own), left_out));
        Some(self.grouped_rows(service, songs, cx))
    }

    pub(crate) fn takes_playlists(&self, track: &Track, cx: &App) -> bool {
        let Some(id) = &track.id else {
            return false;
        };
        match id.route() {
            Route::Main => true,
            Route::Local => id.is_local(),
            Route::Side(_) => kept::addition(std::slice::from_ref(track), cx).is_some(),
        }
    }

    pub(crate) fn playlists_for(&self, track: &Track, cx: &App) -> Option<Menu> {
        let id = track.id.clone()?;
        let shelf = match id.route() {
            Route::Local if id.is_local() => Shelf::Local,
            Route::Local => return None,
            Route::Main | Route::Side(_) => Shelf::Streaming,
        };
        let own: Vec<TrackId> = Some(id)
            .filter(|id| id.side().is_none())
            .into_iter()
            .collect();
        self.song_rows(std::slice::from_ref(track), &own, shelf, 0, cx)
    }

    fn grouped_rows(
        &self,
        service: Option<(Rc<Addition>, usize)>,
        kept: Rc<Addition>,
        cx: &App,
    ) -> Menu {
        let session = Sonora::global(cx).session.read(cx);
        let tafla = Group {
            shelf: Shelf::Local,
            addition: kept,
            left_out: 0,
            title: t!("menu-tafla-playlists"),
            detail: t!("menu-tafla-playlists-detail"),
            icon: "icons/list-music.svg",
            new: t!("menu-new-tafla-playlist"),
        };
        let service = service
            .zip(session.provider_name().zip(session.provider_slug()))
            .map(|((addition, left_out), (name, slug))| Group {
                shelf: Shelf::Streaming,
                addition,
                left_out,
                title: t!("menu-service-playlists", name = name),
                detail: t!("menu-service-playlists-detail", name = name),
                icon: ProviderMark::of(slug).logo(),
                new: t!("menu-new-service-playlist", name = name),
            });
        let searching = !self.playlist_search.query(cx).is_empty();
        let mut rows = Vec::new();
        for (place, group) in std::iter::once(tafla).chain(service).enumerate() {
            let found = self.group_rows(place, &group, searching, cx);
            if found.is_empty() {
                continue;
            }
            if !rows.is_empty() {
                rows.push(MenuItem::separator(("playlist-group-rule", place)));
            }
            rows.push(heading(
                ("playlist-group", place),
                group.title.clone(),
                group.detail.clone(),
                group.icon,
                cx,
            ));
            rows.extend(found);
        }
        if rows.is_empty() {
            rows.push(MenuItem::new("no-matching-playlists", t!("search-no-matches")).disabled());
        }
        Menu::new("playlist-submenu")
            .w(GROUPS_WIDTH)
            .max_h(SUBMENU_HEIGHT)
            .name(t!("player-add-to-playlist"))
            .scrollbar(self.playlist_scrollbar.clone())
            .search(self.playlist_search.clone())
            .items(rows)
    }

    fn group_rows(&self, place: usize, group: &Group, searching: bool, cx: &App) -> Vec<MenuItem> {
        let query = self.playlist_search.query(cx);
        let ids: Rc<[TrackId]> = group
            .addition
            .ids(Sonora::global(cx).session.read(cx))
            .into();
        let new = (!searching).then(|| {
            let (addition, shelf, left_out) = (group.addition.clone(), group.shelf, group.left_out);
            MenuItem::new(("new-playlist", place), group.new.clone())
                .icon("icons/plus.svg")
                .on_click(move |_, window, cx| {
                    let edit = Edit::Create {
                        addition: Addition::clone(&addition),
                        shelf,
                    };
                    PlaylistEditor::open(edit, window, cx);
                    super::tell_left_out(left_out, cx);
                })
        });
        let playlists = self
            .fillable(group.shelf, cx)
            .into_iter()
            .filter(|playlist: &Playlist| holds(&playlist.name, &query))
            .map(|playlist| {
                super::playlist_item(playlist, &group.addition, &ids, group.left_out, cx)
                    .description(group.title.clone())
            });
        new.into_iter().chain(playlists).collect()
    }
}

pub(super) fn heading(
    (id, place): (&'static str, usize),
    title: SharedString,
    detail: SharedString,
    icon: &'static str,
    cx: &App,
) -> MenuItem {
    let theme = *cx.theme();
    MenuItem::new((id, place), "").content(
        div()
            .flex()
            .flex_col()
            .min_w_0()
            .child(
                Label::new(title)
                    .icon(icon)
                    .heading((SharedString::from(format!("{id}-title")), place), 3)
                    .text_color(theme.popover_foreground),
            )
            .child(
                Label::new(detail)
                    .spoken((SharedString::from(format!("{id}-detail")), place))
                    .text_size(theme.text(Text::Small))
                    .text_color(theme.muted_foreground),
            ),
    )
}

pub(super) fn refused_item(track: &Track, cx: &App) -> Option<MenuItem> {
    if !kept::mixing(cx) {
        return None;
    }
    let session = Sonora::global(cx).session.read(cx);
    let id = track.id.as_ref()?;
    let slot = &id.side()?.slot;
    let key = match session.unkept(id)? {
        Unkept::SignedOut(_) => "kept-why-signed-out",
        Unkept::MainOnly(_) => "kept-why-main-only",
        Unkept::Offline => "kept-why-offline",
        Unkept::OtherServer => "kept-why-other-server",
        Unkept::Gone => "kept-why-gone",
        Unkept::Unknown => "kept-why-unknown",
        Unkept::SwitchOff | Unkept::NotASong | Unkept::Unread | Unkept::OtherService(_) => {
            return None;
        }
    };
    let name = session.service_at(slot).unwrap_or_default();
    let mut args = i18n::FluentArgs::new();
    args.set("name", i18n::Value::value(name));
    let why = i18n::lookup(key, Some(&args));
    let theme = cx.theme();
    let detail = div()
        .text_size(theme.text(Text::Small))
        .text_color(theme.muted_foreground)
        .child(why.clone());
    Some(
        MenuItem::new("add-to-playlist", t!("menu-add-to-playlist", count = 1))
            .icon("icons/square-plus.svg")
            .detail(detail)
            .description(why)
            .disabled(),
    )
}
