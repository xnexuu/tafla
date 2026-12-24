use gpui::prelude::*;
use gpui::{App, Pixels, div, px};
use i18n::t;
use music::Transition;
use state::{Playback, Sonora, TransitionKind, TransitionPick};
use ui::{ActiveTheme as _, Menu, MenuItem, Text};

const LENGTHS: [u32; 4] = [3, 6, 9, 12];
const NOTE_WIDTH: Pixels = px(240.);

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
}

impl Wait {
    pub(crate) fn of(playback: &Playback) -> Self {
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
        let choice = |id: (&'static str, usize), label, picked: TransitionPick| {
            let pick = pick.clone();
            MenuItem::new(id, label).on_click(move |_, _, cx| pick(picked, cx))
        };
        let kinds = TransitionKind::ALL
            .into_iter()
            .enumerate()
            .map(|(place, kind)| {
                choice(
                    ("transition-kind", place),
                    i18n::lookup(key(kind), None),
                    TransitionPick::Kind(kind),
                )
                .checked(self.kind == kind)
                .stays_open()
            });
        let mut menu = Menu::new("transition-menu")
            .name(t!("settings-transition"))
            .items(kinds);
        if self.kind == TransitionKind::Crossfade {
            menu = menu
                .item(MenuItem::separator("transition-lengths"))
                .item(line("transition-length", t!("settings-crossfade-length")))
                .items(lengths(self.seconds).into_iter().map(|seconds| {
                    choice(
                        ("transition-seconds", seconds as usize),
                        t!("unit-seconds", value = seconds),
                        TransitionPick::Seconds(seconds),
                    )
                    .checked(self.seconds == seconds)
                    .stays_open()
                }));
        }
        if self.account {
            menu = menu
                .item(MenuItem::separator("transition-accounts"))
                .item(line("transition-account", t!("settings-crossfade-account")));
        }
        if let Some(note) = note(self.wait, self.kind, self.soloist) {
            menu = menu
                .item(MenuItem::separator("transition-notes"))
                .item(line("transition-note", i18n::lookup(note, None)));
        }
        if self.wait == Wait::Pause {
            menu = menu.item(choice(
                ("transition-apply", 0),
                t!("settings-transition-apply"),
                TransitionPick::Apply,
            ));
        }
        menu
    }
}

fn line(id: &'static str, text: gpui::SharedString) -> MenuItem {
    MenuItem::new(id, text.clone()).content(Note(id, text))
}

#[derive(IntoElement)]
struct Note(&'static str, gpui::SharedString);

impl RenderOnce for Note {
    fn render(self, _: &mut gpui::Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .w(NOTE_WIDTH)
            .text_size(theme.text(Text::Small))
            .text_color(theme.muted_foreground)
            .debug_selector(|| self.0.to_owned())
            .child(self.1)
    }
}

fn lengths(current: u32) -> Vec<u32> {
    let (least, most) = Transition::SECONDS;
    let mut lengths: Vec<u32> = LENGTHS
        .into_iter()
        .chain([current])
        .filter(|seconds| (least..=most).contains(seconds))
        .collect();
    lengths.sort_unstable();
    lengths.dedup();
    lengths
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui::{Context, Render, TestAppContext, VisualTestContext, Window, size};
    use ui::{MenuWalk, SelectNext, Submit};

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

    fn picked(shown: Shown, down: usize, cx: &mut TestAppContext) -> Vec<TransitionPick> {
        let (heard, mut cx) = opened(shown, cx);
        for _ in 0..down {
            cx.dispatch_action(SelectNext);
        }
        cx.dispatch_action(Submit);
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
    fn the_menu_picks_a_kind_a_length_and_applying(cx: &mut TestAppContext) {
        for (from, down, pick) in [
            (
                shown(TransitionKind::Off, Wait::Nothing),
                1,
                TransitionPick::Kind(TransitionKind::Crossfade),
            ),
            (
                shown(TransitionKind::Off, Wait::Nothing),
                2,
                TransitionPick::Kind(TransitionKind::Mix),
            ),
            (
                shown(TransitionKind::Crossfade, Wait::Nothing),
                5,
                TransitionPick::Seconds(9),
            ),
            (
                shown(TransitionKind::Mix, Wait::Pause),
                3,
                TransitionPick::Apply,
            ),
            (
                shown(TransitionKind::Mix, Wait::Jam),
                3,
                TransitionPick::Kind(TransitionKind::Off),
            ),
        ] {
            assert_eq!(picked(from, down, cx), [pick]);
        }
    }

    #[gpui::test]
    fn the_account_is_named_before_and_after_every_choice(cx: &mut TestAppContext) {
        for kind in TransitionKind::ALL {
            for wait in [Wait::Nothing, Wait::Pause, Wait::Jam] {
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
    fn a_length_set_in_the_settings_stands_among_the_offered_ones() {
        assert_eq!(lengths(6), [3, 6, 9, 12]);
        assert_eq!(lengths(7), [3, 6, 7, 9, 12]);
    }
}
