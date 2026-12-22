use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Entity, FocusHandle, Focusable as _, MouseButton, Pixels, Render,
    SharedString, Window, div, px, rems,
};
use input::FILTER_CONTEXT;
use ui::{Activate, Dismiss, Input, Listing, PageDown, PageUp, SelectNext, SelectPrevious};
use ui::{Button, Slots};

pub(crate) const WIDEST: Pixels = px(280.);
/// The room between two tools, in rems.
const GAP: f32 = 0.25;
/// The key of the search field's slot, which opens and closes like a tool.
const FIELD: &str = "search-field";

type Apply = Box<dyn Fn(&str, &mut App)>;
type Tools = Box<dyn Fn(&App) -> Vec<Tool>>;

pub(crate) trait Searchable: 'static {
    fn search(&mut self, query: &str, cx: &mut Context<Self>)
    where
        Self: Sized;

    fn hint() -> SharedString
    where
        Self: Sized,
    {
        "common-search".into()
    }
}

pub(crate) trait Tooled: 'static {
    fn toolbar(&self) -> Entity<Toolbar>;

    fn tools(&self, cx: &App) -> Vec<Tool>;
}

/// One control of a page's toolbar, under a key that stays the same across frames. A page
/// hands over every tool it may show, hidden ones included, so one that goes away can still
/// be drawn while it fades and folds up.
pub(crate) struct Tool {
    key: &'static str,
    element: AnyElement,
    shown: bool,
}

impl Tool {
    pub(crate) fn new(key: &'static str, element: impl IntoElement) -> Self {
        Self {
            key,
            element: element.into_any_element(),
            shown: true,
        }
    }

    /// Whether the tool belongs in the toolbar now. A hidden one folds away and stops drawing.
    pub(crate) fn shown(mut self, shown: bool) -> Self {
        self.shown = shown;
        self
    }
}

pub(crate) struct Toolbar {
    input: Entity<Input>,
    apply: Option<Apply>,
    tools: Option<Tools>,
    /// Whether the page draws the field itself, so the title bar shows nothing of this toolbar.
    docked: bool,
    open: bool,
    /// Where focus was before the field took it, handed back when the field closes.
    restore: Option<FocusHandle>,
    /// The places of the tools and the search field, which grow and fold as they come and go.
    slots: Slots,
}

