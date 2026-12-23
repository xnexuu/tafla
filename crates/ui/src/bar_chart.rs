use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{
    App, Context, Div, ElementId, FocusHandle, FontWeight, Hsla, MouseButton, Pixels, SharedString,
    SpringConfig, TextStyleRefinement, Window, canvas, div, px,
};

use crate::glass::Glass as _;
use crate::metrics::{LEADING, Text, text_width};
use crate::motion::{HoverFade, Motion, Springs, Sprung, spring};
use crate::table::{Activate, SelectFirst, SelectLast, SelectNext, SelectPrevious};
use crate::theme::{ActiveTheme as _, Theme};
use crate::time::tabular;

pub const CHART_CONTEXT: &str = "Chart";

const WIDEST: Pixels = px(44.);
const RADIUS: Pixels = px(4.);
const NOTHING: Pixels = px(2.);
const LEAST: Pixels = px(5.);
const GAP: Pixels = px(4.);
const TIGHT: Pixels = px(2.);
const MANY: usize = 40;
const QUIET: f32 = 0.38;
const EMPTY: f32 = 0.14;
const DIMMED: f32 = 0.7;
const LABEL_GAP: Pixels = px(4.);
const GROW: SpringConfig = spring(0.32, 0.);
const GROW_REST: f32 = 0.1;
const LIGHT_REST: f32 = 0.005;
const READOUT_PAD: (Pixels, Pixels) = (px(12.), px(8.));
const READOUT_LIFT: Pixels = px(8.);
const READOUT_REACH: Pixels = px(12.);
const READOUT_ASIDE: Pixels = px(8.);
const BORDER: Pixels = px(1.);

type Pick = Rc<dyn Fn(usize, &mut Window, &mut App)>;

#[derive(Clone, Debug, Default)]
pub struct BarColumn {
    value: f32,
    title: SharedString,
    figure: SharedString,
    note: Option<SharedString>,
    name: SharedString,
    labelled: bool,
    said: SharedString,
    shut: bool,
}

impl BarColumn {
    pub fn new(
        value: f32,
        title: impl Into<SharedString>,
        figure: impl Into<SharedString>,
    ) -> Self {
        let (title, figure) = (title.into(), figure.into());
        Self {
            value: value.max(0.),
            said: SharedString::from(format!("{title}: {figure}")),
            title,
            figure,
            ..Default::default()
        }
    }

    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    pub fn name(mut self, name: impl Into<SharedString>, labelled: bool) -> Self {
        self.name = name.into();
        self.labelled = labelled;
        self
    }

    pub fn said(mut self, said: impl Into<SharedString>) -> Self {
        self.said = said.into();
        self
    }

    pub fn shut(mut self, shut: bool) -> Self {
        self.shut = shut;
        self
    }
}

struct Shape {
    heights: Vec<Sprung>,
    lights: Vec<Sprung>,
    handles: Vec<FocusHandle>,
    hovered: Option<usize>,
    pointed: usize,
    fade: HoverFade,
    shown: bool,
    x: Sprung,
    y: Sprung,
    width: Rc<Cell<Pixels>>,
}

impl Shape {
    fn new() -> Self {
        Self {
            heights: Vec::new(),
            lights: Vec::new(),
            handles: Vec::new(),
            hovered: None,
            pointed: 0,
            fade: HoverFade::new(Motion::Control.span()),
            shown: false,
            x: Sprung::at(0.),
            y: Sprung::at(0.),
            width: Rc::default(),
        }
    }

    fn fit(&mut self, count: usize, cx: &mut Context<Self>) {
        self.heights.resize(count, Sprung::at(0.));
        self.lights.resize(count, Sprung::at(0.));
        self.handles.truncate(count);
        while self.handles.len() < count {
            self.handles.push(cx.focus_handle());
        }
        self.hovered = self.hovered.filter(|&hovered| hovered < count);
        self.pointed = self.pointed.min(count.saturating_sub(1));
    }

    fn focused(&self, window: &Window) -> Option<usize> {
        self.handles
            .iter()
            .position(|handle| handle.is_focused(window))
    }

