use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Div, Entity, EventEmitter, FocusHandle, Hsla, Pixels, Render,
    SharedString, Window, div, hsla, linear_color_stop, linear_gradient, px, transparent_black,
};
use i18n::t;

use crate::form::{FORM_CONTEXT, NextField, PreviousField};
use crate::input::{Input, SelectLeft, SelectRight};
use crate::metrics::Text;
use crate::scrubber::{Scrubber, ScrubberState};
use crate::shades::{read_hex, write_hex};
use crate::table::{SelectFirst, SelectLast};
use crate::theme::ActiveTheme as _;

pub const SLIDER_CONTEXT: &str = "Slider";

const STEP: f32 = 0.02;
const HUES: usize = 6;
const TRACK: Pixels = px(10.);
const THUMB: f32 = 1.5;
const LABEL: f32 = 2.6;
const TURN: f32 = 360.;

pub struct ColorPicked(pub Hsla);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Channel {
    Hue,
    Saturation,
    Lightness,
}

impl Channel {
    const ALL: [Self; 3] = [Self::Hue, Self::Saturation, Self::Lightness];

    fn id(self) -> &'static str {
        match self {
            Self::Hue => "hue",
            Self::Saturation => "saturation",
            Self::Lightness => "lightness",
        }
    }

    fn label(self) -> SharedString {
        match self {
            Self::Hue => t!("color-hue"),
            Self::Saturation => t!("color-saturation"),
            Self::Lightness => t!("color-lightness"),
        }
    }

    fn of(self, color: Hsla) -> f32 {
        match self {
            Self::Hue => color.h,
            Self::Saturation => color.s,
            Self::Lightness => color.l,
        }
    }

    fn put(self, color: Hsla, value: f32) -> Hsla {
        let value = value.clamp(0., 1.);
        match self {
            Self::Hue => Hsla { h: value, ..color },
            Self::Saturation => Hsla { s: value, ..color },
            Self::Lightness => Hsla { l: value, ..color },
        }
    }

    fn spoken(self, color: Hsla) -> SharedString {
        match self {
            Self::Hue => t!("color-degrees", value = (color.h * TURN).round() as i64),
            _ => t!(
                "unit-percent",
                value = (self.of(color) * 100.).round() as i64
            ),
        }
    }

    fn stops(self, color: Hsla) -> Vec<Hsla> {
        match self {
            Self::Hue => (0..=HUES)
                .map(|step| hsla(step as f32 / HUES as f32, 0.85, 0.55, 1.))
                .collect(),
            Self::Saturation => vec![Hsla { s: 0., ..color }, Hsla { s: 1., ..color }],
            Self::Lightness => vec![
                Hsla { l: 0., ..color },
                Hsla { l: 0.5, ..color },
                Hsla { l: 1., ..color },
            ],
        }
    }
}

pub struct ColorPicker {
    id: SharedString,
    color: Hsla,
    sliders: [ScrubberState; 3],
    stops: [FocusHandle; 3],
    hex: Entity<Input>,
}

impl EventEmitter<ColorPicked> for ColorPicker {}

impl ColorPicker {
    pub fn new(id: impl Into<SharedString>, color: Hsla, cx: &mut Context<Self>) -> Self {
        let id = id.into();
        let hex = cx.new(|cx| {
            Input::new("color-hex-hint", cx)
                .name("color-hex")
                .compact()
                .reachable()
        });
        hex.update(cx, |hex, cx| hex.set_text(write_hex(color), cx));
        cx.observe(&hex, |this, hex, cx| {
            let typed = hex.read(cx).text().to_owned();
            this.typed(&typed, cx);
        })
        .detach();
        Self {
            sliders: Channel::ALL
                .map(|channel| ScrubberState::new(format!("{id}-{}", channel.id()))),
            stops: Channel::ALL.map(|_| cx.focus_handle().tab_index(0).tab_stop(true)),
            id,
            color,
            hex,
        }
    }

    pub fn color(&self) -> Hsla {
        self.color
    }

    pub fn hex(&self) -> &Entity<Input> {
        &self.hex
    }

    pub fn set_color(&mut self, color: Hsla, cx: &mut Context<Self>) {
        let color = Hsla { a: 1., ..color };
        if write_hex(self.color) != write_hex(color) {
            self.color = color;
            cx.notify();
        }
        self.show(cx);
    }

