use gpui::accesskit::Toggled;
use gpui::prelude::*;
use gpui::{App, Entity, SharedString, Window, div};
use i18n::t;
use state::{Held, ListenMode, Playback, Repeat, Shuffle, Sonora};
use ui::{ActiveTheme as _, Button, IconSwap, Side};

use crate::chrome::NextPeek;
use crate::shared::ambient;
use crate::shared::beside::{HeartTip, ServiceMark, savable};

pub(crate) const PLAY_SIDE: f32 = 1.25;
const PLAY_GLYPH: f32 = 0.65;
const PLAY_FADED: f32 = 0.55;

/// The heart that shows whether `track` is saved. A click toggles the track shown at click time.
#[derive(IntoElement)]
pub(crate) struct LikeButton {
    /// Whether the track has an id the library could hold.
    known: bool,
    saved: bool,
    /// Whether the track is a radio station, which is kept on the Radio page and never in a
    /// library.
    station: bool,
    playback: Entity<Playback>,
    frosted: bool,
    service: Option<ServiceMark>,
    tip: HeartTip,
}

/// The shuffle, previous, play, next and repeat buttons of a player. `big` is only true in
/// fullscreen, where these buttons float over the ambient background and so blur their hover
/// fills. Without that background, and on the flat player bar, the blur would show nothing. In a
/// player bar the play button stands larger than the rest, with a filled glyph.
#[derive(IntoElement)]
pub(crate) struct Transport {
    playback: Entity<Playback>,
    big: bool,
    peek: Option<Entity<NextPeek>>,
}

impl LikeButton {
    pub(crate) fn new(track: Option<&music::Track>, playback: &Entity<Playback>, cx: &App) -> Self {
        let id = track.and_then(|track| track.id.as_ref());
        let library = Sonora::global(cx).library.read(cx);
        let saved = id.is_some_and(|id| library.saved(id));
        Self {
            known: match track.filter(|track| track.is_side()) {
                Some(track) => savable(track, cx),
                None => id.is_some(),
            },
            saved,
            tip: HeartTip::of(id, saved, cx),
            station: ListenMode::of(track).live(),
            playback: playback.clone(),
            frosted: false,
            service: track.and_then(|track| ServiceMark::of(track, cx)),
        }
    }

    pub(crate) fn places(track: Option<&music::Track>, cx: &App) -> usize {
        match track.is_some_and(|track| track.is_side() && savable(track, cx)) {
            true => 2,
            false => 1,
        }
    }

    /// Blurs the hover fill, for a heart floating over the ambient background.
    pub(crate) fn frosted(mut self, frosted: bool) -> Self {
        self.frosted = frosted;
        self
    }
}

impl RenderOnce for LikeButton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let service = match (self.service, self.known) {
            (Some(service), false) => return service.into_any_element(),
            (service, _) => service,
        };
        let theme = *cx.theme();
        let library = Sonora::global(cx).library.clone();
        let playback = self.playback;
        let saved = self.saved;
        // a station's heart keeps its room so the controls beside it stay where they are
        let station = self.station;

        let heart = Button::new("toggle-liked-track")
            .ghost()
            .backgroundless()
            .small()
            .icon(match saved {
                true => "icons/heart-filled.svg",
                false => "icons/heart.svg",
            })
            .tooltip_above(self.tip.key)
            .when_some(self.tip.service, Button::tooltip_name)
            .tint(match saved {
                true => theme.primary,
                false => theme.muted_foreground,
            })
            .when(saved, Button::beating)
            .when(self.frosted, Button::frosted)
            .disabled(!self.known || station)
            .when(station, |button| button.invisible())
            .on_click(move |_, _, cx| {
                // `track` always returns the local track, which is not the currently played track
                // if remote playback has taken over. Use `shown_track` instead.
                if let Some(track) = playback.read(cx).shown_track(cx) {
                    library.update(cx, |library, cx| library.toggle(track, cx));
                }
            });
        match service {
            Some(service) => div()
                .flex()
                .flex_none()
                .items_center()
                .gap_1()
                .child(heart)
                .child(service)
                .into_any_element(),
            None => heart.into_any_element(),
        }
    }
}

