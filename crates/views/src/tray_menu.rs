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

use crate::mini_player::MiniPlayer;
use crate::root::{Root, ui_font};
use crate::shared::adaptive::Adaptive;
use crate::shared::ambient::Ambient;
use crate::shared::beside::has_page;
use crate::shared::seek;
use crate::shared::transport::{self, PLAY_SIDE};

const MARGIN: Pixels = px(20.);
const SHADOW_DROP: Pixels = px(3.);
const SHADOW_BLUR: Pixels = px(7.);
const SHADOW: f32 = 0.34;
const WIDTH: f32 = 2.15;
const LINE: f32 = 0.75;
const VEIL_DARK: f32 = 0.4;
const VEIL_LIGHT: f32 = 0.65;
const SATURATION: f32 = 0.55;
const READABLE: f32 = 6.8;
const READABLE_STEP: f32 = 0.12;
const READABLE_TRIES: usize = 24;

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
const QUIET: &[&[Spot]] = &[&[Spot::Show], &[Spot::Settings], &[Spot::Quit]];
const SPOTS: usize = Spot::Quit as usize + 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayChoice {
    Show,
    Song,
    Settings,
    Quit,
}

type Choose = Box<dyn Fn(TrayChoice)>;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Up,
    Down,
    Left,
    Right,
    First,
    Last,
    Onward,
    Back,
}

pub struct TrayMenu {
    playback: Entity<Playback>,
    choose: Choose,
    focus: FocusHandle,
    spots: [FocusHandle; SPOTS],
    seek: ScrubberState,
    drawn: i64,
    scale: f32,
    active: bool,
    _adaptive: Option<Entity<Adaptive>>,
}

impl TrayMenu {
    pub const MARGIN: Pixels = MARGIN;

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

        let dressed = cx.windows().iter().any(|window| {
            window.downcast::<Root>().is_some() || window.downcast::<MiniPlayer>().is_some()
        });
        let adaptive = (!dressed).then(|| cx.new(|cx| Adaptive::new(playback.clone(), cx)));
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

    fn lines(&self, cx: &App) -> &'static [&'static [Spot]] {
        let playback = self.playback.read(cx);
        match playback.has_shown_track(cx) {
            true => reachable(playback.shown_track(cx).as_ref()),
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

    fn progress(&self, cx: &App) -> Option<(f32, SharedString)> {
        let playback = self.playback.read(cx);
        if playback.shown_listen_mode(cx).live() {
            return None;
        }
        let (elapsed, total) = playback.shown_time(cx);
        Some((seek::fraction(elapsed, total), clock(elapsed)))
    }

    fn reached(&self, cx: &App) -> i64 {
        let fraction = self.progress(cx).map_or(0., |(fraction, _)| fraction);
        let metrics = &cx.theme().metrics;
        let width = metrics.cover * WIDTH - metrics.pad * 4.;
        (f32::from(width) * fraction * self.scale).round() as i64
    }

    fn song(&self, track: &Track, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = *cx.theme();
        let metrics = theme.metrics;
        let title = SharedString::from(track.name.clone());
        let artists = SharedString::from(track.artists.clone());
        let said = match artists.is_empty() {
            true => title.clone(),
            false => format!("{title}, {artists}").into(),
        };
        let opens = has_page(track);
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
            .when(opens, |this| this.track_focus(self.handle(Spot::Song)))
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

fn reachable(track: Option<&Track>) -> &'static [&'static [Spot]] {
    match track.is_some_and(Track::is_side) {
        true => &PLAYING[1..],
        false => PLAYING,
    }
}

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
    fn a_side_song_opens_no_page_so_the_keys_pass_over_it() {
        let main = Track {
            id: Some("1".into()),
            ..Track::default()
        };
        assert_eq!(reachable(Some(&main)), PLAYING);
        assert_eq!(reachable(None), PLAYING);
        let lines = reachable(Some(&main.into_side("soundcloud")));
        assert_eq!(walk(lines, None, Step::Down), Some(Spot::Play));
        assert_eq!(walk(lines, Some(Spot::Quit), Step::Down), Some(Spot::Play));
        assert!(lines.iter().all(|line| !line.contains(&Spot::Song)));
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
