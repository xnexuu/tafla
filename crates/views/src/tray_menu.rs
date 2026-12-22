//! The player and menu the tray icon opens on Windows, in place of the plain system menu. This
//! is only what the window draws and what its keys do; `sonora` opens the window, places it by
//! the tray and carries out what is chosen.

use gpui::accesskit::{Role, Toggled};
use gpui::prelude::*;
use gpui::{
    App, BoxShadow, Context, Div, Entity, FocusHandle, FontWeight, Hsla, KeyDownEvent, Pixels,
    Render, SharedString, Size, Window, div, px, size,
};
use i18n::t;
use music::Track;
use state::{Playback, Repeat, Shuffle, Sonora};
use ui::{
    ActiveTheme as _, Artwork, Button, Label, Metrics, Scrubber, ScrubberState, Text, Theme, Waves,
    clock,
};

use crate::root::{Root, ui_font};
use crate::shared::adaptive::Adaptive;
use crate::shared::ambient::Ambient;
use crate::shared::seek;
use crate::shared::transport::{self, PLAY_SIDE};

/// The clear room around the panel, which its shadow falls in.
const MARGIN: Pixels = px(20.);
/// The panel's shadow: how far it drops, how wide it blurs and how dark it is. It has all but
/// faded out by the end of `MARGIN`.
const SHADOW_DROP: Pixels = px(3.);
const SHADOW_BLUR: Pixels = px(7.);
const SHADOW: f32 = 0.34;
/// How wide the panel is, as a share of a page's cover.
const WIDTH: f32 = 2.15;
/// How thick the progress line is, as a share of a seek bar's track.
const LINE: f32 = 0.75;
/// How far the cover's colours are mixed into the page under a dark theme and under a light one,
/// and the most saturation they keep.
const VEIL_DARK: f32 = 0.4;
const VEIL_LIGHT: f32 = 0.65;
const SATURATION: f32 = 0.55;
/// The contrast the text keeps against every colour under it, how far a colour that falls short
/// moves towards the page per try and how many tries it gets.
const READABLE: f32 = 6.8;
const READABLE_STEP: f32 = 0.12;
const READABLE_TRIES: usize = 24;

/// What the keys walk while something plays, from top to bottom and left to right.
const PLAYING: &[&[Spot]] = &[
    &[Spot::Song],
    &[
        Spot::Shuffle,
        Spot::Previous,
        Spot::Play,
        Spot::Next,
        Spot::Repeat,
    ],
    &[Spot::Show],
    &[Spot::Settings],
    &[Spot::Quit],
];
/// What the keys walk while nothing does.
const QUIET: &[&[Spot]] = &[&[Spot::Show], &[Spot::Settings], &[Spot::Quit]];
const SPOTS: usize = Spot::Quit as usize + 1;

/// What was chosen in the tray menu. The window is already on its way out by then. Playback is
/// not here, since its buttons act on their own and leave the menu open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayChoice {
    Show,
    /// The page of the song that is playing.
    Song,
    Settings,
    Quit,
}

type Choose = Box<dyn Fn(TrayChoice)>;

/// Everything in the menu the keyboard can reach.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spot {
    Song,
    Shuffle,
    Previous,
    Play,
    Next,
    Repeat,
    Show,
    Settings,
    Quit,
}

/// Where a key moves the keyboard from the spot it is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Up,
    Down,
    Left,
    Right,
    First,
    Last,
    /// The next or the previous spot in reading order, which wraps around.
    Onward,
    Back,
}

