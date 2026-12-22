//! The ambient background: a flowing colour field, five colours folded into one another by slow
//! waves in the `ui::Waves` shader and veiled so the text over them stays readable. `Root` owns
//! the one entity and paints it under everything, title bar included.
//!
//! While `AppSettings::live_field` holds, the field lies under the workspace and fullscreen alike
//! and never leaves the window: calm behind the workspace, on a light stage under a light theme,
//! and stronger behind fullscreen. Otherwise only fullscreen has it, where it stands in for the
//! page and carries the window's own opacity, so a see-through window stays see-through.
//!
//! `ambient` decides whether it is painted at all, and with it whether the fullscreen controls
//! frost what they float over. `ambient_motion` decides whether the field drifts.
//!
//! The colours are the theme's `tint` and `tint_secondary`, which fullscreen samples off the
//! cover whatever the adaptive theme setting says, resolved through `Theme::accent` rather than
//! read off `Theme::selection`, which lags a track change by the length of the theme's own fade.
//! Behind the workspace a theme file paints the field from its own colours instead.
//! Art with no colour leaves no tint and the stage stays neutral. `painted` eases the colours on
//! screen toward those, so a cover change washes in rather than cuts.

use std::time::Instant;

use gpui::prelude::*;
use gpui::{App, Context, EventEmitter, Hsla, Pixels, Render, Rgba, Task, Window, div, px};
use state::{PlaybackState, Sonora};
use ui::{ActiveTheme as _, CoverPalette, Theme};

use crate::shared::adaptive;

/// How many colours make up the field.
const COLORS: usize = 5;
/// The colours of the field in the order the shader lays them down, then its stage.
const PAINTS: usize = COLORS + 1;
/// How the field looks behind fullscreen, under black that holds lyrics readable over it.
const VIVID: Mood = Mood {
    veil: 0.55,
    saturation: 0.6,
    red: 0.45,
    least: 0.,
};
/// How the field looks behind the workspace, where it is on screen all day: veiled halfway into
/// the page colour and never glaring, reds least of all.
const CALM: Mood = Mood {
    veil: 0.36,
    saturation: 0.55,
    red: 0.36,
    least: 0.,
};
/// `CALM` under a light theme, a stronger veil over colours lifted clear of grey.
const CALM_LIGHT: Mood = Mood {
    veil: 0.65,
    least: 0.5,
    ..CALM
};
/// How far around the colour wheel from pure red a hue still counts as partly red.
const RED_REACH: f32 = 1. / 9.;
/// The contrast the theme's text keeps against every colour of the field behind the workspace,
/// a panel's white included. Secondary text, which is dimmer, then still clears 4.5.
const READABLE: f32 = 6.8;
/// How far `readable` moves a colour's lightness per try.
const READABLE_STEP: f32 = 0.01;
/// Time constant of the exponential ease onto a new palette, in seconds. The
/// field lands within a few percent of the target after about three of these.
const WASH: f32 = 0.8;
/// How many times smaller across each side the field behind the window is drawn before it is
/// stretched back over it. Nothing in it is sharper than a heavy blur, so the stretch does not show,
/// and the shader runs on a sixteenth of the pixels.
const FIELD_SHRINK: f32 = 4.;
/// How many ticks of the shared 120 Hz clock pass between drift frames once the colours have
/// settled, which makes 10 Hz. The brightest channel of the field moves about ten 8 bit steps a
/// second, so a frame moves it by one step and the drift shows no stepping. Each drift frame
/// redraws all of fullscreen, which is what an integrated GPU pays for.
const DRIFT_TICKS: u32 = 12;
/// How many ticks pass between frames while the colours still wash onto a new cover, which makes
/// 30 Hz. The wash moves far faster than the drift and steps visibly at the drift's pace.
const WASH_TICKS: u32 = 4;
/// How close every channel of the painted colours has to sit to its target before the wash
/// counts as done.
const SETTLED: f32 = 1. / 255.;

