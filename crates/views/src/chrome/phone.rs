use gpui::prelude::*;
use gpui::{App, Context, Entity, Render, Window, div};
use i18n::t;
use state::{Phone, PhoneStatus, Sonora};
use ui::{ActiveTheme as _, Button, Label, Modal, ModalFocus, Text};

use crate::screens::settings;
use crate::shared::overlay::Overlay;
use crate::shared::phone::{PhoneCode, connected, trouble};

const WIDTH: f32 = 3.2;

pub(crate) struct PhoneRemote {
    phone: Entity<Phone>,
    focus: ModalFocus,
}

impl PhoneRemote {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let phone = Sonora::global(cx).phone.clone();
        cx.observe(&phone, |_, _, cx| cx.notify()).detach();
        Self {
            phone,
            focus: ModalFocus::new(cx),
        }
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.release(window, cx);
        self.phone
            .update(cx, |phone, cx| phone.show_code(false, cx));
    }
}

impl Overlay for PhoneRemote {
    fn open(&self, _: &Window, cx: &App) -> bool {
        self.phone.read(cx).code_shown()
    }
}

impl Render for PhoneRemote {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let phone = self.phone.read(cx);
        if !phone.code_shown() {
            self.focus.leave(window, cx);
            return div().into_any_element();
        }
        let (status, count) = (phone.status(), phone.phones());
        self.focus.enter(window, cx);

        let theme = *cx.theme();
        let note = match status {
            PhoneStatus::On => Some(connected(count)),
            status => trouble(status),
        };
        Modal::new("phone-remote", t!("phone-remote-title"))
            .focus(self.focus.handle())
            .w(theme.metrics.cover * WIDTH)
            .when(status == PhoneStatus::Off, |modal| {
                modal.detail(t!("phone-remote-about"))
            })
            .when_some(PhoneCode::shown(cx), |modal, code| {
                modal.child(code.stacked())
            })
            .when_some(note, |modal, note| {
                modal.child(
                    Label::new(note)
                        .status("phone-remote-note")
                        .text_size(theme.text(Text::Small)),
                )
            })
            .when(status != PhoneStatus::Off, |modal| {
                modal.aside(
                    Button::new("phone-remote-settings")
                        .ghost()
                        .icon("icons/settings.svg")
                        .label(t!("phone-remote-settings"))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.close(window, cx);
                            settings::show_phone_remote(cx);
                        })),
                )
            })
            .action(
                Button::new("close-phone-remote")
                    .map(|button| match status {
                        PhoneStatus::Off => button.ghost(),
                        _ => button.primary(),
                    })
                    .label(t!("devices-jam-code-close"))
                    .on_click(cx.listener(|this, _, window, cx| this.close(window, cx))),
            )
            .when(status == PhoneStatus::Off, |modal| {
                modal.action(
                    Button::new("turn-on-phone-remote")
                        .primary()
                        .label(t!("phone-remote-turn-on"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.phone.update(cx, |phone, cx| phone.set_on(true, cx));
                        })),
                )
            })
            .on_dismiss(cx.listener(|this, _, window, cx| this.close(window, cx)))
            .into_any_element()
    }
}