/// The tray menu: the song that is playing with its transport, then the rows that show the main
/// window, open its settings and quit. It closes its own window once it loses the focus, on
/// Escape, on a press beside the panel and after a choice.
pub struct TrayMenu {
    playback: Entity<Playback>,
    choose: Choose,
    /// The window's own focus, held until a key moves it onto a spot.
    focus: FocusHandle,
    spots: [FocusHandle; SPOTS],
    seek: ScrubberState,
    /// How far along the progress line was drawn last, in device pixels, so a position report
    /// that moves it by less draws nothing.
    drawn: i64,
    scale: f32,
    /// Whether the window was active once, since it opens before it is and only losing the
    /// focus closes it.
    active: bool,
    /// Keeps the theme on the cover while there is no main window to do it.
    _adaptive: Option<Entity<Adaptive>>,
}

impl TrayMenu {
    /// The clear room between the window's edges and the panel.
    pub const MARGIN: Pixels = MARGIN;

    /// Builds the menu for `window`. `choose` hears what is picked before the window goes.
    pub fn new(
        choose: impl Fn(TrayChoice) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let sonora = Sonora::global(cx);
        let playback = sonora.playback.clone();
        let queue = sonora.queue.clone();
        let devices = sonora.devices.clone();
        let listening = sonora.listening.clone();
        let settings = sonora.settings.clone();
        let ticks = playback.read(cx).ticks().clone();
        cx.observe_in(&playback, window, |this, _, window, cx| {
            this.follow_focus(window, cx);
            cx.notify();
        })
        .detach();
        cx.observe_in(&devices, window, |this, _, window, cx| {
            this.follow_focus(window, cx);
            cx.notify();
        })
        .detach();
        cx.observe(&queue, |_, _, cx| cx.notify()).detach();
        cx.observe(&listening, |_, _, cx| cx.notify()).detach();
        cx.observe(&settings, |_, _, cx| cx.notify()).detach();
        cx.observe(&ticks, |this, _, cx| {
            if this.drawn != this.reached(cx) {
                cx.notify();
            }
        })
        .detach();
        cx.observe_window_activation(window, |this, window, _| {
            match (window.is_window_active(), this.active) {
                (true, _) => this.active = true,
                (false, true) => window.remove_window(),
                (false, false) => {}
            }
        })
        .detach();

        let main = cx
            .windows()
            .iter()
            .any(|window| window.downcast::<Root>().is_some());
        let adaptive = (!main).then(|| cx.new(|cx| Adaptive::new(playback.clone(), cx)));
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        Self {
            playback,
            choose: Box::new(choose),
            focus,
            spots: std::array::from_fn(|_| cx.focus_handle()),
            seek: ScrubberState::new("tray-progress"),
            drawn: 0,
            scale: 1.,
            active: false,
            _adaptive: adaptive,
        }
    }

    /// How large the window has to be for what the menu shows now, before the interface scale.
    /// It changes as something starts or stops playing and with the text size.
    pub fn size(cx: &App) -> Size<Pixels> {
        let metrics = &cx.theme().metrics;
        let playing = Sonora::global(cx).playback.read(cx).has_shown_track(cx);
        let top = match playing {
            true => song_height(metrics) + line_height(metrics) + transport_height(metrics),
            false => metrics.field,
        };
        let height =
            top + rule_height(metrics) + metrics.field * QUIET.len() as f32 + metrics.pad * 2.;
        size(
            metrics.cover * WIDTH + MARGIN * 2.,
            height.ceil() + MARGIN * 2.,
        )
    }

    fn choose(&mut self, choice: TrayChoice, window: &mut Window) {
        (self.choose)(choice);
        window.remove_window();
    }

    fn handle(&self, spot: Spot) -> &FocusHandle {
        &self.spots[spot as usize]
    }