impl Toolbar {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| {
            Input::new("common-search", cx)
                .icon("icons/search.svg")
                .compact()
        });
        Self::over(input, cx)
    }

    /// A toolbar around `input`, with nothing to search and no tools yet.
    fn over(input: Entity<Input>, cx: &mut Context<Self>) -> Self {
        cx.observe(&input, |this, input, cx| {
            let query = input.read(cx).text().to_owned();
            if let Some(apply) = &this.apply {
                apply(&query, cx);
            }
            cx.notify();
        })
        .detach();

        Self {
            input,
            apply: None,
            tools: None,
            docked: false,
            open: false,
            restore: None,
            slots: Slots::new(rems(GAP)),
        }
    }

    pub fn searchable<V: Searchable + Tooled>(
        view: &Entity<V>,
        cx: &mut Context<V>,
    ) -> Entity<Self> {
        let view = view.clone();
        cx.new(|cx| {
            let mut toolbar = Self::new(cx);
            toolbar.bind(&view, cx);
            toolbar.wire(&view, cx);
            toolbar
        })
    }

    /// A toolbar whose field the page draws itself through [`ListSearch`], hinting at `hint` and
    /// handing what is typed to `search`. The title bar leaves it out, and the filter shortcut
    /// still reaches it.
    pub fn docked<V: 'static>(
        view: &Entity<V>,
        hint: &'static str,
        search: impl Fn(&mut V, &str, &mut Context<V>) + 'static,
        cx: &mut Context<V>,
    ) -> Entity<Self> {
        let target = view.downgrade();
        let toolbar = cx.new(|cx| {
            let input = cx.new(|cx| {
                Input::new(hint, cx)
                    .icon("icons/search.svg")
                    .blurred()
                    .clearable()
            });
            let mut toolbar = Self::over(input, cx);
            toolbar.docked = true;
            toolbar.apply = Some(Box::new(move |query, cx| {
                target.update(cx, |view, cx| search(view, query, cx)).ok();
            }));
            toolbar
        });
        // the page draws the field, so it follows the field opening and closing
        cx.observe(&toolbar, |_, _, cx| cx.notify()).detach();
        toolbar
    }

    /// Whether the page draws this toolbar itself.
    pub fn is_docked(&self) -> bool {
        self.docked
    }

    /// Whether the toolbar has a field to focus.
    pub fn searches(&self) -> bool {
        self.apply.is_some()
    }

    /// Empties the field, for a page that moved on to another list.
    pub fn empty(&mut self, cx: &mut Context<Self>) {
        self.open = false;
        self.input.update(cx, |input, cx| input.set_text("", cx));
        cx.notify();
    }

    /// Whether the field is in use: opened, focused or holding a query. A page short of room
    /// folds one that is not into its button.
    pub fn engaged(&self, window: &Window, cx: &App) -> bool {
        let input = self.input.read(cx);
        self.open || !input.text().is_empty() || input.focus_handle(cx).is_focused(window)
    }

    pub fn tooled<V: Tooled>(view: &Entity<V>, cx: &mut Context<V>) -> Entity<Self> {
        let view = view.clone();
        cx.new(|cx| {
            let mut toolbar = Self::new(cx);
            toolbar.wire(&view, cx);
            toolbar
        })
    }

    pub fn bind<V: Searchable>(&mut self, view: &Entity<V>, cx: &mut Context<Self>) {
        let target = view.downgrade();
        self.apply = Some(Box::new(move |query, cx| {
            let query = query.to_owned();
            target.update(cx, |view, cx| view.search(&query, cx)).ok();
        }));
        self.input
            .update(cx, |input, cx| input.set_hint(V::hint(), cx));
        cx.notify();
    }

    pub fn wire<V: Tooled>(&mut self, view: &Entity<V>, cx: &mut Context<Self>) {
        let source = view.downgrade();
        self.tools = Some(Box::new(move |cx| {
            source
                .upgrade()
                .map(|view| view.read(cx).tools(cx))
                .unwrap_or_default()
        }));

        cx.observe(view, |_, _, cx| {
            if !ui::scrolling(cx) {
                cx.notify();
            }
        })
        .detach();
        cx.notify();
    }

    /// Shows the tools straight where they belong on the next frame, for a page that comes
    /// back into view, so tools it gained or lost while away do not slide.
    pub fn rest(&mut self, cx: &mut Context<Self>) {
        self.slots.rest();
        cx.notify();
    }

    pub fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.apply.is_none() {
            return;
        }

        self.open = true;
        let own = self.input.read(cx).focus_handle(cx);
        if !own.is_focused(window) {
            self.restore = window.focused(cx);
        }
        window.focus(&own, cx);
        cx.notify();
    }

    fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.open || (self.docked && self.engaged(window, cx)) {
            true => self.close(window, cx),
            false => self.focus(window, cx),
        }
    }

    /// Empties and hides the field, and hands focus back to where it was before the field took
    /// it. Focus left on a field that is no longer drawn reaches no handler, shortcuts included.
    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open = false;
        self.input.update(cx, |input, cx| input.set_text("", cx));
        let restore = self.restore.take();
        if self.input.read(cx).focus_handle(cx).is_focused(window) {
            match restore {
                Some(focus) => window.focus(&focus, cx),
                None => ui::FocusFallback::release(window, cx),
            }
        }
        cx.notify();
    }
}

impl Render for Toolbar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tools = match self.tools.as_ref() {
            Some(tools) => tools(cx),
            None => Vec::new(),
        };
        let tools = tools
            .into_iter()
            .filter_map(|tool| {
                self.slots
                    .slot(tool.key, tool.shown, tool.element, window, cx)
            })
            .collect::<Vec<_>>();
        let field = self.apply.is_some().then(|| {
            let field = div()
                .flex()
                .relative()
                .flex_1()
                .min_w_0()
                .child(self.input.clone())
                // A closing field takes no click, which would hand it focus as it goes.
                .when(!self.open, |this| {
                    this.child(div().absolute().inset_0().occlude())
                });
            self.slots
                .sized(FIELD, self.open, WIDEST, field, window, cx)
        });
        self.slots.settle();

        div()
            .id("toolbar")
            .role(Role::Toolbar)
            .when(self.apply.is_some(), |this| {
                this.aria_label(i18n::lookup("common-search", None))
            })
            .flex()
            .min_w_0()
            .items_center()
            .justify_end()
            .gap(rems(GAP))
            .on_action(cx.listener(|this, _: &Dismiss, window, cx| this.close(window, cx)))
            .when(self.open, walking)
            .children(tools)
            .when(self.apply.is_some(), |this| {
                this.children(field.flatten()).child(
                    Button::new("search-toggle")
                        .icon(match self.open {
                            true => "icons/x.svg",
                            false => "icons/search.svg",
                        })
                        .tooltip(match self.open {
                            true => "common-dismiss",
                            false => "common-search",
                        })
                        .small()
                        .ghost()
                        .aria_expanded(self.open)
                        .on_click(cx.listener(|this, _, window, cx| this.toggle(window, cx))),
                )
            })
    }
}