/// How strongly the field shows its colours. The veil is folded into the colours rather than
/// painted as a sheet of its own, which over an opaque field is the same picture and leaves a
/// see-through window's alpha alone.
struct Mood {
    /// How far every colour is mixed into the ground it lies on.
    veil: f32,
    /// The most saturation a colour keeps, and the most a pure red does.
    saturation: f32,
    red: f32,
    /// The least lightness a colour starts from.
    least: f32,
}

/// The flowing colour field. One sits behind the whole window, and a preview can hold another of
/// its own made with `Ambient::framed`.
pub(crate) struct Ambient {
    /// How far the drift has run, in seconds. It only moves while the field drifts, so a field
    /// that stood still picks up from where it stopped.
    drift: f32,
    /// When the drift last moved on, `None` while the field stands still.
    drifted: Option<Instant>,
    /// Whether what fullscreen shows plays, the only time the field behind the window drifts.
    playing: bool,
    /// Whether the last frame asked for no next one, the field standing still on screen. The
    /// time until the next frame then says nothing about the wash, which picks up from there.
    still: bool,
    stepped: Instant,
    painted: Option<[Hsla; PAINTS]>,
    /// Whether the painted colours are still easing toward the theme's, which keeps the faster
    /// frame pace.
    washing: bool,
    /// Whether a wait for the next drift frame is already running.
    pacing: Option<Task<()>>,
    /// Whether the window shows fullscreen, where the field is stronger than behind the workspace.
    fullscreen: bool,
    /// The palette of the cover a framed field follows, `None` for the one behind the window.
    framed: Option<Sampled>,
}

/// Emitted by a framed field once the colours sampled off the cover it follows land, for whatever
/// draws over it in those colours.
pub(crate) struct Landed;

/// The palette of the cover a framed field follows, sampled by the field itself.
#[derive(Default)]
struct Sampled {
    cover: Option<String>,
    palette: CoverPalette,
    _task: Option<Task<()>>,
}

impl Ambient {
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        let settings = Sonora::global(cx).settings.clone();
        // Turning the drift back on has no frame of its own to land in: with
        // motion off nothing asks for one.
        cx.observe(&settings, |_, _, cx| cx.notify()).detach();
        // Neither has playback starting again after a pause, which the drift stood still for.
        let playback = Sonora::global(cx).playback.clone();
        cx.observe(&playback, |this, _, cx| this.follow_playback(cx))
            .detach();
        let devices = Sonora::global(cx).devices.clone();
        cx.observe(&devices, |this, _, cx| this.follow_playback(cx))
            .detach();