    /// The rows the keys walk now.
    fn lines(&self, cx: &App) -> &'static [&'static [Spot]] {
        match self.playback.read(cx).has_shown_track(cx) {
            true => PLAYING,
            false => QUIET,
        }
    }

    fn focused(&self, window: &Window, cx: &App) -> Option<Spot> {
        self.lines(cx)
            .iter()
            .flat_map(|line| line.iter())
            .copied()
            .find(|spot| self.handle(*spot).is_focused(window))
    }

    /// Takes the focus back when the spot that had it is no longer shown, so the keys still
    /// reach the menu.
    fn follow_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.focused(window, cx).is_none() {
            self.focus.focus(window, cx);
        }
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let step = match event.keystroke.key.as_str() {
            "escape" => return window.remove_window(),
            "up" => Step::Up,
            "down" => Step::Down,
            "left" => Step::Left,
            "right" => Step::Right,
            "home" => Step::First,
            "end" => Step::Last,
            "tab" if event.keystroke.modifiers.shift => Step::Back,
            "tab" => Step::Onward,
            _ => return,
        };
        cx.stop_propagation();
        if let Some(spot) = walk(self.lines(cx), self.focused(window, cx), step) {
            self.handle(spot).clone().focus(window, cx);
            cx.notify();
        }
    }

    /// How far through the song playback is, or `None` for a station, which has no end.
    fn progress(&self, cx: &App) -> Option<(f32, SharedString)> {
        let playback = self.playback.read(cx);
        if playback.shown_listen_mode(cx).live() {
            return None;
        }
        let (elapsed, total) = playback.shown_time(cx);
        Some((seek::fraction(elapsed, total), clock(elapsed)))
    }

    /// How many device pixels of the progress line are filled.
    fn reached(&self, cx: &App) -> i64 {
        let fraction = self.progress(cx).map_or(0., |(fraction, _)| fraction);
        let metrics = &cx.theme().metrics;
        let width = metrics.cover * WIDTH - metrics.pad * 4.;
        (f32::from(width) * fraction * self.scale).round() as i64
    }

    /// The cover, title and artists. A press opens the song's page, for a song that has one.
    fn song(&self, track: &Track, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = *cx.theme();
        let metrics = theme.metrics;
        let title = SharedString::from(track.name.clone());
        let artists = SharedString::from(track.artists.clone());
        let said = match artists.is_empty() {
            true => title.clone(),
            false => format!("{title}, {artists}").into(),
        };
        let opens = track.id.is_some();
        div()
            .id("tray-song")
            .role(match opens {
                true => Role::Button,
                false => Role::Group,
            })
            .aria_label(said)
            .flex()
            .flex_none()
            .items_center()
            .gap(metrics.pad * 1.5)
            .h(song_height(&metrics))
            .px(metrics.pad)
            .rounded(inner_radius(&metrics))
            .track_focus(self.handle(Spot::Song))
            .focus_visible(|style| style.bg(theme.table_hover))
            .when(opens, |this| {
                this.cursor_pointer()
                    .hover(|style| style.bg(theme.table_hover))
                    .on_click(
                        cx.listener(|this, _, window, _| this.choose(TrayChoice::Song, window)),
                    )
            })
            .child(
                Artwork::new(track.cover.clone())
                    .size(metrics.list_row)
                    .flex_none()
                    .corner_radius(inner_radius(&metrics)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .child(title),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(theme.text(Text::Small))
                            .text_color(theme.muted_foreground)
                            .child(artists),
                    ),
            )
    }

    /// The thin line that shows how far through the song playback is. A station keeps its room.
    fn line(&self, cx: &App) -> Div {
        let theme = *cx.theme();
        div()
            .flex()
            .flex_none()
            .items_center()
            .h(line_height(&theme.metrics))
            .px(theme.metrics.pad)
            .when_some(self.progress(cx), |this, (fraction, elapsed)| {
                this.child(
                    Scrubber::new(&self.seek, fraction)
                        .name(t!("song-position"))
                        .value(elapsed)
                        .thickness(LINE)
                        .colors(
                            theme.progress_bar,
                            theme.muted_foreground.opacity(0.3),
                            theme.foreground,
                        )
                        .enabled(false),
                )
            })
    }

    /// Previous, play and next as every player here has them, between shuffle and repeat.
    fn transport(&self, cx: &App) -> Div {
        let theme = *cx.theme();
        let waiting = transport::waiting(cx);
        let waiting = waiting.as_ref();
        let playback = &self.playback;
        let round = |spot, button: Button| {
            self.reached_by_keys(spot, button, cx)
                .size(theme.metrics.control)
                .px_0()
                .rounded_full()
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(theme.metrics.pad)
            .h(transport_height(&theme.metrics))
            .child(round(Spot::Shuffle, shuffle(playback, cx)))
            .child(round(
                Spot::Previous,
                transport::previous(playback, false, waiting, cx),
            ))
            .child(
                self.reached_by_keys(
                    Spot::Play,
                    transport::toggle(playback, false, false, waiting, cx)
                        .fill(theme.secondary, theme.secondary_hover),
                    cx,
                ),
            )
            .child(round(
                Spot::Next,
                transport::next(playback, false, waiting, cx),
            ))
            .child(round(Spot::Repeat, repeat(playback, cx)))
    }

    /// Lets the keys reach `button`, which then wears its hover fill.
    fn reached_by_keys(&self, spot: Spot, button: Button, cx: &App) -> Button {
        let fill = cx.theme().secondary_active;
        button
            .track_focus(self.handle(spot))
            .focus_visible(move |style| style.bg(fill))
    }

    fn row(
        &self,
        (id, icon, label): (&'static str, &'static str, SharedString),
        (spot, choice): (Spot, TrayChoice),
        cx: &mut Context<Self>,
    ) -> Button {
        let metrics = cx.theme().metrics;
        self.reached_by_keys(spot, Button::new(id), cx)
            .icon(icon)
            .label(label)
            .w_full()
            .h(metrics.field)
            .justify_start()
            .gap(metrics.pad * 1.5)
            .rounded(inner_radius(&metrics))
            .on_click(cx.listener(move |this, _, window, _| this.choose(choice, window)))
    }

    /// The ground the panel stands on: the page, with the field the workspace floats over
    /// standing still on it in the cover's colours. The window is clear around the panel, so
    /// the field is laid down here rather than blurred out of what is behind.
    fn ground(theme: &Theme, cx: &App) -> Div {
        let radius = theme.metrics.row_radius;
        let page = Hsla {
            a: 1.,
            ..theme.background
        };
        let owned = Sonora::global(cx)
            .settings
            .read(cx)
            .theme_variant()
            .is_some();
        let colors = match owned {
            true => {
                let pool = Hsla {
                    a: 1.,
                    ..theme.selection
                };
                [0., 0.1, 0.2, 0.4, 0.6].map(|depth| ui::mix(pool, page, depth))
            }
            false => Ambient::colors(theme),
        }
        .map(|color| calmed(color, page, theme));
        div()
            .absolute()
            .inset_0()
            .rounded(radius)
            .bg(page)
            .when(theme.field || theme.tint.is_some(), |this| {
                this.child(
                    div()
                        .absolute()
                        .inset_0()
                        .child(Waves::new(colors).stage(colors[4]).corner_radius(radius)),
                )
            })
            // The fill and hairline of `Glass::panel_surface`, without its blur. The field has
            // nothing sharp in it to blur, and this close to the panel's edge the blur would
            // pull the clear margin in and thin the edge out.
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(radius)
                    .border_1()
                    .border_color(theme.panel_edge())
                    .bg(theme.panel_fill()),
            )
    }
}

