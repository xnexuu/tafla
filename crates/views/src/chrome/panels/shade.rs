use gpui::{App, Global};
use state::{AppSettings, Sonora};
use ui::{ActiveTheme as _, Look, Theme, ThemeKind};

use crate::shared::adaptive;

#[derive(Default)]
struct Left(Option<String>);

impl Global for Left {}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Offer {
    id: String,
    light: bool,
    family: String,
}

fn offers(settings: &AppSettings) -> Vec<Offer> {
    settings
        .theme_families()
        .iter()
        .flat_map(|family| {
            family.variants.iter().map(|variant| Offer {
                id: variant.id.clone(),
                light: variant.is_light(),
                family: family.id.clone(),
            })
        })
        .collect()
}

fn choice(
    now: &str,
    left: Option<&str>,
    (light, system): (bool, bool),
    offers: &[Offer],
) -> String {
    let kind = match light {
        true => ThemeKind::Light,
        false => ThemeKind::Dark,
    };
    if left == Some(ThemeKind::System.id()) && system == light {
        return ThemeKind::System.id().to_owned();
    }
    let find = |id: &str| offers.iter().find(|offer| offer.id == id);
    let left = left
        .and_then(find)
        .filter(|offer| offer.light == light)
        .map(|offer| offer.id.clone());
    let sibling = || {
        let family = &find(now)?.family;
        offers
            .iter()
            .find(|offer| offer.family == *family && offer.light == light)
            .map(|offer| offer.id.clone())
    };
    left.or_else(sibling)
        .unwrap_or_else(|| kind.id().to_owned())
}

pub(super) fn dark(cx: &App) -> bool {
    if !adaptive::staging(cx) {
        return cx.theme().is_dark();
    }
    let settings = Sonora::global(cx).settings.read(cx);
    match settings.theme_variant() {
        Some((_, variant)) => !variant.is_light(),
        None => ThemeKind::from_id(settings.theme()).resolved(cx) == ThemeKind::Dark,
    }
}

pub(super) fn flip(cx: &mut App) {
    let light = dark(cx);
    let system = ThemeKind::System.resolved(cx) == ThemeKind::Light;
    let settings = Sonora::global(cx).settings.clone();
    let left = cx.default_global::<Left>().0.take();
    let (now, next) = {
        let settings = settings.read(cx);
        let now = settings.theme().to_owned();
        let next = choice(&now, left.as_deref(), (light, system), &offers(settings));
        (now, next)
    };
    cx.set_global(Left(Some(now)));
    let (look, overrides) = settings.update(cx, |settings, cx| {
        settings.set_theme(next, cx);
        (settings.look(), settings.theme_overrides())
    });
    if adaptive::staging(cx) {
        return;
    }
    Theme::fade(
        Look {
            tint: cx.theme().tint,
            tint_secondary: cx.theme().tint_secondary,
            ..look
        },
        &overrides,
        cx,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer(id: &str, light: bool, family: &str) -> Offer {
        Offer {
            id: id.to_owned(),
            light,
            family: family.to_owned(),
        }
    }

    #[test]
    fn the_switch_keeps_to_the_family_and_comes_back_to_what_was_left() {
        let offers = [
            offer("mocha", false, "catppuccin"),
            offer("latte", true, "catppuccin"),
            offer("night", false, "night"),
        ];
        let choose = |now, left, light| choice(now, left, (light, false), &offers);
        assert_eq!(choose("dark", None, true), "light");
        assert_eq!(choose("light", Some("dark"), false), "dark");
        assert_eq!(choose("system", None, true), "light");
        assert_eq!(choose("light", Some("system"), false), "system");
        assert_eq!(choose("dark", Some("system"), true), "light");
        assert_eq!(choose("mocha", None, true), "latte");
        assert_eq!(choose("night", None, true), "light");
        assert_eq!(choose("light", Some("night"), false), "night");
        assert_eq!(choose("light", Some("gone"), false), "dark");
        assert_eq!(choose("latte", Some("latte"), false), "mocha");
    }
}
