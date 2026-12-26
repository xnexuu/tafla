use std::time::Duration;

use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Entity, FontWeight, Pixels, Render, SpringConfig, Task, Window, div,
    point, px,
};
use i18n::t;
use router::Destination;
use state::{Sonora, Usage};
use ui::{
    ActiveTheme as _, Button, Disc, Glass as _, INPUT_CONTEXT, Label, Linger, Sprung, Text, Unfold,
    dialog_open, menu_open, spring,
};

use crate::chrome::{PlayerBar, softened};

const REACH: Pixels = px(384.);
const RADIUS: Pixels = px(36.);
const PAD: Pixels = px(24.);
const LEADING: f32 = 1.25;
const DOT: Pixels = px(4.);
const BEAT: Duration = Duration::from_secs(1);
const RISE: f32 = 24.;
const ZOOM: f32 = 0.05;
const ARRIVE: SpringConfig = spring(0.55, 0.15);
const ARRIVE_REST: f32 = 0.001;
const SENT: [&str; 6] = [
    "usage-sent-id",
    match cfg!(windows) {
        true => "usage-sent-version",
        false => "usage-sent-version-only",
    },
    "usage-sent-playing",
    "usage-sent-style",
    "usage-sent-language",
    "usage-sent-trouble",
];

pub(crate) struct Question {
    usage: Entity<Usage>,
    detailed: bool,
    arrive: Sprung,
    height: Unfold,
    watching: Option<Task<()>>,
}

impl Question {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let usage = Sonora::global(cx).usage.clone();
        cx.observe(&usage, |_, _, cx| cx.notify()).detach();
        Self {
            usage,
            detailed: false,
            arrive: Sprung::at(1.),
            height: Unfold::default(),
            watching: None,
        }
    }

    fn watch(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.watching.is_some() || !self.usage.read(cx).may_ask() {
            return;
        }
        self.watching = Some(cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(BEAT).await;
                let waiting = this.update_in(cx, |this, window, cx| {
                    let clear = clear(window, cx);
                    this.usage
                        .update(cx, |usage, cx| usage.ask_once_calm(clear, cx));
                    let waiting = this.usage.read(cx).may_ask();
                    if !waiting {
                        this.watching = None;
                    }
                    waiting
                });
                if !matches!(waiting, Ok(true)) {
                    return;
                }
            }
        }));
    }

    fn answer(&self, agreed: bool, cx: &mut Context<Self>) {
        self.usage.update(cx, |usage, cx| usage.choose(agreed, cx));
    }

    fn content(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.theme();
        let title = theme.text(Text::Large);
        let detailed = self.detailed;

        div()
            .flex()
            .flex_col()
            .gap(PAD)
            .p(PAD)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(Disc::new("icons/heart.svg").large())
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .child(
                                div()
                                    .text_size(title)
                                    .line_height(title * LEADING)
                                    .font_weight(FontWeight::BOLD)
                                    .child(t!("usage-title")),
                            )
                            .child(
                                div()
                                    .text_size(theme.text(Text::Body))
                                    .text_color(theme.muted_foreground)
                                    .child(t!("usage-detail")),
                            ),
                    )
                    .child(
                        Button::new("usage-what")
                            .ghost()
                            .small()
                            .rounded_full()
                            .self_start()
                            .ml(-ui::SMALL_INSET)
                            .label(t!("usage-what"))
                            .trailing(match detailed {
                                true => "icons/chevron-up.svg",
                                false => "icons/chevron-down.svg",
                            })
                            .tint(theme.muted_foreground)
                            .expanded(detailed)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.detailed = !this.detailed;
                                cx.notify();
                            })),
                    )
                    .when(detailed, |this| this.child(sent(cx))),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        Button::new("usage-yes")
                            .primary()
                            .large()
                            .rounded_full()
                            .flex_1()
                            .label(t!("usage-yes"))
                            .on_click(cx.listener(|this, _, _, cx| this.answer(true, cx))),
                    )
                    .child(
                        Button::new("usage-no")
                            .secondary()
                            .large()
                            .rounded_full()
                            .flex_1()
                            .label(t!("usage-no"))
                            .on_click(cx.listener(|this, _, _, cx| this.answer(false, cx))),
                    ),
            )
            .into_any_element()
    }
}

