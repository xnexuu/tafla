use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, MouseButton, Pixels, SharedString, Size, Window, div, size,
};
use i18n::t;
use input::PANEL_ITEMS_CONTEXT;
use state::{Item, Panels};
use ui::{ActiveTheme as _, Label};

use super::places::{Group, Zone, held_at};
use super::{CustomizeView, Said, section};
use crate::chrome::TitleBar;
use crate::chrome::panels::{self, Shape, entry, entry_height, landing, landing_spot, offered};

const COLUMN: f32 = 1.45;
const MOST_COLUMNS: usize = 4;
const UNSEEN: f32 = 0.55;

impl CustomizeView {
    pub(super) fn groups(
        &mut self,
        width: Pixels,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = *cx.theme();
        let gap = theme.metrics.pad;
        let least = theme.metrics.cover * COLUMN;
        self.columns = (((width + gap) / (least + gap)).floor() as usize).clamp(1, MOST_COLUMNS);
        let columns = self.columns as f32;
        let size = size(
            ((width - gap * (columns - 1.)) / columns).floor(),
            entry_height(cx),
        );
        let panels = self.seen(cx);
        let groups: Vec<AnyElement> = Group::ALL
            .into_iter()
            .map(|group| {
                let items = group.items();
                let count = items.len();
                let tiles: Vec<AnyElement> = items
                    .into_iter()
                    .enumerate()
                    .map(|(index, item)| {
                        self.tile(item, (group, index, count), size, &panels, window, cx)
                    })
                    .collect();
                let name = i18n::lookup(group.key(), None);
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(Label::new(name.clone()).eyebrow().heading(
                        SharedString::from(format!("customize-group-{}", group.id())),
                        3,
                    ))
                    .child(
                        div()
                            .id(SharedString::from(format!(
                                "customize-items-{}",
                                group.id()
                            )))
                            .role(Role::List)
                            .aria_label(name)
                            .key_context(PANEL_ITEMS_CONTEXT)
                            .grid()
                            .grid_cols(self.columns as u16)
                            .gap_x(gap)
                            .children(tiles),
                    )
                    .into_any_element()
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(section("panels-offers"))
            .children(groups)
    }

    fn tile(
        &mut self,
        item: Item,
        (group, index, count): (Group, usize, usize),
        size: Size<Pixels>,
        panels: &Panels,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.theme();
        let zone = Zone::Group(group);
        let focus = self.places.handle(zone, (index, count), cx);
        let ringed = focus.is_focused(window) && window.last_input_was_keyboard();
        let name = i18n::lookup(panels::label(item), None);
        let panelled = panels::panelled(cx);
        let standing = zone.standing(index, panels).and_then(|(slot, at)| {
            held_at(&self.panels(cx), slot, at, panelled).map(|index| (slot, index))
        });
        let slot = standing.map_or_else(|| panels::destination(item, cx), |(slot, _)| slot);
        let bar = panels::slot_name(slot, cx);
        let unseen = !panels::present(item, window, cx) || !panels::on_show(slot, cx);
        let (detail, mark) = match (standing, unseen) {
            (Some(_), true) => (
                t!("panels-placed-unseen", slot = bar.as_ref()),
                "icons/check.svg",
            ),
            (Some(_), false) => (bar, "icons/check.svg"),
            (None, _)
                if TitleBar::keeps(item, window, cx)
                    || panels::elsewhere(item, state::Slot::Sidebar, panelled) =>
            {
                (t!("panels-always-title"), "icons/plus.svg")
            }
            (None, _) => (t!("panels-goes-to", slot = bar.as_ref()), "icons/plus.svg"),
        };
        let said = match standing {
            Some(_) => name,
            None => t!("panels-add", name = name.as_ref()),
        };
        let lands = landing(item, cx).filter(|_| standing.is_none());
        let away = panels::lifted(item, cx) && !item.repeats();

        let tile = entry(item, size, detail.clone(), mark, cx)
            .id(SharedString::from(format!("customize-{}", item.id())))
            .role(Role::Button)
            .aria_label(said)
            .aria_description(detail)
            .aria_position_in_set(index + 1)
            .aria_size_of_set(count)
            .track_focus(&focus)
            .hover(|style| style.bg(theme.secondary_hover))
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                this.hover((zone, index), slot, *hovered, cx);
            }))
            .cursor_grab()
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_click(
                cx.listener(move |this, event: &ClickEvent, _, cx| match standing {
                    Some(place) => this.open_item(place, zone, event, cx),
                    None => this.add(item, cx),
                }),
            )
            .when(away || (unseen && standing.is_some()), |this| {
                this.opacity(UNSEEN)
            });
        let spot = standing
            .is_none()
            .then(|| landing_spot(item, Shape::Entry, None, cx))
            .flatten();
        offered(item, size, tile)
            .children(spot)
            .when(ringed, |this| {
                this.child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded(theme.radius)
                        .border_1()
                        .border_color(theme.primary),
                )
                .child(self.in_view(cx))
            })
            .when_some(lands, |this, shown| this.opacity(shown))
            .into_any_element()
    }

    fn add(&mut self, item: Item, cx: &mut Context<Self>) {
        if let Some(slot) = panels::add(item, cx) {
            self.say(Said::Added(item, slot), cx);
        }
    }
}
