//! The customize page, which stands in for the page while the bars are arranged.
//!
//! An item dragged out of a bar and let go anywhere off the bars leaves its bar.

mod bars;
mod items;
mod layouts;
mod places;

use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{
    App, Bounds, Context, Entity, MouseButton, Pixels, Point, Render, ScrollHandle, SharedString,
    Window, canvas, div, transparent_black,
};
use i18n::t;
use input::{MoveItemBack, MoveItemDown, MoveItemOn, MoveItemUp, PANELS_CONTEXT};
use router::{Destination, navigate};
use state::{AppSettings, Arrangement, Item, Panels, Slot, Sonora, Timeline};
use ui::{
    ActiveTheme as _, Button, Input, Label, MenuWalk, ModalFocus, Remove, Room, Scrollbar,
    Scroller, SelectFirst, SelectLast, SelectLeft, SelectNext, SelectPrevious, SelectRight,
};

use self::layouts::Naming;
use self::places::{Places, Walk, Zone, after_removal, held_at, next_bar, seen, seen_at, walked};
use crate::chrome::Chrome;
use crate::chrome::panels;

const WIDEST: f32 = 6.;
const NARROWEST_HEAD: f32 = 1.6;
const SECTIONS: f32 = 1.5;

#[derive(Clone, PartialEq, Eq)]
enum Said {
    Added(Item, Slot),
    Moved(Item, Slot),
    Removed(Item),
    Applied(SharedString),
    Saved(SharedString),
    Undone,
    Redone,
}

impl Said {
    fn text(&self, cx: &App) -> SharedString {
        let named = |item: Item| i18n::lookup(panels::label(item), None).to_string();
        let place = |slot: Slot| panels::slot_name(slot, cx).to_string();
        match self {
            Self::Added(item, slot) => {
                t!("panels-added", name = named(*item), slot = place(*slot))
            }
            Self::Moved(item, slot) => {
                t!("panels-moved", name = named(*item), slot = place(*slot))
            }
            Self::Removed(item) => t!("panels-removed", name = named(*item)),
            Self::Applied(name) => t!("panels-applied", name = name.as_ref()),
            Self::Saved(name) => t!("panels-saved", name = name.as_ref()),
            Self::Undone => t!("panels-undone"),
            Self::Redone => t!("panels-redone"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Back,
    On,
    To(Slot),
    Out,
}

#[derive(Clone)]
enum Opened {
    Item {
        place: (Slot, usize),
        at: Point<Pixels>,
        from: Option<Zone>,
    },
    Layout {
        name: SharedString,
        at: Point<Pixels>,
    },
}

pub(crate) struct CustomizeView {
    settings: Entity<AppSettings>,
    timeline: Timeline<Arrangement>,
    shown: bool,
    said: Option<Said>,
    fresh: bool,
    opened: Option<Opened>,
    walk: MenuWalk,
    places: Places,
    columns: usize,
    hovered: Option<((Zone, usize), Slot)>,
    naming: Option<Naming>,
    name: Entity<Input>,
    name_focus: ModalFocus,
    scrollbar: Entity<Scrollbar>,
}

impl CustomizeView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        panels::install(cx);
        let settings = Sonora::global(cx).settings.clone();
        cx.observe(&settings, |this, settings, cx| {
            let now = settings.read(cx).arrangement();
            if this.timeline.note(now) {
                this.opened = None;
                if !std::mem::take(&mut this.fresh) {
                    this.said = None;
                }
            }
            cx.notify();
        })
        .detach();
        let chrome = Chrome::entity(cx);
        cx.observe(&chrome, |_, _, cx| cx.notify()).detach();
        cx.observe(&router::trail(cx), |this, _, cx| {
            let shown = panels::arranging(cx);
            if this.shown != shown {
                this.shown = shown;
                this.start(cx);
            }
        })
        .detach();
        let me = cx.entity_id();
        let name = cx.new(|cx| Input::new("panels-layout-name", cx));
        cx.observe(&name, |_, _, cx| cx.notify()).detach();
        Self {
            timeline: Timeline::new(settings.read(cx).arrangement()),
            settings,
            shown: panels::arranging(cx),
            said: None,
            fresh: false,
            opened: None,
            walk: MenuWalk::default(),
            places: Places::default(),
            columns: 1,
            hovered: None,
            naming: None,
            name,
            name_focus: ModalFocus::new(cx),
            scrollbar: cx.new(|_| Scrollbar::new(ScrollHandle::new()).watching(me)),
        }
    }

    fn start(&mut self, cx: &mut Context<Self>) {
        self.timeline = Timeline::new(self.settings.read(cx).arrangement());
        self.said = None;
        self.fresh = false;
        self.opened = None;
        self.hovered = None;
        self.naming = None;
        self.name_focus.clear();
        cx.notify();
    }

    fn panels(&self, cx: &App) -> Panels {
        self.settings.read(cx).panels()
    }

    fn seen(&self, cx: &App) -> Panels {
        seen(&self.panels(cx), panels::panelled(cx))
    }

    fn say(&mut self, said: Said, cx: &mut Context<Self>) {
        self.fresh = self.settings.read(cx).arrangement() != *self.timeline.now();
        self.said = Some(said);
        cx.notify();
    }

    pub(crate) fn undo(&mut self, cx: &mut Context<Self>) {
        self.travel(Timeline::undo, Said::Undone, cx);
    }

    pub(crate) fn redo(&mut self, cx: &mut Context<Self>) {
        self.travel(Timeline::redo, Said::Redone, cx);
    }

    fn travel(
        &mut self,
        to: fn(&mut Timeline<Arrangement>) -> Option<Arrangement>,
        said: Said,
        cx: &mut Context<Self>,
    ) {
        if cx.has_active_drag() || self.naming.is_some() {
            return;
        }
        if let Some(arrangement) = to(&mut self.timeline) {
            self.opened = None;
            panels::arrange(arrangement, cx);
            self.say(said, cx);
        }
    }

    pub(crate) fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.naming.is_some() {
            self.close_naming(window, cx);
            return true;
        }
        self.opened.take().is_some() || ui::menu_open(cx)
    }

