use std::rc::Rc;

use gpui::prelude::*;
use gpui::{App, Pixels, SharedString, Window, div, px, svg};
use i18n::t;
use music::Transition;
use state::{Playback, Sonora, TransitionKind, TransitionPick};
use ui::{ActiveTheme as _, Menu, MenuItem, OptionCard, Scrubber, ScrubberState, Submit, Text};

const WIDTH: Pixels = px(300.);
const PICTURE: f32 = 1.2;
const PICTURE_SHAPE: f32 = 25. / 66.;

type Pick = Rc<dyn Fn(TransitionPick, &mut App)>;

pub(crate) fn key(kind: TransitionKind) -> &'static str {
    match kind {
        TransitionKind::Off => "settings-transition-off",
        TransitionKind::Crossfade => "settings-transition-crossfade",
        TransitionKind::Mix => "settings-transition-dj-mix",
    }
}

pub(crate) fn tip(kind: TransitionKind) -> &'static str {
    match kind {
        TransitionKind::Off => "panels-transitions-off",
        TransitionKind::Crossfade => "panels-transitions-crossfade",
        TransitionKind::Mix => "panels-transitions-dj-mix",
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Wait {
    Nothing,
    Pause,
    Jam,
    Session,
}

impl Wait {
    pub(crate) fn of(playback: &Playback) -> Self {
        if playback.in_company() && playback.transition() != TransitionKind::Off {
            return Self::Session;
        }
        match (playback.transition_waits(), playback.in_jam()) {
            (false, _) => Self::Nothing,
            (true, false) => Self::Pause,
            (true, true) => Self::Jam,
        }
    }
}

pub(crate) fn note(wait: Wait, kind: TransitionKind, soloist: bool) -> Option<&'static str> {
    match (wait, kind, soloist) {
        (Wait::Pause, ..) => Some("settings-transition-waits"),
        (Wait::Jam, ..) => Some("settings-transition-waits-jam"),
        (Wait::Session, ..) => Some("settings-transition-waits-session"),
        (Wait::Nothing, TransitionKind::Mix, true) => Some("settings-transition-mix-soloist"),
        (Wait::Nothing, TransitionKind::Mix, false) => Some("settings-transition-mix-own"),
        _ => None,
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Shown {
    kind: TransitionKind,
    seconds: u32,
    wait: Wait,
    soloist: bool,
    account: bool,
}

impl Shown {
    pub(crate) fn read(cx: &App) -> Self {
        let sonora = Sonora::global(cx);
        let playback = sonora.playback.read(cx);
        Self {
            kind: playback.transition(),
            seconds: playback.crossfade_seconds(),
            wait: Wait::of(playback),
            soloist: sonora.soloist.read(cx).plays(cx),
            account: sonora.soloist.read(cx).shown(cx),
        }
    }

    pub(crate) fn menu(self, pick: impl Fn(TransitionPick, &mut App) + Clone + 'static) -> Menu {
        let pick: Pick = Rc::new(pick);
        let mut menu = Menu::new("transition-menu")
            .name(t!("settings-transition"))
            .item(
                MenuItem::new("transition-kinds", t!("settings-transition")).content(Kinds {
                    chosen: self.kind,
                    pick: pick.clone(),
                }),
            );
        if self.kind == TransitionKind::Crossfade {
            menu = menu.item(
                MenuItem::new("transition-length", t!("settings-crossfade-length")).content(
                    Length {
                        seconds: self.seconds,
                        pick: pick.clone(),
                    },
                ),
            );
        }
        if let Some(note) = note(self.wait, self.kind, self.soloist) {
            menu = menu.item(line("transition-note", i18n::lookup(brief(note), None)));
        }
        if self.account {
            menu = menu.item(line("transition-account", t!("transition-account-short")));
        }
        if self.wait == Wait::Pause {
            menu = menu.item(
                MenuItem::new("transition-apply", t!("settings-transition-apply"))
                    .on_click(move |_, _, cx| pick(TransitionPick::Apply, cx)),
            );
        }
        menu
    }
}

fn brief(note: &'static str) -> &'static str {
    match note {
        "settings-transition-mix-soloist" => "transition-mix-soloist-short",
        "settings-transition-mix-own" => "transition-mix-own-short",
        _ => note,
    }
}

fn picture(kind: TransitionKind) -> &'static str {
    match kind {
        TransitionKind::Off => "icons/transition-off.svg",
        TransitionKind::Crossfade => "icons/transition-fade.svg",
        TransitionKind::Mix => "icons/transition-mix.svg",
    }
}

fn share(seconds: u32) -> f32 {
    let (least, most) = Transition::SECONDS;
    seconds.saturating_sub(least) as f32 / (most - least) as f32
}

fn seconds_at(share: f32) -> u32 {
    let (least, most) = Transition::SECONDS;
    least + (share.clamp(0., 1.) * (most - least) as f32).round() as u32
}

#[derive(IntoElement)]
struct Kinds {
    chosen: TransitionKind,
    pick: Pick,
}

impl RenderOnce for Kinds {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let count = TransitionKind::ALL.len();
        let cards = TransitionKind::ALL
            .into_iter()
            .enumerate()
            .map(|(place, kind)| {
                let id = ("transition-kind", place);
                let focus = window
                    .use_keyed_state(("transition-kind-focus", place), cx, |_, cx| {
                        cx.focus_handle().tab_stop(true)
                    })
                    .read(cx)
                    .clone();
                let reached = focus.is_focused(window) && window.last_input_was_keyboard();
                let chosen = self.chosen == kind;
                let (clicked, submitted) = (self.pick.clone(), self.pick.clone());
                OptionCard::new(id)
                    .thumb_height(theme.metrics.list_row)
                    .thumb(
                        div()
                            .size_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(reached, |this| this.bg(theme.secondary_active))
                            .child(
                                svg()
                                    .path(icons::path(picture(kind)))
                                    .w(theme.metrics.list_row * PICTURE)
                                    .h(theme.metrics.list_row * PICTURE * PICTURE_SHAPE)
                                    .text_color(match chosen {
                                        true => theme.popover_foreground,
                                        false => theme.muted_foreground,
                                    }),
                            ),
                    )
                    .label(i18n::lookup(key(kind), None))
                    .selected(chosen)
                    .on_click(move |_, _, cx| clicked(TransitionPick::Kind(kind), cx))
                    .track_focus(&focus)
                    .on_action(move |_: &Submit, _, cx| submitted(TransitionPick::Kind(kind), cx))
                    .aria_position_in_set(place + 1)
                    .aria_size_of_set(count)
                    .debug_selector(move || format!("transition-kind-{place}"))
                    .flex_1()
                    .flex_basis(px(0.))
            })
            .collect::<Vec<_>>();
        div().w(WIDTH).flex().gap_3().p_1().pt_2().children(cards)
    }
}

struct Slide {
    scrubber: ScrubberState,
    pending: Option<u32>,
}

#[derive(IntoElement)]
struct Length {
    seconds: u32,
    pick: Pick,
}

impl RenderOnce for Length {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let slide = window.use_keyed_state("transition-slide", cx, |_, _| Slide {
            scrubber: ScrubberState::new("transition-seconds"),
            pending: None,
        });
        let seconds = slide.read(cx).pending.unwrap_or(self.seconds);
        let told = t!("unit-seconds", value = seconds);
        let (moving, released) = (slide.clone(), slide.clone());
        let pick = self.pick;
        let scrubber = Scrubber::new(&slide.read(cx).scrubber, share(seconds))
            .name(t!("settings-crossfade-length"))
            .value(told.clone())
            .colors(
                theme.progress_bar,
                theme.muted_foreground.opacity(0.3),
                theme.foreground,
            )
            .on_move(move |share: &f32, _, cx| {
                let wanted = seconds_at(*share);
                moving.update(cx, |slide, cx| {
                    slide.pending = Some(wanted);
                    cx.notify();
                });
            })
            .on_release(move |_, _, cx| {
                let wanted = released.update(cx, |slide, cx| {
                    cx.notify();
                    slide.pending.take()
                });
                if let Some(wanted) = wanted {
                    pick(TransitionPick::Seconds(wanted), cx);
                }
            });
        div()
            .w(WIDTH)
            .flex()
            .flex_col()
            .gap_1()
            .px_1()
            .pt_1()
            .debug_selector(|| "transition-length".to_owned())
            .child(
                div()
                    .flex()
                    .justify_between()
                    .text_size(theme.text(Text::Label))
                    .child(t!("settings-crossfade-length"))
                    .child(div().text_color(theme.muted_foreground).child(told)),
            )
            .child(
                div()
                    .debug_selector(|| "transition-slider".to_owned())
                    .child(scrubber),
            )
    }
}