    fn step(&self, to: impl Fn(usize) -> usize, window: &mut Window, cx: &mut App) {
        let Some(at) = self.focused(window) else {
            return cx.propagate();
        };
        let to = to(at).min(self.handles.len().saturating_sub(1));
        if let Some(handle) = self.handles.get(to) {
            window.focus(handle, cx);
        }
    }
}

#[derive(IntoElement)]
pub struct BarChart {
    id: ElementId,
    name: SharedString,
    columns: Rc<[BarColumn]>,
    height: Pixels,
    chosen: Option<usize>,
    pick: Option<Pick>,
}

impl BarChart {
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        height: Pixels,
        columns: Rc<[BarColumn]>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            columns,
            height,
            chosen: None,
            pick: None,
        }
    }

    pub fn chosen(mut self, chosen: Option<usize>) -> Self {
        self.chosen = chosen;
        self
    }

    pub fn on_pick(mut self, pick: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.pick = Some(Rc::new(pick));
        self
    }
}

impl RenderOnce for BarChart {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            name,
            columns,
            height,
            chosen,
            pick,
        } = self;
        let theme = *cx.theme();
        let count = columns.len();
        let most = columns.iter().map(|column| column.value).fold(0., f32::max);
        let tallest = columns
            .iter()
            .position(|column| column.value == most && most > 0.);
        let radius = match theme.radius > Pixels::ZERO {
            true => RADIUS,
            false => Pixels::ZERO,
        };
        let gap = match count > MANY {
            true => TIGHT,
            false => GAP,
        };
        let line = theme.text(Text::Tiny) * LEADING;
        let named = columns.iter().any(|column| column.labelled);
        let foot = match named {
            true => LABEL_GAP + line,
            false => Pixels::ZERO,
        };

        let key = ElementId::NamedChild(Arc::new(id.clone()), "shape".into());
        let shape = window.use_keyed_state(key, cx, |_, _| Shape::new());
        let (drawn, handles, stop, readout, width) = shape.update(cx, |shape, cx| {
            shape.fit(count, cx);
            let focused = shape.focused(window);
            let lit = shape.hovered.or(focused);
            let drawn: Vec<(Pixels, f32)> = columns
                .iter()
                .enumerate()
                .map(|(index, column)| {
                    let tall = stature(column.value, most, height) / px(1.);
                    let leading = match chosen {
                        Some(chosen) => chosen == index,
                        None => tallest == Some(index),
                    };
                    let light = strength(column.value > 0., leading, lit.map(|lit| lit == index));
                    (
                        px(shape.heights[index].follow(tall, GROW, GROW_REST, window, cx)),
                        shape.lights[index].follow(
                            light,
                            Springs::RESPONSIVE,
                            LIGHT_REST,
                            window,
                            cx,
                        ),
                    )
                })
                .collect();

            shape.fade.set(lit.is_some());
            if let Some(lit) = lit {
                shape.pointed = lit;
            }
            let level = shape.fade.level(window, cx);
            let room = shape.width.get();
            let readout = (level > 0. && count > 0).then(|| {
                let at = shape.pointed;
                let share = room / count as f32;
                let place = Place {
                    middle: share * (at as f32 + 0.5),
                    half: (share - gap).min(WIDEST) / 2.,
                    tall: stature(columns[at].value, most, height),
                };
                let size = extent(&columns[at], &theme, window);
                let (left, lift) = place.perch(size, room, height);
                let (x, y) = (left / px(1.), lift / px(1.));
                if !shape.shown {
                    shape.x.jump(x);
                    shape.y.jump(y);
                }
                let glide = |spring: &mut Sprung, to| {
                    px(spring.follow(to, Springs::RESPONSIVE, GROW_REST, window, cx))
                };
                (
                    at,
                    glide(&mut shape.x, x),
                    glide(&mut shape.y, y),
                    size.0,
                    level,
                )
            });
            shape.shown = readout.is_some();
            let stop = focused.or(chosen).unwrap_or_default();
            (
                drawn,
                shape.handles.clone(),
                stop,
                readout,
                shape.width.clone(),
            )
        });

        let bubble = readout.map(|(at, left, lift, wide, level)| {
            bubble(&columns[at], &theme)
                .popover_surface(cx)
                .absolute()
                .left(left)
                .bottom(foot + lift)
                .w(wide)
                .opacity(level)
        });

        let (next, previous, first, last, activated) = (
            shape.clone(),
            shape.clone(),
            shape.clone(),
            shape.clone(),
            shape.clone(),
        );
        let chart = div()
            .id(id)
            .role(Role::ListBox)
            .aria_label(name)
            .key_context(CHART_CONTEXT)
            .relative()
            .w_full()
            .flex()
            .on_action(move |_: &SelectNext, window, cx| {
                step(&next, |at| at.saturating_add(1), window, cx)
            })
            .on_action(move |_: &SelectPrevious, window, cx| {
                step(&previous, |at| at.saturating_sub(1), window, cx)
            })
            .on_action(move |_: &SelectFirst, window, cx| step(&first, |_| 0, window, cx))
            .on_action(move |_: &SelectLast, window, cx| step(&last, |_| usize::MAX, window, cx))
            .when_some(pick.clone(), |this, pick| {
                let columns = columns.clone();
                this.on_action(move |_: &Activate, window, cx| {
                    match activated.read(cx).focused(window) {
                        Some(at) if columns.get(at).is_some_and(|column| !column.shut) => {
                            pick(at, window, cx)
                        }
                        _ => cx.propagate(),
                    }
                })
            })
            .child(
                canvas(
                    move |bounds, _, _| width.set(bounds.size.width),
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            );

        chart
            .children(columns.iter().zip(drawn).zip(handles).enumerate().map(
                |(index, ((column, (tall, light)), handle))| {
                    let marked = chosen == Some(index);
                    let crowded = chosen.is_some_and(|chosen| {
                        chosen.abs_diff(index) == 1 && !columns[chosen].labelled
                    });
                    let label =
                        (marked || (column.labelled && !crowded)).then(|| column.name.clone());
                    let (entered, pick) = (shape.clone(), pick.clone());
                    div()
                        .id(index)
                        .role(Role::ListBoxOption)
                        .aria_label(column.said.clone())
                        .aria_selected(marked)
                        .aria_position_in_set(index + 1)
                        .aria_size_of_set(count)
                        .track_focus(&handle.tab_index(0).tab_stop(index == stop))
                        .flex_1()
                        .min_w_0()
                        .px(gap / 2.)
                        .flex()
                        .flex_col()
                        .gap(LABEL_GAP)
                        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                        .on_hover(move |hovered, _, cx| {
                            entered.update(cx, |shape, cx| {
                                match hovered {
                                    true => shape.hovered = Some(index),
                                    false if shape.hovered == Some(index) => shape.hovered = None,
                                    false => return,
                                }
                                cx.notify();
                            })
                        })
                        .when_some(pick.filter(|_| !column.shut), |this, pick| {
                            this.cursor_pointer()
                                .on_click(move |_, window, cx| pick(index, window, cx))
                        })
                        .child(
                            div()
                                .h(height)
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_end()
                                .child(
                                    div()
                                        .w_full()
                                        .max_w(WIDEST)
                                        .h(tall)
                                        .rounded_t(radius)
                                        .bg(theme.primary.opacity(light)),
                                ),
                        )
                        .when(named, |this| {
                            this.child(caption(label, marked, line, &theme))
                        })
                },
            ))
            .children(bubble)
    }
}