    fn apply(&mut self, name: SharedString, arrangement: Arrangement, cx: &mut Context<Self>) {
        panels::arrange(arrangement, cx);
        self.say(Said::Applied(name), cx);
    }

    fn step(
        &mut self,
        (slot, index): (Slot, usize),
        step: Step,
        from: Option<Zone>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = self.panels(cx).slot(slot).get(index).copied() else {
            return;
        };
        let panelled = panels::panelled(cx);
        let before = self.panels(cx);
        let at = seen_at(&before, slot, index, panelled);
        let by = |to: Option<usize>| {
            let to = to.and_then(|to| held_at(&before, slot, to, panelled))?;
            Some(to as isize - index as isize)
        };
        let shown = |slot: Slot, index: usize, cx: &App| {
            (slot, seen_at(&self.panels(cx), slot, index, panelled))
        };
        let landed = match step {
            Step::Back => by(at.checked_sub(1))
                .and_then(|by| panels::shift(slot, index, by, cx))
                .map(|index| shown(slot, index, cx)),
            Step::On => by(Some(at + 1))
                .and_then(|by| panels::shift(slot, index, by, cx))
                .map(|index| shown(slot, index, cx)),
            Step::To(to) => panels::transfer(slot, index, to, cx).map(|index| shown(to, index, cx)),
            Step::Out => panels::remove(slot, index, cx)
                .then(|| after_removal(slot, at, &seen(&self.panels(cx), panelled)))
                .flatten(),
        };
        if self.settings.read(cx).arrangement() == *self.timeline.now() {
            return;
        }
        let said = match (step, landed) {
            (Step::Out, _) | (_, None) => Said::Removed(item),
            (_, Some((slot, _))) => Said::Moved(item, slot),
        };
        self.say(said, cx);
        if let (Some(Zone::Bar(_)), Some((slot, index))) = (from, landed) {
            self.places.go((Zone::Bar(slot), index), window, cx);
        }
    }

    fn walk_places(&mut self, walk: Walk, window: &mut Window, cx: &mut Context<Self>) {
        let landed = self
            .places
            .focused(window)
            .map(|from| walked(from, walk, self.columns, &self.seen(cx)));
        match landed {
            Some(Some(to)) => self.places.go(to, window, cx),
            Some(None) => {}
            None => cx.propagate(),
        }
        cx.notify();
    }

    fn step_focused(
        &mut self,
        step: impl FnOnce(Item, Slot, &[Slot]) -> Option<Step>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((zone, index)) = self.places.focused(window) else {
            cx.propagate();
            return;
        };
        let held = self.panels(cx);
        let panelled = panels::panelled(cx);
        let Some((slot, index)) = zone.standing(index, &self.seen(cx)) else {
            return;
        };
        let Some(index) = held_at(&held, slot, index, panelled) else {
            return;
        };
        let item = held.slot(slot)[index];
        let shown: Vec<Slot> = Slot::ALL
            .into_iter()
            .filter(|slot| panels::on_show(*slot, cx) && !panels::elsewhere(item, *slot, panelled))
            .collect();
        if let Some(step) = step(item, slot, &shown) {
            self.step((slot, index), step, Some(zone), window, cx);
        }
    }

