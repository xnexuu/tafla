use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{AnyElement, App, Entity, SharedString, Window, div};
use i18n::{FluentArgs, Value as _, t};
use music::{Track, TrackId};
use router::{Destination, SettingsPage, navigate};
use state::{Hit, Outcome, Search, Shelf, SideNote, SideTrouble, Sonora, Toast, Toasts};
use ui::{
    ActiveTheme as _, Badge, Button, Card, Perch, Pin, PinKind, Spinner, Tipped as _, Vacancy,
};

use crate::shared::marks::ProviderMark;

#[derive(Clone, IntoElement)]
pub(crate) struct ServiceMark {
    pub(crate) icon: &'static str,
    pub(crate) label: SharedString,
}

impl ServiceMark {
    pub(crate) fn of(track: &Track, cx: &App) -> Option<Self> {
        let id = track.id.as_ref()?;
        let slot = &id.side()?.slot;
        let session = Sonora::global(cx).session.read(cx);
        let name = session
            .provider_for(id)
            .map_or(&**slot, |provider| provider.name());
        Some(Self {
            icon: ProviderMark::of(slot).logo(),
            label: t!("side-from", name = name),
        })
    }
}

impl RenderOnce for ServiceMark {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .id("song-service")
            .role(Role::Image)
            .aria_label(self.label.clone())
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(cx.theme().metrics.control_small)
            .child(Badge::icon(self.icon))
            .tip_label(self.label, Perch::Above)
    }
}

pub(crate) fn marked(card: Card, hit: &Hit, cx: &App) -> Card {
    let mark = match hit {
        Hit::Song(track) => ServiceMark::of(track, cx),
        _ => None,
    };
    match mark {
        Some(mark) => card.mark(mark.icon, mark.label),
        None => card,
    }
}

pub(crate) fn savable(track: &Track, cx: &App) -> bool {
    let library = Sonora::global(cx).library.read(cx);
    let id = track.id.as_ref();
    id.is_some_and(|id| library.takes_heart(id, cx))
}

pub(crate) struct HeartTip {
    pub(crate) key: &'static str,
    pub(crate) service: Option<SharedString>,
}

impl HeartTip {
    pub(crate) fn plain(saved: bool) -> Self {
        Self {
            key: match saved {
                true => "menu-remove-from-library",
                false => "menu-add-to-library",
            },
            service: None,
        }
    }

    pub(crate) fn of(id: Option<&TrackId>, saved: bool, cx: &App) -> Self {
        let session = Sonora::global(cx).session.read(cx);
        let side = id.and_then(TrackId::side);
        match side.and_then(|side| session.service_at(&side.slot)) {
            Some(name) => Self {
                key: match saved {
                    true => "menu-side-unlike",
                    false => "menu-side-like",
                },
                service: Some(name.into()),
            },
            None => Self::plain(saved),
        }
    }

    pub(crate) fn shared<'a>(
        ids: impl IntoIterator<Item = &'a TrackId>,
        saved: bool,
        cx: &App,
    ) -> Self {
        let mut ids = ids.into_iter();
        let first = ids.next();
        let slot = |id: &TrackId| id.side().map(|side| side.slot.clone());
        let one = first.is_some_and(|first| ids.all(|id| slot(id) == slot(first)));
        Self::of(first.filter(|_| one), saved, cx)
    }
}

pub(crate) fn has_page(track: &Track) -> bool {
    track.id.is_some() && !track.is_side()
}

pub(crate) fn is_side_pin(pin: &Pin) -> bool {
    pin.kind == PinKind::Song && state::pinned_track(pin).side().is_some()
}

pub(crate) fn taken(pins: &[Pin], shelf: Shelf) -> Option<(Vec<Pin>, usize)> {
    let own: Vec<Pin> = pins
        .iter()
        .filter(|pin| !is_side_pin(pin))
        .cloned()
        .collect();
    let fits = |pin: &Pin| {
        pin.kind == PinKind::Song && Shelf::of_track(&state::pinned_track(pin)) == Some(shelf)
    };
    let left_out = pins.len() - own.len();
    (!own.is_empty() && own.iter().all(fits)).then_some((own, left_out))
}

pub(crate) fn sides<'a>(ids: impl IntoIterator<Item = &'a TrackId>) -> usize {
    ids.into_iter().filter(|id| id.side().is_some()).count()
}

