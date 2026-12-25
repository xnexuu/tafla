use std::time::Instant;

use gpui::prelude::*;
use gpui::{AnyElement, App, Context, SharedString, div};
use i18n::t;
use router::{Destination, SettingsPage, navigate};
use state::{PhoneNetwork, PhoneStatus, Sonora};
use ui::{Button, MenuItem, Picker, Switch};

use super::{Group, Reveal, Row, SettingsView, Slot, accounts};
use crate::shared::phone::{PhoneCode, connected, trouble};

const NETWORK: &str = "phone-remote-network";

impl SettingsView {
    pub(super) fn phone_group(&self, cx: &App) -> Group {
        let phone = Sonora::global(cx).phone.read(cx);
        let mut slots = vec![Slot::PhoneRemote];
        if phone.status() == PhoneStatus::On {
            slots.extend([Slot::PhoneRemotePair, Slot::PhoneRemotePhones]);
        }
        let stuck = phone.status() == PhoneStatus::NoNetwork && !phone.networks().is_empty();
        if phone.networks().len() > 1 || stuck {
            slots.push(Slot::PhoneRemoteNetwork);
        }
        Group::new("settings-group-phone-remote").rows(slots)
    }

    pub(super) fn phone_remote_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let phone = Sonora::global(cx).phone.clone();
        let on = phone.read(cx).on(cx);
        let status = trouble(phone.read(cx).status());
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

    pub(super) fn phone_remote_pair(&self, cx: &App) -> AnyElement {
        PhoneCode::shown(cx).map_or_else(|| div().into_any_element(), IntoElement::into_any_element)
    }

    pub(super) fn phone_remote_phones_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let phone = Sonora::global(cx).phone.clone();
        let count = phone.read(cx).phones();
        Row::new(
            connected(count),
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
            chosen
                .as_ref()
                .map_or_else(|| t!("settings-phone-remote-network-none"), named),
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
                    let picked = network.clone();
                    MenuItem::new(("phone-remote-network", index), named(network))
                        .selected(chosen.as_ref() == Some(network))
                        .on_click(cx.listener(move |_, _, _, cx| {
                            phone.update(cx, |phone, cx| phone.use_network(&picked, cx));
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

pub(crate) fn show_phone_remote(cx: &mut App) {
    if let Some(view) = accounts::installed(cx) {
        view.update(cx, |this, cx| {
            this.reveal = Some(Reveal::Slot(Slot::PhoneRemote));
            this.marked = Some((Slot::PhoneRemote, Instant::now()));
            this.clear_search(cx);
            cx.notify();
        });
    }
    navigate(Destination::Settings(SettingsPage::Playback), cx);
}
