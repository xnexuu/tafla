//! The dialog that sets Soloist up: the download, the API key and the pairing, one step at a
//! time. `state::Soloist` says which step is on and what went wrong in the one before. This
//! draws it and holds the key field.

use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Entity, Focusable as _, Pixels, Render, SharedString, Window, div,
    px, svg,
};
use i18n::t;
use soloist::{DASHBOARD, DEVICE, TERMS};
use state::{Soloist, SoloistProblem, SoloistState, SoloistStep, Sonora};
use ui::FocusAfterFrame as _;
use ui::{
    ActiveTheme as _, Button, Disc, Field, Form, Input, Modal, ModalFocus, Rising as _, Spinner,
    Text,
};

use crate::shared::overlay::Overlay;
use crate::shared::steps::progress;

const ID: &str = "soloist-setup";
const LOCK: Pixels = px(12.);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KeyMove {
    Open,
    Paste,
    Retry,
    Send,
}

impl KeyMove {
    fn next(opened: bool, typing: bool, held: bool, problem: Option<&SoloistProblem>) -> Self {
        match problem {
            _ if typing => Self::Send,
            Some(SoloistProblem::Key | SoloistProblem::Download(_)) => Self::Paste,
            Some(_) if held => Self::Retry,
            Some(_) => Self::Paste,
            None if opened => Self::Paste,
            None => Self::Open,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tone {
    Calm,
    Busy,
    Failed,
    Done,
}

struct Page {
    icon: &'static str,
    tone: Tone,
    title: SharedString,
    detail: Option<SharedString>,
}

impl Page {
    fn new(icon: &'static str, title: SharedString, detail: SharedString) -> Self {
        Self {
            icon,
            tone: Tone::Calm,
            title,
            detail: Some(detail),
        }
    }

    fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    fn hero(&self, step: SoloistStep, cx: &App) -> AnyElement {
        let theme = cx.theme();
        let disc = match self.tone {
            Tone::Calm => Disc::new(self.icon),
            Tone::Busy => Disc::busy("soloist-busy"),
            Tone::Failed => Disc::new(self.icon).tint(theme.status_error),
            Tone::Done => Disc::new(self.icon).tint(theme.status_success),
        };
        let voice = match self.tone {
            Tone::Calm => None,
            Tone::Failed => Some(Role::Alert),
            Tone::Busy | Tone::Done => Some(Role::Status),
        };
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(theme.metrics.inset)
            .child(progress(
                [
                    t!("soloist-step-download"),
                    t!("soloist-step-key"),
                    t!("soloist-step-pair"),
                ],
                match step {
                    SoloistStep::Consent | SoloistStep::Fetching => 0,
                    SoloistStep::Key => 1,
                    SoloistStep::Pairing | SoloistStep::Done => 2,
                },
            ))
            .child(
                div()
                    .id(SharedString::from(format!("soloist-said-{}", self.title)))
                    .when_some(voice, |this, voice| {
                        this.role(voice)
                            .aria_label(self.title.clone())
                            .when_some(self.detail.clone(), |this, detail| {
                                this.aria_description(detail)
                            })
                    })
                    .child(
                        div()
                            .child(disc.large())
                            .rising(SharedString::from(format!("soloist-disc-{}", self.icon))),
                    ),
            )
            .into_any_element()
    }
}

pub(crate) struct SoloistSetup {
    soloist: Entity<Soloist>,
    key: Entity<Input>,
    focus: ModalFocus,
    /// The step drawn last, so focus moves and the body scrolls back up when it changes.
    step: Option<SoloistStep>,
    opened: bool,
    typing: bool,
    empty: bool,
}

impl SoloistSetup {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let soloist = Sonora::global(cx).soloist.clone();
        cx.observe(&soloist, |_, _, cx| cx.notify()).detach();
        let key = cx.new(|cx| {
            Input::new("common-api-key", cx)
                .masked()
                .name("common-api-key")
        });
        cx.observe(&key, |_, _, cx| cx.notify()).detach();
        Self {
            soloist,
            key,
            focus: ModalFocus::new(cx),
            step: None,
            opened: false,
            typing: false,
            empty: false,
        }
    }

    fn reset(&mut self) {
        self.step = None;
        self.opened = false;
        self.typing = false;
        self.empty = false;
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.release(window, cx);
        self.key.update(cx, |key, cx| key.set_text("", cx));
        self.reset();
        self.soloist.update(cx, |soloist, cx| soloist.close(cx));
    }

    /// The step the dialog is open on, or `None` while it is closed.
    fn open_on(&self, cx: &App) -> Option<SoloistStep> {
        match self.soloist.read(cx).state() {
            SoloistState::Setup(step) => Some(*step),
            _ => None,
        }
    }

    fn held(&self, cx: &App) -> bool {
        !self.key.read(cx).text().trim().is_empty()
    }

    fn key_move(&self, cx: &App) -> KeyMove {
        KeyMove::next(
            self.opened,
            self.typing,
            self.held(cx),
            self.soloist.read(cx).problem(),
        )
    }

    /// Enter and the emphasised button: the next step, where the current one has one.
    fn proceed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.open_on(cx) {
            Some(SoloistStep::Consent) => {
                self.soloist.update(cx, |soloist, cx| soloist.download(cx));
            }
            Some(SoloistStep::Key) => match self.key_move(cx) {
                KeyMove::Open => self.visit(cx),
                KeyMove::Paste => self.paste(cx),
                KeyMove::Retry | KeyMove::Send => self.submit(cx),
            },
            Some(SoloistStep::Done) => self.close(window, cx),
            _ => {}
        }
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        self.empty = false;
        let key = self.key.read(cx).text().to_owned();
        self.soloist
            .update(cx, |soloist, cx| soloist.submit(key, cx));
    }

    fn visit(&mut self, cx: &mut Context<Self>) {
        self.opened = true;
        self.empty = false;
        cx.open_url(DASHBOARD);
        cx.notify();
    }

    fn type_in(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.typing = true;
        self.empty = false;
        self.key.update(cx, |key, cx| key.set_text("", cx));
        self.key
            .read(cx)
            .focus_handle(cx)
            .focus_after_frame(window, cx);
        cx.notify();
    }

    fn paste(&mut self, cx: &mut Context<Self>) {
        let copied = cx
            .read_from_clipboard()
            .and_then(|item| item.text())
            .map(|text| text.trim().to_owned())
            .filter(|text| !text.is_empty());
        self.typing = false;
        let Some(copied) = copied else {
            self.opened = true;
            self.empty = true;
            cx.notify();
            return;
        };
        self.key.update(cx, |key, cx| key.set_text(copied, cx));
        self.submit(cx);
    }

    /// Follows the dialog to `step`: the key field takes focus on its step and the dialog
    /// itself on the others, and the body starts from the top again.
    fn enter(&mut self, step: SoloistStep, window: &mut Window, cx: &mut Context<Self>) {
        let first = self.step.is_none();
        self.step = Some(step);
        Modal::rewind(ID, cx);
        let target = match step {
            SoloistStep::Key if self.typing => self.key.read(cx).focus_handle(cx),
            _ => self.focus.handle().clone(),
        };
        match first {
            true => self.focus.enter_with(&target, window, cx),
            false => target.focus_after_frame(window, cx),
        }
    }

    fn page(&self, step: SoloistStep, cx: &App) -> Page {
        let soloist = self.soloist.read(cx);
        let missed = step == SoloistStep::Key && self.empty;
        if let Some(problem) = soloist.problem().filter(|_| !missed) {
            let (title, detail) = said(problem);
            return Page::new("icons/triangle-alert.svg", title, detail).tone(Tone::Failed);
        }
        match step {
            SoloistStep::Consent => Page::new(
                "icons/download.svg",
                t!("soloist-download-title"),
                match soloist.offered() {
                    true => t!("soloist-offered"),
                    false => t!("soloist-download-detail"),
                },
            ),
            SoloistStep::Fetching => Page::new(
                "icons/download.svg",
                t!("soloist-downloading"),
                t!("soloist-downloading-detail"),
            )
            .tone(Tone::Busy),
            SoloistStep::Key if self.empty => Page::new(
                "icons/clipboard-paste.svg",
                t!("soloist-key-empty"),
                t!("soloist-key-empty-detail"),
            )
            .tone(Tone::Failed),
            SoloistStep::Key => match self.key_move(cx) {
                KeyMove::Open => Page::new(
                    "icons/key.svg",
                    t!("soloist-key-open-title"),
                    t!("soloist-key-open-detail"),
                ),
                KeyMove::Send => Page::new(
                    "icons/pencil.svg",
                    t!("soloist-key-type-title"),
                    t!("soloist-key-type-detail"),
                ),
                KeyMove::Paste | KeyMove::Retry => Page::new(
                    "icons/clipboard-paste.svg",
                    t!("soloist-key-paste-title"),
                    t!("soloist-key-paste-detail"),
                ),
            },
            SoloistStep::Pairing if soloist.manual() => Page::new(
                "icons/smartphone.svg",
                t!("soloist-pair-manual-title"),
                t!("soloist-pair-manual-detail", device = DEVICE),
            ),
            SoloistStep::Pairing => Page::new(
                "icons/link.svg",
                t!("soloist-signing-in"),
                t!("soloist-signing-in-detail"),
            )
            .tone(Tone::Busy),
            SoloistStep::Done => Page::new(
                "icons/check.svg",
                t!("soloist-done-title"),
                t!("soloist-done-detail"),
            )
            .tone(Tone::Done),
        }
    }

    fn actions(&self, step: SoloistStep, cx: &mut Context<Self>) -> Vec<Button> {
        match step {
            SoloistStep::Consent => {
                let label = match self.soloist.read(cx).problem() {
                    Some(_) => t!("trouble-retry"),
                    None => t!("soloist-download"),
                };
                vec![
                    self.main(label, "icons/download.svg", cx),
                    self.leave(t!("common-not-now"), cx),
                ]
            }
            SoloistStep::Fetching => vec![self.leave(t!("soloist-hide"), cx)],
            SoloistStep::Key => {
                let (main, other) = match self.key_move(cx) {
                    KeyMove::Open => (
                        self.main(t!("soloist-key-open"), "icons/external-link.svg", cx),
                        self.paster(t!("soloist-key-have"), cx),
                    ),
                    KeyMove::Paste => (
                        self.main(t!("soloist-key-paste"), "icons/clipboard-paste.svg", cx),
                        Button::new("soloist-dashboard")
                            .ghost()
                            .label(t!("soloist-key-open"))
                            .on_click(cx.listener(|this, _, _, cx| this.visit(cx))),
                    ),
                    KeyMove::Retry => (
                        self.main(t!("trouble-retry"), "icons/refresh-cw.svg", cx),
                        self.paster(t!("soloist-key-paste"), cx),
                    ),
                    KeyMove::Send => (
                        self.main(t!("soloist-continue"), "icons/check.svg", cx)
                            .disabled(!self.held(cx)),
                        self.paster(t!("soloist-key-paste"), cx),
                    ),
                };
                vec![main, other]
            }
            SoloistStep::Pairing => vec![
                Button::new("soloist-back")
                    .ghost()
                    .label(t!("nav-back"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.soloist.update(cx, |soloist, cx| soloist.back(cx));
                    })),
            ],
            SoloistStep::Done => {
                vec![self.main(t!("soloist-done"), "icons/check.svg", cx)]
            }
        }
    }

