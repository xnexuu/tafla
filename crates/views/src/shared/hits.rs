//! What the app shows and does for a search hit, the same on the search page and in the quick
//! search.

use gpui::prelude::*;
use gpui::{AnyElement, App, Entity, SharedString, div};
use i18n::t;
use music::{Track, TrackId};
use router::{Destination, navigate};
use state::{Hit, Kind, Origin, Playback, Sonora, Spot};
use ui::{ActiveTheme as _, Card, InlineLink, InlineLinks, Pinnable};

use crate::shared::ahead::{CardAhead as _, peek, rest};
use crate::shared::artist_links::{ArtistLinks as _, Credits};
use crate::shared::beside::{self, album_page};
use crate::shared::cards;
use crate::shared::copies;
use crate::shared::kept;
use crate::shared::pins::drag_of_hit;
use crate::shared::station_menu::tune_all;
use crate::shared::tracks::playback_status;

const BULLET: SharedString = SharedString::new_static("·");

/// How a search hit is drawn.
pub(crate) trait HitCard {
    /// The card for the hit. `compact` is the mixed list, where the subtitle leads with the kind
    /// and a song names its album. A local hit carries the library's local file badge unless
    /// every hit is local. The caller decides what a press and the play button do.
    fn card(&self, place: usize, compact: bool, current: bool, cx: &App) -> Card;

    /// The line under the hit's name as plain text.
    fn meta(&self, compact: bool, cx: &App) -> SharedString;

    /// Whether the hit carries the local file badge. A local hit does unless the session plays
    /// local files alone, when every hit is local and the badge would tell nothing apart.
    fn marks_local(&self, cx: &App) -> bool;

    fn kept_here(&self, cx: &App) -> bool;
}

/// What choosing a search hit does.
pub(crate) trait HitActions {
    /// What Enter or a click does: a song starts playing with its radio after it, a radio
    /// station tunes in, a provider's station starts or pauses, and any other hit opens its page. Either way the hit moves to the top of the
    /// search history.
    fn enter(&self, playback: &Entity<Playback>, cx: &mut App);

    /// The play button on a hit: pauses or resumes what already plays from it, and starts it
    /// otherwise. The hit moves to the top of the search history.
    fn toggle(&self, playback: &Entity<Playback>, cx: &mut App);

    /// Opens the hit's page, a song's included. A radio station opens the Radio page, and a
    /// provider's station and an artist the provider gave no id open nothing.
    fn open_page(&self, cx: &mut App);

    fn holds(&self, playback: &Playback, playing: Option<&TrackId>) -> bool;

    fn queues(&self) -> Vec<Track>;

    /// The origin that playing the hit starts, for every kind but a song, which starts a radio,
    /// and a radio station, which tunes in.
    fn origin(&self) -> Option<Origin>;
}

/// The words for a kind of hit.
pub(crate) trait KindName {
    /// The kind as a noun, such as "Song".
    fn noun(self) -> SharedString;

    /// The kind as the tag a row of the mixed list leads with.
    fn tag(self) -> SharedString;
}

impl HitCard for Hit {
    fn card(&self, place: usize, compact: bool, current: bool, cx: &App) -> Card {
        let theme = cx.theme();
        let local = self.marks_local(cx);
        let meta = subtitle(self, place, compact, cx);
        let card = match self {
            Hit::Song(track) => Card::new(("song", place), track.name.clone())
                .cover(track.cover.as_deref().map(str::to_owned))
                .fallback("icons/music.svg")
                .when(current, |card| card.tint(theme.primary))
                .when(track.explicit, |card| card.explicit())
                .trailing(copies::length(track, None, cx)),
            Hit::Artist(artist) => Card::new(("artist", place), artist.name.clone())
                .cover(artist.cover.clone())
                .fallback(ui::PinKind::Artist.icon())
                .circle()
                .underline(),
            Hit::Album(album) => Card::new(("album", place), album.name.clone())
                .cover(album.cover.clone())
                .fallback("icons/disc-3.svg")
                .underline(),
            Hit::Playlist(list) => Card::new(("playlist", place), list.name.clone())
                .cover(cards::playlist_cover(&list.id, list.cover.as_ref(), cx))
                .fallback("icons/list.svg")
                .underline(),
            Hit::Set(set) => Card::new(("side-set", place), set.name.clone())
                .cover(set.cover.clone())
                .fallback("icons/list.svg")
                .when(current, |card| card.tint(theme.primary)),
            Hit::Listing(listing) => {
                let artist = self.kind() == Kind::Artist;
                Card::new((id_of(self.kind()), place), listing.name.clone())
                    .cover(listing.cover.clone())
                    .fallback(match self.kind() {
                        Kind::Artist => ui::PinKind::Artist.icon(),
                        Kind::Album => "icons/disc-3.svg",
                        _ => "icons/list.svg",
                    })
                    .when(artist, Card::circle)
                    .underline()
            }
            Hit::Radio(station) => Card::new(("station", place), station.name.clone())
                .cover(station.artwork().map(str::to_owned))
                .fallback("icons/radio.svg")
                .stops()
                .when(current, |card| card.tint(theme.primary)),
            Hit::Station(station) => Card::new(("provider-station", place), station.name.clone())
                .cover(station.cover.clone())
                .fallback(ui::PinKind::Station.icon()),
        };

        beside::marked(cards::marked_local(card, local), self, cx)
            .meta(meta)
            .when_some(drag_of_hit(self, cx), Pinnable::pin)
            .when(compact, Card::tucked)
            // The mixed list tags each row with its kind, which the card's name leaves out.
            .when(compact, |card| card.aria_description(self.kind().noun()))
            .when_some(self.peek(), |card, peek| card.reads_ahead(peek))
    }

