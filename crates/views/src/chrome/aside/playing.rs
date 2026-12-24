use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Entity, FontWeight, Hsla, Pixels, Render, SharedString, Task, Window,
    canvas, div, linear_color_stop, linear_gradient, px, relative,
};
use i18n::t;
use music::{Artist, ItemId, Track};
use router::{Destination, Link as _};
use state::{ArtistDetail, Io, LyricsState, Playback, Sonora};
use ui::{
    ActiveTheme as _, Artwork, Flight, Glass as _, InlineLinks, LEADING, Label, Scrollbar,
    Scroller, Tails as _, Text, cover_palette, snapped,
};

use super::centre_lyrics;
use crate::chrome::{Chrome, softened};
use crate::shared::ahead::LinkAhead as _;
use crate::shared::artist_links::ArtistLinks as _;
use crate::shared::cover_turn::CoverTurn;
use crate::shared::format;
use crate::shared::now_playing::title_page;
use crate::shared::shell_swap::{PANEL_FLIGHT, ShellSwap, panel_cover, panel_shows_cover};
use crate::shared::transport::LikeButton;

const PAD: Pixels = px(14.);
const IN_SIGHT: f32 = 0.4;
const CARD_PAD: Pixels = px(16.);
const RADIUS: Pixels = px(22.);
const PORTRAIT: Pixels = px(48.);
const TITLE_LINES: usize = 2;
const VERSE_LINES: usize = 3;
const ABOUT_LINES: usize = 3;
const BOLD_LEADING: f32 = 1.15;
const TIGHT: f32 = -0.025;
const NEXT: f32 = 0.66;
const FADE: Pixels = px(20.);
const STEADY: Pixels = px(0.5);
const ANGLE: f32 = 160.;
const LIGHT_END: f32 = 0.3;
const DARK_END: f32 = 0.2;
const SATURATION: f32 = 0.5;
const RED_SATURATION: f32 = 0.32;
const RED_REACH: f32 = 0.07;
const SETTLE: Duration = Duration::from_millis(900);
const SOON: Duration = Duration::from_millis(1200);
const BREATH: Duration = Duration::from_millis(50);

pub(crate) struct PlayingPanel {
    playback: Entity<Playback>,
    about: Entity<ArtistDetail>,
    artist: Option<ItemId>,
    track: Option<Track>,
    verse: Verse,
    width: Rc<Cell<Pixels>>,
    scrollbar: Entity<Scrollbar>,
    turn: Option<Task<()>>,
    settling: Option<Task<()>>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Verse {
    now: Option<SharedString>,
    next: Option<SharedString>,
}

impl PlayingPanel {
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        let sonora = Sonora::global(cx);
        let playback = sonora.playback.clone();
        let (session, library) = (sonora.session.clone(), sonora.library.clone());
        let (lyrics, cover) = (sonora.lyrics.clone(), sonora.cover.clone());
        let ticks = playback.read(cx).ticks().clone();
        let io = Io::global(cx);
        let about = cx.new(|cx| ArtistDetail::new(session, library.clone(), io, cx));

        cx.observe(&playback, |this, _, cx| {
            this.follow_track(cx);
            this.follow_verse(cx);
        })
        .detach();
        cx.observe(&ticks, |this, _, cx| this.follow_verse(cx))
            .detach();
        cx.observe(&lyrics, |this, _, cx| this.follow_verse(cx))
            .detach();
        cx.observe(&cover, |_, _, cx| cx.notify()).detach();
        cx.observe(&library, |_, _, cx| cx.notify()).detach();
        cx.observe(&about, |_, _, cx| cx.notify()).detach();
        let chrome = Chrome::entity(cx);
        cx.observe(&chrome, |_, _, cx| cx.notify()).detach();

        let me = cx.entity_id();
        let mut panel = Self {
            playback,
            about,
            artist: None,
            track: None,
            verse: Verse::default(),
            width: Rc::default(),
            scrollbar: cx.new(|_| Scrollbar::inset().watching(me)),
            turn: None,
            settling: None,
        };
        panel.follow_track(cx);
        panel.follow_verse(cx);
        panel
    }

    fn follow_track(&mut self, cx: &mut Context<Self>) {
        let track = self.playback.read(cx).shown_track(cx);
        if self.track != track {
            self.track = track;
            cx.notify();
        }
    }