/// The search field of a docked toolbar, drawn by the page wherever it has room for it. A page
/// short of room folds it into a button that opens it.
#[derive(IntoElement)]
pub(crate) struct ListSearch {
    toolbar: Entity<Toolbar>,
    folds: Option<Pixels>,
}

impl ListSearch {
    pub(crate) fn new(toolbar: &Entity<Toolbar>) -> Self {
        Self {
            toolbar: toolbar.clone(),
            folds: None,
        }
    }

    /// Folds the field into a button until it is used, when it opens up to `width` wide.
    pub(crate) fn folded(mut self, width: Pixels) -> Self {
        self.folds = Some(width);
        self
    }
}

impl RenderOnce for ListSearch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let input = self.toolbar.read(cx).input.clone();
        let closing = self.toolbar.clone();
        let shown = input.clone();
        let field = |open: bool| {
            div()
                .flex()
                .relative()
                .flex_1()
                .min_w_0()
                .child(shown)
                // A closing field takes no click, which would hand it focus as it goes.
                .when(!open, |this| {
                    this.child(div().absolute().inset_0().occlude())
                })
        };
        let base = div()
            .id("list-search")
            .role(Role::Search)
            .aria_label(i18n::lookup("list-search", None))
            .flex()
            .items_center()
            .min_w_0()
            .gap(rems(GAP))
            // The hero around the field drags as a whole, which a press in the field must not do.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_action(move |_: &Dismiss, window, cx| {
                closing.update(cx, |toolbar, cx| toolbar.close(window, cx));
            });

        // A field clicked where it stands open counts as opened for as long as it has the focus,
        // so it stays open when it folds. Its button takes the focus before it takes the click.
        let focused = input.read(cx).focus_handle(cx).is_focused(window);
        let folds = self.folds.is_some();
        self.toolbar.update(cx, |toolbar, _| {
            toolbar.open = focused || (folds && toolbar.open);
        });
        let Some(width) = self.folds else {
            return base.flex_1().map(walking).child(field(true));
        };

        let open = self.toolbar.read(cx).engaged(window, cx);
        let slot = self.toolbar.update(cx, |toolbar, cx| {
            let slot = toolbar
                .slots
                .sized(FIELD, open, width, field(open), window, cx);
            toolbar.slots.settle();
            slot
        });
        let toolbar = self.toolbar;
        base.when(open, walking).children(slot).child(
            Button::new("list-search-toggle")
                .icon(match open {
                    true => "icons/x.svg",
                    false => "icons/search.svg",
                })
                .tooltip(match open {
                    true => "common-dismiss",
                    false => "list-search",
                })
                .ghost()
                .aria_expanded(open)
                .on_click(move |_, window, cx| {
                    toolbar.update(cx, |toolbar, cx| toolbar.toggle(window, cx));
                }),
        )
    }
}

/// Has the field in `element` answer the keys it has no use for by walking the page's list, and
/// keep them from reaching the page, which would take the focus off the query.
fn walking<E: InteractiveElement>(element: E) -> E {
    element
        .key_context(FILTER_CONTEXT)
        .on_action(|_: &SelectNext, window, cx| {
            walk(window, cx, |list, window, cx| list.select_next(window, cx));
        })
        .on_action(|_: &SelectPrevious, window, cx| {
            walk(window, cx, |list, window, cx| {
                list.select_previous(window, cx)
            });
        })
        .on_action(|_: &PageDown, window, cx| {
            walk(window, cx, |list, window, cx| list.page_down(window, cx));
        })
        .on_action(|_: &PageUp, window, cx| {
            walk(window, cx, |list, window, cx| list.page_up(window, cx));
        })
        .on_action(|_: &Activate, window, cx| {
            walk(window, cx, |list, _, cx| list.activate(cx));
        })
}

/// Hands a key the filter field has no use for to the list the page shows, and stops it there,
/// since the page would answer the same key by taking the focus for its rows.
fn walk(window: &mut Window, cx: &mut App, step: impl FnOnce(&dyn Listing, &mut Window, &mut App)) {
    let Some(list) = ui::shown_listing(cx) else {
        return;
    };

    step(list.as_ref(), window, cx);
    cx.stop_propagation();
}