    fn meta(&self, compact: bool, cx: &App) -> SharedString {
        match self {
            Hit::Song(track) => SharedString::from(track.artists.clone()),
            Hit::Album(album) => SharedString::from(album.artists.clone()),
            Hit::Artist(artist) => match compact {
                true => Kind::Artist.noun(),
                false => match artist.saved {
                    0 => Kind::Artist.noun(),
                    count => t!("search-saved", count = count),
                },
            },
            Hit::Playlist(_) if self.kept_here(cx) => t!("kind-tafla-playlist"),
            Hit::Playlist(list) => match list.owner.is_empty() {
                true => Kind::Playlist.noun(),
                false => SharedString::from(list.owner.clone()),
            },
            Hit::Set(set) if set.cut => t!(
                "side-set-cut",
                name = set.service.as_str(),
                count = set.tracks.len()
            ),
            Hit::Set(set) => t!(
                "side-set",
                name = set.service.as_str(),
                count = set.tracks.len()
            ),
            Hit::Listing(listing) => match (listing.owner.is_empty(), compact) {
                (true, _) => self.kind().noun(),
                (false, true) => format!("{} {}", self.kind().tag(), listing.owner).into(),
                (false, false) => SharedString::from(listing.owner.clone()),
            },
            Hit::Radio(station) => match (station.caption(), compact) {
                (None, _) => Kind::Radio.noun(),
                (Some(caption), true) => format!("{} {caption}", Kind::Radio.tag()).into(),
                (Some(caption), false) => SharedString::from(caption.to_owned()),
            },
            Hit::Station(_) => Kind::Station.noun(),
        }
    }

    fn marks_local(&self, cx: &App) -> bool {
        !Sonora::global(cx).session.read(cx).local_only() && self.is_local() && !self.kept_here(cx)
    }

    fn kept_here(&self, cx: &App) -> bool {
        matches!(self, Hit::Playlist(_)) && self.is_local() && kept::mixing(cx)
    }
}

impl HitActions for Hit {
    fn enter(&self, playback: &Entity<Playback>, cx: &mut App) {
        self.remember(cx);
        match self {
            Hit::Song(track) => playback.update(cx, |playback, cx| playback.play_radio(track, cx)),
            Hit::Radio(station) => tune_all(&station.track(), cx),
            Hit::Station(_) | Hit::Set(_) => self.toggle(playback, cx),
            _ => self.open_page(cx),
        }
    }

    fn toggle(&self, playback: &Entity<Playback>, cx: &mut App) {
        self.remember(cx);
        let current = self.holds(playback.read(cx), playback_status(playback, cx).0.as_ref());
        match self {
            Hit::Song(track) => playback.update(cx, |playback, cx| match current {
                true => playback.toggle_play(cx),
                false => playback.play_radio(track, cx),
            }),
            Hit::Radio(station) => match current {
                true => playback.update(cx, |playback, cx| playback.toggle_play(cx)),
                false => tune_all(&station.track(), cx),
            },
            Hit::Set(set) => playback.update(cx, |playback, cx| match current {
                true => playback.toggle_play(cx),
                false => playback.start_set(set, cx),
            }),
            Hit::Listing(listing) => {
                playback.update(cx, |playback, cx| playback.toggle_listing(listing, cx))
            }
            Hit::Artist(_) | Hit::Album(_) | Hit::Playlist(_) | Hit::Station(_) => {
                if let Some(origin) = self.origin() {
                    playback.update(cx, |playback, cx| playback.toggle_origin(&origin, cx));
                }
            }
        }
    }

    fn open_page(&self, cx: &mut App) {
        let destination = match self {
            Hit::Song(track) => track
                .id
                .as_ref()
                .filter(|id| id.side().is_none())
                .map(|id| Destination::Song(id.to_string().into())),
            Hit::Artist(artist) => artist
                .id
                .as_ref()
                .map(|id| Destination::Artist(id.text().into())),
            Hit::Album(album) => Some(Destination::Album(album.id.text().into())),
            Hit::Playlist(list) => Some(Destination::Playlist(list.id.text().into())),
            Hit::Radio(_) => Some(Destination::Radio),
            Hit::Listing(listing) => Some(beside::listing_page(listing)),
            Hit::Station(_) | Hit::Set(_) => None,
        };
        if let Some(destination) = destination {
            navigate(destination, cx);
        }
    }

