use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{
    Anchor, AnyElement, App, Bounds, Context, Div, DragMoveEvent, Entity, MouseButton, Pixels,
    Render, SharedString, Stateful, Task, Window, anchored, deferred, div, point, px,
};
use i18n::t;
use input::ToggleQueue;
use music::Track;
use state::{ListenMode, Playback, Queue, QueuePosition, QueueView, SideTab, Sonora};
use ui::{
    ActiveTheme as _, Badge, Button, Card, ClippedText, DraggedPin, Edge, Glass as _, Label,
    Linger, Pinnable as _, Rising as _, Spot, blurring, drop_gap, drop_marker, popover_fill,
};

use crate::chrome::SidebarRight;
use crate::shared::beside::ServiceMark;
use crate::shared::pins::carried;
use crate::shared::transport;

const LISTED: usize = 5;
const DWELL: Duration = Duration::from_millis(450);
const GRACE: Duration = Duration::from_millis(260);
const GAP: Pixels = px(8.);
const MARGIN: Pixels = px(8.);
const WIDTH: f32 = 2.3;
const PEEK: &str = "queue-peek";

pub(crate) struct NextPeek {
    playback: Entity<Playback>,
    queue: Entity<Queue>,
    over_button: bool,
    over_panel: bool,
    open: bool,
    wait: Option<Task<()>>,
    button: Rc<Cell<Bounds<Pixels>>>,
    drop_gap: Option<usize>,
}