    fn main(&self, label: SharedString, icon: &'static str, cx: &mut Context<Self>) -> Button {
        Button::new("soloist-proceed")
            .primary()
            .label(label)
            .icon(icon)
            .on_click(cx.listener(|this, _, window, cx| this.proceed(window, cx)))
    }

    fn paster(&self, label: SharedString, cx: &mut Context<Self>) -> Button {
        Button::new("soloist-key-paste")
            .ghost()
            .label(label)
            .on_click(cx.listener(|this, _, _, cx| this.paste(cx)))
    }

    fn leave(&self, label: SharedString, cx: &mut Context<Self>) -> Button {
        Button::new("soloist-cancel")
            .ghost()
            .label(label)
            .on_click(cx.listener(|this, _, window, cx| this.close(window, cx)))
    }

    fn body(&self, step: SoloistStep, cx: &App) -> Option<AnyElement> {
        match step {
            SoloistStep::Key if self.typing => Some(
                Form::new("soloist-key-form")
                    .field(Field::new(&self.key, cx))
                    .into_any_element(),
            ),
            SoloistStep::Pairing if self.soloist.read(cx).manual() => Some(waiting(
                "soloist-pair-waiting",
                t!("soloist-pair-waiting"),
                cx,
            )),
            _ => None,
        }
    }

