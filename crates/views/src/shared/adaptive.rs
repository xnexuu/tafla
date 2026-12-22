use std::sync::Arc;

use gpui::{App, Context, Entity, Task};
use state::{AppSettings, Playback, QueuePosition, Reloaded, Sonora};
use ui::{ActiveTheme as _, CoverPalette, Look, Theme, ThemeKind, ThemeOverrides};

/// Drives the theme's tint from the playing track's cover, and keeps the next
/// track's cover sampled ahead of time so a track change recolours on the frame
/// it happens rather than once a download and a decode have come back.
pub struct Adaptive {
    playback: Entity<Playback>,
    settings: Entity<AppSettings>,
    /// Whether the fullscreen shell is up. The ambient background is painted
    /// out of the tint, so fullscreen samples the cover whatever the adaptive
    /// theme setting says.
    fullscreen: bool,
    cover: Option<Arc<str>>,
    /// The palette the theme is wearing, so a change that is not a track change can be put
    /// back on without sampling the cover again.
    painted: CoverPalette,
    /// What was last applied from here, since the theme itself does not carry all of it.
    worn: Option<Worn>,
    ahead: Option<Ahead>,
    task: Option<Task<()>>,
}

/// What tells one dress of the theme from another when the cover stays the same.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Worn {
    kind: ThemeKind,
    /// Whether the theme file's colours were left off for the ambient background.
    plain: bool,
    field: bool,
    /// Whether the page is the plain black or white of the capsule style.
    bare: bool,
    wash: bool,
}

/// The cover of the track queued after the current one, with the palette once
/// the sampling has finished. The task is held so that requeueing cancels a
/// sampling that is no longer wanted; it is never cleared from inside itself.
struct Ahead {
    cover: Arc<str>,
    palette: Option<CoverPalette>,
    _task: Task<()>,
}

impl Adaptive {
    pub fn new(playback: Entity<Playback>, cx: &mut Context<Self>) -> Self {
        let sonora = Sonora::global(cx);
        let (queue, settings) = (sonora.queue.clone(), sonora.settings.clone());
        cx.observe(&playback, |this, _, cx| this.sync(false, cx))
            .detach();
        cx.observe(&settings, |this, _, cx| this.sync(false, cx))
            .detach();
        // A reload can change what the theme is built from without changing its kind or tint,
        // so forget what was worn and paint it again.
        cx.subscribe(&settings, |this, _, _: &Reloaded, cx| {
            this.worn = None;
            this.sync(false, cx);
        })
        .detach();
        cx.observe(&queue, |this, _, cx| this.look_ahead(cx))
            .detach();

        let mut adaptive = Self {
            playback,
            settings,
            fullscreen: false,
            cover: None,
            painted: CoverPalette::default(),
            worn: None,
            ahead: None,
            task: None,
        };
        adaptive.sync(false, cx);
        adaptive
    }

    /// Records whether fullscreen is up and resamples. Leaving fullscreen with the adaptive
    /// theme off drops the tint here, so the rest of the app never keeps a cover's colour.
    /// The swap is instant either way: the whole palette appears or disappears at once, and
    /// washing the workspace through that on the way out is a change nobody asked for.
    pub fn set_fullscreen(&mut self, fullscreen: bool, cx: &mut Context<Self>) {
        if self.fullscreen == fullscreen {
            return;
        }
        self.fullscreen = fullscreen;
        self.sync(true, cx);
    }

    /// Resamples the cover and hands the palette to the theme. `instant` skips the fade, for
    /// a change that is not a track change.
    fn sync(&mut self, instant: bool, cx: &mut Context<Self>) {
        let cover = self
            .settings
            .read(cx)
            .cover_tint(self.fullscreen)
            .then(|| {
                self.playback
                    .read(cx)
                    .shown_track(cx)
                    .and_then(|track| track.cover)
            })
            .flatten();

        if cover == self.cover {
            // The kind can still have changed under the same cover, which is what entering
            // and leaving fullscreen does.
            self.apply(self.painted, instant, cx);
            self.look_ahead(cx);
            return;
        }
        self.cover = cover.clone();

        let Some(cover) = cover else {
            self.task = None;
            self.apply(CoverPalette::default(), instant, cx);
            self.look_ahead(cx);
            return;
        };

        // The track we sampled ahead is usually the one that just started, so
        // the recolour lands without a round trip.
        match self.ready(&cover) {
            Some(palette) => {
                self.task = None;
                self.apply(palette, instant, cx);
            }
            None => {
                // Fullscreen must not open in the workspace's theme while its cover is sampled,
                // so a change of dress goes on at once and the cover's colours fade in after.
                let (_, _, worn) = self.dress(cx);
                let redress = instant && self.worn != Some(worn);
                if redress {
                    self.apply(self.painted, true, cx);
                }
                let instant = instant && !redress;
                let palette = ui::palette(cover, cx);
                self.task = Some(cx.spawn(async move |this, cx| {
                    let palette = palette.await;
                    this.update(cx, |this, cx| this.apply(palette, instant, cx))
                        .ok();
                }));
            }
        }
        self.look_ahead(cx);
    }

