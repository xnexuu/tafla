use std::collections::{HashMap, HashSet};

use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{App, SharedString, Window, div, svg};
use i18n::{FluentArgs, Value as _, t};
use music::kept::Away;
use music::{Track, TrackId};
use router::{Destination, SettingsPage, navigate};
use state::{Absent, Addition, Outcome, Shelf, Sonora, Target, Toast, Toasts};
use ui::{ActiveTheme as _, Badge, Button, Label, Perch, Pin, PinKind, Text, Tipped as _};

use crate::shared::blend::LOCAL_MARK;
use crate::shared::marks::ProviderMark;
use crate::shared::pins::hauled_song;
use crate::shared::playlist_editor::Edit;

pub(crate) fn mixing(cx: &App) -> bool {
    Sonora::global(cx).session.read(cx).seats().mixing
}

fn takes(id: &TrackId, cx: &App) -> bool {
    !id.is_station() && Sonora::global(cx).session.read(cx).unkept(id).is_none()
}

pub(crate) fn addition(tracks: &[Track], cx: &App) -> Option<Addition> {
    let ids = || tracks.iter().filter_map(|track| track.id.as_ref());
    if !mixing(cx) || !ids().any(|id| takes(id, cx)) {
        return None;
    }
    let songs = tracks
        .iter()
        .filter(|track| track.id.as_ref().is_some_and(|id| !id.is_station()))
        .cloned()
        .collect();
    Some(Addition::songs(songs, Sonora::global(cx).session.read(cx)))
}

pub(crate) fn whole(tracks: Vec<Track>, cx: &App) -> Option<Edit> {
    if !beside_main(tracks.iter().filter_map(|track| track.id.as_ref())) {
        return None;
    }
    let mut seen = HashSet::new();
    let once: Vec<Track> = tracks
        .into_iter()
        .filter(|track| track.id.as_ref().is_some_and(|id| seen.insert(id.clone())))
        .collect();
    Some(Edit::Create {
        addition: addition(&once, cx)?,
        shelf: Shelf::Local,
    })
}

fn beside_main<'a>(ids: impl IntoIterator<Item = &'a TrackId>) -> bool {
    ids.into_iter().any(|id| !id.of_main() && !id.is_station())
}

pub(crate) fn takes_drop(pins: &[Pin], cx: &App) -> bool {
    mixing(cx)
        && pins.first().is_some_and(|pin| pin.kind == PinKind::Song)
        && pins.iter().any(|pin| takes(&state::pinned_track(pin), cx))
}

pub(crate) fn dropped(pins: &[Pin], cx: &App) -> Addition {
    let sonora = Sonora::global(cx);
    let lost: HashSet<TrackId> = pins
        .iter()
        .filter(|pin| hauled_song(pin).is_none())
        .map(state::pinned_track)
        .collect();
    let mut known: Vec<Track> = Vec::new();
    if !lost.is_empty() {
        let queued = sonora.queue.read(cx).tracks();
        let heard = sonora.history.read(cx).tracks().iter();
        let found = queued
            .chain(heard)
            .filter(|track| track.id.as_ref().is_some_and(|id| lost.contains(id)));
        known.extend(found.cloned());
    }
    match gathered(pins, &known) {
        Some(songs) => Addition::songs(songs, sonora.session.read(cx)),
        None => Addition::Tracks(pins.iter().map(state::pinned_track).collect()),
    }
}

fn gathered(pins: &[Pin], known: &[Track]) -> Option<Vec<Track>> {
    let known: HashMap<&TrackId, &Track> = known
        .iter()
        .filter_map(|track| Some((track.id.as_ref()?, track)))
        .collect();
    let song = |pin| {
        let named = || known.get(&state::pinned_track(pin)).copied();
        hauled_song(pin).or_else(named).cloned()
    };
    pins.iter().map(song).collect()
}

pub(crate) fn many_places<'a>(tracks: impl IntoIterator<Item = &'a Track>) -> bool {
    let mut places = tracks
        .into_iter()
        .filter_map(|track| Some(place(track.id.as_ref()?)));
    let Some(first) = places.next() else {
        return false;
    };
    places.any(|place| place != first)
}

#[derive(PartialEq)]
enum Place<'a> {
    Files,
    Main,
    Side(&'a str),
}

fn place(id: &TrackId) -> Place<'_> {
    match id {
        TrackId::Local(_) | TrackId::Station(_) => Place::Files,
        TrackId::Provider(_) => Place::Main,
        TrackId::Side(side) => Place::Side(&side.slot),
    }
}

#[derive(IntoElement)]
pub(crate) struct PlaceMark {
    row: usize,
    icon: &'static str,
    label: SharedString,
}

impl PlaceMark {
    pub(crate) fn of(row: usize, track: &Track, cx: &App) -> Option<Self> {
        let session = Sonora::global(cx).session.read(cx);
        let (slot, name) = match track.id.as_ref()? {
            TrackId::Local(_) => {
                return Some(Self {
                    row,
                    icon: LOCAL_MARK,
                    label: t!("song-local"),
                });
            }
            TrackId::Station(_) => return None,
            TrackId::Provider(_) => (session.provider_slug()?, session.provider_name()?),
            TrackId::Side(side) => (&*side.slot, session.service_at(&side.slot)?),
        };
        Some(Self::from(row, slot, name))
    }

    pub(crate) fn slot(row: usize, slot: &str, cx: &App) -> Self {
        let session = Sonora::global(cx).session.read(cx);
        Self::from(row, slot, session.service_at(slot).unwrap_or(slot))
    }

