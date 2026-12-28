use std::rc::Rc;

use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{AnyElement, App, Entity, Pixels, SharedString, Window, div, px, size};
use i18n::t;
use music::GenreItem;
use state::Playback;
use ui::{ActiveTheme as _, Label, Poster, Skeleton};

use super::greeting;
use crate::chrome::softened;
use crate::shared::cards;
use crate::shared::shelves::CardRail;

const GREETING: f32 = 1.6;
const HEIGHT: Pixels = px(288.);
const GAP: Pixels = px(20.);
const LEAST: Pixels = px(270.);
const MOST: usize = 3;
const POSTER_RADIUS: Pixels = px(36.);
const COVER_RADIUS: Pixels = px(24.);

pub(super) fn posters(width: Pixels) -> usize {
    (((width + GAP) / (LEAST + GAP)).floor().max(1.) as usize).min(MOST)
}

pub(super) fn varied(items: Rc<Vec<GenreItem>>, recents: usize) -> Rc<Vec<GenreItem>> {
    let reach = match recents >= MOST {
        true => recents.min(items.len()),
        false => items.len(),
    };
    let names: Vec<SharedString> = items[..reach].iter().map(|item| words(item).0).collect();
    let lead = distinct(&names, MOST);
    if lead.iter().copied().eq(0..lead.len()) {
        return items;
    }
    let rest = (0..items.len()).filter(|index| !lead.contains(index));
    let order = lead.iter().copied().chain(rest);
    Rc::new(order.map(|index| items[index].clone()).collect())
}

fn distinct(names: &[SharedString], most: usize) -> Vec<usize> {
    let mut lead: Vec<usize> = Vec::with_capacity(most);
    for (index, name) in names.iter().enumerate() {
        if lead.len() == most {
            break;
        }
        if !lead.iter().any(|held| names[*held] == *name) {
            lead.push(index);
        }
    }
    lead
}

#[derive(IntoElement)]
pub(super) struct Showcase {
    items: Rc<Vec<GenreItem>>,
    playback: Entity<Playback>,
    width: Pixels,
    loading: bool,
}

impl Showcase {
    pub(super) fn new(
        items: Rc<Vec<GenreItem>>,
        playback: Entity<Playback>,
        width: Pixels,
    ) -> Self {
        Self {
            items,
            playback,
            width,
            loading: false,
        }
    }

    pub(super) fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }
}

impl RenderOnce for Showcase {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let columns = posters(self.width);
        let across = (self.width - GAP * (columns - 1) as f32) / columns as f32;
        let count = columns.min(self.items.len());
        let row = || div().flex().gap(GAP);
        let body: AnyElement = match (count, self.loading) {
            (0, false) => Label::new(t!("home-quick-picks-empty"))
                .vacant()
                .spoken("quick-picks-vacancy")
                .into_any_element(),
            (0, true) => row()
                .children((0..columns).map(|_| {
                    Skeleton::new()
                        .w(across)
                        .h(HEIGHT)
                        .rounded(softened(POSTER_RADIUS, cx))
                }))
                .into_any_element(),
            _ => row()
                .id("quick-picks")
                .role(Role::List)
                .aria_label(t!("home-quick-picks"))
                .children(
                    self.items
                        .iter()
                        .take(count)
                        .enumerate()
                        .map(|(place, item)| {
                            let (headline, caption) = words(item);
                            cards::item_card(("showcase", place), item, &self.playback, cx)
                                .poster(Poster {
                                    size: size(across, HEIGHT),
                                    headline,
                                    caption,
                                })
                                .aria_position_in_set(place + 1)
                                .aria_size_of_set(count)
                        }),
                )
                .into_any_element(),
        };

        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(cx.theme().metrics.inset)
            .child(greeting::heading(GREETING, cx))
            .child(body)
    }
}

pub(super) fn rails(
    items: &Rc<Vec<GenreItem>>,
    from: usize,
    recents: usize,
    playback: &Entity<Playback>,
    width: Pixels,
    cx: &App,
) -> Vec<AnyElement> {
    let inset = cx.theme().metrics.inset;
    let rail = |place: usize, title: SharedString, from: usize, to: usize| {
        let (items, playback) = (items.clone(), playback.clone());
        (from < to).then(|| {
            let rail = CardRail::new("home-picks", place, title, width).cards(
                to - from,
                move |index, _, cx| {
                    let item = items.get(from + index)?;
                    Some(
                        cards::item_card(("home-pick", from + index), item, &playback, cx)
                            .art_radius(softened(COVER_RADIUS, cx)),
                    )
                },
            );
            ui::held(("home-picks", place), div().mx(-inset).child(rail)).into_any_element()
        })
    };
    [
        rail(0, t!("home-recently-played"), from, recents),
        rail(1, t!("home-quick-picks"), from.max(recents), items.len()),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn words(item: &GenreItem) -> (SharedString, SharedString) {
    let (headline, caption) = match item {
        GenreItem::Track(track) => {
            let headline = match track.album.is_empty() {
                true => SharedString::from(track.name.clone()),
                false => SharedString::from(track.album.clone()),
            };
            return (headline, track.artists.clone().into());
        }
        GenreItem::Album(album) => (&album.name, album.artists.clone().into()),
        GenreItem::Playlist(playlist) => (&playlist.name, cards::playlist_meta(playlist)),
        GenreItem::Artist(artist) => (&artist.name, i18n::lookup("artist-eyebrow", None)),
        GenreItem::Station(station) => (&station.name, t!("kind-provider-station")),
        GenreItem::Listing(listing) => (&listing.name, listing.owner.clone().into()),
        GenreItem::Genre(genre) => (&genre.name, SharedString::default()),
    };
    (SharedString::from(headline.clone()), caption)
}

#[cfg(test)]
mod tests {
    use gpui::px;

    use super::{distinct, posters};

    #[test]
    fn a_row_drops_posters_as_the_page_narrows() {
        assert_eq!(posters(px(1328.)), 3);
        assert_eq!(posters(px(850.)), 3);
        assert_eq!(posters(px(849.)), 2);
        assert_eq!(posters(px(300.)), 1);
    }

    #[test]
    fn the_posters_lead_with_different_names() {
        let names = ["Waves", "Waves", "Sun", "Waves", "Moss", "Dunes"].map(Into::into);
        assert_eq!(distinct(&names, 3), [0, 2, 4]);
        assert_eq!(distinct(&names[..2], 3), [0]);
    }
}