fn step(
    shape: &gpui::Entity<Shape>,
    to: impl Fn(usize) -> usize,
    window: &mut Window,
    cx: &mut App,
) {
    shape.update(cx, |shape, cx| {
        shape.hovered = None;
        shape.step(to, window, cx);
        cx.notify();
    });
}

fn caption(label: Option<SharedString>, marked: bool, line: Pixels, theme: &Theme) -> Div {
    div()
        .h(line)
        .flex()
        .justify_center()
        .whitespace_nowrap()
        .text_size(theme.text(Text::Tiny))
        .line_height(line)
        .text_color(ink(marked, theme))
        .when(marked, |this| this.font_weight(FontWeight::SEMIBOLD))
        .font_features(tabular())
        .children(label)
}

fn ink(marked: bool, theme: &Theme) -> Hsla {
    match marked {
        true => theme.foreground,
        false => theme.muted_foreground,
    }
}

fn bubble(column: &BarColumn, theme: &Theme) -> Div {
    let line = |size: Text| {
        let size = theme.text(size);
        div()
            .whitespace_nowrap()
            .text_size(size)
            .line_height(size * LEADING)
    };
    div()
        .flex()
        .flex_col()
        .px(READOUT_PAD.0)
        .py(READOUT_PAD.1)
        .rounded(theme.radius)
        .border_1()
        .border_color(theme.border)
        .shadow_md()
        .font_features(tabular())
        .child(
            line(Text::Small)
                .text_color(theme.muted_foreground)
                .child(column.title.clone()),
        )
        .child(
            line(Text::Large)
                .font_weight(FontWeight::MEDIUM)
                .child(column.figure.clone()),
        )
        .children(column.note.clone().map(|note| {
            line(Text::Small)
                .text_color(theme.muted_foreground)
                .child(note)
        }))
}

