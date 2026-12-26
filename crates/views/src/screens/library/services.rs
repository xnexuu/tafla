use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Pixels, SharedString, Window, div};
use i18n::{FluentArgs, Value as _, t};
use music::{Shape, Track, TrackId};
use router::{Destination, SettingsPage, navigate};
use state::{Library, LibraryState, Shelf, ShelfPick, SidePart, SideTrouble, Sonora};
use ui::{ActiveTheme as _, Button, Label, Spinner, TabBar, Vacancy, snapped};

use super::{LibraryView, Section, loading};
use crate::shared::blend::LOCAL_MARK;
use crate::shared::marks::ProviderMark;

const TROUBLE: &str = "icons/triangle-alert.svg";

pub(super) fn part_of(section: Section) -> Option<SidePart> {
    match section {
        Section::Songs => Some(SidePart::Likes),
        Section::Playlists => Some(SidePart::Lists),
        Section::Albums | Section::Artists => None,
    }
}

pub(super) fn beside(library: &Library, section: Section, cx: &App) -> bool {
    let Some(part) = part_of(section) else {
        return false;
    };
    let shelves = Sonora::global(cx).side_shelves.read(cx);
    if shelves.shelves().is_empty()
        || part == SidePart::Likes && library.shape(Shelf::Streaming) != Shape::Saved
    {
        return false;
    }
    if let ShelfPick::Side(_) = shelves.pick(part) {
        return true;
    }
    let main = library.state(Shelf::Streaming);
    let held = match section {
        Section::Songs => !main.tracks().is_empty(),
        _ => !main.playlists().is_empty(),
    };
    let failed = matches!(main, LibraryState::Failed(_))
        || library
            .part_problem(Shelf::Streaming, section.part())
            .is_some();
    held || !(failed || library.waiting(Shelf::Streaming, section.part(), cx))
}

pub(super) fn picks(track: &Track, cx: &App) -> bool {
    let pick = Sonora::global(cx)
        .side_shelves
        .read(cx)
        .pick(SidePart::Likes);
    match (pick, &track.id) {
        (ShelfPick::All, _) => true,
        (ShelfPick::Main, Some(TrackId::Provider(_))) => true,
        (ShelfPick::Local, Some(TrackId::Local(_))) => true,
        (ShelfPick::Side(slot), Some(TrackId::Side(side))) => *side.slot == *slot,
        _ => false,
    }
}

fn named(key: &'static str, name: &str) -> SharedString {
    let mut args = FluentArgs::new();
    args.set("name", name.value());
    i18n::lookup(key, Some(&args))
}

fn tab(id: &str, label: SharedString, on: bool) -> Button {
    Button::new(SharedString::from(format!("library-service-{id}")))
        .label(label)
        .small()
        .ghost()
        .selected(on)
}

impl LibraryView {
    pub(super) fn pick(&self, cx: &App) -> ShelfPick {
        match part_of(self.section) {
            Some(part) => Sonora::global(cx).side_shelves.read(cx).pick(part),
            None => ShelfPick::All,
        }
    }

    pub(super) fn bar_height(&self, window: &Window, cx: &App) -> Pixels {
        match self.offers_services(cx) {
            true => {
                let metrics = cx.theme().metrics;
                snapped(metrics.control + metrics.pad * 2., window)
            }
            false => Pixels::ZERO,
        }
    }

    fn offers_services(&self, cx: &App) -> bool {
        let shelves = Sonora::global(cx).side_shelves.read(cx);
        let library = self.library.read(cx);
        match part_of(self.section) {
            Some(SidePart::Likes) => {
                library.shape(Shelf::Streaming) == Shape::Saved && !shelves.shelves().is_empty()
            }
            Some(SidePart::Lists) => !shelves.shelves().is_empty(),
            None => false,
        }
    }

    pub(super) fn services(&self, window: &Window, cx: &Context<Self>) -> Option<AnyElement> {
        let part = part_of(self.section).filter(|_| self.offers_services(cx))?;
        let sonora = Sonora::global(cx);
        let shelves = sonora.side_shelves.read(cx);
        let session = sonora.session.read(cx);
        let local = self.library.read(cx).state(Shelf::Local);
        let files = match part {
            SidePart::Likes => !local.tracks().is_empty(),
            SidePart::Lists => !local.playlists().is_empty(),
        };
        let pick = shelves.pick(part);
        let choose = |pick: ShelfPick| {
            move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
                let shelves = Sonora::global(cx).side_shelves.clone();
                shelves.update(cx, |shelves, cx| shelves.choose(part, pick, cx));
            }
        };