impl Render for TrayMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let metrics = theme.metrics;
        let settings = Sonora::global(cx).settings.read(cx);
        let zoom = settings.interface_scale();
        let font = ui_font(settings.font(), i18n::language() == i18n::Language::Persian);
        window.set_rem_size(theme.font_size);
        window.set_zoom(zoom, cx);
        self.scale = window.scale_factor();
        self.drawn = self.reached(cx);

        let track = self.playback.read(cx).shown_track(cx);
        div()
            .size_full()
            .p(MARGIN)
            .font(font)
            .text_size(theme.font_size)
            .text_color(theme.foreground)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key_down))
            .child(
                div()
                    .id("tray-panel")
                    .relative()
                    .flex()
                    .flex_col()
                    .size_full()
                    .p(metrics.pad)
                    .rounded(metrics.row_radius)
                    .shadow(vec![
                        BoxShadow::new(Pixels::ZERO, SHADOW_DROP, gpui::black().opacity(SHADOW))
                            .blur_radius(SHADOW_BLUR),
                    ])
                    // The clear margin belongs to the window, so a press there never reaches
                    // what is under it and has to close the menu itself.
                    .on_mouse_down_out(|_, window, _| window.remove_window())
                    .child(Self::ground(&theme, cx))
                    .map(|this| match &track {
                        Some(track) => this
                            .child(self.song(track, cx))
                            .child(self.line(cx))
                            .child(self.transport(cx)),
                        None => this.child(
                            div()
                                .flex()
                                .flex_none()
                                .items_center()
                                .h(metrics.field)
                                .px(metrics.pad * 1.5)
                                .text_size(theme.text(Text::Small))
                                .text_color(theme.muted_foreground)
                                .child(
                                    Label::new(t!("player-nothing-playing")).spoken("tray-quiet"),
                                ),
                        ),
                    })
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .h(rule_height(&metrics))
                            .px(metrics.pad)
                            .child(div().h_px().w_full().bg(theme.border)),
                    )
                    .child(self.row(
                        ("tray-show", "icons/maximize.svg", t!("tray-show")),
                        (Spot::Show, TrayChoice::Show),
                        cx,
                    ))
                    .child(self.row(
                        ("tray-settings", "icons/settings.svg", t!("app-settings")),
                        (Spot::Settings, TrayChoice::Settings),
                        cx,
                    ))
                    .child(self.row(
                        ("tray-quit", "icons/log-out.svg", t!("app-quit")),
                        (Spot::Quit, TrayChoice::Quit),
                        cx,
                    )),
            )
    }
}