    fn head(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let standard = self.settings.read(cx).arrangement() == Arrangement::default()
            || self.panels(cx) == Panels::default();
        let roomy = Chrome::room(window, cx).fits(Room::Snug);
        let hint = match &self.said {
            Some(said) => said.text(cx),
            None => t!("panels-hint"),
        };
        let words = div()
            .flex()
            .flex_col()
            .flex_1()
            .gap_1()
            .min_w(theme.metrics.cover * NARROWEST_HEAD)
            .child(
                Label::new(t!("panels-title"))
                    .title()
                    .heading("customize-title", 1),
            )
            .child(
                Label::new(hint)
                    .status("customize-hint")
                    .text_color(theme.muted_foreground),
            );
        let buttons = div()
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .child(stop(
                Button::new("customize-undo")
                    .icon("icons/undo-2.svg")
                    .tooltip("common-undo")
                    .disabled(!self.timeline.can_undo())
                    .on_click(cx.listener(|this, _, _, cx| this.undo(cx))),
                self.timeline.can_undo(),
                cx,
            ))
            .child(stop(
                Button::new("customize-redo")
                    .icon("icons/redo-2.svg")
                    .tooltip("panels-redo")
                    .disabled(!self.timeline.can_redo())
                    .on_click(cx.listener(|this, _, _, cx| this.redo(cx))),
                self.timeline.can_redo(),
                cx,
            ))
            .child(stop(
                Button::new("customize-restore")
                    .map(|button| match roomy {
                        true => button.label(t!("panels-restore")),
                        false => button
                            .icon("icons/refresh-cw.svg")
                            .tooltip("panels-restore"),
                    })
                    .disabled(standard)
                    .on_click(cx.listener(|this, _, _, cx| {
                        let name = t!("panels-layout-standard");
                        this.apply(name, Arrangement::default(), cx);
                    })),
                !standard,
                cx,
            ))
            .child(
                stop(
                    Button::new("customize-done")
                        .primary()
                        .label(t!("panels-done"))
                        .on_click(|_, _, cx| done(cx)),
                    true,
                    cx,
                )
                .ml_1(),
            );
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_3()
            .child(words)
            .child(buttons)
    }