        let all = tab("all", t!("search-services-all"), pick == ShelfPick::All)
            .on_click(choose(ShelfPick::All));
        let main = session.provider_name().zip(session.provider_slug());
        let main = main.map(|(name, slug)| {
            tab("main", name.into(), pick == ShelfPick::Main)
                .icon(ProviderMark::of(slug).logo())
                .on_click(choose(ShelfPick::Main))
        });
        let ahead = 1 + usize::from(main.is_some());
        let sides = shelves.shelves().iter().map(|shelf| {
            let (slot, name) = (shelf.seat.slot, shelf.seat.name);
            let tab = tab(slot, name.into(), pick == ShelfPick::Side(slot));
            let tab = match (shelf.trouble(part), shelf.is_reading(part)) {
                (Some(trouble), _) => tab.icon(TROUBLE).explained(named(trouble.key(), name)),
                (None, true) => {
                    let id = SharedString::from(format!("library-service-{slot}-busy"));
                    let reading = match part {
                        SidePart::Likes => "side-likes-reading",
                        SidePart::Lists => "side-lists-reading",
                    };
                    tab.leading(Spinner::new(id))
                        .explained(named(reading, name))
                }
                (None, false) => tab.icon(ProviderMark::of(slot).logo()),
            };
            tab.on_click(choose(ShelfPick::Side(slot)))
        });
        let local = files.then(|| {
            tab("local", t!("common-local-files"), pick == ShelfPick::Local)
                .icon(LOCAL_MARK)
                .on_click(choose(ShelfPick::Local))
        });
        let shown = match pick {
            ShelfPick::All => 0,
            ShelfPick::Main => 1,
            ShelfPick::Side(slot) => {
                let mut slots = shelves.shelves().iter().map(|shelf| shelf.seat.slot);
                ahead + slots.position(|named| named == slot).unwrap_or(0)
            }
            ShelfPick::Local => ahead + shelves.shelves().len(),
        };
        let tabs = [all].into_iter().chain(main).chain(sides).chain(local);
        Some(
            div()
                .flex()
                .flex_none()
                .min_w_0()
                .items_start()
                .h(self.bar_height(window, cx))
                .px(cx.theme().metrics.inset)
                .child(
                    TabBar::new("library-services")
                        .name(t!("library-services"))
                        .items(tabs)
                        .reveal(Some(shown))
                        .max_w_full(),
                )
                .into_any_element(),
        )
    }

    pub(super) fn service_trouble(&self, cx: &App) -> Option<AnyElement> {
        let part = part_of(self.section)?;
        let ShelfPick::Side(slot) = self.pick(cx) else {
            return None;
        };
        let shelves = Sonora::global(cx).side_shelves.read(cx);
        let shelf = shelves.shelf(slot)?;
        let trouble = shelf.trouble(part)?;
        let theme = cx.theme();
        let button = match trouble {
            SideTrouble::Lapsed => Button::new("library-service-sign-in")
                .label(t!("toast-sign-in"))
                .on_click(|_, _, cx| navigate(Destination::Settings(SettingsPage::Accounts), cx)),
            _ => Button::new("library-service-retry")
                .label(t!("trouble-retry"))
                .icon("icons/refresh-cw.svg")
                .on_click(move |_, _, cx| {
                    let shelves = Sonora::global(cx).side_shelves.clone();
                    shelves.update(cx, |shelves, cx| shelves.retry(part, slot, cx));
                }),
        };
        Some(
            div()
                .px(theme.metrics.inset)
                .pb(theme.metrics.pad)
                .flex()
                .items_center()
                .gap(theme.metrics.pad)
                .text_color(theme.muted_foreground)
                .child(
                    Label::new(named(trouble.key(), shelf.seat.name))
                        .spoken("library-service-trouble")
                        .min_w_0(),
                )
                .child(button.outline().small().flex_none())
                .into_any_element(),
        )
    }

    pub(super) fn service_note(&self, cx: &App) -> Option<Vacancy> {
        let part = part_of(self.section)?;
        let ShelfPick::Side(slot) = self.pick(cx) else {
            return None;
        };
        let shelves = Sonora::global(cx).side_shelves.read(cx);
        let shelf = shelves.shelf(slot)?;
        if shelf.trouble(part).is_some() {
            return None;
        }
        let key = match (part, shelf.is_reading(part)) {
            (SidePart::Likes, true) => "side-likes-reading",
            (SidePart::Lists, true) => "side-lists-reading",
            (SidePart::Likes, false) => "library-service-no-songs",
            (SidePart::Lists, false) => "library-service-no-playlists",
        };
        let icon = self.section.glyph(self.shape(cx));
        let note = Vacancy::new(named(key, shelf.seat.name));
        Some(note.spoken("library-service-note").icon(icon))
    }

    pub(super) fn more_likes(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let shelves = Sonora::global(cx).side_shelves.read(cx);
        let shown = matches!(self.pick(cx), ShelfPick::All | ShelfPick::Side(_));
        if self.section != Section::Songs || !shown || !shelves.more_likes() {
            return None;
        }
        let more = Button::new("library-more-likes")
            .label(t!("side-page-more"))
            .trailing("icons/chevron-down.svg")
            .small()
            .ghost()
            .on_click(|_, _, cx| {
                let shelves = Sonora::global(cx).side_shelves.clone();
                shelves.update(cx, |shelves, cx| shelves.read_more_likes(cx));
            });
        let inset = cx.theme().metrics.inset;
        Some(div().px(inset).pt_2().child(more).into_any_element())
    }

    pub(super) fn is_waiting(&self, cx: &App) -> bool {
        loading(&self.library, self.section, cx)
            && !matches!(self.pick(cx), ShelfPick::Side(_) | ShelfPick::Local)
    }
}