    fn foot(&self, step: SoloistStep, cx: &mut Context<Self>) -> Option<AnyElement> {
        let foot = div()
            .flex()
            .flex_col()
            .items_center()
            .w_full()
            .pt_2()
            .gap_1();
        let quiet = |id: &'static str, label: SharedString| {
            Button::new(id)
                .ghost()
                .small()
                .rounded_full()
                .label(label)
                .tint(cx.theme().muted_foreground)
        };
        match step {
            SoloistStep::Consent => Some(
                foot.child(fine("soloist-terms", t!("soloist-terms"), None, cx))
                    .child(
                        quiet("soloist-terms-open", t!("soloist-terms-open"))
                            .trailing("icons/external-link.svg")
                            .on_click(|_, _, cx| cx.open_url(TERMS)),
                    )
                    .into_any_element(),
            ),
            SoloistStep::Key => Some(
                foot.when(!self.typing, |foot| {
                    foot.child(
                        quiet("soloist-key-type", t!("soloist-key-type"))
                            .on_click(cx.listener(|this, _, window, cx| this.type_in(window, cx))),
                    )
                })
                .child(fine(
                    "soloist-key-note",
                    t!("soloist-key-note"),
                    Some("icons/lock.svg"),
                    cx,
                ))
                .into_any_element(),
            ),
            SoloistStep::Pairing => self.soloist.read(cx).blocked_port().map(|port| {
                // as text, so no locale groups the digits of a port number
                let port = port.to_string();
                foot.child(fine(
                    "soloist-pair-firewall",
                    t!("soloist-pair-firewall", port = port.as_str()),
                    None,
                    cx,
                ))
                .into_any_element()
            }),
            SoloistStep::Fetching | SoloistStep::Done => None,
        }
    }
}

