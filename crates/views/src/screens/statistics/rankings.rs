use std::sync::Arc;

use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Div, ElementId, Entity, FontWeight, Pixels, SharedString, Window,
    canvas, div, px, size,
};
use i18n::t;
use music::{Album, ItemId, SavedArtist, Track, TrackId};
use state::{Addition, Order, Playback, Ranked, Report, Shelf, Sonora, Summary};
use ui::{
    ActiveTheme as _, Button, Card, Label, Lazy, PinKind, Poster, Room, TabBar, Text, Vacancy,
    snapped, tabular,
};

use super::overview::chip;
use super::words::{hour_span, picked, range, spell};
use super::{GAP, LEAD, StatisticsView, Tops};
use crate::shared::album_grid::{CardGrid, CardLayout};
use crate::shared::beside;
use crate::shared::cards;
use crate::shared::kept;
use crate::shared::playlist_editor::{Edit, PlaylistEditor};

const RANK: Pixels = px(24.);
const RANK_DIGIT: Pixels = px(8.);
const FULL_ROW: usize = 4;
const TOP: usize = 10;
const MIX: usize = 50;

#[derive(Clone)]
pub(super) struct Rankings {
    summary: Arc<Summary>,
    order: Order,
    playback: Entity<Playback>,
}

impl Rankings {
    pub(super) fn new(summary: &Arc<Summary>, order: Order, playback: &Entity<Playback>) -> Self {
        Self {
            summary: summary.clone(),
            order,
            playback: playback.clone(),
        }
    }

    fn weight<T>(&self, ranked: &Ranked<T>) -> SharedString {
        match self.order {
            Order::Plays => t!("count-plays", count = ranked.plays),
            Order::Time => spell(ranked.listened),
        }
    }

    fn len(&self, tops: Tops) -> usize {
        match tops {
            Tops::Artists => self.summary.top_artists.len(),
            Tops::Songs => self.summary.top_songs.len(),
            Tops::Albums => self.summary.top_albums.len(),
        }
    }

    fn queue(&self, count: usize) -> Vec<Track> {
        self.summary
            .top_songs
            .iter(self.order)
            .take(count)
            .map(|song| (*song.item).clone())
            .collect()
    }

    pub(super) fn favourite(&self, width: Pixels, cx: &App) -> Option<AnyElement> {
        let first = self.summary.best.first()?;
        let track = &first.item;
        let caption = SharedString::from(format!(
            "{} · {}",
            t!("count-plays", count = first.plays),
            track.artists
        ));
        let poster = Poster {
            size: size(width, LEAD),
            headline: SharedString::from(track.name.clone()),
            caption: caption.clone(),
        };
        let summary = self.summary.clone();
        let queue = move || {
            summary
                .best
                .iter()
                .map(|song| (*song.item).clone())
                .collect()
        };
        Some(
            playable("statistics-favourite", track, 0, queue, &self.playback, cx)
                .aria_description(caption)
                .poster(poster)
                .into_any_element(),
        )
    }

    fn song(&self, place: usize, count: usize, cx: &App) -> Option<Div> {
        let theme = *cx.theme();
        let song = self.summary.top_songs.get(self.order, place)?;
        let weight = self.weight(song);
        let described = SharedString::from(format!("{} · {weight}", song.item.artists));
        let small = |text: SharedString| {
            div()
                .flex_none()
                .text_size(theme.text(Text::Small))
                .text_color(theme.muted_foreground)
                .font_features(tabular())
                .child(text)
        };
        let digits = count.max(1).ilog10().saturating_sub(1) as f32;
        let rankings = self.clone();
        let queue = move || rankings.queue(count);
        Some(
            div()
                .flex()
                .items_center()
                .child(
                    small(SharedString::from((place + 1).to_string()))
                        .w(RANK + RANK_DIGIT * digits)
                        .text_right(),
                )
                .child(
                    div().flex_1().min_w_0().child(
                        playable(
                            ("statistics-song", place),
                            &song.item,
                            place,
                            queue,
                            &self.playback,
                            cx,
                        )
                        .aria_description(described)
                        .aria_position_in_set(place + 1)
                        .aria_size_of_set(count)
                        .bare_meta(cards::track_artists(
                            SharedString::new_static("statistics-song-artist"),
                            &song.item,
                            &theme,
                        ))
                        .trailing(small(weight)),
                    ),
                ),
        )
    }

