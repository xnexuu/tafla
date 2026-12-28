use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, Focusable as _, Hsla, MouseButton, MouseDownEvent,
    Pixels, SharedString, Window, div, px, relative, svg, transparent_black,
};
use i18n::t;
use state::{Item, Panels, Preset, SavedLayout, Slot};
use ui::{
    ActiveTheme as _, Button, Field, Form, Menu, MenuItem, Modal, OptionCard, Remove, Text, Theme,
};

use super::{CustomizeView, Opened, Said, section};
use crate::chrome::panels;
use crate::shared::confirm::{Confirm, Kind};

const MOST_COLUMNS: usize = 6;
const THUMB: f32 = 1.6;
const DIALOG: f32 = 2.8;
const GROUND: f32 = 0.1;
const PANE: f32 = 0.14;
const DOT_INK: f32 = 0.6;
const LINE_INK: f32 = 0.45;
const GAP: f32 = 0.05;
const DOT: f32 = 0.05;
const LINE: f32 = 0.022;
const STRIP: f32 = 0.16;
const RAIL: f32 = 0.24;
const MENU_DOTS: usize = 3;
const SHELF: usize = 4;

#[derive(Clone)]
pub(super) enum Naming {
    Save,
    Rename(SharedString),
}

impl CustomizeView {
    pub(super) fn cards(
        &mut self,
        width: Pixels,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = *cx.theme();
        let now = self.panels(cx);
        let own = self.settings.read(cx).layouts().to_vec();
        let gap = theme.metrics.pad * 1.5;
        let least = theme.metrics.cover;
        let columns = (((width + gap) / (least + gap)).floor() as usize).clamp(2, MOST_COLUMNS);
        let count = Preset::ALL.len() + own.len();
        let chosen = Preset::ALL
            .into_iter()
            .map(Preset::panels)
            .chain(own.iter().map(|layout| layout.arrangement().panels()))
            .position(|panels| panels == now);

        let mut cards = Vec::with_capacity(count + 1);
        for (place, preset) in Preset::ALL.into_iter().enumerate() {
            let name = i18n::lookup(preset.key(), None);
            let said = name.clone();
            let card = self.card(
                SharedString::from(format!("customize-layout-{}", preset.id())),
                name,
                &preset.panels(),
                (place, count, chosen == Some(place)),
                cx,
            );
            cards.push(card.on_click(cx.listener(move |this, _, _, cx| {
                this.apply(said.clone(), preset.arrangement(), cx);
            })));
        }
        for (index, layout) in own.into_iter().enumerate() {
            let place = Preset::ALL.len() + index;
            cards.push(self.own_card(layout, (place, count, chosen == Some(place)), cx));
        }
        cards.push(stopping(
            OptionCard::new("customize-layout-save")
                .dashed()
                .label(t!("panels-layout-save"))
                .thumb_height(theme.metrics.list_row * THUMB)
                .thumb(
                    div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            svg()
                                .path(icons::path("icons/plus.svg"))
                                .size(theme.text(Text::Large))
                                .text_color(theme.muted_foreground),
                        ),
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    let name = this.suggested_name(cx);
                    this.open_naming(Naming::Save, name, window, cx);
                })),
            cx,
        ));
        let cards: Vec<AnyElement> = cards
            .into_iter()
            .enumerate()
            .map(|(index, card)| {
                let focus = self.places.card(index, cx);
                let ringed = focus.is_focused(window) && window.last_input_was_keyboard();
                div()
                    .relative()
                    .min_w_0()
                    .child(card.track_focus(&focus))
                    .when(ringed, |this| this.child(self.in_view(cx)))
                    .into_any_element()
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(section("panels-layouts"))
            .child(
                div()
                    .grid()
                    .grid_cols(columns as u16)
                    .gap(gap)
                    .children(cards),
            )
    }

    fn card(
        &self,
        id: SharedString,
        name: SharedString,
        panels: &Panels,
        (place, count, chosen): (usize, usize, bool),
        cx: &App,
    ) -> OptionCard {
        let theme = *cx.theme();
        let height = theme.metrics.list_row * THUMB;
        let sidebar = panels::on_show(Slot::Sidebar, cx);
        stopping(
            OptionCard::new(id)
                .label(name)
                .thumb_height(height)
                .thumb(sketch(panels, sidebar, height, &theme))
                .selected(chosen),
            cx,
        )
        .aria_position_in_set(place + 1)
        .aria_size_of_set(count)
    }

    fn own_card(
        &self,
        layout: SavedLayout,
        place: (usize, usize, bool),
        cx: &mut Context<Self>,
    ) -> OptionCard {
        let name = SharedString::from(layout.name().to_owned());
        let id = SharedString::from(format!("customize-own-{}", name.to_lowercase()));
        let arrangement = layout.arrangement();
        let (said, menued, pressed, doomed) =
            (name.clone(), name.clone(), name.clone(), name.clone());
        self.card(id, name.clone(), &arrangement.panels(), place, cx)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.apply(said.clone(), arrangement.clone(), cx);
            }))
            .variants_name(t!("panels-layout-options", name = name.as_ref()))
            .on_variants(cx.listener(move |this, event: &ClickEvent, _, cx| {
                this.open_layout(menued.clone(), event.position(), cx);
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.open_layout(pressed.clone(), event.position, cx);
                }),
            )
            .on_action(cx.listener(move |this, _: &Remove, _, cx| {
                this.ask_delete(doomed.clone(), cx);
            }))
    }

    fn open_layout(&mut self, name: SharedString, at: gpui::Point<Pixels>, cx: &mut Context<Self>) {
        self.walk.reset();
        self.opened = Some(Opened::Layout { name, at });
        cx.notify();
    }

    pub(super) fn layout_menu(&self, name: SharedString, cx: &mut Context<Self>) -> Menu {
        let (kept, renamed, doomed) = (name.clone(), name.clone(), name.clone());
        Menu::new("customize-layout-menu")
            .name(name)
            .item(
                MenuItem::new("customize-layout-update", t!("panels-layout-update"))
                    .icon("icons/check.svg")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.keep_layout(&kept, cx);
                    })),
            )
            .item(
                MenuItem::new("customize-layout-rename", t!("panels-layout-rename"))
                    .icon("icons/pencil.svg")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let naming = Naming::Rename(renamed.clone());
                        this.open_naming(naming, renamed.clone(), window, cx);
                    })),
            )
            .item(
                MenuItem::new("customize-layout-delete", t!("common-delete"))
                    .icon("icons/trash-2.svg")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.ask_delete(doomed.clone(), cx);
                    })),
            )
    }

    fn keep_layout(&mut self, name: &str, cx: &mut Context<Self>) -> bool {
        let saved = self
            .settings
            .update(cx, |settings, cx| settings.save_layout(name, cx));
        if saved {
            let name = SharedString::from(name.trim().to_owned());
            self.say(Said::Saved(name), cx);
        }
        saved
    }

    fn ask_delete(&mut self, name: SharedString, cx: &mut Context<Self>) {
        let settings = self.settings.clone();
        Confirm::ask(
            Kind::PanelLayout(name.clone()),
            move |cx| settings.update(cx, |settings, cx| settings.delete_layout(&name, cx)),
            cx,
        );
    }

    fn suggested_name(&self, cx: &App) -> SharedString {
        let settings = self.settings.read(cx);
        (1..)
            .map(|number| t!("panels-layout-new", number = number))
            .find(|name| settings.layout(name).is_none())
            .unwrap_or_default()
    }

    fn open_naming(
        &mut self,
        naming: Naming,
        text: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.opened = None;
        self.naming = Some(naming);
        self.name.update(cx, |input, cx| input.set_text(text, cx));
        let field = self.name.read(cx).focus_handle(cx);
        self.name_focus.take(&field, window, cx);
        cx.notify();
    }

    pub(super) fn close_naming(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.naming = None;
        self.name_focus.release(window, cx);
        cx.notify();
    }

    fn taken(&self, cx: &App) -> bool {
        let typed = self.name.read(cx).text();
        let settings = self.settings.read(cx);
        let Some(found) = settings.layout(typed) else {
            return false;
        };
        match &self.naming {
            Some(Naming::Rename(from)) => settings
                .layout(from)
                .is_none_or(|own| own.name() != found.name()),
            _ => true,
        }
    }

    fn submit_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(naming) = self.naming.clone() else {
            return;
        };
        let typed = self.name.read(cx).text().to_owned();
        let done = match naming {
            Naming::Save => self.keep_layout(&typed, cx),
            Naming::Rename(from) => self
                .settings
                .update(cx, |settings, cx| settings.rename_layout(&from, &typed, cx)),
        };
        if done {
            self.close_naming(window, cx);
        }
    }

    pub(super) fn name_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Modal> {
        let saving = matches!(self.naming.as_ref()?, Naming::Save);
        let focus = self.name.read(cx).focus_handle(cx);
        self.name_focus.enter_with(&focus, window, cx);
        let empty = self.name.read(cx).text().trim().is_empty();
        let taken = self.taken(cx);
        let field = Field::new(&self.name, cx);
        let field = match (taken, saving) {
            (true, true) => field.note(t!("panels-layout-replaces")),
            (true, false) => field.error(Some(t!("panels-layout-taken"))),
            (false, _) => field,
        };
        let title = match saving {
            true => t!("panels-layout-save"),
            false => t!("panels-layout-rename"),
        };
        Some(
            Modal::new("customize-layout-name", title)
                .focus(self.name_focus.handle())
                .w(cx.theme().metrics.cover * DIALOG)
                .child(Form::new("customize-layout-form").field(field))
                .action(
                    Button::new("customize-layout-cancel")
                        .ghost()
                        .label(t!("common-cancel"))
                        .on_click(cx.listener(|this, _, window, cx| this.close_naming(window, cx))),
                )
                .action(
                    Button::new("customize-layout-confirm")
                        .primary()
                        .label(t!("common-save"))
                        .disabled(empty || (taken && !saving))
                        .on_click(cx.listener(|this, _, window, cx| this.submit_name(window, cx))),
                )
                .on_dismiss(cx.listener(|this, _, window, cx| this.close_naming(window, cx)))
                .on_submit(cx.listener(|this, _, window, cx| this.submit_name(window, cx))),
        )
    }
}