        Self {
            drift: 0.,
            drifted: None,
            playing: playing(cx),
            still: false,
            stepped: Instant::now(),
            painted: None,
            washing: false,
            pacing: None,
            fullscreen: false,
            framed: None,
        }
    }

    /// A field for a preview that fills a frame rather than the window. It takes its colours
    /// from the cover `follow` hands it whatever the adaptive theme says, and rounds its corners
    /// with the theme's radius, which is the frame's.
    pub(crate) fn framed(cx: &mut Context<Self>) -> Self {
        Self {
            framed: Some(Sampled::default()),
            ..Self::new(cx)
        }
    }

    /// Samples `cover` for a framed field once it differs from the one sampled last. A field
    /// behind the window takes its colours from the theme and ignores this.
    pub(crate) fn follow(&mut self, cover: Option<String>, cx: &mut Context<Self>) {
        let Some(sampled) = self.framed.as_mut() else {
            return;
        };
        if sampled.cover == cover {
            return;
        }
        sampled.cover = cover.clone();
        let Some(cover) = cover else {
            sampled._task = None;
            sampled.palette = CoverPalette::default();
            cx.notify();
            return;
        };
        let palette = ui::palette(cover, cx);
        sampled._task = Some(cx.spawn(async move |this, cx| {
            let palette = palette.await;
            this.update(cx, |this, cx| {
                if let Some(sampled) = this.framed.as_mut() {
                    sampled.palette = palette;
                    cx.emit(Landed);
                    cx.notify();
                }
            })
            .ok();
        }));
    }

    /// The theme this field is painted from: the app's own behind the window, and in a frame
    /// the one fullscreen would wear for the sampled cover. A preview draws over it with the same.
    pub(crate) fn theme(&self, cx: &App) -> Theme {
        match &self.framed {
            None => *cx.theme(),
            Some(sampled) => adaptive::stage(sampled.palette, cx),
        }
    }

    /// Follows the window into or out of fullscreen. A field that stays behind both shells washes
    /// from one look into the other. One that only now comes into view lands its colours outright,
    /// so entering fullscreen never washes in from whatever played before, and its drift picks up
    /// where it stood when the field was last drawn, whatever time passed unseen.
    pub(crate) fn set_fullscreen(&mut self, fullscreen: bool, cx: &mut Context<Self>) {
        self.fullscreen = fullscreen;
        if fullscreen && !live(cx) {
            self.painted = None;
            self.still = false;
            self.drifted = None;
        }
        cx.notify();
    }

    /// The colours to show for `theme`, veiled the way the place the field lies in asks for.
    fn paints(&self, theme: &Theme, cx: &App) -> [Hsla; PAINTS] {
        let page = Hsla {
            a: 1.,
            ..theme.background
        };
        if !self.calm(cx) {
            return layered(Self::colors(theme), page)
                .map(|color| veiled(color, Hsla::black(), &VIVID));
        }

        let owned = Sonora::global(cx)
            .settings
            .read(cx)
            .theme_variant()
            .is_some();
        // A cover leaves no bare stage, or the field would stand in dark pools between its
        // colours. A theme file's own page colour is the stage it was drawn for.
        let (colors, stage) = match owned {
            true => (house(theme), page),
            false => {
                let colors = Self::colors(theme);
                (colors, colors[COLORS - 1])
            }
        };
        let mood = match theme.is_dark() {
            true => &CALM,
            false => &CALM_LIGHT,
        };
        layered(colors, stage).map(|color| readable(veiled(color, page, mood), page, theme))
    }

    /// Whether the field lies behind the workspace, where it follows the theme, rather than under
    /// the black of fullscreen or in a preview of it.
    fn calm(&self, cx: &App) -> bool {
        self.framed.is_none() && !self.fullscreen && live(cx)
    }

    /// Draws the field again when playback starts or stops, which starts or stops its drift.
    fn follow_playback(&mut self, cx: &mut Context<Self>) {
        let playing = playing(cx);
        if self.playing != playing {
            self.playing = playing;
            cx.notify();
        }
    }

    /// Moves the drift on by the time since it last moved while it drifts, and holds it where
    /// it is while it does not.
    fn drift(&mut self, drifting: bool) -> f32 {
        let now = Instant::now();
        match drifting {
            true => {
                if let Some(drifted) = self.drifted {
                    self.drift += now.duration_since(drifted).as_secs_f32();
                }
                self.drifted = Some(now);
            }
            false => self.drifted = None,
        }
        self.drift
    }

    /// Schedules the next drift update without keeping display callbacks pending between updates.
    /// It comes at the wash's pace while the colours still ease and at the drift's once they
    /// settle, so `wash` has to run first in a frame.
    fn pace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pacing.is_some() {
            return;
        }
        let ticks = match self.washing {
            true => WASH_TICKS,
            false => DRIFT_TICKS,
        };
        let timer = super::animation::next(ticks, cx);
        let handle = window.window_handle();
        self.pacing = Some(cx.spawn(async move |this, cx| {
            timer.await;
            if this
                .update(cx, |this, cx| {
                    this.pacing = None;
                    cx.notify();
                })
                .is_err()
            {
                return;
            }
            handle
                .update(cx, |_, window, _| window.on_next_frame(|_, _| {}))
                .ok();
        }));
    }

    /// Eases the painted colours one frame toward `target` and returns them.
    /// The step is the real time since the last frame, so a gap long enough to
    /// mean the field was off screen lands on the target outright and entering
    /// fullscreen never washes in from whatever played before. With motion off
    /// there are no frames to ease over, so the target is taken as it is.
    fn wash(&mut self, target: [Hsla; PAINTS], animates: bool) -> [Hsla; PAINTS] {
        let now = Instant::now();
        let step = match std::mem::take(&mut self.still) {
            true => 0.,
            false => now.duration_since(self.stepped).as_secs_f32(),
        };
        self.stepped = now;

        let painted = match self.painted {
            Some(painted) if animates => {
                let delta = 1. - (-step / WASH).exp();
                std::array::from_fn(|index| ui::mix(painted[index], target[index], delta))
            }
            _ => target,
        };
        self.washing = !settled(painted, target);
        self.painted = Some(painted);
        painted
    }

    /// Resolves the five field colours from the theme: the cover's leading hue
    /// carried from a light highlight down to a dark shadow, plus its runner-up
    /// where the art names one. Art with no colour leaves no tints behind, and
    /// then the stage is quiet neutrals.
    pub(crate) fn colors(theme: &Theme) -> [Hsla; COLORS] {
        let neutral = |light: f32| Hsla {
            h: 0.06,
            s: 0.12,
            l: light,
            a: 1.,
        };
        // A dark theme gets a dark stage; lift the floor a little so the
        // pools stay apart from the stage.
        let floor = match theme.is_dark() {
            true => (0.13 + theme.background.l * 0.8).clamp(0.13, 0.30),
            false => 0.72,
        };

        let Some(tint) = theme.tint else {
            return [
                neutral(floor),
                neutral(floor + 0.025),
                neutral(floor + 0.05),
                neutral(floor + 0.015),
                neutral(floor + 0.04),
            ];
        };
        let accent = theme.accent(tint);
        let base = Hsla {
            h: accent.h,
            s: (accent.s * 0.9 + 0.04).clamp(0.45, 0.75),
            l: (0.40 + (accent.l - 0.45) * 0.5).clamp(0.28, 0.52),
            a: 1.,
        };
        let second = match theme.tint_secondary {
            Some(second) => Hsla {
                h: second.h,
                s: (second.s * 0.9).clamp(0.4, 0.72),
                l: (0.38 + (second.l - 0.45) * 0.5).clamp(0.28, 0.5),
                a: 1.,
            },
            None => neutral(floor + 0.03),
        };
        [
            base,
            Hsla {
                l: (base.l + 0.14).clamp(0.3, 0.62),
                s: (base.s - 0.08).clamp(0.4, 0.75),
                ..base
            },
            second,
            Hsla {
                l: (base.l - 0.13).clamp(0.18, 0.45),
                s: (base.s + 0.04).clamp(0.45, 0.8),
                ..base
            },
            Hsla {
                h: (base.h + 0.97).rem_euclid(1.),
                l: (base.l - 0.16).clamp(0.16, 0.4),
                s: (base.s - 0.02).clamp(0.4, 0.78),
                ..base
            },
        ]
    }
}

