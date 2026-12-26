use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{App, SharedString, Window, div};
use i18n::t;
use music::{Track, TrackId};
use state::Sonora;
use ui::{ActiveTheme as _, Badge, Perch, Text, Tipped as _, clock, tabular};

use crate::shared::blend::LOCAL_MARK;
use crate::shared::marks::ProviderMark;

pub(crate) struct Service {
    pub(crate) icon: &'static str,
    pub(crate) name: SharedString,
}

impl Service {
    pub(crate) fn of(track: &Track, cx: &App) -> Option<Self> {
        let session = Sonora::global(cx).session.read(cx);
        let (icon, name) = match track.id.as_ref()? {
            TrackId::Local(_) => (LOCAL_MARK, t!("common-local-files")),
            TrackId::Station(_) => return None,
            TrackId::Provider(_) => (
                ProviderMark::of(session.provider_slug()?).logo(),
                session.provider_name()?.into(),
            ),
            TrackId::Side(side) => (
                ProviderMark::of(&side.slot).logo(),
                session.service_at(&side.slot)?.into(),
            ),
        };
        Some(Self { icon, name })
    }
}

#[derive(IntoElement)]
pub(crate) struct AlsoOn {
    icons: Vec<&'static str>,
    label: SharedString,
}

impl AlsoOn {
    pub(crate) fn of(
        track: &Track,
        copies: &[&Track],
        starts: Option<&Track>,
        cx: &App,
    ) -> Option<Self> {
        let own = Service::of(track, cx).map(|service| service.name);
        let mut services: Vec<Service> = Vec::new();
        let playable = copies.iter().filter(|copy| copy.playable);
        for service in playable.filter_map(|copy| Service::of(copy, cx)) {
            let known = services.iter().any(|known| known.name == service.name);
            if !known && own.as_ref() != Some(&service.name) {
                services.push(service);
            }
        }
        let label = match starts.and_then(|copy| Service::of(copy, cx)) {
            Some(service) => t!("search-plays-from", name = &service.name),
            None => {
                let names: Vec<&str> = services.iter().map(|service| &*service.name).collect();
                t!("search-also-on", name = names.join(", "))
            }
        };
        (!services.is_empty()).then(|| Self {
            icons: services.into_iter().map(|service| service.icon).collect(),
            label,
        })
    }
}

impl RenderOnce for AlsoOn {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .id("song-also-on")
            .role(Role::Image)
            .aria_label(self.label.clone())
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .children(self.icons.into_iter().map(Badge::icon))
            .tip_label(self.label, Perch::Above)
    }
}

pub(crate) fn length(track: &Track, also: Option<AlsoOn>, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap_2()
        .children(also)
        .child(
            div()
                .flex_none()
                .whitespace_nowrap()
                .text_size(theme.text(Text::Small))
                .text_color(theme.muted_foreground)
                .font_features(tabular())
                .child(clock(track.duration)),
        )
}

pub(crate) fn turned_away(track: &Track, cx: &mut App) -> bool {
    let sonora = Sonora::global(cx);
    if track.playable || !sonora.copies.read(cx).offered(track, cx) {
        return false;
    }
    let playback = sonora.playback.clone();
    playback.update(cx, |playback, cx| playback.tell_unavailable(track, cx));
    true
}