fn stopping(card: OptionCard, cx: &App) -> OptionCard {
    let theme = *cx.theme();
    card.p_1p5()
        .rounded(theme.radius)
        .border_1()
        .border_color(transparent_black())
        .focus_visible(move |style| style.border_color(theme.muted_foreground))
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
}

fn sketch(panels: &Panels, sidebar: bool, height: Pixels, theme: &Theme) -> Div {
    let ink = theme.foreground;
    let gap = height * GAP;
    let count = |slot: Slot| {
        let items = panels.slot(slot).iter();
        items.filter(|item| **item != Item::Separator).count()
    };
    let pane = move || div().rounded(gap * 1.5).bg(ink.opacity(PANE));
    let dots = move |slot: Slot| {
        div()
            .flex()
            .items_center()
            .gap(height * DOT * 0.6)
            .children((0..count(slot)).map(move |_| {
                div()
                    .size(height * DOT)
                    .rounded_full()
                    .bg(ink.opacity(DOT_INK))
            }))
    };
    let strip = pane()
        .h(height * STRIP)
        .px(gap)
        .flex()
        .items_center()
        .child(div().flex().flex_1().child(dots(Slot::TitleStart)))
        .child(dots(Slot::TitleCenter))
        .child(
            div()
                .flex()
                .flex_1()
                .justify_end()
                .child(dots(Slot::TitleEnd)),
        );
    let held = [Slot::Sidebar, Slot::Library].into_iter().any(|slot| {
        panels
            .slot(slot)
            .iter()
            .any(|item| *item != Item::Separator && !panels::elsewhere(*item, slot, true))
    });
    let head = div()
        .flex()
        .items_center()
        .gap(gap)
        .child(div().flex_1().child(line(height, ink)))
        .when(held, |head| {
            head.child(
                div()
                    .flex()
                    .gap(height * LINE / 2.)
                    .children((0..MENU_DOTS).map(move |_| {
                        div()
                            .size(height * LINE)
                            .rounded_full()
                            .bg(ink.opacity(DOT_INK))
                    })),
            )
        });
    let rail = pane()
        .w(relative(RAIL))
        .p(gap)
        .flex()
        .flex_col()
        .gap(gap)
        .overflow_hidden()
        .child(head)
        .children((0..SHELF).map(|_| line(height, ink)));
    let foot = pane()
        .h(height * STRIP)
        .px(gap)
        .gap(gap * 1.5)
        .flex()
        .items_center()
        .child(
            div()
                .size(height * STRIP * 0.55)
                .flex_none()
                .rounded(gap / 2.)
                .bg(theme.highlight().opacity(DOT_INK)),
        )
        .child(div().flex_1().child(line(height, ink)))
        .child(dots(Slot::Player))
        .child(dots(Slot::PlayerEnd));

    div()
        .size_full()
        .overflow_hidden()
        .bg(theme.highlight().opacity(GROUND))
        .rounded((theme.radius - px(1.)).max(Pixels::ZERO))
        .flex()
        .flex_col()
        .gap(gap)
        .p(gap)
        .child(strip)
        .child(
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .gap(gap)
                .when(sidebar, |this| this.child(rail))
                .child(pane().flex_1()),
        )
        .child(foot)
}

fn line(height: Pixels, ink: Hsla) -> Div {
    div()
        .w_full()
        .h(height * LINE)
        .rounded_full()
        .bg(ink.opacity(LINE_INK))
}