    fn songs(&self, from: usize, count: usize, columns: usize, cx: &App) -> Div {
        let to = count.min(from + TOP);
        let each = (to - from).div_ceil(columns).max(1);
        div().flex().gap(GAP).children((0..columns).map(|column| {
            let start = from + column * each;
            div().flex_1().min_w_0().flex().flex_col().children(
                (start..to.min(start + each)).filter_map(|place| self.song(place, count, cx)),
            )
        }))
    }

    fn artist(&self, place: usize, cx: &mut App) -> Option<Card> {
        let artist = self.summary.top_artists.get(self.order, place)?;
        let id = ("statistics-artist", place);
        let weight = self.weight(artist);
        let card = match &artist.item.id {
            Some(known) => {
                let saved = SavedArtist {
                    id: known.clone(),
                    name: artist.item.name.clone(),
                    cover: picture(known, cx),
                    ..Default::default()
                };
                cards::artist_card(id, &saved, &self.playback, cx)
            }
            None => Card::new(id, SharedString::from(artist.item.name.clone()))
                .fallback(PinKind::Artist.icon())
                .circle()
                .weight(FontWeight::SEMIBOLD),
        };
        Some(card.aria_description(weight.clone()).meta(weight))
    }

    fn album(&self, place: usize, cx: &mut App) -> Option<Card> {
        let ranked = self.summary.top_albums.get(self.order, place)?;
        let id = ("statistics-album", place);
        let weight = self.weight(ranked);
        let album = &ranked.item;
        let cover = album.cover.as_deref().map(str::to_owned);
        let described = SharedString::from(format!("{} · {weight}", album.artists));
        let card = match &album.id {
            Some(known) => {
                let saved = Album {
                    id: known.clone(),
                    name: album.name.to_string(),
                    artists: album.artists.to_string(),
                    artist_refs: album.artist_refs.to_vec(),
                    cover,
                    ..Default::default()
                };
                cards::album_card(id, &saved, &self.playback, cx)
            }
            None => Card::new(id, SharedString::from(album.name.clone()))
                .cover(cover)
                .fallback(PinKind::Album.icon())
                .weight(FontWeight::SEMIBOLD),
        };
        Some(card.aria_description(described).meta(weight))
    }

    fn cards(
        &self,
        tops: Tops,
        row: usize,
        count: usize,
        layout: CardLayout,
        cx: &mut App,
    ) -> CardGrid {
        let columns = layout.columns.max(1);
        let places = row * columns..count.min((row + 1) * columns);
        let cards: Vec<AnyElement> = places
            .filter_map(|place| {
                let card = match tops {
                    Tops::Artists => self.artist(place, cx),
                    Tops::Albums => self.album(place, cx),
                    Tops::Songs => None,
                }?;
                Some(
                    card.tile(layout.card)
                        .flat()
                        .aria_position_in_set(place + 1)
                        .aria_size_of_set(count)
                        .into_any_element(),
                )
            })
            .collect();
        CardGrid::new(layout).children(cards)
    }
}