    /// Whether the ambient background is up, which puts the plain adaptive Dark theme on. The
    /// field behind the lyrics is dark whatever the cover gave it, so a light theme or a theme
    /// file's own colours would lose their text on it.
    fn plain(&self, cx: &App) -> bool {
        self.fullscreen && self.settings.read(cx).ambient()
    }

    /// The look and overrides to wear, before any tint, and what tells them apart. Under the
    /// ambient background of fullscreen only the theme file's radius and font size survive, so
    /// the layout does not shift on the way in.
    fn dress(&self, cx: &App) -> (Look, ThemeOverrides, Worn) {
        let settings = self.settings.read(cx);
        let plain = self.plain(cx);
        let (look, overrides) = match plain {
            true => (
                staged(settings.look()),
                stripped(settings.theme_overrides()),
            ),
            false => (settings.look(), settings.theme_overrides()),
        };
        let worn = Worn {
            kind: look.kind,
            plain,
            field: look.field,
            bare: look.plain,
            wash: look.wash,
        };
        (look, overrides, worn)
    }

    /// Puts the palette and the dress on the theme, as a fade or as a swap on the spot.
    fn apply(&mut self, palette: CoverPalette, instant: bool, cx: &mut App) {
        let (look, overrides, worn) = self.dress(cx);
        let theme = *cx.theme();
        if self.worn == Some(worn)
            && theme.tint == palette.primary
            && theme.tint_secondary == palette.secondary
        {
            return;
        }
        // The root lays the ambient field down or takes it away on its next frame, so a theme
        // still fading its fills over would leave the window bare in between. The chrome of
        // another style takes its place at once too.
        let instant = instant
            || self
                .worn
                .is_some_and(|was| was.field != worn.field || was.bare != worn.bare);
        self.worn = Some(worn);
        self.painted = palette;

        let look = Look {
            tint: palette.primary,
            tint_secondary: palette.secondary,
            ..look
        };

        match instant {
            true => Theme::set(look, &overrides, cx),
            false => Theme::fade(look, &overrides, cx),
        }
    }

    /// The palette sampled ahead for `cover`, taken out of the slot so the next
    /// track can claim it.
    fn ready(&mut self, cover: &str) -> Option<CoverPalette> {
        let palette = self
            .ahead
            .as_ref()
            .filter(|ahead| *ahead.cover == *cover)?
            .palette?;
        self.ahead = None;
        Some(palette)
    }

    /// Samples the cover of the track queued next, so its palette is waiting
    /// when it starts. A shuffle or a jump elsewhere in the library simply
    /// misses and falls back to sampling on the change.
    fn look_ahead(&mut self, cx: &mut Context<Self>) {
        let next = match self.settings.read(cx).cover_tint(self.fullscreen) {
            true => self
                .playback
                .read(cx)
                .shown_queue(cx)
                .track(QueuePosition::Upcoming(0), cx)
                .and_then(|track| track.cover),
            false => None,
        };

        let Some(cover) = next else {
            self.ahead = None;
            return;
        };
        if self
            .ahead
            .as_ref()
            .is_some_and(|ahead| ahead.cover == cover)
        {
            return;
        }

        let palette = ui::palette(cover.clone(), cx);
        let wanted = cover.clone();
        let task = cx.spawn(async move |this, cx| {
            let palette = palette.await;
            this.update(cx, |this, _| {
                let Some(ahead) = this.ahead.as_mut().filter(|ahead| ahead.cover == wanted) else {
                    return;
                };
                ahead.palette = Some(palette);
            })
            .ok();
        });
        self.ahead = Some(Ahead {
            cover,
            palette: None,
            _task: task,
        });
    }
}

/// The theme fullscreen wears over the ambient background for a cover's `palette`, for a preview
/// that has to look like fullscreen while the app wears the chosen theme.
pub(crate) fn stage(palette: CoverPalette, cx: &App) -> Theme {
    let settings = Sonora::global(cx).settings.read(cx);
    let look = Look {
        tint: palette.primary,
        tint_secondary: palette.secondary,
        ..staged(settings.look())
    };
    Theme::for_look(look, &stripped(settings.theme_overrides()))
}

/// `look` as fullscreen wears it over the ambient background: dark, washed in the cover's colours
/// whatever the adaptive theme says, and without the glass the workspace lays over the field or
/// the plain page of the capsule style, since fullscreen draws straight on the field.
fn staged(look: Look) -> Look {
    Look {
        kind: ThemeKind::Dark,
        field: false,
        plain: false,
        wash: true,
        ..look
    }
}

/// The overrides with every colour taken out, leaving the radius and font size.
fn stripped(overrides: ThemeOverrides) -> ThemeOverrides {
    ThemeOverrides {
        radius: overrides.radius,
        font_size: overrides.font_size,
        ..ThemeOverrides::default()
    }
}
