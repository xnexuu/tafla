use std::rc::Rc;

use gpui::{Hsla, SharedString};
use music::{ArtistRef, SavedArtist, Track};
use router::{Destination, navigate};
use state::{Peek, Sonora, Spot};
use ui::{InlineLink, InlineLinks, Pin, PinKind};

use crate::shared::ahead::rest;
use crate::shared::beside::artist_page;
use crate::shared::menus::{CardMenu, Item};
use crate::shared::shelved::routed;

pub(crate) enum Credits<'a> {
    Named(&'a [ArtistRef]),
    Song(&'a Track),
}

impl Credits<'_> {
    pub(crate) fn page(&self, at: usize) -> Option<Destination> {
        match self {
            Self::Named(artists) => {
                let artist = artists.get(at)?.id.as_ref()?;
                Some(Destination::Artist(artist.text().into()))
            }
            Self::Song(track) => artist_page(track, at),
        }
    }

    fn links(&self) -> (Vec<InlineLink>, Aside) {
        let artists = match self {
            Self::Named(artists) => artists,
            Self::Song(track) => &*track.artist_refs,
        };
        let mut aside = Vec::new();
        let artists = artists.iter().enumerate();
        let links = artists.map(|(at, artist)| {
            let value = self.page(at).map(|page| match page {
                Destination::Artist(id) => id,
                page => {
                    let link = SharedString::from(format!("beside:{at}"));
                    aside.push((link.clone(), page));
                    link
                }
            });
            InlineLink::new(artist.name.clone(), value)
        });
        (links.collect(), Aside(aside.into()))
    }
}

#[derive(Clone)]
struct Aside(Rc<[(SharedString, Destination)]>);

impl Aside {
    fn page(&self, link: &SharedString) -> Option<Destination> {
        let mut pages = self.0.iter();
        pages
            .find(|(known, _)| known == link)
            .map(|(_, page)| page.clone())
    }
}

impl<'a> From<&'a [ArtistRef]> for Credits<'a> {
    fn from(artists: &'a [ArtistRef]) -> Self {
        Self::Named(artists)
    }
}

impl<'a> From<&'a Vec<ArtistRef>> for Credits<'a> {
    fn from(artists: &'a Vec<ArtistRef>) -> Self {
        Self::Named(artists)
    }
}

impl<'a> From<&'a Track> for Credits<'a> {
    fn from(track: &'a Track) -> Self {
        Self::Song(track)
    }
}

/// Artist names as links, the way every page lists the artists of a track or an album.
pub(crate) trait ArtistLinks {
    /// Links each of `artists` to its page. A right click opens the artist's menu and a drag
    /// hauls a pin of the artist. `fallback` shows when the list is empty.
    fn artists<'a>(
        id: impl Into<SharedString>,
        artists: impl Into<Credits<'a>>,
        fallback: impl Into<SharedString>,
        color: Hsla,
    ) -> Self;
}

impl ArtistLinks for InlineLinks {
    fn artists<'a>(
        id: impl Into<SharedString>,
        artists: impl Into<Credits<'a>>,
        fallback: impl Into<SharedString>,
        color: Hsla,
    ) -> Self {
        let (links, aside) = artists.into().links();
        let (rested, chosen, held) = (aside.clone(), aside.clone(), aside.clone());
        InlineLinks::new(id, links, fallback, color)
            .on_click(move |id, cx| {
                let page = aside.page(&id).unwrap_or(Destination::Artist(id));
                navigate(page, cx);
            })
            .on_rest(move |id, resting, cx| {
                if rested.page(&id).is_none() {
                    rest(Peek::Artist(routed(&id)), Spot::Link, resting, cx);
                }
            })
            .on_secondary(move |link, event, window, cx| {
                let own = link.value.as_ref().filter(|id| chosen.page(id).is_none());
                let Some(id) = own.map(|id| routed(id)) else {
                    return;
                };
                let sonora = Sonora::global(cx);
                let artist = sonora
                    .library
                    .read(cx)
                    .artist(&id)
                    .cloned()
                    .unwrap_or_else(|| SavedArtist {
                        id,
                        name: link.label.to_string(),
                        ..SavedArtist::default()
                    });
                let playback = sonora.playback.clone();
                CardMenu::opener(Item::Artist(artist), playback)(event, window, cx);
            })
            .pin_with(move |link, cx| {
                let id = link.value.as_ref().filter(|id| held.page(id).is_none())?;
                let id = routed(id);
                let library = Sonora::global(cx).library.read(cx);
                let cover = library.artist(&id).and_then(|artist| artist.cover.clone());
                Some(Pin::new(PinKind::Artist, id.to_string(), link.label.as_ref()).cover(cover))
            })
    }
}