    fn show(&mut self, cx: &mut Context<Self>) {
        let written = write_hex(self.color);
        self.hex.update(cx, |hex, cx| {
            hex.set_invalid(false, cx);
            if hex.text() != written {
                hex.set_text(written, cx);
            }
        });
    }

    fn typed(&mut self, typed: &str, cx: &mut Context<Self>) {
        let read = read_hex(typed);
        self.hex
            .update(cx, |hex, cx| hex.set_invalid(read.is_none(), cx));
        let Some(color) = read else {
            return;
        };
        if write_hex(color) == write_hex(self.color) {
            return;
        }
        self.color = color;
        cx.emit(ColorPicked(color));
        cx.notify();
    }

    fn slide(&mut self, channel: Channel, value: f32, cx: &mut Context<Self>) {
        let color = channel.put(self.color, value);
        if color == self.color {
            return;
        }
        self.color = color;
        self.show(cx);
        cx.emit(ColorPicked(color));
        cx.notify();
    }

    fn slider(
        &self,
        place: usize,
        channel: Channel,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.theme();
        let color = self.color;
        let name = channel.label();
        let value = channel.of(color);
        let handle = &self.stops[place];
        let shown = handle.is_focused(window) && window.last_input_was_keyboard();
        let edge = match shown {
            true => theme.primary,
            false => transparent_black(),
        };

        div()
            .flex()
            .items_center()
            .gap_3()
            .child(
                div()
                    .flex_none()
                    .w(theme.metrics.control * LABEL)
                    .truncate()
                    .text_size(theme.text(Text::Label))
                    .text_color(theme.muted_foreground)
                    .child(name.clone()),
            )
            .child(
                div()
                    .id(SharedString::from(format!(
                        "{}-{}-stop",
                        self.id,
                        channel.id()
                    )))
                    .role(Role::Group)
                    .aria_label(name.clone())
                    .key_context(SLIDER_CONTEXT)
                    .track_focus(handle)
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .rounded_full()
                    .border_1()
                    .border_color(edge)
                    .on_action(cx.listener(move |this, _: &SelectLeft, _, cx| {
                        this.slide(channel, value - STEP, cx)
                    }))
                    .on_action(cx.listener(move |this, _: &SelectRight, _, cx| {
                        this.slide(channel, value + STEP, cx)
                    }))
                    .on_action(
                        cx.listener(move |this, _: &SelectFirst, _, cx| {
                            this.slide(channel, 0., cx)
                        }),
                    )
                    .on_action(
                        cx.listener(move |this, _: &SelectLast, _, cx| this.slide(channel, 1., cx)),
                    )
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_center()
                            .child(ribbon(&channel.stops(color)).border_color(theme.border)),
                    )
                    .child(
                        Scrubber::new(&self.sliders[place], value)
                            .name(name)
                            .value(channel.spoken(color))
                            .thumb_scale(THUMB)
                            .colors(transparent_black(), transparent_black(), theme.foreground)
                            .on_move(cx.listener(move |this, value: &f32, _, cx| {
                                this.slide(channel, *value, cx)
                            })),
                    ),
            )
            .into_any_element()
    }
}

impl Render for ColorPicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let sliders = Channel::ALL
            .into_iter()
            .enumerate()
            .map(|(place, channel)| self.slider(place, channel, window, cx))
            .collect::<Vec<_>>();

        div()
            .id(self.id.clone())
            .role(Role::Group)
            .aria_label(t!("color-picker"))
            .w_full()
            .flex()
            .flex_col()
            .gap_1()
            .children(sliders)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex_none()
                            .w(theme.metrics.control * LABEL)
                            .truncate()
                            .text_size(theme.text(Text::Label))
                            .text_color(theme.muted_foreground)
                            .child(t!("color-hex")),
                    )
                    .child(
                        div()
                            .key_context(FORM_CONTEXT)
                            .on_action(|_: &NextField, window, cx| window.focus_next(cx))
                            .on_action(|_: &PreviousField, window, cx| window.focus_prev(cx))
                            .w(theme.metrics.cover)
                            .child(self.hex.clone()),
                    ),
            )
    }
}