impl Overlay for SoloistSetup {
    fn open(&self, _: &Window, cx: &App) -> bool {
        self.open_on(cx).is_some()
    }
}

impl Render for SoloistSetup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(step) = self.open_on(cx) else {
            if self.focus.leave(window, cx) {
                self.reset();
                let key = self.key.clone();
                window.defer(cx, move |_, cx| {
                    key.update(cx, |key, cx| key.set_text("", cx))
                });
            }
            return div().into_any_element();
        };
        if self.step != Some(step) {
            self.enter(step, window, cx);
        }

        let page = self.page(step, cx);
        let hero = page.hero(step, cx);
        let modal = Modal::new(ID, page.title)
            .hero(hero)
            .focus(self.focus.handle())
            .close_button()
            .when(
                matches!(step, SoloistStep::Key | SoloistStep::Pairing),
                Modal::stays,
            )
            .on_dismiss(cx.listener(|this, _, window, cx| this.close(window, cx)))
            .on_submit(cx.listener(|this, _, window, cx| this.proceed(window, cx)))
            .when_some(page.detail, Modal::detail)
            .when_some(self.body(step, cx), Modal::child)
            .when_some(self.foot(step, cx), Modal::aside);
        self.actions(step, cx)
            .into_iter()
            .fold(modal, Modal::action)
            .into_any_element()
    }
}

/// What a problem says: a short title and the sentence under it.
fn said(problem: &SoloistProblem) -> (SharedString, SharedString) {
    match problem {
        SoloistProblem::Download(error) => (
            t!("soloist-problem-download"),
            SharedString::from(error.clone()),
        ),
        SoloistProblem::Key => (t!("soloist-problem-key"), t!("soloist-problem-key-detail")),
        SoloistProblem::Account(name) => (
            t!("soloist-problem-account"),
            t!("soloist-problem-account-detail", name = name.as_str()),
        ),
        SoloistProblem::Waited => (
            t!("soloist-problem-waited"),
            t!("soloist-problem-waited-detail"),
        ),
        SoloistProblem::Pairing(error) => (
            t!("soloist-problem-pairing"),
            SharedString::from(error.clone()),
        ),
    }
}

fn fine(id: &'static str, text: SharedString, icon: Option<&'static str>, cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .id(id)
        .role(Role::Paragraph)
        .aria_label(text.clone())
        .flex()
        .w_full()
        .min_w_0()
        .items_center()
        .justify_center()
        .gap_1p5()
        .text_center()
        .text_size(theme.text(Text::Small))
        .text_color(theme.muted_foreground)
        .children(icon.map(|icon| {
            svg()
                .path(icons::path(icon))
                .size(LOCK)
                .flex_none()
                .text_color(theme.muted_foreground)
        }))
        .child(div().min_w_0().child(text))
        .into_any_element()
}

/// A spinner with what is being waited for beside it, announced as a status.
fn waiting(id: &'static str, text: SharedString, cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .id(id)
        .role(Role::Status)
        .aria_label(text.clone())
        .flex()
        .items_center()
        .justify_center()
        .gap_2()
        .text_size(theme.text(Text::Small))
        .text_color(theme.muted_foreground)
        .child(Spinner::new(SharedString::from(format!("{id}-spinner"))))
        .child(text)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_step_leads_with_one_thing() {
        let waited = SoloistProblem::Waited;
        let wrong = SoloistProblem::Key;
        assert_eq!(KeyMove::next(false, false, false, None), KeyMove::Open);
        assert_eq!(KeyMove::next(true, false, false, None), KeyMove::Paste);
        assert_eq!(
            KeyMove::next(false, false, true, Some(&wrong)),
            KeyMove::Paste
        );
        assert_eq!(
            KeyMove::next(true, false, true, Some(&waited)),
            KeyMove::Retry
        );
        assert_eq!(
            KeyMove::next(true, false, false, Some(&waited)),
            KeyMove::Paste
        );
        assert_eq!(KeyMove::next(true, true, true, Some(&wrong)), KeyMove::Send);
    }
}