impl EventEmitter<Landed> for Ambient {}

impl Render for Ambient {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme(cx);
        // Without motion the field is a still gradient: no frame requests, so
        // fullscreen stops redrawing once settled. Either the system preference
        // or the setting of its own is enough to stop it.
        let animates =
            ui::motion::animates(cx) && Sonora::global(cx).settings.read(cx).ambient_motion();
        let target = self.paints(&theme, cx);
        let [first, second, third, fourth, last, stage] = self.wash(target, animates);
        // The field behind the window drifts only while something plays, so a paused player
        // stands still and draws nothing until the music moves again. A cover change still
        // washes in. A preview drifts whatever plays, to show what the setting does.
        let drifting = animates && (self.playing || self.framed.is_some());
        let elapsed = match animates {
            true => {
                match drifting || self.washing {
                    true => self.pace(window, cx),
                    false => self.still = true,
                }
                self.drift(drifting)
            }
            // Forget when the drift last moved, so turning motion back on does not add the
            // time it was off.
            false => {
                self.drift(false);
                0.
            }
        };
        // Behind fullscreen alone the field stands in for the page rather than sitting on it, so
        // it carries the window's own opacity and `Root` paints no background beneath it. A field
        // under the whole window is what makes it opaque.
        let clarity = match theme.transparent && !live(cx) {
            true => theme.background.a,
            false => 1.,
        };
        // The field reaches into the corners the chrome or its frame rounds, and gpui clips to
        // neither, so it takes that radius itself.
        let radius = match self.framed {
            None => window_radius(window, cx),
            Some(_) => Some(cx.theme().radius),
        };