fn ribbon(stops: &[Hsla]) -> Div {
    let last = stops.len().saturating_sub(2);
    div()
        .w_full()
        .h(TRACK)
        .flex()
        .rounded_full()
        .border_1()
        .children(stops.windows(2).enumerate().map(|(place, pair)| {
            div()
                .flex_1()
                .h_full()
                .when(place == 0, |part| part.rounded_l_full())
                .when(place == last, |part| part.rounded_r_full())
                .bg(linear_gradient(
                    90.,
                    linear_color_stop(pair[0], 0.),
                    linear_color_stop(pair[1], 1.),
                ))
        }))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui::TestAppContext;

    use super::*;
    use crate::theme::Theme;

    #[gpui::test]
    fn typing_a_colour_tells_once_and_a_bad_one_changes_nothing(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_global(Theme::dark()));
        let picker = cx.new(|cx| ColorPicker::new("test", read_hex("#336699").unwrap(), cx));
        let heard = Rc::new(RefCell::new(Vec::new()));
        let log = heard.clone();
        cx.update(|cx| {
            cx.subscribe(&picker, move |_, ColorPicked(color), _| {
                log.borrow_mut().push(write_hex(*color))
            })
            .detach();
        });
        let hex = picker.read_with(cx, |picker, _| picker.hex().clone());

        hex.update(cx, |hex, cx| hex.set_text("#12", cx));
        cx.run_until_parked();
        picker.read_with(cx, |picker, _| {
            assert_eq!(write_hex(picker.color()), "#336699")
        });

        hex.update(cx, |hex, cx| hex.set_text("f08a24", cx));
        cx.run_until_parked();
        assert_eq!(*heard.borrow(), ["#f08a24"]);
        hex.read_with(cx, |hex, _| assert_eq!(hex.text(), "f08a24"));

        picker.update(cx, |picker, cx| picker.slide(Channel::Saturation, 0., cx));
        cx.run_until_parked();
        let hue = picker.read_with(cx, |picker, _| picker.color().h);
        picker.update(cx, |picker, cx| picker.slide(Channel::Saturation, 1., cx));
        cx.run_until_parked();
        picker.read_with(cx, |picker, _| {
            assert_eq!(picker.color().h, hue, "grey keeps the hue it came from")
        });
        assert_eq!(heard.borrow().len(), 3);

        picker.update(cx, |picker, cx| {
            picker.set_color(read_hex("#ffffff").unwrap(), cx)
        });
        cx.run_until_parked();
        assert_eq!(heard.borrow().len(), 3, "a set colour is not a picked one");
        hex.read_with(cx, |hex, _| assert_eq!(hex.text(), "#ffffff"));
    }

    #[gpui::test]
    fn the_arrow_keys_move_the_focused_slider(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_global(Theme::dark()));
        let (picker, cx) =
            cx.add_window_view(|_, cx| ColorPicker::new("test", hsla(0.5, 0.5, 0.5, 1.), cx));
        let heard = Rc::new(RefCell::new(0));
        let count = heard.clone();
        cx.update(|_, cx| {
            cx.subscribe(&picker, move |_, _: &ColorPicked, _| {
                *count.borrow_mut() += 1
            })
            .detach();
        });
        let lightness = picker.read_with(cx, |picker, _| picker.stops[2].clone());
        cx.update(|window, cx| {
            window.focus(&lightness, cx);
            window.refresh();
        });
        cx.run_until_parked();

        cx.dispatch_action(SelectRight);
        picker.read_with(cx, |picker, _| {
            assert!((picker.color().l - 0.5 - STEP).abs() < 1e-4);
            assert_eq!(picker.color().h, 0.5);
        });
        cx.dispatch_action(SelectLast);
        cx.run_until_parked();
        picker.read_with(cx, |picker, cx| {
            assert_eq!(picker.color().l, 1.);
            assert_eq!(picker.hex().read(cx).text(), "#ffffff");
        });
        cx.dispatch_action(SelectLast);
        assert_eq!(*heard.borrow(), 2, "standing at the end tells nothing");
        cx.dispatch_action(SelectFirst);
        picker.read_with(cx, |picker, _| assert_eq!(picker.color().h, 0.5));
    }
}