pub(crate) fn tell_left_out(count: usize, cx: &mut App) {
    if count > 0 {
        Toasts::post(Toast::new(Outcome::Info, "side-left-out").count(count), cx);
    }
}

pub(crate) fn text(note: &SideNote) -> SharedString {
    let mut args = FluentArgs::new();
    args.set("name", note.service.value());
    i18n::lookup(note.key(), Some(&args))
}

pub(crate) fn note(
    id: &'static str,
    note: &SideNote,
    search: &Entity<Search>,
    cx: &App,
) -> AnyElement {
    let said = Vacancy::new(text(note)).spoken(id);
    if note.trouble.is_none() {
        return div()
            .flex()
            .flex_col()
            .items_center()
            .gap(cx.theme().metrics.pad)
            .p(cx.theme().metrics.pad * 2.)
            .child(Spinner::new(SharedString::from(format!("{id}-waiting"))))
            .child(said)
            .into_any_element();
    }
    let query = search.read(cx).query().to_owned();
    let search = search.clone();
    let retry = Button::new(SharedString::from(format!("{id}-retry")))
        .label(t!("trouble-retry"))
        .on_click(move |_, _, cx| search.update(cx, |search, cx| search.ask(&query, cx)));
    let sign_in = (note.trouble == Some(SideTrouble::Lapsed)).then(|| {
        Button::new(SharedString::from(format!("{id}-sign-in")))
            .label(t!("toast-sign-in"))
            .on_click(|_, _, cx| navigate(Destination::Settings(SettingsPage::Accounts), cx))
    });
    said.action(
        div()
            .flex()
            .gap(cx.theme().metrics.pad)
            .children(sign_in)
            .child(retry),
    )
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::menus::Item;
    use crate::shared::pins::{Pinned as _, carried};

    fn track(id: &str) -> Track {
        Track {
            id: Some(id.into()),
            name: id.to_owned(),
            playable: true,
            ..Track::default()
        }
    }

    fn drag(ids: &[&str]) -> Vec<Pin> {
        ids.iter().filter_map(|id| carried(&track(id))).collect()
    }

    const SIDE: &str = "side:soundcloud:1";

    #[test]
    fn a_side_song_offers_no_page_or_pin() {
        for (id, page, pins) in [
            ("1", true, true),
            ("local:/a.mp3", true, true),
            (SIDE, false, false),
        ] {
            let track = track(id);
            assert_eq!(has_page(&track), page, "{id}");
            assert_eq!(track.pin().is_some(), pins, "{id}");
            assert_eq!(Item::Track(track).pin().is_some(), pins, "{id}");
        }
        assert!(!has_page(&Track::default()));
    }

    #[test]
    fn a_side_song_is_carried_within_the_queue_and_known_on_a_drop() {
        let pins = drag(&["1", SIDE]);
        assert_eq!(pins.len(), 2);
        assert!(!is_side_pin(&pins[0]));
        assert!(is_side_pin(&pins[1]));
        assert!(!is_side_pin(&Pin::new(PinKind::Album, SIDE, "Album")));
    }

    #[test]
    fn a_playlist_takes_the_main_songs_of_a_mixed_drag() {
        let ids = |taken: Option<(Vec<Pin>, usize)>| {
            taken.map(|(pins, left_out)| {
                let ids: Vec<String> = pins.into_iter().map(|pin| pin.id).collect();
                (ids, left_out)
            })
        };
        let of = |songs: &[&str], shelf| ids(taken(&drag(songs), shelf));
        let some = |songs: &[&str], left_out| {
            Some((songs.iter().map(|id| (*id).to_owned()).collect(), left_out))
        };
        assert_eq!(of(&["1", "2"], Shelf::Streaming), some(&["1", "2"], 0));
        assert_eq!(
            of(&["1", SIDE, "2"], Shelf::Streaming),
            some(&["1", "2"], 1)
        );
        assert_eq!(of(&[SIDE], Shelf::Streaming), None);
        assert_eq!(of(&[SIDE], Shelf::Local), None);
        assert_eq!(of(&["1", "local:/a.mp3"], Shelf::Streaming), None);
        assert_eq!(
            of(&["local:/a.mp3", SIDE], Shelf::Local),
            some(&["local:/a.mp3"], 1)
        );
    }
}