fn shuffle(playback: &Entity<Playback>, cx: &App) -> Button {
    let theme = *cx.theme();
    let held = playback.read(cx);
    let mode = held.shown_shuffle_mode(cx);
    let on = mode.shuffles();
    let live = held.shown_listen_mode(cx).live();
    let playback = playback.clone();
    Button::new("shuffle")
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
        .tint(lit(on, &theme))
        .disabled(live)
        .on_click(move |_, _, cx| {
            playback.update(cx, |playback, cx| playback.cycle_shuffle(cx));
        })
}

fn repeat(playback: &Entity<Playback>, cx: &App) -> Button {
    let theme = *cx.theme();
    let held = playback.read(cx);
    let mode = held.shown_repeat(cx);
    let live = held.shown_listen_mode(cx).live();
    let playback = playback.clone();
    Button::new("repeat")
        .icon(match mode {
            Repeat::One => "icons/repeat-one.svg",
            _ => "icons/repeat.svg",
        })
        .blending()
        .indicator(mode != Repeat::Off)
        .tooltip_above(match mode {
            Repeat::Off => "player-repeat",
            Repeat::All => "player-repeat-all",
            Repeat::One => "player-repeat-one",
        })
        .tint(lit(mode != Repeat::Off, &theme))
        .disabled(live)
        .on_click(move |_, _, cx| {
            playback.update(cx, |playback, cx| playback.cycle_repeat(cx));
        })
}

fn lit(on: bool, theme: &Theme) -> Hsla {
    match on {
        true => theme.primary,
        false => theme.muted_foreground,
    }
}

/// How round the rows and the cover are, so their corners run along the panel's.
fn inner_radius(metrics: &Metrics) -> Pixels {
    metrics.row_radius - metrics.pad
}

fn song_height(metrics: &Metrics) -> Pixels {
    metrics.list_row + metrics.pad * 2.
}