        let waves = ui::Waves::new([first, second, third, fourth, last])
            .stage(stage)
            .pale(self.calm(cx) && !theme.is_dark())
            .time(elapsed);

        div()
            .id("ambient")
            .absolute()
            .inset_0()
            .opacity(clarity)
            .map(|this| match self.framed {
                // A preview is small enough to draw at full size.
                Some(_) => this.child(waves.when_some(radius, ui::Waves::corner_radius)),
                None => {
                    let viewport = window.viewport_size();
                    let scale = window.scale_factor();
                    // gpui keeps a scaled layer out of the overscan past the window's right and
                    // bottom edges, so a backdrop near them, such as fullscreen's veil under the
                    // controls, would blur in nothing there and let the desktop through. The
                    // stage carries on past those edges instead, where the window never shows it.
                    this.child(
                        div()
                            .absolute()
                            .left_0()
                            .top(viewport.height)
                            .w(viewport.width * 2.)
                            .h(viewport.height)
                            .bg(stage),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(viewport.width)
                            .top_0()
                            .w(viewport.width)
                            .h(viewport.height)
                            .bg(stage),
                    )
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .w(field_side(viewport.width, scale))
                            .h(field_side(viewport.height, scale))
                            .layer_scale(FIELD_SHRINK)
                            .layer_scale_origin(gpui::point(0., 0.))
                            .child(waves.when_some(
                                radius.map(|radius| radius / FIELD_SHRINK),
                                ui::Waves::corner_radius,
                            )),
                    )
                }
            })
    }
}

/// Whether what fullscreen shows plays, here or on the device that has playback.
fn playing(cx: &App) -> bool {
    let playback = Sonora::global(cx).playback.read(cx);
    match playback.steered(cx) {
        Some(elsewhere) => elsewhere.state.playing,
        None => matches!(
            playback.state(),
            PlaybackState::Playing | PlaybackState::Loading
        ),
    }
}

/// Whether the ambient background is on. Fullscreen reads it for the frosted
/// glass on its controls as well, which only has the field to blur.
pub(crate) fn shown(cx: &App) -> bool {
    Sonora::global(cx).settings.read(cx).ambient()
}

/// Whether the field lies under the whole window, the workspace included.
fn live(cx: &App) -> bool {
    Sonora::global(cx).settings.read(cx).live_field()
}

/// The radius of the window's own corners, where the chrome rounds them.
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
fn window_radius(window: &Window, cx: &App) -> Option<Pixels> {
    crate::chrome::window_radius(Sonora::global(cx).settings.read(cx), cx, window)
}

#[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
fn window_radius(_window: &Window, _cx: &App) -> Option<Pixels> {
    None
}

/// The colours in the order the field lays them down, the runner-up last, then the stage. Each
/// pool covers the ones under it, so drawn third it sank beneath the two shadows and a cover's
/// second colour barely showed.
fn layered(colors: [Hsla; COLORS], stage: Hsla) -> [Hsla; PAINTS] {
    let [base, highlight, second, shadow, deep] = colors;
    [base, highlight, shadow, deep, second, stage]
}

/// The field's colours out of a theme file's own: pools of its selection sinking into its page,
/// lit by a little of its primary. They come in the order `Ambient::colors` gives them.
fn house(theme: &Theme) -> [Hsla; COLORS] {
    let opaque = |color: Hsla| Hsla { a: 1., ..color };
    let pool = opaque(theme.selection);
    let page = opaque(theme.background);
    [
        pool,
        ui::mix(pool, opaque(theme.primary), 0.25),
        ui::mix(pool, page, 0.15),
        ui::mix(pool, page, 0.35),
        ui::mix(pool, page, 0.6),
    ]
}

