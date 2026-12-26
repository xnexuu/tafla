use gpui::prelude::*;
use gpui::{App, Global, Pixels, px};
use i18n::t;
use music::Track;
use state::{QueuePlacement, Sonora, described};
use ui::{Menu, MenuItem, Scrollbar};

use super::keeping::heading;
use super::{ItemMenu, queue_item};
use crate::shared::beside::HeartTip;
use crate::shared::copies::Service;

const COPIES_WIDTH: Pixels = px(272.);
const LISTED: usize = 4;

#[derive(Default)]
struct CopyMenus(Vec<ItemMenu>);

impl Global for CopyMenus {}

pub(super) fn install(cx: &mut App) {
    if cx.has_global::<CopyMenus>() {
        return;
    }
    cx.set_global(CopyMenus::default());
    let menus = std::iter::repeat_with(|| {
        let scrollbar = cx.new(|_| Scrollbar::inset());
        ItemMenu::new(scrollbar, cx)
    });
    let menus = menus.take(LISTED).collect();
    cx.set_global(CopyMenus(menus));
}

pub(super) fn reset(cx: &App) {
    for menu in cx.try_global::<CopyMenus>().iter().flat_map(|it| &it.0) {
        menu.reset_own(cx);
    }
}

impl ItemMenu {
    pub(crate) fn for_song(&self, track: &Track, copies: Vec<Track>, cx: &App) -> Menu {
        let menu = Self {
            copies: copies.into(),
            ..self.clone()
        };
        menu.for_track(track, cx)
    }

    pub(super) fn elsewhere(&self, track: &Track, cx: &App) -> Option<MenuItem> {
        let known = Sonora::global(cx).copies.read(cx);
        if !self.copies.is_empty() {
            return Some(self.copies_item(self.copies.iter(), cx));
        }
        let found = known.of(track, cx);
        if !found.is_empty() {
            return Some(self.copies_item(found.into_iter(), cx));
        }
        if let Some(held) = known.held(track, cx) {
            return Some(self.copies_item(std::iter::once(&held), cx));
        }
        known.offered(track, cx).then(|| {
            let track = track.clone();
            MenuItem::new("find-copy", t!("menu-find-copy"))
                .icon("icons/search.svg")
                .on_click(move |_, _, cx| {
                    let copies = Sonora::global(cx).copies.clone();
                    copies.update(cx, |copies, cx| copies.look(&track, cx));
                })
        })
    }

    fn copies_item<'a>(&self, copies: impl Iterator<Item = &'a Track>, cx: &App) -> MenuItem {
        let pool = cx.try_global::<CopyMenus>();
        let playback = Sonora::global(cx).playback.read(cx);
        let mut rows = Vec::new();
        for (at, copy) in copies.take(LISTED).enumerate() {
            let Some(service) = Service::of(copy, cx) else {
                continue;
            };
            if !rows.is_empty() {
                rows.push(MenuItem::separator(("copy-rule", at)));
            }
            rows.push(heading(
                ("copy", at),
                service.name.clone(),
                described(copy).into(),
                service.icon,
                cx,
            ));
            let playing = copy.clone();
            let play = MenuItem::new(("copy-play", at), t!("common-play"))
                .icon("icons/play.svg")
                .description(service.name.clone());
            let refusal = playback.sides_refused(std::slice::from_ref(copy), cx);
            rows.push(match (copy.playable, refusal) {
                (true, None) => play.on_click(move |_, _, cx| {
                    let playback = Sonora::global(cx).playback.clone();
                    playback.update(cx, |playback, cx| playback.play_here(playing.clone(), cx));
                }),
                (true, Some(reason)) => play.disabled().tooltip(reason),
                (false, _) => play.disabled(),
            });
            let queued: Vec<Track> = Some(copy.clone())
                .filter(|copy| copy.playable)
                .into_iter()
                .collect();
            rows.push(
                queue_item(
                    ("copy-queue", at),
                    t!("menu-add-to-queue", count = 1),
                    "icons/list-plus.svg",
                    &queued,
                    QueuePlacement::End,
                    cx,
                )
                .description(service.name.clone()),
            );
            rows.extend(heart_item(copy, at, cx));
            let nested = pool.and_then(|pool| pool.0.get(at));
            let filled = nested.and_then(|menu| Some((menu, menu.playlists_for(copy, cx)?)));
            if let Some((menu, playlists)) = filled {
                rows.push(
                    MenuItem::new(("copy-playlist", at), t!("menu-add-to-playlist", count = 1))
                        .icon("icons/square-plus.svg")
                        .description(service.name)
                        .submenu(playlists, menu.playlist_submenu.clone()),
                );
            }
        }
        let menu = Menu::new("copies-submenu")
            .w(COPIES_WIDTH)
            .name(t!("menu-play-from"))
            .items(rows);
        MenuItem::new("play-from", t!("menu-play-from"))
            .icon("icons/play.svg")
            .submenu(menu, self.copies_submenu.clone())
    }
}

fn heart_item(copy: &Track, at: usize, cx: &App) -> Option<MenuItem> {
    let sonora = Sonora::global(cx);
    let library = sonora.library.read(cx);
    let id = copy.id.as_ref().filter(|id| !id.is_local())?;
    if !library.takes_heart(id, cx) {
        return None;
    }
    let saved = library.saved(id);
    let tip = HeartTip::of(Some(id), saved, cx);
    let service = tip.service.unwrap_or_default();
    let mut args = i18n::FluentArgs::new();
    args.set("name", i18n::Value::value(&*service));
    let item =
        MenuItem::new(("copy-heart", at), i18n::lookup(tip.key, Some(&args))).icon(match saved {
            true => "icons/heart-filled.svg",
            false => "icons/heart.svg",
        });
    if library.pending(id) {
        return Some(item.disabled());
    }
    let (library, copy) = (sonora.library.clone(), copy.clone());
    Some(item.on_click(move |_, _, cx| {
        library.update(cx, |library, cx| library.toggle(copy.clone(), cx));
    }))
}
