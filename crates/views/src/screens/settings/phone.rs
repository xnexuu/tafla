use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Pixels, SharedString, div, px};
use i18n::t;
use state::{PhoneNetwork, PhoneStatus, Sonora};
use ui::{ActiveTheme as _, Button, Label, MenuItem, Picker, Qr, Switch, Text};

use super::{Group, Row, SettingsView, Slot};

const CODE: Pixels = px(180.);
const WORDS: Pixels = px(220.);
const NETWORK: &str = "phone-remote-network";

impl SettingsView {
    pub(super) fn phone_group(&self, cx: &App) -> Group {
        let phone = Sonora::global(cx).phone.read(cx);
        let mut slots = vec![Slot::PhoneRemote];
        if phone.status() == PhoneStatus::On {
            slots.extend([Slot::PhoneRemotePair, Slot::PhoneRemotePhones]);
        }
        if phone.networks().len() > 1 {
            slots.push(Slot::PhoneRemoteNetwork);
        }
        Group::new("settings-group-phone-remote").rows(slots)
    }

    pub(super) fn phone_remote_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let phone = Sonora::global(cx).phone.clone();
        let on = phone.read(cx).on(cx);
        let status = match phone.read(cx).status() {
            PhoneStatus::Off | PhoneStatus::On => None,
            PhoneStatus::Starting => Some(t!("settings-phone-remote-starting")),
            PhoneStatus::NoNetwork => Some(t!("settings-phone-remote-no-network")),
            PhoneStatus::Blocked => Some(t!("settings-phone-remote-blocked")),
        };
        let row = Row::switch(
            t!("settings-phone-remote"),
            Switch::new("phone-remote", on).on_click(move |_, _, cx| {
                phone.update(cx, |phone, cx| phone.set_on(!on, cx));
            }),
        )
        .detail(t!("settings-phone-remote-detail"));
        match status {
            Some(status) => row.status(status),
            None => row,
        }
        .into_any_element()
    }

    pub(super) fn phone_remote_pair(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.theme();
        let Some(link) = Sonora::global(cx).phone.read(cx).link() else {
            return div().into_any_element();
        };
        let words = |id: &'static str, text: SharedString| {
            Label::new(text)
                .spoken(id)
                .text_size(theme.text(Text::Small))
                .text_color(theme.muted_foreground)
        };

        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(theme.metrics.pad * 2.)
            .py(theme.metrics.pad)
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
                    .flex_1()
                    .min_w(WORDS)
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(Label::new(t!("settings-phone-remote-pair")).spoken("phone-remote-pair"))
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
            .into_any_element()
    }

    pub(super) fn phone_remote_phones_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let phone = Sonora::global(cx).phone.clone();
        let count = phone.read(cx).phones();
        Row::new(
            t!("settings-phone-remote-connected", count = count),
            Button::new("phone-remote-disconnect")
                .label(t!("settings-phone-remote-disconnect"))
                .small()
                .outline()
                .on_click(move |_, _, cx| {
                    phone.update(cx, |phone, cx| phone.disconnect_all(cx));
                }),
        )
        .detail(t!("settings-phone-remote-disconnect-detail"))
        .into_any_element()
    }

    pub(super) fn phone_remote_network_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let phone = Sonora::global(cx).phone.clone();
        let chosen = phone.read(cx).network().cloned();
        let picker = Picker::new(
            NETWORK,
            &self.popovers,
            chosen.as_ref().map(named).unwrap_or_default(),
        )
        .width(Picker::WIDE)
        .items(
            phone
                .read(cx)
                .networks()
                .iter()
                .enumerate()
                .map(|(index, network)| {
                    let phone = phone.clone();
                    let name = network.name.clone();
                    MenuItem::new(("phone-remote-network", index), named(network))
                        .selected(chosen.as_ref() == Some(network))
                        .on_click(cx.listener(move |_, _, _, cx| {
                            phone.update(cx, |phone, cx| phone.use_network(&name, cx));
                            cx.notify();
                        }))
                }),
        );
        Row::picker(t!("settings-phone-remote-network"), picker)
            .detail(t!("settings-phone-remote-network-detail"))
            .into_any_element()
    }
}

fn named(network: &PhoneNetwork) -> SharedString {
    format!("{} · {}", network.name, network.address).into()
}