    fn from(row: usize, slot: &str, name: &str) -> Self {
        Self {
            row,
            icon: ProviderMark::of(slot).logo(),
            label: t!("side-from", name = name),
        }
    }
}

impl RenderOnce for PlaceMark {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .id(("song-place", self.row))
            .role(Role::Image)
            .aria_label(self.label.clone())
            .flex_none()
            .child(Badge::icon(self.icon))
            .tip_label(self.label, Perch::Above)
    }
}

pub(crate) fn absent(track: &Track, cx: &App) -> Option<Absent> {
    Sonora::global(cx).session.read(cx).absent(track)
}

pub(crate) fn lapsed(track: &Track, cx: &App) -> Option<SharedString> {
    let slot = &track.id.as_ref()?.side()?.slot;
    let session = Sonora::global(cx).session.read(cx);
    if !session.side_refused(slot) {
        return None;
    }
    let name = session.service_at(slot).unwrap_or(slot);
    let mut args = FluentArgs::new();
    args.set("name", name.value());
    Some(i18n::lookup("side-lapsed", Some(&args)))
}

pub(crate) fn why(absent: Absent) -> SharedString {
    said(absent.song_key(), absent)
}

fn said(key: &str, absent: Absent) -> SharedString {
    let mut args = FluentArgs::new();
    args.set("count", absent.count);
    args.set("name", absent.name.unwrap_or_default().value());
    i18n::lookup(key, Some(&args))
}

pub(crate) fn turned_away(track: &Track, cx: &mut App) -> bool {
    let Some(absent) = absent(track, cx) else {
        return false;
    };
    let mut toast = Toast::new(Outcome::Info, absent.song_key());
    if let Some(name) = absent.name {
        toast = toast.name(name);
    }
    let toast = match absent.away {
        Away::SwitchOff => toast.action("kept-turn-on", turn_on),
        Away::SignedOut => toast.open("toast-sign-in", Target::ProviderSettings),
        _ => toast,
    };
    Toasts::post(toast, cx);
    true
}

fn turn_on(cx: &mut App) {
    let settings = Sonora::global(cx).settings.clone();
    settings.update(cx, |settings, cx| settings.set_all_services(true, cx));
}

#[derive(IntoElement)]
pub(crate) struct AbsenceNote(Vec<Absent>);

impl AbsenceNote {
    pub(crate) fn new(absences: &[Absent]) -> Option<Self> {
        (!absences.is_empty()).then(|| Self(absences.to_vec()))
    }
}

impl RenderOnce for AbsenceNote {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let lines = self.0.into_iter().enumerate().map(|(place, absent)| {
            let help = match absent.away {
                Away::SwitchOff => Some(
                    Button::new(("absence-turn-on", place))
                        .label(t!("kept-turn-on"))
                        .on_click(|_, _, cx| turn_on(cx)),
                ),
                Away::SignedOut => Some(
                    Button::new(("absence-sign-in", place))
                        .label(t!("toast-sign-in"))
                        .on_click(|_, _, cx| {
                            navigate(Destination::Settings(SettingsPage::Accounts), cx)
                        }),
                ),
                _ => None,
            };
            div()
                .flex()
                .min_w_0()
                .items_center()
                .gap(theme.metrics.pad)
                .child(
                    svg()
                        .path(icons::path("icons/circle-alert.svg"))
                        .size(theme.text(Text::Small))
                        .flex_none()
                        .text_color(theme.muted_foreground),
                )
                .child(
                    Label::new(said(absent.key(), absent))
                        .status(("absence", place))
                        .min_w_0()
                        .text_size(theme.text(Text::Label))
                        .text_color(theme.muted_foreground),
                )
                .children(help.map(|button| button.outline().small().flex_none()))
        });
        div().flex().flex_col().gap_2().min_w_0().children(lines)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::pins::carried;

    fn track(id: &str) -> Track {
        Track {
            id: Some(id.into()),
            ..Track::default()
        }
    }

    fn tracks(ids: &[&str]) -> Vec<Track> {
        ids.iter().map(|id| track(id)).collect()
    }

    #[test]
    fn songs_are_badged_only_among_songs_of_another_place() {
        for (ids, badged) in [
            (&[][..], false),
            (&["1", "2"], false),
            (&["local:/a.mp3", "local:/b.mp3"], false),
            (&["side:soundcloud:1", "side:soundcloud:2"], false),
            (&["1", "local:/a.mp3"], true),
            (&["1", "2", "side:soundcloud:1"], true),
            (&["side:soundcloud:1", "side:tidal:1"], true),
        ] {
            assert_eq!(many_places(&tracks(ids)), badged, "{ids:?}");
        }
        assert!(!many_places(&[track("1"), Track::default()]));
    }

    #[test]
    fn a_queue_is_kept_whole_only_when_the_main_service_cannot_take_it() {
        for (ids, beside) in [
            (&[][..], false),
            (&["1", "2"], false),
            (&["1", "station:http://radio"], false),
            (&["1", "side:soundcloud:1"], true),
            (&["1", "local:/a.mp3"], true),
        ] {
            let tracks = tracks(ids);
            let ids = tracks.iter().filter_map(|track| track.id.as_ref());
            assert_eq!(beside_main(ids), beside, "{tracks:?}");
        }
    }

    #[test]
    fn a_drop_is_kept_with_what_is_known_of_every_song_or_only_named() {
        let songs = tracks(&["1", "side:soundcloud:1"]);
        let pins: Vec<Pin> = songs.iter().filter_map(carried).collect();
        assert_eq!(gathered(&pins, &songs[1..]), None);
        assert_eq!(gathered(&pins, &songs), Some(songs));
    }
}