    fn in_view(&self, cx: &App) -> impl IntoElement + use<> {
        let bar = self.scrollbar.clone();
        let seen = self.places.seen();
        let foot = Chrome::bottom(cx);
        let room = cx.theme().metrics.inset;
        canvas(
            move |bounds, window, cx| {
                if seen.replace(true) {
                    return;
                }
                let view = bar.read(cx).scroll().bounds();
                let shift = into_view(bounds, view, room, foot);
                if shift != Pixels::ZERO {
                    window.defer(cx, move |window, cx| {
                        bar.update(cx, |bar, cx| {
                            let to = bar.scroll().offset().y + shift;
                            match cx.reduce_motion() {
                                true => bar.place(to.min(Pixels::ZERO)),
                                false => bar.aim(to.min(Pixels::ZERO), window),
                            }
                            cx.notify();
                            window.refresh();
                        });
                    });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }

    fn point(&mut self, window: &Window, cx: &mut Context<Self>) {
        let focused = self
            .places
            .focused(window)
            .filter(|_| window.last_input_was_keyboard())
            .and_then(|(zone, index)| match zone {
                Zone::Bar(slot) => Some(slot),
                Zone::Group(group) => {
                    let panels = self.seen(cx);
                    let item = *group.items().get(index)?;
                    Some(
                        zone.standing(index, &panels)
                            .map_or_else(|| panels::destination(item, cx), |(slot, _)| slot),
                    )
                }
            });
        let wanted = focused
            .or_else(|| self.hovered.map(|(_, slot)| slot))
            .filter(|_| self.shown);
        if panels::pointed(cx) != wanted {
            cx.defer(move |cx| panels::point_out(wanted, cx));
        }
    }
}

impl Render for CustomizeView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        panels::animate(window, cx);
        self.places.follow(window, cx);
        self.point(window, cx);
        let theme = *cx.theme();
        let inset = theme.metrics.inset;
        let width = (Chrome::content(window, cx) - inset * 2.)
            .min(theme.metrics.cover * WIDEST)
            .max(ui::MIN_CONTENT);
        let column = || div().w(width).max_w_full();

        let head = div()
            .flex()
            .flex_none()
            .justify_center()
            .px(inset)
            .pt(inset + Chrome::top(cx))
            .pb(theme.metrics.pad * 1.5)
            .child(column().child(self.head(window, cx)));
        let body = Scroller::new("customize-page", &self.scrollbar)
            .fade_scrolled(inset)
            .bottom_inset(Chrome::bottom(cx))
            .flex()
            .flex_col()
            .items_center()
            .px(inset)
            .pt(theme.metrics.pad)
            .pb(inset)
            .child(
                column()
                    .flex()
                    .flex_none()
                    .flex_col()
                    .gap(inset * SECTIONS)
                    .child(self.cards(width, window, cx))
                    .child(self.bars(window, cx))
                    .child(self.groups(width, window, cx)),
            );
        let page = div()
            .id("customize")
            .role(Role::Region)
            .aria_label(t!("panels-title"))
            .size_full()
            .flex()
            .flex_col()
            .child(head)
            .child(div().flex_1().min_h_0().child(body));

        div()
            .relative()
            .size_full()
            .key_context(PANELS_CONTEXT)
            .on_action(cx.listener(|this, _: &SelectLeft, window, cx| {
                this.walk_places(Walk::Back, window, cx)
            }))
            .on_action(cx.listener(|this, _: &SelectRight, window, cx| {
                this.walk_places(Walk::On, window, cx)
            }))
            .on_action(cx.listener(|this, _: &SelectPrevious, window, cx| {
                this.walk_places(Walk::Up, window, cx)
            }))
            .on_action(cx.listener(|this, _: &SelectNext, window, cx| {
                this.walk_places(Walk::Down, window, cx)
            }))
            .on_action(cx.listener(|this, _: &SelectFirst, window, cx| {
                this.walk_places(Walk::First, window, cx)
            }))
            .on_action(cx.listener(|this, _: &SelectLast, window, cx| {
                this.walk_places(Walk::Last, window, cx)
            }))
            .on_action(cx.listener(|this, _: &Remove, window, cx| {
                this.step_focused(|_, _, _| Some(Step::Out), window, cx)
            }))
            .on_action(cx.listener(|this, _: &MoveItemBack, window, cx| {
                this.step_focused(|_, _, _| Some(Step::Back), window, cx)
            }))
            .on_action(cx.listener(|this, _: &MoveItemOn, window, cx| {
                this.step_focused(|_, _, _| Some(Step::On), window, cx)
            }))
            .on_action(cx.listener(|this, _: &MoveItemUp, window, cx| {
                let up = |item, slot, shown: &[Slot]| next_bar(item, slot, -1, shown).map(Step::To);
                this.step_focused(up, window, cx)
            }))
            .on_action(cx.listener(|this, _: &MoveItemDown, window, cx| {
                let down =
                    |item, slot, shown: &[Slot]| next_bar(item, slot, 1, shown).map(Step::To);
                this.step_focused(down, window, cx)
            }))
            .child(page)
            .children(self.popup(cx))
            .children(self.name_dialog(window, cx))
            .children(panels::flying(window, cx))
            .children(panels::held(window, cx))
            .child(panels::catcher())
    }
}

fn into_view(bounds: Bounds<Pixels>, view: Bounds<Pixels>, room: Pixels, foot: Pixels) -> Pixels {
    let above = view.top() + room - bounds.top();
    let below = bounds.bottom() - (view.bottom() - foot - room);
    match (above > Pixels::ZERO, below > Pixels::ZERO) {
        (true, _) => above,
        (false, true) => -below,
        (false, false) => Pixels::ZERO,
    }
}

fn stop(button: Button, live: bool, cx: &App) -> Button {
    let ring = cx.theme().muted_foreground;
    button
        .tab_index(0)
        .tab_stop(live)
        .border_1()
        .border_color(transparent_black())
        .focus_visible(move |style| style.border_color(ring))
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
}

fn section(key: &'static str) -> impl IntoElement {
    Label::new(i18n::lookup(key, None))
        .heading(key, 2)
        .font_weight(gpui::FontWeight::SEMIBOLD)
}

/// Leaves the customize page for the page it was opened from, or Home when it was the first.
pub(crate) fn done(cx: &mut App) {
    match router::trail(cx).read(cx).can_go_back() {
        true => router::back(cx),
        false => navigate(Destination::Home, cx),
    }
}

#[cfg(test)]
mod tests {
    use gpui::{point, px, size};

    use super::*;

    #[test]
    fn a_focused_item_scrolls_only_as_far_as_it_has_to() {
        let at = |top: f32| Bounds::new(point(px(0.), px(top)), size(px(100.), px(50.)));
        let view = Bounds::new(point(px(0.), px(100.)), size(px(400.), px(600.)));
        let shift = |top| into_view(at(top), view, px(20.), px(80.));
        assert_eq!(shift(300.), px(0.));
        assert_eq!(shift(550.), px(0.));
        assert_eq!(shift(100.), px(20.));
        assert_eq!(shift(-30.), px(150.));
        assert_eq!(shift(600.), px(-50.));
    }
}