fn line_height(metrics: &Metrics) -> Pixels {
    metrics.pad * 2.
}

fn transport_height(metrics: &Metrics) -> Pixels {
    metrics.control * PLAY_SIDE + metrics.pad
}

fn rule_height(metrics: &Metrics) -> Pixels {
    metrics.pad * 2.
}

/// `color` veiled towards the `page`, and on towards it until the theme's text reads on it under
/// the panel's fill.
fn calmed(color: Hsla, page: Hsla, theme: &Theme) -> Hsla {
    let veil = match theme.is_dark() {
        true => VEIL_DARK,
        false => VEIL_LIGHT,
    };
    let held = Hsla {
        s: color.s.min(SATURATION),
        ..color
    };
    let mut calm = ui::mix(held, page, veil);
    for _ in 0..READABLE_TRIES {
        if ui::contrast(theme.foreground, calm.blend(theme.panel_fill())) >= READABLE {
            break;
        }
        calm = ui::mix(calm, page, READABLE_STEP);
    }
    calm
}

/// The spot `step` leads to from `from` over `lines`, `None` when there is nowhere to go. A line
/// entered from above or below is entered in its middle. With no spot yet, a step forward
/// starts at the first line and a step back at the last.
fn walk(lines: &[&[Spot]], from: Option<Spot>, step: Step) -> Option<Spot> {
    let middle = |line: &&[Spot]| line.get(line.len() / 2).copied();
    let first = lines.first()?;
    let last = lines.last()?;
    let place = from.and_then(|from| {
        lines.iter().enumerate().find_map(|(row, line)| {
            let column = line.iter().position(|spot| *spot == from)?;
            Some((row, column))
        })
    });
    let Some((row, column)) = place else {
        return match step {
            Step::Up | Step::Back | Step::Last => middle(last),
            _ => middle(first),
        };
    };
    match step {
        Step::Up => middle(row.checked_sub(1).map_or(last, |row| &lines[row])),
        Step::Down => middle(lines.get(row + 1).unwrap_or(first)),
        Step::Left => lines[row].get(column.checked_sub(1)?).copied(),
        Step::Right => lines[row].get(column + 1).copied(),
        Step::First => middle(first),
        Step::Last => middle(last),
        Step::Onward => lines[row]
            .get(column + 1)
            .or_else(|| lines.get(row + 1).unwrap_or(first).first())
            .copied(),
        Step::Back => match column.checked_sub(1) {
            Some(column) => lines[row].get(column).copied(),
            None => row
                .checked_sub(1)
                .map_or(last, |row| &lines[row])
                .last()
                .copied(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn up_and_down_cross_the_transport_at_play() {
        let step = |from, step| walk(PLAYING, from, step);
        assert_eq!(step(Some(Spot::Song), Step::Down), Some(Spot::Play));
        assert_eq!(step(Some(Spot::Shuffle), Step::Down), Some(Spot::Show));
        assert_eq!(step(Some(Spot::Show), Step::Up), Some(Spot::Play));
        assert_eq!(step(Some(Spot::Quit), Step::Down), Some(Spot::Song));
        assert_eq!(step(Some(Spot::Repeat), Step::Right), None);
    }

    #[test]
    fn a_menu_opened_by_hand_starts_at_either_end() {
        assert_eq!(walk(QUIET, None, Step::Down), Some(Spot::Show));
        assert_eq!(walk(QUIET, None, Step::Up), Some(Spot::Quit));
    }

    #[test]
    fn tab_reads_through_every_spot_and_wraps() {
        let mut spot = Some(Spot::Song);
        for _ in 0..SPOTS {
            spot = walk(PLAYING, spot, Step::Onward);
        }
        assert_eq!(spot, Some(Spot::Song));
        assert_eq!(walk(PLAYING, spot, Step::Back), Some(Spot::Quit));
    }
}