impl NextPeek {
    pub(crate) fn new(
        playback: Entity<Playback>,
        queue: Entity<Queue>,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&playback, |_, _, cx| cx.notify()).detach();
        cx.observe(&queue, |_, _, cx| cx.notify()).detach();
        cx.observe(&router::trail(cx), |this, _, cx| this.dismiss(cx))
            .detach();
        Self {
            playback,
            queue,
            over_button: false,
            over_panel: false,
            open: false,
            wait: None,
            button: Rc::default(),
            drop_gap: None,
        }
    }

    fn offers(&self, cx: &App) -> bool {
        let playback = self.playback.read(cx);
        playback.can_next(cx)
            && playback.shown_queue(cx).sections.upcoming > 0
            && !transport::waiting(cx).is_some_and(|held| held.holds_next())
    }

    fn dismiss(&mut self, cx: &mut Context<Self>) {
        self.over_button = false;
        self.over_panel = false;
        self.wait = None;
        if std::mem::take(&mut self.open) {
            cx.notify();
        }
    }

    fn settle(&mut self, cx: &mut Context<Self>) {
        let over = self.over_button || self.over_panel;
        self.wait = match (over, self.open) {
            (true, false) => Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(DWELL).await;
                this.update(cx, |this, cx| {
                    if this.offers(cx) {
                        this.open = true;
                        cx.notify();
                    }
                })
                .ok();
            })),
            (false, true) => Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(GRACE).await;
                    let closed = this.update(cx, |this, cx| {
                        if cx.has_active_drag() {
                            return false;
                        }
                        this.open = false;
                        cx.notify();
                        true
                    });
                    if closed.unwrap_or(true) {
                        return;
                    }
                }
            })),
            _ => None,
        };
    }

    fn jump(&mut self, position: QueuePosition, uid: Option<&str>, cx: &mut Context<Self>) {
        self.playback.update(cx, |playback, cx| {
            let listing = playback.shown_queue(cx);
            match (listing.remote_pick(position, cx), uid) {
                (Some(pick), _) => playback.jump_remote_queue(&pick, cx),
                (None, Some(uid)) if listing.editable() => playback.play_queue(uid, cx),
                _ => {}
            }
        });
    }

    fn aim(&mut self, event: &DragMoveEvent<DraggedPin>, index: usize, cx: &mut Context<Self>) {
        let Some(held) = event.drag(cx).spot(PEEK) else {
            return;
        };
        let Some(gap) = drop_gap(event.bounds, event.event.position, index) else {
            return;
        };
        let gap = (gap != held.index && gap != held.index + 1).then_some(gap);
        if self.drop_gap != gap {
            self.drop_gap = gap;
            cx.notify();
        }
    }

    fn land(&mut self, dragged: &DraggedPin, cx: &mut Context<Self>) {
        self.over_panel = true;
        self.wait = None;
        if let (Some(held), Some(gap)) = (dragged.spot(PEEK), self.drop_gap.take()) {
            self.queue.update(cx, |queue, cx| {
                if queue.revision() == held.revision {
                    queue.move_upcoming_to_gap(held.index, gap, cx);
                }
            });
        }
        cx.notify();
    }

    fn row(
        &self,
        track: Track,
        index: usize,
        total: usize,
        listing: &QueueView,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let theme = *cx.theme();
        let position = QueuePosition::Upcoming(index);
        let editable = listing.editable();
        let uid = listing.uid(position, cx);
        let playable = editable || listing.remote_pick(position, cx).is_some();
        let next = index == 0;
        let artists = SharedString::from(track.artists.clone());
        let service = ServiceMark::of(&track, cx);
        let description = match next {
            true => SharedString::from(format!("{}, {artists}", t!("queue-peek-next"))),
            false => artists.clone(),
        };
        let key = uid.clone().unwrap_or_else(|| index.to_string());
        let (pressed, removed) = (uid.clone(), uid);

        let card = Card::new(
            SharedString::from(format!("peek-{key}")),
            SharedString::from(track.name.clone()),
        )
        .aria_description(description)
        .cover(track.cover.as_deref().map(str::to_owned))
        .fallback(match ListenMode::of(Some(&track)).live() {
            true => "icons/radio.svg",
            false => "icons/music.svg",
        })
        .tucked()
        .when(!artists.is_empty(), |card| {
            card.meta(ClippedText::new("artists", artists))
        })
        .when(track.explicit, Card::explicit)
        .when_some(service, |card, service| {
            card.mark(service.icon, service.label)
        })
        .when(listing.recommended(position, cx), Card::recommended)
        .when(next, |card| {
            card.tint(theme.primary)
                .trailing(Badge::text(t!("queue-peek-next")))
        })
        .when(playable, |card| {
            card.press(cx.listener(move |this, _, _, cx| {
                this.jump(position, pressed.as_deref(), cx);
            }))
        })
        .when_some(removed.filter(|_| editable), |card, uid| {
            card.collapsed_action(
                Button::new(SharedString::from(format!("peek-remove-{key}")))
                    .ghost()
                    .small()
                    .mr_1()
                    .icon("icons/x.svg")
                    .tooltip("menu-remove-from-queue")
                    .tint(theme.muted_foreground)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.playback.update(cx, |playback, cx| {
                            playback.remove_queued(&uid, cx);
                        });
                    })),
            )
        })
        .when(editable, |card| {
            card.on_drag_move(
                cx.listener(move |this, event: &DragMoveEvent<DraggedPin>, _, cx| {
                    this.aim(event, index, cx);
                }),
            )
        })
        .when_some(carried(&track).filter(|_| editable), |card, pin| {
            card.pin_from(pin, Spot::new(PEEK, index).revision(listing.revision(cx)))
        });

        let marker = match self.drop_gap {
            Some(gap) if gap == index => Some(Edge::Above),
            Some(gap) if gap == total && index + 1 == total => Some(Edge::Below),
            _ => None,
        };
        div()
            .id(SharedString::from(format!("peek-row-{key}")))
            .role(Role::ListItem)
            .aria_position_in_set(index + 1)
            .aria_size_of_set(total)
            .relative()
            .min_w_0()
            .child(card)
            .children(marker.map(|edge| drop_marker(edge, cx)))
    }

    fn panel(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.theme();
        let listing = self.playback.read(cx).shown_queue(cx);
        let total = listing.sections.upcoming.min(LISTED);
        let rows: Vec<Stateful<Div>> = (0..total)
            .filter_map(|index| {
                let track = listing.track(QueuePosition::Upcoming(index), cx)?;
                Some(self.row(track, index, total, &listing, cx))
            })
            .collect();
        let settings = Sonora::global(cx).settings.read(cx);
        let shown = settings.sidebar_right_open() && settings.sidebar_right_tab() == SideTab::Queue;
        let leads = SidebarRight::available(window) && !shown;

        let panel = div()
            .id("next-peek-panel")
            .role(Role::Group)
            .aria_label(t!("queue-up-next"))
            .occlude()
            .w(theme.metrics.cover * WIDTH)
            .flex()
            .flex_col()
            .p(theme.metrics.pad)
            .rounded(theme.radius)
            .border_1()
            .border_color(theme.border)
            .bg(popover_fill(cx))
            .text_color(theme.popover_foreground)
            .shadow_lg()
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                this.over_panel = *hovered;
                this.settle(cx);
            }))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_drag_move(cx.listener(|this, _: &DragMoveEvent<DraggedPin>, _, cx| {
                if this.drop_gap.take().is_some() {
                    cx.notify();
                }
            }))
            .on_drop(cx.listener(|this, dragged: &DraggedPin, _, cx| this.land(dragged, cx)))
            .child(
                Label::new(t!("queue-up-next"))
                    .eyebrow()
                    .px(theme.metrics.pad)
                    .pb(theme.metrics.pad / 2.),
            )
            .child(
                div()
                    .id("next-peek-rows")
                    .role(Role::List)
                    .aria_label(t!("queue-up-next"))
                    .flex()
                    .flex_col()
                    .children(rows),
            )
            .when(leads, |this| {
                this.child(
                    Button::new("next-peek-queue")
                        .ghost()
                        .small()
                        .w_full()
                        .mt(theme.metrics.pad / 2.)
                        .icon("icons/list-music.svg")
                        .label(t!("queue-peek-open"))
                        .tint(theme.muted_foreground)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.dismiss(cx);
                            window.dispatch_action(Box::new(ToggleQueue), cx);
                        })),
                )
            });

        Linger::new(
            "next-peek-linger",
            div()
                .relative()
                .when(blurring(cx), |this| {
                    this.frost_under(theme.radius, "next-peek-frost")
                })
                .child(panel.rising("next-peek-rise")),
        )
        .into_any_element()
    }
}

impl Render for NextPeek {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.open && !self.offers(cx) {
            self.open = false;
            self.wait = None;
        }
        if !cx.has_active_drag() {
            self.drop_gap = None;
        }
        let waiting = transport::waiting(cx);
        let button = transport::next(&self.playback, false, waiting.as_ref(), cx)
            .when(self.open, |button| button.expanded(true));
        let bounds = self.button.clone();
        let at = self.button.get();
        let panel = self.open.then(|| self.panel(window, cx));

        div()
            .on_children_prepainted(move |children, _, _| {
                if let Some(button) = children.first() {
                    bounds.set(*button);
                }
            })
            .id("next-peek")
            .flex()
            .flex_none()
            .capture_any_mouse_down(cx.listener(|this, _, _, _| {
                if !this.open {
                    this.wait = None;
                }
            }))
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                this.over_button = *hovered;
                this.settle(cx);
            }))
            .child(button)
            .children(panel.map(|panel| {
                deferred(
                    anchored()
                        .anchor(Anchor::BottomCenter)
                        .position(point(at.center().x, at.top() - GAP))
                        .snap_to_window_with_margin(MARGIN)
                        .child(panel),
                )
            }))
    }
}