impl Render for Question {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.watch(window, cx);
        if !self.usage.read(cx).asking() {
            self.detailed = false;
            self.arrive.jump(1.);
            self.height.reset();
            return div().into_any_element();
        }

        let theme = *cx.theme();
        let pad = theme.metrics.pad;
        let viewport = window.viewport_size();
        let foot = PlayerBar::top(window, cx) + theme.metrics.gutter;
        let room = viewport.height - foot - theme.metrics.title_bar;
        let hidden = self.arrive.follow(0., ARRIVE, ARRIVE_REST, window, cx);
        let content = self.content(cx);
        let content = self.height.wrap(content, false, window, cx);

        let card = div()
            .id("usage-question")
            .role(Role::Alert)
            .aria_label(t!("usage-title"))
            .aria_description(t!("usage-detail"))
            .occlude()
            .relative()
            .w_full()
            .rounded(softened(RADIUS, cx))
            .toast_surface(cx)
            .shadow_lg()
            .child(
                div()
                    .id("usage-question-scroll")
                    .max_h(room)
                    .overflow_y_scroll()
                    .child(content),
            )
            .child(
                div().absolute().top(pad * 2.).right(pad * 2.).child(
                    Button::new("usage-dismiss")
                        .ghost()
                        .small()
                        .rounded_full()
                        .icon("icons/x.svg")
                        .tint(theme.muted_foreground)
                        .tooltip("common-dismiss")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.usage.update(cx, |usage, cx| usage.dismiss(cx));
                        })),
                ),
            )
            .when(hidden != 0., |this| {
                this.layer_translate(point(px(0.), px(RISE * hidden)))
                    .layer_scale(1. - ZOOM * hidden)
                    .layer_scale_origin(point(1., 1.))
                    .opacity((1. - hidden).clamp(0., 1.))
            });

        div()
            .absolute()
            .right(theme.metrics.gutter)
            .bottom(foot)
            .w(REACH.min(viewport.width - theme.metrics.gutter * 2.))
            .child(Linger::new("usage-question-linger", card))
            .into_any_element()
    }
}

fn sent(cx: &App) -> impl IntoElement {
    let theme = *cx.theme();
    div()
        .flex()
        .flex_col()
        .gap_3()
        .text_size(theme.text(Text::Small))
        .text_color(theme.muted_foreground)
        .child(
            div()
                .id("usage-sent")
                .role(Role::List)
                .aria_label(t!("usage-what"))
                .flex()
                .flex_col()
                .gap_2()
                .children(SENT.into_iter().enumerate().map(|(place, key)| {
                    let text = i18n::lookup(key, None);
                    div()
                        .id(key)
                        .role(Role::ListItem)
                        .aria_label(text.clone())
                        .aria_position_in_set(place + 1)
                        .aria_size_of_set(SENT.len())
                        .flex()
                        .items_start()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .flex_none()
                                .items_center()
                                .h(theme.text(Text::Small) * ui::LEADING)
                                .child(div().size(DOT).rounded_full().bg(theme.primary)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_color(theme.popover_foreground)
                                .child(text),
                        )
                })),
        )
        .child(Label::new(t!("usage-rhythm")).spoken("usage-rhythm"))
}

pub(super) fn clear(window: &Window, cx: &App) -> bool {
    let page = router::trail(cx).read(cx).current();
    let elsewhere =
        page.in_settings() || matches!(page, Destination::Fullscreen | Destination::Customize);
    let typing = window
        .context_stack()
        .iter()
        .any(|context| context.contains(INPUT_CONTEXT));
    window.is_window_active()
        && !elsewhere
        && !typing
        && !dialog_open()
        && !menu_open(cx)
        && !cx.has_active_drag()
}