impl Transport {
    pub(crate) fn new(playback: &Entity<Playback>) -> Self {
        Self {
            playback: playback.clone(),
            big: false,
            peek: None,
        }
    }

    pub(crate) fn big(mut self, big: bool) -> Self {
        self.big = big;
        self
    }

    pub(crate) fn peek(mut self, peek: &Entity<NextPeek>) -> Self {
        self.peek = Some(peek.clone());
        self
    }
}

/// Why the transport is off while a Session waits for a song that cannot play here, and whether
/// moving to another song waits too. Only the listener hosting the Session can move it off such
/// a song, so for everyone else the whole transport holds.
pub(crate) struct Waiting {
    said: SharedString,
    moving_on: bool,
}

impl Waiting {
    pub(crate) fn holds_next(&self) -> bool {
        self.moving_on
    }
}

impl RenderOnce for Transport {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let (playback, big) = (&self.playback, self.big);
        let frosted = big && ambient::shown(cx);
        let waiting = waiting(cx);

        div()
            .flex()
            .items_center()
            .gap_2()
            .child(shuffle(playback, frosted, cx))
            .child(previous(playback, frosted, waiting.as_ref(), cx))
            .child(toggle(playback, big, frosted, waiting.as_ref(), cx))
            .map(|this| match self.peek {
                Some(peek) => this.child(peek),
                None => this.child(next(playback, frosted, waiting.as_ref(), cx)),
            })
            .child(repeat(playback, frosted, cx))
    }
}

/// What the Session is waiting for, when playback here is held for a song it plays and this
/// service does not have.
pub(crate) fn waiting(cx: &App) -> Option<Waiting> {
    let listening = Sonora::global(cx).listening.read(cx);
    let (song, held) = listening.held()?;
    let name = song.as_ref();
    Some(Waiting {
        said: match held {
            Held::Looking => t!("player-session-looking", name = name),
            Held::MovingOn => t!("player-session-held", name = name),
        },
        moving_on: listening.held_from_moving_on(),
    })
}

/// Turns a button off with what the Session waits for on hover, when `holds` says this one
/// waits too.
fn waited(button: Button, waiting: Option<&Waiting>, holds: bool) -> Button {
    match waiting.filter(|_| holds) {
        Some(waiting) => button.disabled(true).reason(waiting.said.clone()),
        None => button,
    }
}

pub(crate) fn toggle(
    playback: &Entity<Playback>,
    big: bool,
    frosted: bool,
    waiting: Option<&Waiting>,
    cx: &App,
) -> Button {
    let held = playback.read(cx);
    let steered = Sonora::global(cx).devices.read(cx).steered();
    let playing = steered
        .as_ref()
        .map_or_else(|| held.wants_playing(), |remote| remote.state.playing);
    let idle = held.track().is_none() && steered.is_none() && !held.can_restart_queue(cx);
    // A station stops rather than pauses, since there is nothing to come back to
    let live = held.shown_listen_mode(cx).live();
    let playback = playback.clone();

    let (icon, tooltip) = match (playing, live) {
        (true, true) => ("icons/stop-filled.svg", "play-stop"),
        (true, false) => ("icons/pause-filled.svg", "play-pause"),
        (false, _) => ("icons/play-filled.svg", "play-resume"),
    };
    let theme = *cx.theme();
    let side = theme.metrics.control * PLAY_SIDE;
    let ink = match idle || waiting.is_some() {
        true => theme.muted_foreground.opacity(PLAY_FADED),
        false => theme.foreground,
    };

    // One id for both states, so the button keeps its press and swaps one icon for the other.
    let button = Button::new("play-pause")
        .ghost()
        .when(frosted, Button::frosted)
        .map(|button| match big {
            true => button.icon(icon),
            false => button
                .size(side)
                .px_0()
                .rounded_full()
                .leading(IconSwap::new("play-glyph", icon, side * PLAY_GLYPH, ink)),
        })
        .tooltip_above(tooltip)
        .disabled(idle)
        .on_click(move |_, _, cx| {
            playback.update(cx, |playback, cx| playback.toggle_play(cx));
        });
    // play and pause are held for every member, the host included: the Session stays on the
    // song, and nothing here would be heard by anyone else
    waited(button, waiting, true)
}

