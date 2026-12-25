use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{App, Pixels, SharedString, Window, div, px};
use i18n::t;
use state::{PhoneStatus, Sonora};
use ui::{ActiveTheme as _, Label, Qr, Text};

const CODE: Pixels = px(200.);
const WORDS: Pixels = px(220.);

#[derive(IntoElement)]
pub(crate) struct PhoneCode {
    link: String,
    stacked: bool,
}

impl PhoneCode {
    pub(crate) fn shown(cx: &App) -> Option<Self> {
        let link = Sonora::global(cx).phone.read(cx).link()?;
        Some(Self {
            link,
            stacked: false,
        })
    }

    pub(crate) fn stacked(mut self) -> Self {
        self.stacked = true;
        self
    }
}

impl RenderOnce for PhoneCode {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { link, stacked } = self;
        let theme = *cx.theme();
        let words = |id: &'static str, text: SharedString| {
            Label::new(text)
                .spoken(id)
                .text_size(theme.text(Text::Small))
                .text_color(theme.muted_foreground)
        };

        div()
            .flex()
            .items_center()
            .gap(theme.metrics.pad * 2.)
            .map(|this| match stacked {
                true => this.flex_col(),
                false => this.flex_wrap().py(theme.metrics.pad),
            })
            .child(
                div()
                    .id("phone-remote-code")
                    .role(Role::Image)
                    .aria_label(t!("settings-phone-remote-code"))
                    .flex_none()
                    .child(Qr::new(link).size(CODE).rounded(theme.radius * 2.)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .map(|this| match stacked {
                        true => this.w_full(),
                        false => this.flex_1().min_w(WORDS),
                    })
                    .child(words(
                        "phone-remote-pair-detail",
                        t!("settings-phone-remote-pair-detail"),
                    ))
                    .when(cfg!(windows), |this| {
                        this.child(words(
                            "phone-remote-firewall",
                            t!("settings-phone-remote-firewall"),
                        ))
                    }),
            )
    }
}

pub(crate) fn trouble(status: PhoneStatus) -> Option<SharedString> {
    match status {
        PhoneStatus::Off | PhoneStatus::On => None,
        PhoneStatus::Starting => Some(t!("settings-phone-remote-starting")),
        PhoneStatus::NoNetwork => Some(t!("settings-phone-remote-no-network")),
        PhoneStatus::Blocked => Some(t!("settings-phone-remote-blocked")),
    }
}

pub(crate) fn connected(count: usize) -> SharedString {
    t!("settings-phone-remote-connected", count = count)
}