fn extent(column: &BarColumn, theme: &Theme, window: &mut Window) -> (Pixels, Pixels) {
    let mut measured = |size: Text, weight: Option<FontWeight>, text: &SharedString| {
        let style = TextStyleRefinement {
            font_size: Some(theme.text(size).into()),
            font_weight: weight,
            font_features: Some(tabular()),
            ..Default::default()
        };
        window.with_text_style(Some(style), |window| text_width(text.clone(), window))
    };
    let title = measured(Text::Small, None, &column.title);
    let figure = measured(Text::Large, Some(FontWeight::MEDIUM), &column.figure);
    let note = column
        .note
        .as_ref()
        .map(|note| measured(Text::Small, None, note));
    let small = match note {
        Some(_) => 2.,
        None => 1.,
    };
    let lines = (theme.text(Text::Small) * small + theme.text(Text::Large)) * LEADING;
    (
        title.max(figure).max(note.unwrap_or_default()).ceil() + (READOUT_PAD.0 + BORDER) * 2.,
        lines + (READOUT_PAD.1 + BORDER) * 2.,
    )
}

struct Place {
    middle: Pixels,
    half: Pixels,
    tall: Pixels,
}

impl Place {
    fn perch(
        &self,
        (wide, high): (Pixels, Pixels),
        room: Pixels,
        height: Pixels,
    ) -> (Pixels, Pixels) {
        let above = self.tall + READOUT_LIFT;
        let furthest = room + READOUT_REACH - wide;
        if above + high <= height || high > height {
            let left = (self.middle - wide / 2.).min(furthest).max(-READOUT_REACH);
            return (left, above);
        }
        let after = self.middle + self.half + READOUT_ASIDE;
        let left = match after <= furthest {
            true => after,
            false => (self.middle - self.half - READOUT_ASIDE - wide).max(-READOUT_REACH),
        };
        (left, height - high)
    }
}

fn strength(filled: bool, leading: bool, lit: Option<bool>) -> f32 {
    let rest = match (filled, leading) {
        (_, true) => 1.,
        (true, false) => QUIET,
        (false, false) => EMPTY,
    };
    match lit {
        None => rest,
        Some(true) if filled => 1.,
        Some(true) => rest.max(QUIET),
        Some(false) => rest * DIMMED,
    }
}