/// `color` held to the saturation `mood` allows and mixed into `ground` by its veil.
fn veiled(color: Hsla, ground: Hsla, mood: &Mood) -> Hsla {
    let hue = color.h.rem_euclid(1.);
    let redness = (1. - hue.min(1. - hue) / RED_REACH).max(0.);
    let most = mood.saturation + (mood.red - mood.saturation) * redness;
    let held = Hsla {
        s: color.s.min(most),
        l: color.l.max(mood.least),
        ..color
    };
    ui::mix(held, ground, mood.veil)
}

/// `color` moved towards the lightness of the `page` until the theme's text reads on it, under a
/// panel's white as well as bare. It stops at the page's own lightness, since a theme file whose
/// text is faint on its own page would otherwise drain the field of colour.
fn readable(mut color: Hsla, page: Hsla, theme: &Theme) -> Hsla {
    let panel = theme.panel_fill();
    let reads = |color: Hsla| {
        ui::contrast(theme.foreground, color) >= READABLE
            && ui::contrast(theme.foreground, color.blend(panel)) >= READABLE
    };
    while !reads(color) && (color.l - page.l).abs() > READABLE_STEP {
        color.l += READABLE_STEP * (page.l - color.l).signum();
    }
    color
}

/// Whether every channel of `painted` sits within `SETTLED` of `target`.
fn settled(painted: [Hsla; PAINTS], target: [Hsla; PAINTS]) -> bool {
    painted.iter().zip(target.iter()).all(|(painted, target)| {
        let (painted, target) = (Rgba::from(*painted), Rgba::from(*target));
        [
            painted.r - target.r,
            painted.g - target.g,
            painted.b - target.b,
            painted.a - target.a,
        ]
        .iter()
        .all(|gap| gap.abs() <= SETTLED)
    })
}

/// Straight-line blend between two colours through RGB, so a wash between two
/// unrelated hues passes through grey rather than through every hue between
/// them.
/// The logical length of one side of the shrunken field, a whole number of device pixels that
/// reaches the window's own `side` once stretched by `FIELD_SHRINK`. A plain logical quarter can
/// snap below that and leave a line of whatever lies behind the window along its bottom or right.
fn field_side(side: Pixels, scale: f32) -> Pixels {
    let device = (f32::from(side) * scale).round();
    px((device / FIELD_SHRINK).ceil() / scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tinted(hue: f32) -> Theme {
        let mut theme = Theme::dark();
        theme.tint = Some(Hsla {
            h: hue,
            s: 0.6,
            l: 0.4,
            a: 1.,
        });
        theme.selection = Hsla {
            h: hue,
            s: 0.7,
            l: 0.44,
            a: 1.,
        };
        theme.tint_secondary = Some(Hsla {
            h: (hue + 0.5).rem_euclid(1.),
            s: 0.6,
            l: 0.4,
            a: 1.,
        });
        theme
    }

    #[test]
    fn accent_theme_yields_its_family() {
        let colors = Ambient::colors(&tinted(0.78));

        for (index, color) in colors.iter().enumerate() {
            // The runner-up sits in slot two; everything else is family.
            if index == 2 {
                let gap = (color.h - 0.28).abs().min(1. - (color.h - 0.28).abs());
                assert!(gap < 0.06, "second hue was {}", color.h);
                continue;
            }
            let gap = (color.h - 0.78).abs().min(1. - (color.h - 0.78).abs());
            assert!(gap < 0.06, "hue was {}", color.h);
        }
        assert!(colors[1].l > colors[0].l, "highlight lifts");
        assert!(colors[3].l < colors[0].l, "shadow sinks");
    }

    #[test]
    fn untinted_theme_yields_neutrals() {
        let colors = Ambient::colors(&Theme::dark());

        assert!(colors.iter().all(|color| color.s < 0.2));
    }
}
