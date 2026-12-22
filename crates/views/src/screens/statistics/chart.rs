use std::time::Duration;

use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{App, ElementId, Pixels, SharedString, Window, div, px};
use ui::{ActiveTheme as _, Motion, Motioned as _, Perch, Text, Tipped as _, tabular};

use crate::chrome::softened;

/// The widest a bar grows, so a chart of a few does not turn into blocks.
const WIDEST: Pixels = px(44.);
/// How round the top of a bar is.
const RADIUS: Pixels = px(4.);
/// How tall a bar of nothing stands, which keeps its place in the row visible, and the least one
/// of something does.
const NOTHING: Pixels = px(2.);
const LEAST: Pixels = px(5.);
/// The space between two bars, and between two of a chart with a great many.
const GAP: Pixels = px(4.);
const TIGHT: Pixels = px(2.);
const MANY: usize = 40;
/// How much of its colour a bar keeps next to the tallest one, and a bar of nothing.
const QUIET: f32 = 0.38;
const EMPTY: f32 = 0.14;

/// One bar of a [`Chart`].
pub(super) struct Column {
    pub(super) value: Duration,
    /// What stands under the bar. A chart with many bars names only some.
    pub(super) label: Option<SharedString>,
    /// What the bar's tooltip and a screen reader say.
    pub(super) said: SharedString,
}

/// Time as a row of bars that grow out of their baseline, the tallest one in full colour. A
/// chart with a new id grows again.
#[derive(IntoElement)]
pub(super) struct Chart {
    id: SharedString,
    name: SharedString,
    columns: Vec<Column>,
    height: Pixels,
}

impl Chart {
    /// A chart `height` tall without its labels. `name` is what screen readers call it.
    pub(super) fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        height: Pixels,
        columns: impl IntoIterator<Item = Column>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            columns: columns.into_iter().collect(),
            height,
        }
    }
}

impl RenderOnce for Chart {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            name,
            columns,
            height,
        } = self;
        let theme = *cx.theme();
        let radius = softened(RADIUS, cx);
        let count = columns.len();
        let most = columns
            .iter()
            .map(|column| column.value)
            .max()
            .unwrap_or_default();
        let tallest = columns
            .iter()
            .position(|column| column.value == most && !most.is_zero());
        let labelled = columns.iter().any(|column| column.label.is_some());

        div()
            .id(ElementId::from(id.clone()))
            .role(Role::List)
            .aria_label(name)
            .w_full()
            .flex()
            .gap(match count > MANY {
                true => TIGHT,
                false => GAP,
            })
            .children(columns.into_iter().enumerate().map(|(index, column)| {
                let tall = stature(column.value, most, height);
                let fill = match (tallest == Some(index), column.value.is_zero()) {
                    (true, _) => theme.primary,
                    (false, false) => theme.primary.opacity(QUIET),
                    (false, true) => theme.primary.opacity(EMPTY),
                };
                let bar = div()
                    .w_full()
                    .max_w(WIDEST)
                    .rounded_t(radius)
                    .bg(fill)
                    .motion(
                        ElementId::NamedInteger(id.clone(), index as u64),
                        Motion::Slow,
                        move |bar, t| bar.h(tall * t),
                    );
                div()
                    .id(index)
                    .role(Role::ListItem)
                    .aria_label(column.said.clone())
                    .aria_position_in_set(index + 1)
                    .aria_size_of_set(count)
                    // The whole column answers the pointer, since a short bar is hard to hit.
                    .tip_label(column.said, Perch::Above)
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .h(height)
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_end()
                            .child(bar),
                    )
                    .when(labelled, |this| {
                        this.child(
                            div()
                                .h(theme.text(Text::Tiny) * ui::LEADING)
                                .flex()
                                .justify_center()
                                .whitespace_nowrap()
                                .text_size(theme.text(Text::Tiny))
                                .line_height(theme.text(Text::Tiny) * ui::LEADING)
                                .text_color(theme.muted_foreground)
                                .font_features(tabular())
                                .children(column.label),
                        )
                    })
            }))
    }
}

/// How tall the bar of `value` stands in a chart `height` tall whose tallest is `most`.
fn stature(value: Duration, most: Duration, height: Pixels) -> Pixels {
    if value.is_zero() || most.is_zero() {
        return NOTHING;
    }
    (height * (value.as_secs_f32() / most.as_secs_f32())).max(LEAST)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bars_keep_to_scale_and_never_vanish() {
        let secs = Duration::from_secs;
        assert_eq!(stature(secs(100), secs(100), px(80.)), px(80.));
        assert_eq!(stature(secs(50), secs(100), px(80.)), px(40.));
        assert_eq!(stature(secs(1), secs(100_000), px(80.)), LEAST);
        assert_eq!(stature(secs(0), secs(100), px(80.)), NOTHING);
        assert_eq!(stature(secs(0), secs(0), px(80.)), NOTHING);
    }
}