fn shuffle(playback: &Entity<Playback>, frosted: bool, cx: &App) -> Button {
    let theme = *cx.theme();
    let mode = playback.read(cx).shown_shuffle_mode(cx);
    let on = mode.shuffles();
    let live = playback.read(cx).shown_listen_mode(cx).live();
    let playback = playback.clone();

    Button::new("shuffle")
        .ghost()
        .when(frosted, Button::frosted)
        .small()
        .icon(match mode {
            Shuffle::Smart => "icons/shuffle-smart.svg",
            _ => "icons/shuffle.svg",
        })
        .blending()
        .indicator(on)
        .aria_toggled(Toggled::from(on))
        .tooltip_above(match mode {
            Shuffle::Off => "player-shuffle",
            Shuffle::On => "player-shuffle-on",
            Shuffle::Smart => "player-shuffle-smart",
        })
        .tint(match on {
            true => theme.primary,
            false => theme.muted_foreground,
        })
        .disabled(live)
        .on_click(move |_, _, cx| {
            playback.update(cx, |playback, cx| playback.cycle_shuffle(cx));
        })
}

fn repeat(playback: &Entity<Playback>, frosted: bool, cx: &App) -> Button {
    let theme = *cx.theme();
    let repeat = playback.read(cx).shown_repeat(cx);
    let live = playback.read(cx).shown_listen_mode(cx).live();
    let playback = playback.clone();

    Button::new("repeat")
        .ghost()
        .when(frosted, Button::frosted)
        .small()
        .icon(match repeat {
            Repeat::One => "icons/repeat-one.svg",
            _ => "icons/repeat.svg",
        })
        .blending()
        .indicator(repeat != Repeat::Off)
        .tooltip_above(match repeat {
            Repeat::Off => "player-repeat",
            Repeat::All => "player-repeat-all",
            Repeat::One => "player-repeat-one",
        })
        .tint(match repeat {
            Repeat::Off => theme.muted_foreground,
            _ => theme.primary,
        })
        .disabled(live)
        .on_click(move |_, _, cx| {
            playback.update(cx, |playback, cx| playback.cycle_repeat(cx));
        })
}

pub(crate) fn previous(
    playback: &Entity<Playback>,
    frosted: bool,
    waiting: Option<&Waiting>,
    cx: &App,
) -> Button {
    // a lone station has nowhere to go back to, since going back never restarts one
    let live = playback.read(cx).shown_listen_mode(cx).live();
    let enabled = playback.read(cx).can_previous(cx);
    let playback = playback.clone();

    let button = Button::new("previous")
        .ghost()
        .when(frosted, Button::frosted)
        .small()
        .icon("icons/skip-back.svg")
        .belt(Side::Left)
        .tooltip_above(match live {
            true => "player-previous-station",
            false => "player-previous",
        })
        .disabled(!enabled)
        .on_click(move |_, _, cx| {
            playback.update(cx, |playback, cx| playback.previous(cx));
        });
    waited(button, waiting, waiting.is_some_and(|held| held.moving_on))
}

pub(crate) fn next(
    playback: &Entity<Playback>,
    frosted: bool,
    waiting: Option<&Waiting>,
    cx: &App,
) -> Button {
    let enabled = playback.read(cx).can_next(cx);
    let live = playback.read(cx).shown_listen_mode(cx).live();
    let playback = playback.clone();

    let button = Button::new("next")
        .ghost()
        .when(frosted, Button::frosted)
        .small()
        .icon("icons/skip-forward.svg")
        .belt(Side::Right)
        .tooltip_above(match live {
            true => "player-next-station",
            false => "player-next",
        })
        .disabled(!enabled)
        .on_click(move |_, _, cx| {
            playback.update(cx, |playback, cx| playback.next(cx));
        });
    waited(button, waiting, waiting.is_some_and(|held| held.moving_on))
}