    fn holds(&self, playback: &Playback, playing: Option<&TrackId>) -> bool {
        let Some(playing) = playing else {
            return false;
        };
        match self {
            Hit::Song(track) => track.id.as_ref() == Some(playing),
            Hit::Radio(station) => station.track().id.as_ref() == Some(playing),
            Hit::Set(set) => playback.started_set(set) && set.holds(playing),
            Hit::Artist(_) | Hit::Album(_) | Hit::Playlist(_) | Hit::Station(_) => false,
            Hit::Listing(listing) => playback.listing_playing(listing).is_some(),
        }
    }

    fn queues(&self) -> Vec<Track> {
        match self {
            Hit::Song(track) => vec![track.as_ref().clone()],
            Hit::Set(set) => set.tracks.clone(),
            Hit::Artist(_)
            | Hit::Album(_)
            | Hit::Playlist(_)
            | Hit::Radio(_)
            | Hit::Station(_)
            | Hit::Listing(_) => Vec::new(),
        }
    }

    fn origin(&self) -> Option<Origin> {
        match self {
            Hit::Song(_) | Hit::Radio(_) | Hit::Set(_) | Hit::Listing(_) => None,
            Hit::Artist(artist) => {
                Some(Origin::artist(artist.id.clone()?).named(artist.name.clone()))
            }
            Hit::Album(album) => Some(Origin::album(album.id.clone()).named(album.name.clone())),
            Hit::Playlist(list) => Some(Origin::playlist(list.id.clone()).named(list.name.clone())),
            Hit::Station(station) => {
                Some(Origin::station(station.id.clone()).named(station.name.clone()))
            }
        }
    }
}

impl KindName for Kind {
    fn noun(self) -> SharedString {
        match self {
            Kind::Song => t!("kind-song"),
            Kind::Artist => t!("kind-artist"),
            Kind::Album => t!("kind-album"),
            Kind::Playlist => t!("kind-playlist"),
            Kind::Radio => t!("kind-station"),
            Kind::Station => t!("kind-provider-station"),
        }
    }

    fn tag(self) -> SharedString {
        let noun = self.noun();
        t!("search-tag", kind = &noun)
    }
}

fn id_of(kind: Kind) -> &'static str {
    match kind {
        Kind::Artist => "side-artist",
        Kind::Album => "side-album",
        _ => "side-playlist",
    }
}

/// The line under a hit's name, where every artist, owner and album links to its page.
fn subtitle(hit: &Hit, place: usize, compact: bool, cx: &App) -> AnyElement {
    let theme = cx.theme();
    if let (Hit::Album(album), false) = (hit, compact) {
        return cards::released(
            format!("album-artist-{place}"),
            album.year,
            None,
            &album.artist_refs,
            album.artists.clone(),
            theme,
        )
        .into_any_element();
    }

    let muted = theme.muted_foreground;
    let (kind, id, artists, fallback) = match hit {
        Hit::Song(track) => (
            Kind::Song,
            format!("song-artist-{place}"),
            Credits::Song(track),
            SharedString::from(track.artists.clone()),
        ),
        Hit::Album(album) => (
            Kind::Album,
            format!("album-artist-{place}"),
            Credits::Named(&album.artist_refs),
            album.artists.clone().into(),
        ),
        Hit::Playlist(list) if !list.owner.is_empty() => (
            Kind::Playlist,
            format!("playlist-owner-{place}"),
            Credits::Named(&[]),
            list.owner.clone().into(),
        ),
        Hit::Artist(_)
        | Hit::Playlist(_)
        | Hit::Radio(_)
        | Hit::Station(_)
        | Hit::Set(_)
        | Hit::Listing(_) => {
            return ui::ClippedText::new("meta", hit.meta(compact, cx)).into_any_element();
        }
    };

    let links = InlineLinks::artists(id, artists, fallback, muted).truncate();
    if !compact {
        return links.into_any_element();
    }

    let album = match hit {
        Hit::Song(track) if !track.album.is_empty() => Some(
            InlineLinks::new(
                format!("song-album-{place}"),
                [InlineLink::new(
                    track.album.clone(),
                    album_page(track).map(|_| track.album.clone().into()),
                )],
                track.album.clone(),
                muted,
            )
            .truncate()
            .when_some(album_page(track), |links, page| {
                let ahead = peek(&page);
                links
                    .on_click(move |_, cx| navigate(page.clone(), cx))
                    .when_some(ahead, |links, ahead| {
                        links.on_rest(move |_, resting, cx| {
                            rest(ahead.clone(), Spot::Link, resting, cx)
                        })
                    })
            }),
        ),
        _ => None,
    };

    div()
        .flex()
        .min_w_0()
        .gap_1()
        .child(div().flex_none().child(kind.tag()))
        .child(links)
        .when_some(album, |this, album| {
            this.child(div().flex_none().child(BULLET)).child(album)
        })
        .into_any_element()
}
