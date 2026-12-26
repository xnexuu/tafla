use gpui::prelude::*;
use gpui::{AnyElement, App, Context, SharedString, div};
use i18n::t;
use router::{Destination, SettingsPage, navigate};
use state::{Asked, Hit, HitSource, Kind, Shelf, SideAnswer, SideTrouble, Sonora};
use ui::{Button, Spinner, TabBar};

use super::SearchView;
use crate::shared::blend::LOCAL_MARK;
use crate::shared::marks::ProviderMark;

const MOST: usize = 20;
const TROUBLE: &str = "icons/triangle-alert.svg";

enum Lead {
    Mark(&'static str),
    Busy,
    Trouble,
}

impl SearchView {
    pub(super) fn chosen(&self, cx: &App) -> Option<&HitSource> {
        let asked = self.search.read(cx).asked();
        self.source.as_ref().filter(|source| match source {
            HitSource::Side(slot) => asked.iter().any(|side| *side.seat.slot == **slot),
            HitSource::Main | HitSource::Local => !asked.is_empty(),
        })
    }

    pub(super) fn best_hit<'a>(&self, cx: &'a App) -> Option<&'a Hit> {
        let search = self.search.read(cx);
        match self.chosen(cx) {
            Some(source) => search.hits().iter().find(|hit| hit.source() == *source),
            None => search.best(),
        }
    }

    pub(super) fn only_songs(&self, cx: &App) -> bool {
        matches!(self.chosen(cx), Some(HitSource::Side(_)))
    }

    pub(super) fn vacancy(&self, only: &[Kind], cx: &App) -> SharedString {
        let search = self.search.read(cx);
        let waiting = match self.chosen(cx) {
            Some(HitSource::Side(slot)) => {
                let mut asked = search.asked().iter();
                return asked
                    .find(|side| *side.seat.slot == **slot)
                    .map_or_else(|| t!("search-no-matches"), state_of);
            }
            Some(HitSource::Main) => search.is_loading(),
            Some(HitSource::Local) => false,
            None => search.side_pending() && only.contains(&Kind::Song),
        };
        match waiting {
            true => t!("search-service-waiting"),
            false => t!("search-no-matches"),
        }
    }

    pub(super) fn services(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let search = self.search.read(cx);
        let asked = search.asked();
        if asked.is_empty() {
            return None;
        }
        let sonora = Sonora::global(cx);
        let session = sonora.session.read(cx);
        let main = session.provider_name().zip(session.provider_slug());
        let has_files = !sonora
            .library
            .read(cx)
            .state(Shelf::Local)
            .tracks()
            .is_empty();
        let chosen = self.chosen(cx);

        let ahead = 1 + usize::from(main.is_some());
        let shown = match chosen {
            None => 0,
            Some(HitSource::Main) => 1,
            Some(HitSource::Side(slot)) => {
                let mut slots = asked.iter().map(|side| side.seat.slot);
                ahead + slots.position(|named| *named == **slot).unwrap_or(0)
            }
            Some(HitSource::Local) => ahead + asked.len(),
        };

        let all = tab("all".into(), t!("search-services-all"), chosen.is_none())
            .on_click(cx.listener(|this, _, _, cx| this.choose_source(None, cx)));
        let main = main.map(|(name, slug)| {
            let lost = search.error().is_some();
            let lead = match (search.is_loading(), lost) {
                (true, _) => Lead::Busy,
                (false, true) => Lead::Trouble,
                (false, false) => Lead::Mark(ProviderMark::of(slug).logo()),
            };
            let tab = tab("main".into(), name.into(), chosen == Some(&HitSource::Main));
            led(tab, "main", lead)
                .when(lost, |tab| {
                    tab.explained(t!("search-service-lost", name = name))
                })
                .on_click(cx.listener(move |this, _, _, cx| match lost {
                    true => {
                        let query = this.search.read(cx).query().to_owned();
                        this.search.update(cx, |search, cx| search.ask(&query, cx));
                    }
                    false => this.choose_source(Some(HitSource::Main), cx),
                }))
        });
        let sides = asked.iter().map(|side| {
            let slot = side.seat.slot;
            let trouble = matches!(side.answer, SideAnswer::Trouble(_));
            let lead = match side.answer {
                SideAnswer::Waking | SideAnswer::Asking => Lead::Busy,
                SideAnswer::Found(_) => Lead::Mark(ProviderMark::of(slot).logo()),
                SideAnswer::Trouble(_) => Lead::Trouble,
            };
            let counted =
                |count: usize| t!("search-service-count", name = side.seat.name, count = count);
            let label = match side.answer {
                SideAnswer::Found(count) => counted(count),
                _ => side.seat.name.into(),
            };
            let on = matches!(chosen, Some(HitSource::Side(named)) if **named == *slot);
            let tab = tab(slot.into(), label, on).reserve([side.seat.name.into(), counted(MOST)]);
            led(tab, slot, lead)
                .explained(state_of(side))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let session = Sonora::global(cx).session.read(cx);
                    match trouble {
                        true if session.side_refused(slot) => {
                            navigate(Destination::Settings(SettingsPage::Accounts), cx)
                        }
                        true => this
                            .search
                            .update(cx, |search, cx| search.ask_side_again(slot, cx)),
                        false => this.choose_source(Some(HitSource::Side(slot.into())), cx),
                    }
                }))
        });
        let local = has_files.then(|| {
            let label = t!("common-local-files");
            tab("local".into(), label, chosen == Some(&HitSource::Local))
                .icon(LOCAL_MARK)
                .on_click(
                    cx.listener(|this, _, _, cx| this.choose_source(Some(HitSource::Local), cx)),
                )
        });
        let tabs = [all].into_iter().chain(main).chain(sides).chain(local);

        Some(
            div()
                .flex()
                .flex_none()
                .min_w_0()
                .child(
                    TabBar::new("search-services")
                        .name(t!("search-services"))
                        .items(tabs)
                        .reveal(Some(shown))
                        .max_w_full(),
                )
                .into_any_element(),
        )
    }

    fn choose_source(&mut self, source: Option<HitSource>, cx: &mut Context<Self>) {
        if self.source == source {
            return;
        }
        self.source = source;
        self.rest();
        for bar in [&self.songs, &self.artists, &self.albums, &self.mixed] {
            let scroll = bar.read(cx).scroll();
            scroll.set_offset(Default::default());
        }
        cx.notify();
    }
}

