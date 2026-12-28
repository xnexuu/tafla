use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, MouseButton, SharedString, Window, div, svg, transparent_black,
};
use i18n::t;
use input::PANEL_ITEMS_CONTEXT;
use state::{Item, Slot};
use ui::{ActiveTheme as _, Kbd, Label, Menu, MenuItem, Popup, Room, Text};

use super::places::{Zone, seen_at, visible};
use super::{CustomizeView, Opened, Step, section};
use crate::chrome::{Chrome, panels};

const NAMES: f32 = 1.3;
const UNSEEN: f32 = 0.55;

impl CustomizeView {
    pub(super) fn bars(&mut self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let beside = Chrome::room(window, cx).fits(Room::Snug);
        let rows: Vec<AnyElement> = Slot::ALL
            .into_iter()
            .map(|slot| self.bar(slot, beside, window, cx))
            .collect();
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(section("panels-bars"))
            .children(rows)
    }

    fn bar(
        &mut self,
        slot: Slot,
        beside: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.theme();
        let items = visible(&self.panels(cx), slot, panels::panelled(cx));
        let shown = panels::on_show(slot, cx);
        let name = panels::slot_name(slot, cx);
        let line = theme.metrics.control_small;
        let title = div()
            .flex()
            .flex_none()
            .flex_col()
            .when(beside, |this| this.w(theme.metrics.cover * NAMES))
            .child(
                div()
                    .min_h(line)
                    .flex()
                    .items_center()
                    .text_size(theme.text(Text::Label))
                    .child(name.clone()),
            )
            .when(!shown, |this| {
                this.child(
                    Label::new(t!("settings-style-panels-only"))
                        .spoken(SharedString::from(format!("customize-off-{}", slot.id())))
                        .text_size(theme.text(Text::Small))
                        .text_color(theme.muted_foreground),
                )
            });
        let count = items.len();
        let chips: Vec<AnyElement> = items
            .into_iter()
            .enumerate()
            .map(|(at, (index, item))| self.chip(item, slot, (index, at, count), window, cx))
            .collect();
        let held = div()
            .id(SharedString::from(format!("customize-list-{}", slot.id())))
            .role(Role::List)
            .aria_label(name)
            .key_context(PANEL_ITEMS_CONTEXT)
            .flex()
            .flex_wrap()
            .flex_1()
            .min_w_0()
            .gap_1()
            .when(!shown, |this| this.opacity(UNSEEN))
            .children(chips)
            .when(count == 0, |this| {
                this.child(
                    Label::new(t!("panels-empty"))
                        .spoken(SharedString::from(format!("customize-empty-{}", slot.id())))
                        .flex()
                        .items_center()
                        .h(line)
                        .px_2()
                        .text_size(theme.text(Text::Label))
                        .text_color(theme.muted_foreground),
                )
            });
        div()
            .id(SharedString::from(format!("customize-bar-{}", slot.id())))
            .flex()
            .map(|this| match beside {
                true => this.gap_3(),
                false => this.flex_col(),
            })
            .py_1()
            .px_2()
            .mx_neg_2()
            .rounded(theme.radius)
            .hover(|style| style.bg(theme.table_hover))
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                this.hover((Zone::Bar(slot), usize::MAX), slot, *hovered, cx);
            }))
            .child(title)
            .child(held)
            .into_any_element()
    }

    pub(super) fn hover(
        &mut self,
        place: (Zone, usize),
        slot: Slot,
        hovered: bool,
        cx: &mut Context<Self>,
    ) {
        match hovered {
            true => self.hovered = Some((place, slot)),
            false if self.hovered.is_some_and(|(held, _)| held == place) => self.hovered = None,
            false => return,
        }
        cx.notify();
    }

    fn chip(
        &mut self,
        item: Item,
        slot: Slot,
        (index, at, count): (usize, usize, usize),
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.theme();
        let zone = Zone::Bar(slot);
        let focus = self.places.handle(zone, (at, count), cx);
        let name = i18n::lookup(panels::label(item), None);
        let present = panels::present(item, window, cx);
        let ringed = focus.is_focused(window) && window.last_input_was_keyboard();
        div()
            .id(SharedString::from(format!(
                "customize-place-{}-{index}",
                slot.id()
            )))
            .role(Role::Button)
            .aria_label(name.clone())
            .aria_position_in_set(at + 1)
            .aria_size_of_set(count)
            .when(!present, |this| {
                this.aria_description(t!("panels-unseen")).opacity(UNSEEN)
            })
            .track_focus(&focus)
            .flex()
            .flex_none()
            .max_w_full()
            .items_center()
            .gap_1p5()
            .h(theme.metrics.control_small)
            .px_2()
            .rounded(theme.radius)
            .border_1()
            .border_color(transparent_black())
            .cursor_pointer()
            .text_size(theme.text(Text::Label))
            .hover(|style| style.bg(theme.secondary_hover))
            .focus_visible(|style| style.border_color(theme.primary))
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                this.open_item((slot, index), zone, event, cx);
            }))
            .child(
                svg()
                    .path(icons::path(panels::icon(item)))
                    .size(theme.text(Text::Body))
                    .flex_none()
                    .text_color(theme.muted_foreground),
            )
            .child(div().min_w_0().truncate().child(name))
            .when(ringed, |this| this.relative().child(self.in_view(cx)))
            .into_any_element()
    }

    pub(super) fn open_item(
        &mut self,
        place: (Slot, usize),
        zone: Zone,
        event: &ClickEvent,
        cx: &mut Context<Self>,
    ) {
        self.walk.reset();
        self.opened = Some(Opened::Item {
            place,
            at: event.position(),
            from: matches!(event, ClickEvent::Keyboard(_)).then_some(zone),
        });
        cx.notify();
    }

    pub(super) fn popup(&self, cx: &mut Context<Self>) -> Option<Popup> {
        let (at, menu) = match self.opened.clone()? {
            Opened::Item { place, at, from } => (at, self.item_menu(place, from, cx)?),
            Opened::Layout { name, at } => (at, self.layout_menu(name, cx)),
        };
        Some(
            Popup::new(at, menu.walk(&self.walk)).on_close(cx.listener(|this, _, _, cx| {
                this.opened = None;
                cx.notify();
            })),
        )
    }

    fn item_menu(
        &self,
        (slot, index): (Slot, usize),
        from: Option<Zone>,
        cx: &mut Context<Self>,
    ) -> Option<Menu> {
        let panels = self.panels(cx);
        let item = *panels.slot(slot).get(index)?;
        let panelled = panels::panelled(cx);
        let at = seen_at(&panels, slot, index, panelled);
        let last = visible(&panels, slot, panelled).len().saturating_sub(1);
        let row = |id: &'static str, label: SharedString, step: Step, cx: &mut Context<Self>| {
            MenuItem::new(id, label).on_click(cx.listener(move |this, _, window, cx| {
                this.step((slot, index), step, from, window, cx);
            }))
        };
        let (back, on) = match slot.stacks() {
            true => ("icons/chevron-up.svg", "icons/chevron-down.svg"),
            false => ("icons/chevron-left.svg", "icons/chevron-right.svg"),
        };
        let mut menu = Menu::new("customize-item-menu")
            .name(i18n::lookup(panels::label(item), None))
            .item(
                row("customize-back", t!("panels-move-back"), Step::Back, cx)
                    .icon(back)
                    .trailing(Kbd::new("alt-left"))
                    .when(at == 0, MenuItem::disabled),
            )
            .item(
                row("customize-on", t!("panels-move-on"), Step::On, cx)
                    .icon(on)
                    .trailing(Kbd::new("alt-right"))
                    .when(at == last, MenuItem::disabled),
            )
            .item(MenuItem::separator("customize-rule"));
        for to in Slot::ALL {
            if to == slot || !panels::takes(to, item, cx) || !panels::on_show(to, cx) {
                continue;
            }
            let label = t!(
                "panels-move-to",
                slot = panels::slot_name(to, cx).to_string()
            );
            menu = menu.item(row(to.id(), label, Step::To(to), cx));
        }
        Some(
            menu.item(MenuItem::separator("customize-end")).item(
                row("customize-out", t!("panels-take-out"), Step::Out, cx)
                    .icon("icons/x.svg")
                    .trailing(Kbd::new("delete")),
            ),
        )
    }
}