impl StatisticsView {
    pub(super) fn tops(
        &self,
        rankings: &Rankings,
        report: &Report,
        width: Pixels,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let empty = [Tops::Artists, Tops::Songs, Tops::Albums]
            .into_iter()
            .all(|tops| rankings.len(tops) == 0);
        let quiet = empty.then(|| {
            Vacancy::new(t!("statistics-quiet"))
                .detail(t!("statistics-quiet-hour"))
                .spoken("statistics-quiet-hour")
                .icon("icons/headphones.svg")
                .into_any_element()
        });
        [
            Some(self.sieve(&rankings.summary, report, width, cx)),
            quiet,
            self.grid(rankings, Tops::Artists, width, window, cx),
            self.ranked_songs(rankings, Room::of(width), window, cx),
            self.grid(rankings, Tops::Albums, width, window, cx),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    fn sieve(
        &self,
        summary: &Summary,
        report: &Report,
        width: Pixels,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.theme();
        let view = cx.entity().downgrade();
        let orders = [
            (Order::Plays, t!("statistics-order-plays")),
            (Order::Time, t!("statistics-order-time")),
        ];
        let when = match summary.look.picked {
            Some(day) => picked(day, summary.grain(), report.today),
            None => range(summary, report.today),
        };
        let hour = summary.look.hour.map(|hour| {
            chip(
                "statistics-picked-hour",
                hour_span(hour),
                "statistics-back-hours",
            )
            .on_click(cx.listener(|this, _, _, cx| this.pick_hour(None, cx)))
        });
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(GAP)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .min_h(theme.metrics.control_small)
                    .child(Label::new(when).eyebrow().spoken("statistics-when"))
                    .children(hour),
            )
            .child(
                TabBar::segmented(
                    "statistics-order",
                    orders,
                    self.order,
                    move |order, _, cx| {
                        let order = *order;
                        view.update(cx, |this, cx| {
                            this.order = order;
                            cx.notify();
                        })
                        .ok();
                    },
                )
                .name(t!("statistics-order"))
                .max_w(width),
            )
            .into_any_element()
    }

    fn opener(
        &self,
        tops: Tops,
        count: usize,
        shown: usize,
        cx: &mut Context<Self>,
    ) -> Option<Button> {
        let open = self.open.contains(&tops);
        if count <= shown {
            return None;
        }
        let id = match tops {
            Tops::Artists => "statistics-all-artists",
            Tops::Songs => "statistics-all-songs",
            Tops::Albums => "statistics-all-albums",
        };
        Some(
            Button::new(id)
                .ghost()
                .small()
                .label(match open {
                    true => t!("common-show-less"),
                    false => t!("statistics-show-all", count = count),
                })
                .expanded(open)
                .on_click(cx.listener(move |this, _, _, cx| this.toggle(tops, cx))),
        )
    }

    fn grid(
        &self,
        rankings: &Rankings,
        tops: Tops,
        width: Pixels,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let count = rankings.len(tops);
        if count == 0 {
            return None;
        }
        let (tag, title) = match (tops, self.order) {
            (Tops::Artists, Order::Plays) => ("artists", t!("statistics-top-artists")),
            (Tops::Artists, Order::Time) => ("artists", t!("statistics-long-artists")),
            (_, Order::Plays) => ("albums", t!("statistics-top-albums")),
            (_, Order::Time) => ("albums", t!("statistics-long-albums")),
        };
        let layout = CardGrid::layout(width, window, cx);
        let shown = shown(count, layout);
        let columns = layout.columns.max(1);
        let list = div()
            .id(SharedString::from(format!("statistics-list-{tag}")))
            .role(Role::List)
            .aria_label(title.clone())
            .flex()
            .flex_col()
            .gap_6();
        let list = match self.open.contains(&tops) {
            false => list.children(
                (0..shown.div_ceil(columns))
                    .map(|row| rankings.cards(tops, row, shown, layout, cx))
                    .collect::<Vec<_>>(),
            ),
            true => {
                let height = Card::tile_height(layout.card, window, cx);
                list.children((0..count.div_ceil(columns)).map(|row| {
                    let rankings = rankings.clone();
                    Lazy::new((tag, row), move |_, cx| {
                        rankings
                            .cards(tops, row, count, layout, cx)
                            .into_any_element()
                    })
                    .guess(height)
                }))
            }
        };
        let opener = self.opener(tops, count, shown, cx);
        Some(section(tag, title, opener, list).into_any_element())
    }

    fn ranked_songs(
        &self,
        rankings: &Rankings,
        room: Room,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let count = rankings.len(Tops::Songs);
        if count == 0 {
            return None;
        }
        let title = match self.order {
            Order::Plays => t!("statistics-top-songs"),
            Order::Time => t!("statistics-long-songs"),
        };
        let columns = match room.fits(Room::Wide) {
            true => 2,
            false => 1,
        };
        let list = div()
            .id("statistics-songs-list")
            .role(Role::List)
            .aria_label(title.clone())
            .flex()
            .flex_col();
        let list = match self.open.contains(&Tops::Songs) {
            false => list.child(rankings.songs(0, count.min(TOP), columns, cx)),
            true => {
                let row = snapped(cx.theme().metrics.list_row, window);
                list.children((0..count.div_ceil(TOP)).map(|block| {
                    let from = block * TOP;
                    let rows = (count - from).min(TOP).div_ceil(columns);
                    let rankings = rankings.clone();
                    Lazy::new(("songs", block), move |_, cx| {
                        rankings.songs(from, count, columns, cx).into_any_element()
                    })
                    .guess(row * rows as f32)
                }))
            }
        };
        let actions = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(self.play_button(rankings))
            .children(self.save_button(rankings, cx))
            .children(self.opener(Tops::Songs, count, TOP, cx));
        let top = self.songs_top.clone();
        Some(
            section("songs", title, Some(actions), list)
                .relative()
                .child(
                    canvas(
                        move |bounds, _, _| top.set(Some(bounds.top())),
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0(),
                )
                .into_any_element(),
        )
    }

    fn play_button(&self, rankings: &Rankings) -> Button {
        let count = rankings.len(Tops::Songs).min(MIX);
        let rankings = rankings.clone();
        Button::new("statistics-play")
            .secondary()
            .small()
            .icon("icons/play-filled.svg")
            .label(t!("statistics-play-top", count = count))
            .on_click(move |_, _, cx| {
                let queue = rankings.queue(MIX);
                rankings.playback.update(cx, |playback, cx| {
                    let first = queue
                        .iter()
                        .position(|track| track.playable && !playback.side_closed(track, cx));
                    playback.start(queue, first.unwrap_or_default(), None, cx)
                });
            })
    }

    fn save_button(&self, rankings: &Rankings, cx: &App) -> Option<Button> {
        let songs = || {
            rankings
                .summary
                .top_songs
                .iter(rankings.order)
                .take(MIX)
                .filter_map(|song| song.item.id.as_ref())
        };
        let session = Sonora::global(cx).session.read(cx);
        let streams = session.client_of(Shelf::Streaming).is_some()
            && !session.guest()
            && songs().any(|id| on_shelf(Shelf::Streaming, id));
        let keeps = kept::mixing(cx) && songs().any(|id| !id.is_station());
        let shelf = match streams {
            true => Shelf::Streaming,
            false if keeps => Shelf::Local,
            false => {
                session.client_of(Shelf::Local)?;
                songs().find(|id| id.is_local())?;
                Shelf::Local
            }
        };
        let rankings = rankings.clone();
        Some(
            Button::new("statistics-save")
                .ghost()
                .small()
                .icon("icons/list-plus.svg")
                .label(t!("statistics-save"))
                .on_click(move |_, window, cx| {
                    if let Some(edit) = kept::whole(rankings.queue(MIX), cx) {
                        return PlaylistEditor::open(edit, window, cx);
                    }
                    let held: Vec<TrackId> = rankings
                        .queue(MIX)
                        .into_iter()
                        .filter_map(|track| track.id)
                        .collect();
                    let left_out = beside::sides(&held);
                    let ids: Vec<TrackId> =
                        held.into_iter().filter(|id| on_shelf(shelf, id)).collect();
                    if ids.is_empty() {
                        return beside::tell_left_out(left_out, cx);
                    }
                    let edit = Edit::Create {
                        addition: Addition::Tracks(ids),
                        shelf,
                    };
                    PlaylistEditor::open(edit, window, cx);
                    beside::tell_left_out(left_out, cx);
                }),
        )
    }
}

fn on_shelf(shelf: Shelf, id: &TrackId) -> bool {
    match shelf {
        Shelf::Streaming => id.of_main(),
        Shelf::Local => id.is_local(),
    }
}

fn playable(
    id: impl Into<ElementId>,
    track: &Track,
    place: usize,
    queue: impl Fn() -> Vec<Track> + Clone + 'static,
    playback: &Entity<Playback>,
    cx: &App,
) -> Card {
    let (current, playing) = cards::track_status(track, playback, cx);
    let start = {
        let playback = playback.clone();
        move |cx: &mut App| {
            playback.update(cx, |playback, cx| match current {
                true => playback.toggle_play(cx),
                false => playback.start(queue(), place, None, cx),
            })
        }
    };
    let pressed = start.clone();
    if playback.read(cx).side_closed(track, cx) {
        return cards::track_card(id, track, playback, cx)
            .tint(cx.theme().muted_foreground)
            .press(move |_, _, cx| pressed(cx));
    }
    cards::track_card(id, track, playback, cx)
        .play(playing, move |_, _, cx| start(cx))
        .press(move |_, _, cx| pressed(cx))
}

fn section(
    tag: &'static str,
    title: SharedString,
    actions: Option<impl IntoElement>,
    content: impl IntoElement,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_4()
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    Label::new(title)
                        .title()
                        .heading(SharedString::from(format!("statistics-heading-{tag}")), 2),
                )
                .children(actions),
        )
        .child(content)
}

fn shown(count: usize, layout: CardLayout) -> usize {
    let columns = layout.columns.max(1);
    let rows = match columns < FULL_ROW {
        true => 2,
        false => 1,
    };
    count.min(TOP).min(columns * rows)
}

fn picture(id: &ItemId, cx: &mut App) -> Option<String> {
    let sonora = Sonora::global(cx);
    let kept = sonora
        .library
        .read(cx)
        .artist(id)
        .and_then(|artist| artist.cover.clone());
    if kept.is_some() {
        return kept;
    }
    let portraits = sonora.portraits.clone();
    portraits.update(cx, |portraits, cx| {
        portraits.want(id, cx);
        portraits.get(id).flatten().map(str::to_owned)
    })
}
