use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Global, div};
use i18n::t;
use router::{Destination, navigate};
use state::Sonora;
use ui::{ActiveTheme as _, Button, TabBar};

use super::EqualizerView;

const DOT: f32 = 0.75;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Category {
    #[default]
    Sound,
    Effects,
}

#[derive(Default)]
struct Shown(Category);

impl Global for Shown {}

pub(super) struct Landing(pub(super) Option<Category>);

impl Global for Landing {}

impl Category {
    const ALL: [Self; 2] = [Self::Sound, Self::Effects];

    fn key(self) -> &'static str {
        match self {
            Self::Sound => "equalizer-sound",
            Self::Effects => "equalizer-effects",
        }
    }

    pub(crate) fn shown(cx: &App) -> Self {
        cx.try_global::<Shown>()
            .map_or_else(Self::default, |shown| shown.0)
    }

    pub(crate) fn open(self, cx: &mut App) {
        cx.set_global(Landing(Some(self)));
        navigate(Destination::Equalizer, cx);
    }
}

impl EqualizerView {
    pub(super) fn land(&mut self, cx: &mut Context<Self>) {
        let landing = cx.try_global::<Landing>().and_then(|landing| landing.0);
        if let Some(category) = landing {
            cx.set_global(Landing(None));
            self.show_category(category, cx);
        }
    }

    fn show_category(&mut self, category: Category, cx: &mut Context<Self>) {
        if category != self.category {
            self.escape(cx);
            self.category = category;
            cx.set_global(Shown(category));
            self.stand_by(cx);
            self.redraw(cx);
            cx.notify();
        }
    }

    pub(super) fn stand_by(&self, cx: &mut Context<Self>) {
        let shown = self.watch.is_some() && self.category == Category::Effects;
        self.effects
            .update(cx, |effects, cx| effects.stand_by(shown, cx));
    }

    pub(super) fn categories(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.theme();
        let effects = Sonora::global(cx).effects.read(cx);
        let on = effects.on_count()
            + usize::from(effects.knob_parked())
            + usize::from(effects.tempo().changes());
        let segments = Category::ALL.map(|category| {
            let marked = category == Category::Effects && on > 0;
            Button::new(("equalizer-category", category as usize))
                .label(i18n::lookup(category.key(), None))
                .small()
                .ghost()
                .selected(category == self.category)
                .when(marked, |button| {
                    button
                        .aside(
                            div()
                                .size(theme.metrics.pad * DOT)
                                .rounded_full()
                                .bg(theme.primary),
                        )
                        .aria_description(t!("equalizer-effects-on", count = on))
                })
                .on_click(cx.listener(move |this, _, _, cx| this.show_category(category, cx)))
        });
        TabBar::new("equalizer-categories")
            .name(t!("equalizer-categories"))
            .items(segments)
            .flex_none()
            .max_w_full()
            .into_any_element()
    }
}