fn line(id: &'static str, text: SharedString) -> MenuItem {
    MenuItem::new(id, text.clone()).content(Note(id, text))
}

#[derive(IntoElement)]
struct Note(&'static str, SharedString);

impl RenderOnce for Note {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .w(WIDTH)
            .px_1()
            .text_size(theme.text(Text::Small))
            .text_color(theme.muted_foreground)
            .debug_selector(|| self.0.to_owned())
            .child(self.1)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{Context, Modifiers, Render, TestAppContext, VisualTestContext, point, size};
    use ui::MenuWalk;

    use super::*;

    type Heard = Rc<RefCell<Vec<TransitionPick>>>;

    struct Page {
        shown: Shown,
        heard: Heard,
        walk: MenuWalk,
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let heard = self.heard.clone();
            let menu = self
                .shown
                .menu(move |pick, _| heard.borrow_mut().push(pick));
            div().size_full().child(menu.walk(&self.walk))
        }
    }

    fn opened(shown: Shown, cx: &mut TestAppContext) -> (Heard, VisualTestContext) {
        cx.update(|cx| cx.set_global(ui::Theme::dark()));
        let heard = Heard::default();
        let window = cx.open_window(size(px(400.), px(600.)), |_, _| Page {
            shown,
            heard: heard.clone(),
            walk: MenuWalk::default(),
        });
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        (heard, cx)
    }

    fn named(shown: Shown, note: &'static str, cx: &mut TestAppContext) -> bool {
        opened(shown, cx).1.debug_bounds(note).is_some()
    }

    fn picked(shown: Shown, on: &'static str, cx: &mut TestAppContext) -> Vec<TransitionPick> {
        let (heard, mut cx) = opened(shown, cx);
        let place = cx.debug_bounds(on).unwrap().center();
        cx.simulate_click(place, Modifiers::none());
        cx.run_until_parked();
        heard.take()
    }

    fn shown(kind: TransitionKind, wait: Wait) -> Shown {
        Shown {
            kind,
            seconds: 6,
            wait,
            soloist: false,
            account: false,
        }
    }

    #[gpui::test]
    fn a_card_picks_its_kind(cx: &mut TestAppContext) {
        for (place, kind) in TransitionKind::ALL.into_iter().enumerate() {
            let card = [
                "transition-kind-0",
                "transition-kind-1",
                "transition-kind-2",
            ][place];
            for from in TransitionKind::ALL {
                assert_eq!(
                    picked(shown(from, Wait::Nothing), card, cx),
                    [TransitionPick::Kind(kind)]
                );
            }
        }
    }

    #[gpui::test]
    fn the_keyboard_reaches_the_cards(cx: &mut TestAppContext) {
        let (heard, mut cx) = opened(shown(TransitionKind::Off, Wait::Nothing), cx);
        for _ in 0..2 {
            cx.update(|window, cx| window.focus_next(cx));
            cx.run_until_parked();
        }
        cx.dispatch_action(Submit);
        assert_eq!(
            heard.take(),
            [TransitionPick::Kind(TransitionKind::Crossfade)]
        );
    }

    #[gpui::test]
    fn the_slider_shows_only_for_a_crossfade_and_picks_once(cx: &mut TestAppContext) {
        for kind in [TransitionKind::Off, TransitionKind::Mix] {
            assert!(!named(shown(kind, Wait::Nothing), "transition-slider", cx));
        }
        let (heard, mut cx) = opened(shown(TransitionKind::Crossfade, Wait::Nothing), cx);
        let slider = cx.debug_bounds("transition-slider").unwrap();
        let y = slider.center().y;
        cx.simulate_mouse_down(
            point(slider.left() + px(12.), y),
            gpui::MouseButton::Left,
            Modifiers::none(),
        );
        for x in [slider.center().x, slider.right() - px(1.)] {
            cx.simulate_mouse_move(point(x, y), gpui::MouseButton::Left, Modifiers::none());
        }
        assert!(heard.borrow().is_empty(), "dragging sends nothing yet");
        cx.simulate_mouse_up(
            point(slider.right() - px(1.), y),
            gpui::MouseButton::Left,
            Modifiers::none(),
        );
        cx.run_until_parked();
        assert_eq!(heard.take(), [TransitionPick::Seconds(12)]);
    }

    #[gpui::test]
    fn the_account_is_named_before_and_after_every_choice(cx: &mut TestAppContext) {
        for kind in TransitionKind::ALL {
            for wait in [Wait::Nothing, Wait::Pause, Wait::Jam, Wait::Session] {
                for account in [true, false] {
                    let shown = Shown {
                        account,
                        ..shown(kind, wait)
                    };
                    assert_eq!(named(shown, "transition-account", cx), account, "{kind:?}");
                }
            }
        }
    }

    #[test]
    fn every_length_has_its_place_on_the_slider() {
        let (least, most) = Transition::SECONDS;
        for seconds in least..=most {
            assert_eq!(seconds_at(share(seconds)), seconds);
        }
        assert_eq!((seconds_at(-1.), seconds_at(2.)), (least, most));
    }
}
