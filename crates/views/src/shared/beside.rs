use gpui::prelude::*;
use gpui::{AnyElement, App, Entity, SharedString, div};
use i18n::{FluentArgs, Value as _, t};
use state::{Search, SideNote};
use ui::{ActiveTheme as _, Button, Spinner, Vacancy};

pub(crate) fn text(note: &SideNote) -> SharedString {
    let mut args = FluentArgs::new();
    args.set("name", note.service.value());
    i18n::lookup(note.key(), Some(&args))
}

pub(crate) fn note(
    id: &'static str,
    note: &SideNote,
    search: &Entity<Search>,
    cx: &App,
) -> AnyElement {
    let said = Vacancy::new(text(note)).spoken(id);
    if note.trouble.is_none() {
        return div()
            .flex()
            .flex_col()
            .items_center()
            .gap(cx.theme().metrics.pad)
            .p(cx.theme().metrics.pad * 2.)
            .child(Spinner::new(SharedString::from(format!("{id}-waiting"))))
            .child(said)
            .into_any_element();
    }
    let query = search.read(cx).query().to_owned();
    let search = search.clone();
    said.action(
        Button::new(SharedString::from(format!("{id}-retry")))
            .label(t!("trouble-retry"))
            .on_click(move |_, _, cx| search.update(cx, |search, cx| search.ask(&query, cx))),
    )
    .into_any_element()
}