fn stature(value: f32, most: f32, height: Pixels) -> Pixels {
    if value <= 0. || most <= 0. {
        return NOTHING;
    }
    (height * (value / most)).max(LEAST)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{Modifiers, Render, TestAppContext, VisualTestContext, point};

    use super::*;

    #[test]
    fn bars_keep_to_scale_and_never_vanish() {
        assert_eq!(stature(100., 100., px(80.)), px(80.));
        assert_eq!(stature(50., 100., px(80.)), px(40.));
        assert_eq!(stature(1., 100_000., px(80.)), LEAST);
        assert_eq!(stature(0., 100., px(80.)), NOTHING);
        assert_eq!(stature(0., 0., px(80.)), NOTHING);
    }

    #[test]
    fn the_pointed_bar_outshines_the_rest() {
        for (filled, leading) in [(true, true), (true, false), (false, false)] {
            let rest = strength(filled, leading, None);
            assert!(strength(filled, leading, Some(true)) >= rest);
            assert!(strength(filled, leading, Some(false)) < rest);
        }
    }

    #[test]
    fn the_readout_follows_its_bar_but_stays_on_the_card() {
        let (size, room, height) = ((px(120.), px(80.)), px(400.), px(150.));
        let at = |middle, tall| Place {
            middle: px(middle),
            half: px(20.),
            tall: px(tall),
        };
        let perch = |middle, tall| at(middle, tall).perch(size, room, height);
        assert_eq!(perch(200., 10.), (px(140.), px(18.)));
        assert_eq!(perch(5., 10.).0, -READOUT_REACH);
        assert_eq!(perch(395., 10.).0 + size.0, room + READOUT_REACH);
    }

    #[test]
    fn beside_a_tall_bar_the_readout_never_rises_over_the_chart() {
        let (size, room, height) = ((px(120.), px(80.)), px(400.), px(150.));
        for middle in [20., 200., 380.] {
            let place = Place {
                middle: px(middle),
                half: px(20.),
                tall: px(140.),
            };
            let (left, lift) = place.perch(size, room, height);
            assert!(lift + size.1 <= height);
            assert!(left >= px(middle + 20.) || left + size.0 <= px(middle - 20.));
            assert!(left + size.0 <= room + READOUT_REACH);
        }
    }

    const COUNT: usize = 7;
    const WIDTH: f32 = 700.;

    struct Page {
        picked: Rc<RefCell<Vec<usize>>>,
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let columns = (0..COUNT)
                .map(|place| {
                    BarColumn::new(place as f32, format!("day {place}"), "1 h")
                        .note("3 plays")
                        .name("d", true)
                        .shut(place == COUNT - 1)
                })
                .collect::<Vec<_>>();
            let picked = self.picked.clone();
            div().w(px(WIDTH)).pt(px(200.)).child(
                BarChart::new("chart", "days", px(100.), columns.into())
                    .chosen(Some(2))
                    .on_pick(move |place, _, _| picked.borrow_mut().push(place)),
            )
        }
    }

    fn page(cx: &mut TestAppContext) -> (Rc<RefCell<Vec<usize>>>, &mut VisualTestContext) {
        cx.update(|cx| cx.set_global(Theme::dark()));
        let picked = Rc::new(RefCell::new(Vec::new()));
        let seen = picked.clone();
        let (_, cx) = cx.add_window_view(move |_, _| Page { picked: seen });
        cx.run_until_parked();
        (picked, cx)
    }

    #[gpui::test]
    fn the_whole_column_takes_the_click(cx: &mut TestAppContext) {
        let (picked, cx) = page(cx);
        let column = WIDTH / COUNT as f32;
        for place in [0, 3, COUNT - 1] {
            let above = point(px(column * place as f32 + 1.), px(205.));
            cx.simulate_mouse_move(above, None, Modifiers::default());
            cx.simulate_click(above, Modifiers::default());
        }
        assert_eq!(*picked.borrow(), [0, 3]);
    }

    #[gpui::test]
    fn the_keyboard_walks_the_bars(cx: &mut TestAppContext) {
        let (picked, cx) = page(cx);
        cx.update(|window, cx| window.focus_next(cx));
        cx.run_until_parked();
        cx.dispatch_action(Activate);
        cx.dispatch_action(SelectNext);
        cx.dispatch_action(Activate);
        cx.dispatch_action(SelectFirst);
        cx.dispatch_action(SelectPrevious);
        cx.dispatch_action(Activate);
        cx.dispatch_action(SelectLast);
        cx.dispatch_action(Activate);
        assert_eq!(*picked.borrow(), [2, 3, 0]);
    }
}