    fn follow_verse(&mut self, cx: &mut Context<Self>) {
        let (verse, wait) = self.sung(cx);
        self.turn = wait.filter(|wait| *wait <= SOON).map(|wait| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(wait.max(BREATH)).await;
                this.update(cx, |this, cx| this.follow_verse(cx)).ok();
            })
        });
        if self.verse != verse {
            self.verse = verse;
            cx.notify();
        }
    }

    fn sung(&self, cx: &App) -> (Verse, Option<Duration>) {
        let sheet = Sonora::global(cx).lyrics.read(cx);
        let Some(hit) = sheet
            .current()
            .filter(|_| *sheet.state() == LyricsState::Ready)
        else {
            return (Verse::default(), None);
        };
        let lines = match &hit.lyrics {
            music::Lyrics::Plain { text, .. } => {
                let mut lines = text.lines().filter_map(line);
                let verse = Verse {
                    now: lines.next(),
                    next: lines.next(),
                };
                return (verse, None);
            }
            music::Lyrics::Synced { lines } => lines,
        };

        let playback = self.playback.read(cx);
        let (position, playing) = match playback.steered(cx) {
            Some(remote) => (remote.state.live_position(), remote.state.playing),
            None => (playback.live_position(), playback.wants_playing()),
        };
        let at = lyrics::active(lines, position);
        let coming = &lines[at.map_or(0, |at| at + 1)..];
        let verse = Verse {
            now: at.and_then(|at| line(&lines[at].text)),
            next: coming.iter().find_map(|coming| line(&coming.text)),
        };
        let wait = coming.first().filter(|_| playing).map(|coming| {
            let left = coming.start.saturating_sub(position);
            match playback.steered(cx) {
                Some(_) => left,
                None => left.div_f32(playback.pace()),
            }
        });
        (verse, wait)
    }

    fn meet_artist(&mut self, cx: &mut Context<Self>) {
        let artist = self
            .track
            .as_ref()
            .and_then(|track| track.artist_refs.first())
            .and_then(|artist| artist.id.clone());
        if self.artist == artist {
            return;
        }
        self.artist = artist.clone();
        self.settling = artist.map(|artist| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(SETTLE).await;
                this.update(cx, |this, cx| {
                    this.about.update(cx, |about, cx| about.open(&artist, cx));
                })
                .ok();
            })
        });
    }

    fn cover(&self, track: &Track, side: Pixels, cx: &App) -> AnyElement {
        let radius = softened(RADIUS, cx);
        let album = track.album_id.clone();
        let local = track.id.as_ref().is_some_and(music::TrackId::is_local);
        let large = album
            .as_ref()
            .filter(|_| !local)
            .and_then(|album| Sonora::global(cx).cover.read(cx).large_for(album))
            .map(str::to_owned);
        let name = match track.album.is_empty() {
            true => t!("song-view-album"),
            false => SharedString::from(track.album.clone()),
        };
        let away = ShellSwap::global(cx).away && panel_cover(cx);
        let art = div()
            .relative()
            .size(side)
            .child(
                Artwork::new(track.cover.clone())
                    .size(side)
                    .corner_radius(radius),
            )
            .when_some(large.clone(), |this, large| {
                this.child(
                    Artwork::new(Some(large))
                        .size(side)
                        .corner_radius(radius)
                        .overlay()
                        .absolute()
                        .top_0()
                        .left_0(),
                )
            });
        let turn = CoverTurn::new("panel-cover-turn", track.cover.clone(), side, art)
            .best(large.map(SharedString::from))
            .radius(Some(radius));

        div()
            .id("playing-cover")
            .relative()
            .flex_none()
            .size(side)
            .when_some(album, |this, album| {
                this.aria_label(name)
                    .link_ahead(Destination::Album(album.text().into()))
            })
            .child(
                Flight::new(
                    "playing-panel-flight",
                    div()
                        .size(side)
                        .when(away, |this| this.invisible())
                        .child(turn),
                )
                .seen_as(PANEL_FLIGHT)
                .follows(false),
            )
            .into_any_element()
    }

    fn details(&self, track: &Track, cx: &App) -> AnyElement {
        let theme = *cx.theme();
        let name = SharedString::from(track.name.clone());

        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .px_1()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(
                        div()
                            .id("playing-title")
                            .min_w_0()
                            .overflow_hidden()
                            .line_clamp(TITLE_LINES)
                            .text_ellipsis()
                            .text_size(theme.text(Text::Title))
                            .line_height(relative(BOLD_LEADING))
                            .letter_spacing(TIGHT)
                            .font_weight(FontWeight::BOLD)
                            .tails()
                            .map(|this| match title_page(track, cx) {
                                Some(page) => this
                                    .aria_label(name.clone())
                                    .hover(|style| style.underline())
                                    .link_ahead(page),
                                None => this.role(Role::Label).aria_value(name.clone()),
                            })
                            .child(name),
                    )
                    .when(!track.artists.is_empty(), |this| {
                        this.child(
                            InlineLinks::artists(
                                "playing-artist",
                                &track.artist_refs,
                                track.artists.clone(),
                                theme.muted_foreground,
                            )
                            .text_size(theme.text(Text::Body))
                            .truncate(),
                        )
                    }),
            )
            .child(LikeButton::new(Some(track), &self.playback, cx))
            .into_any_element()
    }

    fn verse(&self, track: &Track, cx: &App) -> Option<AnyElement> {
        let Verse { now, next } = self.verse.clone();
        if now.is_none() && next.is_none() {
            return None;
        }
        let theme = *cx.theme();
        let ink = theme.overlay_foreground;
        let (light, dark) = shades(track, cx);
        let spoken = [now.clone(), next.clone()]
            .into_iter()
            .flatten()
            .map(|line| line.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        let row = |text: SharedString| {
            div()
                .min_w_0()
                .overflow_hidden()
                .line_clamp(VERSE_LINES)
                .text_ellipsis()
                .tails()
                .child(text)
        };

        Some(
            div()
                .id("playing-lyrics")
                .role(Role::Button)
                .aria_label(t!("playing-open-lyrics"))
                .aria_description(spoken)
                .flex()
                .flex_col()
                .flex_none()
                .gap_2()
                .p(CARD_PAD)
                .rounded(softened(RADIUS, cx))
                .bg(linear_gradient(
                    ANGLE,
                    linear_color_stop(light, 0.),
                    linear_color_stop(dark, 1.),
                ))
                .text_color(ink)
                .cursor_pointer()
                .on_click(|_, window, cx| centre_lyrics(window, cx))
                .child(
                    div()
                        .text_size(theme.text(Text::Label))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(t!("lyrics-title")),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .text_size(theme.text(Text::Large))
                        .line_height(relative(BOLD_LEADING))
                        .letter_spacing(TIGHT)
                        .font_weight(FontWeight::BOLD)
                        .children(now.map(row))
                        .children(next.map(|next| row(next).text_color(ink.opacity(NEXT)))),
                )
                .into_any_element(),
        )
    }

    fn artist(&self, cx: &App) -> Option<AnyElement> {
        let about = self.about.read(cx);
        let id = about.id().filter(|id| Some(*id) == self.artist.as_ref())?;
        let Artist {
            name,
            cover_large,
            biography,
            monthly_listeners,
            ..
        } = about.artist()?;
        let text = biography
            .as_deref()
            .map(plain)
            .filter(|text| !text.is_empty());
        let listeners = monthly_listeners.map(|count| {
            let value = format::count(count);
            t!("artist-monthly-listeners", count = count, value = &value)
        });
        if text.is_none() && cover_large.is_none() && listeners.is_none() {
            return None;
        }
        let said = [listeners.clone(), text.clone()]
            .into_iter()
            .flatten()
            .map(|part| part.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        let theme = *cx.theme();
        let name = SharedString::from(name.clone());

        Some(
            div()
                .id("playing-about")
                .link(Destination::Artist(id.text().into()))
                .aria_label(t!("common-open-named", name = name.as_ref()))
                .when(!said.is_empty(), |this| this.aria_description(said))
                .flex()
                .flex_col()
                .flex_none()
                .gap_3()
                .p(CARD_PAD)
                .rounded(softened(RADIUS, cx))
                .field_surface(cx)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .when_some(cover_large.clone(), |this, cover| {
                            this.child(
                                Artwork::new(Some(cover))
                                    .size(PORTRAIT)
                                    .circle()
                                    .flex_none(),
                            )
                        })
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .min_w_0()
                                .child(Label::new(t!("artist-about")).eyebrow())
                                .child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .tails()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(name),
                                )
                                .when_some(listeners, |this, listeners| {
                                    this.child(
                                        div()
                                            .min_w_0()
                                            .truncate()
                                            .tails()
                                            .text_size(theme.text(Text::Small))
                                            .text_color(theme.muted_foreground)
                                            .child(listeners),
                                    )
                                }),
                        ),
                )
                .when_some(text, |this, text| {
                    this.child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .line_clamp(ABOUT_LINES)
                            .text_ellipsis()
                            .text_size(theme.text(Text::Label))
                            .line_height(relative(LEADING))
                            .text_color(theme.muted_foreground)
                            .child(text),
                    )
                })
                .into_any_element(),
        )
    }

    fn gauge(&self, cx: &Context<Self>) -> impl IntoElement {
        let (width, me) = (self.width.clone(), cx.entity_id());
        canvas(
            move |bounds, window, _| {
                let wide = bounds.size.width;
                if (width.get() - wide).abs() >= STEADY {
                    width.set(wide);
                    window.on_next_frame(move |_, cx| cx.notify(me));
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }
}

impl Render for PlayingPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.meet_artist(cx);
        let width = match self.width.get() > Pixels::ZERO {
            true => self.width.get(),
            false => cx.theme().metrics.cover * 2.,
        };
        let side = snapped((width - PAD * 2.).max(Pixels::ZERO), window);
        let scrolled = -self.scrollbar.read(cx).scroll().offset().y;
        panel_shows_cover(self.track.is_some() && scrolled < side * IN_SIGHT, cx);

        let cards = self.track.as_ref().map(|track| {
            [
                Some(self.cover(track, side, cx)),
                Some(self.details(track, cx)),
                self.verse(track, cx),
                self.artist(cx),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
        });

        div()
            .id("playing")
            .role(Role::Complementary)
            .aria_label(t!("queue-now-playing"))
            .relative()
            .size_full()
            .min_w_0()
            .min_h_0()
            .child(self.gauge(cx))
            .map(|this| match cards {
                None => this.child(
                    Label::new(t!("player-nothing-playing"))
                        .vacant()
                        .status("playing-vacant"),
                ),
                Some(cards) => this.child(
                    Scroller::new("playing-scroll", &self.scrollbar)
                        .fade_ends(FADE)
                        .bottom_inset(Chrome::sidebar_bottom(cx))
                        .flex()
                        .flex_col()
                        .gap(PAD)
                        .p(PAD)
                        .children(cards),
                ),
            })
    }
}

fn shades(track: &Track, cx: &App) -> (Hsla, Hsla) {
    let theme = cx.theme();
    let palette = track
        .cover
        .as_deref()
        .and_then(|cover| cover_palette(cover, cx));
    let (lead, second) = match palette {
        Some(palette) => {
            let lead = palette.primary.unwrap_or(Hsla {
                s: 0.,
                ..theme.primary
            });
            (lead, palette.secondary)
        }
        None => (theme.tint.unwrap_or(theme.primary), theme.tint_secondary),
    };
    (
        tamed(lead, LIGHT_END),
        tamed(second.unwrap_or(lead), DARK_END),
    )
}

fn tamed(color: Hsla, lightness: f32) -> Hsla {
    let from_red = color.h.min(1. - color.h);
    let most = match from_red < RED_REACH {
        true => RED_SATURATION,
        false => SATURATION,
    };
    Hsla {
        h: color.h,
        s: color.s.min(most),
        l: lightness,
        a: 1.,
    }
}

fn line(text: &str) -> Option<SharedString> {
    let text = text.trim();
    (!text.is_empty()).then(|| SharedString::from(text.to_owned()))
}

fn plain(biography: &str) -> SharedString {
    let mut text = String::with_capacity(biography.len());
    let mut rest = biography;
    while let Some((before, tag)) = rest.split_once('<') {
        text.push_str(before);
        let Some((_, after)) = tag.split_once('>') else {
            text.push('<');
            rest = tag;
            break;
        };
        rest = after;
    }
    text.push_str(rest);
    SharedString::from(text.trim().to_owned())
}

#[cfg(test)]
mod tests {
    use gpui::hsla;

    use super::{RED_SATURATION, SATURATION, plain, tamed};

    #[test]
    fn reds_are_muted_on_both_sides_of_the_wheel() {
        for hue in [0., 0.03, 0.97] {
            assert_eq!(tamed(hsla(hue, 1., 0.5, 1.), 0.3).s, RED_SATURATION);
        }
        assert_eq!(tamed(hsla(0.6, 1., 0.5, 1.), 0.3).s, SATURATION);
        assert_eq!(tamed(hsla(0.6, 0.1, 0.5, 1.), 0.3).s, 0.1);
    }

    #[test]
    fn a_biography_loses_its_tags_and_nothing_else() {
        assert_eq!(&*plain("Made <i>Blue</i> in 1971."), "Made Blue in 1971.");
        assert_eq!(&*plain(" 1 < 2 "), "1 < 2");
    }
}