fn tab(id: SharedString, label: SharedString, on: bool) -> Button {
    Button::new(SharedString::from(format!("search-service-{id}")))
        .label(label)
        .small()
        .ghost()
        .selected(on)
}

fn led(tab: Button, id: &str, lead: Lead) -> Button {
    match lead {
        Lead::Mark(icon) => tab.icon(icon),
        Lead::Busy => tab.leading(Spinner::new(SharedString::from(format!(
            "search-service-{id}-busy"
        )))),
        Lead::Trouble => tab.icon(TROUBLE),
    }
}

fn state_of(side: &Asked) -> SharedString {
    let name = side.seat.name;
    match side.answer {
        SideAnswer::Waking => t!("side-waking", name = name),
        SideAnswer::Asking => t!("search-service-asking", name = name),
        SideAnswer::Found(count) => t!("search-service-found", name = name, count = count),
        SideAnswer::Trouble(trouble) => match trouble {
            SideTrouble::Checked => t!("search-service-checked", name = name),
            SideTrouble::SigningIn => t!("side-signing-in", name = name),
            SideTrouble::Resting => t!("side-resting", name = name),
            SideTrouble::Lapsed => t!("side-lapsed", name = name),
            SideTrouble::Unreachable | SideTrouble::Unplayable => {
                t!("search-service-lost", name = name)
            }
        },
    }
}
