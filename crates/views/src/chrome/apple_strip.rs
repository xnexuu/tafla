use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{Context, Entity, FontWeight, Pixels, Render, SharedString, Window, div, px};
use i18n::t;
use state::{AppleCommand, Playback, Sonora};
use ui::{ActiveTheme as _, Button, Glass as _, Text};

use crate::chrome::{PlayerBar, panel_radius};

const FLOATING_WIDTH: Pixels = px(520.);

pub(crate) struct AppleStrip {
    playback: Entity<Playback>,
}

impl AppleStrip {
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        let playback = Sonora::global(cx).playback.clone();
        cx.observe(&playback, |_, _, cx| cx.notify()).detach();
        Self { playback }
    }

    fn command(
        &self,
        id: &'static str,
        icon: &'static str,
        tooltip: &'static str,
        command: AppleCommand,
        cx: &Context<Self>,
    ) -> Button {
        let allowed = self
            .playback
            .read(cx)
            .apple_now()
            .is_some_and(|now| now.allows(command));
        let playback = self.playback.clone();
        Button::new(id)
            .ghost()
            .small()
            .icon(icon)
            .tooltip_above(tooltip)
            .disabled(!allowed)
            .on_click(move |_, _, cx| {
                playback.update(cx, |playback, cx| playback.apple_command(command, cx));
            })
    }
}

impl Render for AppleStrip {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(now) = self.playback.read(cx).apple_now() else {
            return div().into_any_element();
        };
        let theme = *cx.theme();
        let titled = now.connected && !now.title.is_empty();
        let title: SharedString = match titled {
            true => now.title.clone().into(),
            false => "Apple Music".into(),
        };
        let detail: SharedString = match (now.unavailable, now.connected) {
            (true, _) => t!("player-apple-unavailable"),
            (false, false) => t!("player-apple-waiting"),
            (false, true) if now.artist.is_empty() => t!("player-apple-connected"),
            (false, true) => now.artist.clone().into(),
        };
        let toggle = match now.playing {
            true => self.command(
                "apple-pause",
                "icons/pause-filled.svg",
                "play-pause",
                AppleCommand::Pause,
                cx,
            ),
            false => self.command(
                "apple-play",
                "icons/play-filled.svg",
                "play-resume",
                AppleCommand::Play,
                cx,
            ),
        };
        let playback = self.playback.clone();
        let strip = div()
            .id("apple-music-strip")
            .role(Role::Toolbar)
            .aria_label(t!("player-apple-title"))
            .occlude()
            .flex()
            .items_center()
            .gap_2()
            .px(theme.metrics.pad)
            .py_1()
            .rounded(panel_radius(cx))
            .child(
                gpui::svg()
                    .path(icons::path("icons/applemusic.svg"))
                    .size_4()
                    .flex_none()
                    .text_color(theme.foreground),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_size(theme.text(Text::Label))
                            .font_weight(FontWeight::MEDIUM)
                            .child(title),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(theme.text(Text::Small))
                            .text_color(theme.muted_foreground)
                            .child(detail),
                    ),
            )
            .child(self.command(
                "apple-previous",
                "icons/skip-back.svg",
                "player-previous",
                AppleCommand::Previous,
                cx,
            ))
            .child(toggle)
            .child(self.command(
                "apple-next",
                "icons/skip-forward.svg",
                "player-next",
                AppleCommand::Next,
                cx,
            ))
            .child(
                Button::new("apple-disconnect")
                    .ghost()
                    .small()
                    .icon("icons/x.svg")
                    .tooltip_above("player-apple-disconnect")
                    .on_click(move |_, _, cx| {
                        playback.update(cx, |playback, cx| playback.disconnect_apple(cx));
                    }),
            );

        match PlayerBar::floating(window, cx) {
            true => div()
                .absolute()
                .left_0()
                .right_0()
                .bottom(PlayerBar::height(window, cx))
                .px(theme.metrics.gutter)
                .flex()
                .justify_center()
                .child(
                    strip
                        .w_full()
                        .max_w(FLOATING_WIDTH)
                        .bg(theme.popover)
                        .text_color(theme.popover_foreground)
                        .border_1()
                        .border_color(theme.border)
                        .shadow_md(),
                )
                .into_any_element(),
            false => div()
                .flex_none()
                .w_full()
                .px(theme.metrics.gutter)
                .pb(theme.metrics.gutter)
                .child(strip.panel_surface(cx))
                .into_any_element(),
        }
    }
}
