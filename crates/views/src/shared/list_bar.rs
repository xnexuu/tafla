use std::rc::Rc;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{AnyElement, App, Div, Entity, Pixels, SharedString, Window, div, px};
use i18n::t;
use music::Contributor;
use ui::{ActiveTheme as _, Button, Menu, Picker, Popovers, SortAxis, Text, Theme};

use crate::chrome::{ListSearch, Toolbar, WIDEST, jam, tools};
use crate::shared::hero::{ACTION_GAP, HeroPlayButton};
use crate::shared::page::COLUMN;

pub(crate) const OVERFLOW: &str = "detail-overflow";
const FIELD_LEAST: Pixels = px(180.);
const PERSON_WIDEST: Pixels = px(220.);
const PERSON_FACE: f32 = 1.3;
const PERSON_GAP: Pixels = px(6.);
const TITLE_LEAST: Pixels = px(200.);

type Rank = Rc<dyn Fn(&'static str, &mut App)>;
type Clear = Box<dyn Fn(&mut App)>;

pub(crate) struct ListBar {
    play: HeroPlayButton,
    shuffle: HeroPlayButton,
    save: Option<Button>,
    download: Option<Button>,
    people: Option<Button>,
    menu: Option<Menu>,
    popovers: Popovers,
    search: Entity<Toolbar>,
    filters: Option<Picker>,
    sorts: Option<(Vec<SortAxis>, Rank)>,
    person: Option<(Arc<Contributor>, Clear)>,
    room: Pixels,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Stand {
    extras: usize,
    named: bool,
    field: bool,
}

impl Stand {
    fn of(spare: Pixels, step: Pixels, extras: usize, naming: Pixels) -> Self {
        let fitting = (spare.max(Pixels::ZERO) / step).floor() as usize;
        let shown = fitting.min(extras);
        let spare = spare - step * shown as f32;
        let named = shown == extras && spare >= naming;
        let field = named && spare - naming >= FIELD_LEAST - step;
        Self {
            extras: shown,
            named,
            field,
        }
    }
}

impl ListBar {
    pub(crate) fn new(
        play: HeroPlayButton,
        shuffle: HeroPlayButton,
        search: &Entity<Toolbar>,
        popovers: &Popovers,
        room: Pixels,
    ) -> Self {
        Self {
            play,
            shuffle: shuffle.quiet(),
            save: None,
            download: None,
            people: None,
            menu: None,
            popovers: popovers.clone(),
            search: search.clone(),
            filters: None,
            sorts: None,
            person: None,
            room,
        }
    }

    pub(crate) fn save(mut self, save: Option<Button>) -> Self {
        self.save = save.map(Button::ghost);
        self
    }

    pub(crate) fn download(mut self, download: Option<Button>) -> Self {
        self.download = download.map(Button::ghost);
        self
    }

    pub(crate) fn people(mut self, people: Option<Button>) -> Self {
        self.people = people.map(Button::ghost);
        self
    }

    pub(crate) fn menu(mut self, menu: Option<Menu>) -> Self {
        self.menu = menu;
        self
    }

    pub(crate) fn filters(mut self, filters: Option<Picker>) -> Self {
        self.filters = filters.map(Picker::large);
        self
    }

    pub(crate) fn sorts(
        mut self,
        axes: Vec<SortAxis>,
        rank: impl Fn(&'static str, &mut App) + 'static,
    ) -> Self {
        self.sorts = (!axes.is_empty()).then(|| (axes, Rc::new(rank) as Rank));
        self
    }

    pub(crate) fn person(
        mut self,
        person: Option<Arc<Contributor>>,
        clear: impl Fn(&mut App) + 'static,
    ) -> Self {
        self.person = person.map(|person| (person, Box::new(clear) as Clear));
        self
    }

    pub(super) fn height(theme: &Theme) -> Pixels {
        theme.metrics.title_control
    }

    pub(super) fn row(mut self, window: &mut Window, cx: &mut App) -> Div {
        let theme = *cx.theme();
        let side = Self::height(&theme);
        let gap = ACTION_GAP.to_pixels(window.rem_size());
        let step = icon_width(window) + gap;
        let person = self.person.as_ref().map_or(Pixels::ZERO, |(person, _)| {
            person_width(person, window, cx) + gap
        });
        let naming = match &self.sorts {
            Some((axes, _)) => Button::width([tools::sorted_by(axes)], window) + gap - step,
            None => Pixels::ZERO,
        };
        let standing = [
            true,
            self.people.is_some(),
            self.menu.is_some(),
            self.filters.is_some(),
            self.sorts.is_some(),
        ];
        let standing = standing.into_iter().filter(|stands| *stands).count();
        let extras = 1 + usize::from(self.save.is_some()) + usize::from(self.download.is_some());
        let spare = self.room - side - person - step * standing as f32;
        let stand = Stand::of(spare, step, extras, naming);

        let search = ListSearch::new(&self.search);
        let row = div().flex().items_center().size_full().gap(gap);
        if !stand.field && self.search.read(cx).engaged(window, cx) {
            return row
                .child(self.play.round(side))
                .child(div().flex_1())
                .child(search.folded((self.room - side - step - gap).max(FIELD_LEAST)));
        }

        let person = self
            .person
            .take()
            .map(|person| person_button(person, true, cx));
        let sort = self.sort(stand.named, false, cx);
        let filters = self.filters.take();
        let actions = self.actions(stand.extras, side, cx);
        row.children(actions)
            .child(div().flex_1())
            .children(person)
            .child(match stand.field {
                true => div()
                    .flex()
                    .w(WIDEST)
                    .min_w_0()
                    .child(search)
                    .into_any_element(),
                false => search.folded(WIDEST).into_any_element(),
            })
            .children(filters)
            .children(sort)
    }

    pub(super) fn edge(mut self, window: &mut Window, cx: &mut App) -> Vec<AnyElement> {
        let theme = *cx.theme();
        let side = theme.metrics.control;
        let step = icon_width(window) + ACTION_GAP.to_pixels(window.rem_size());
        let person = self
            .person
            .take()
            .map(|person| person_button(person, false, cx));
        let taken = side + step * (1 + usize::from(person.is_some())) as f32;
        let spare = self.room - TITLE_LEAST - taken;
        let search = ListSearch::new(&self.search);

        let mut row = vec![self.play.round(side).into_any_element()];
        if self.search.read(cx).engaged(window, cx) {
            row.push(
                search
                    .folded(spare.clamp(FIELD_LEAST, WIDEST))
                    .into_any_element(),
            );
            return row;
        }

        let mut left = (spare.max(Pixels::ZERO) / step).floor() as usize;
        let mut fits = || {
            let fits = left > 0;
            left = left.saturating_sub(1);
            fits
        };
        let menu = self.menu.take().filter(|_| fits());
        let sorts = self.sorts.take().filter(|_| fits());
        let filters = self.filters.take().filter(|_| fits());
        let shuffle = fits().then_some(self.shuffle);
        let people = self.people.take().filter(|_| fits());
        let download = self.download.take().filter(|_| fits());
        let save = self.save.take().filter(|_| fits());

        row.extend(shuffle.map(IntoElement::into_any_element));
        row.extend(save.map(IntoElement::into_any_element));
        row.extend(download.map(IntoElement::into_any_element));
        row.extend(people.map(IntoElement::into_any_element));
        row.extend(menu.map(|menu| more(menu, &self.popovers).into_any_element()));
        row.extend(sorts.map(|(axes, rank)| {
            sort_control(axes, rank, false, &self.popovers, cx).into_any_element()
        }));
        row.extend(filters.map(IntoElement::into_any_element));
        row.push(search.folded(WIDEST).into_any_element());
        row.extend(person.map(IntoElement::into_any_element));
        row
    }

    pub(super) fn stacked(mut self, window: &mut Window, cx: &mut App) -> Div {
        let theme = *cx.theme();
        let side = Self::height(&theme);
        let gap = ACTION_GAP.to_pixels(window.rem_size());
        let step = icon_width(window) + gap;
        let standing = usize::from(self.people.is_some()) + usize::from(self.menu.is_some());
        let extras = (((COLUMN - side) / step).floor() as usize).saturating_sub(standing);
        let person = self
            .person
            .take()
            .map(|person| person_button(person, true, cx));
        let sort = self.sort(true, true, cx);
        let filters = self.filters.take();
        let search = ListSearch::new(&self.search);
        let line = || div().flex().items_center().gap(gap);

        div()
            .flex()
            .flex_col()
            .gap(gap)
            .pt(gap)
            .child(line().children(self.actions(extras, side, cx)))
            .child(line().child(search).children(filters))
            .child(line().children(sort).children(person))
    }

    fn actions(self, extras: usize, side: Pixels, cx: &App) -> Vec<AnyElement> {
        let mut left = extras;
        let mut fits = || {
            let fits = left > 0;
            left = left.saturating_sub(1);
            fits
        };
        let (shuffle, folded) = match fits() {
            true => (Some(self.shuffle), None),
            false => (None, Some(self.shuffle.shuffle_item(cx))),
        };
        let save = self.save.filter(|_| fits());
        let download = self.download.filter(|_| fits());
        let menu = self
            .menu
            .map(|menu| more(menu.lead(folded), &self.popovers).left());

        [
            Some(self.play.round(side).into_any_element()),
            shuffle.map(IntoElement::into_any_element),
            save.map(IntoElement::into_any_element),
            download.map(IntoElement::into_any_element),
            self.people.map(IntoElement::into_any_element),
            menu.map(IntoElement::into_any_element),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    fn sort(&mut self, named: bool, left: bool, cx: &App) -> Option<Picker> {
        let (axes, rank) = self.sorts.take()?;
        let picker = sort_control(axes, rank, named, &self.popovers, cx);
        Some(match left {
            true => picker.left(),
            false => picker,
        })
    }
}

fn icon_width(window: &Window) -> Pixels {
    Button::width(std::iter::empty::<SharedString>(), window)
}

fn sort_control(
    axes: Vec<SortAxis>,
    rank: Rank,
    named: bool,
    popovers: &Popovers,
    cx: &App,
) -> Picker {
    tools::sort_picker(popovers, axes, named, move |key, cx| rank(key, cx), cx).large()
}

fn more(menu: Menu, popovers: &Popovers) -> Picker {
    Picker::icon(OVERFLOW, popovers, "icons/ellipsis.svg")
        .tooltip("common-more")
        .large()
        .menu(menu)
}

fn person_button((person, clear): (Arc<Contributor>, Clear), named: bool, cx: &App) -> Button {
    let face = cx.theme().text(Text::Body) * PERSON_FACE;
    let name = person.name.as_str();
    let button = Button::new("list-person")
        .secondary()
        .leading(jam::adder_face(&person, face))
        .name(t!("list-person-clear", name = name))
        .tooltip("list-person-everyone")
        .on_click(move |_, _, cx| clear(cx));
    match named {
        true => button
            .label(t!("queue-added-by", name = name))
            .trailing("icons/x.svg")
            .max_w(PERSON_WIDEST),
        false => button.trailing("icons/x.svg"),
    }
}

fn person_width(person: &Contributor, window: &Window, cx: &App) -> Pixels {
    let label = t!("queue-added-by", name = person.name.as_str());
    let face = cx.theme().text(Text::Body) * PERSON_FACE;
    (Button::width([label], window) + face + PERSON_GAP).min(PERSON_WIDEST)
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: Pixels = px(50.);
    const NAMING: Pixels = px(60.);

    #[test]
    fn a_bar_short_of_room_folds_the_field_then_the_name_then_the_buttons() {
        let stand = |spare: f32| Stand::of(px(spare), STEP, 3, NAMING);
        let of = |extras, named, field| Stand {
            extras,
            named,
            field,
        };

        assert_eq!(stand(400.), of(3, true, true));
        assert_eq!(stand(339.), of(3, true, false));
        assert_eq!(stand(209.), of(3, false, false));
        assert_eq!(stand(149.), of(2, false, false));
        assert_eq!(stand(-20.), of(0, false, false));
    }

    #[test]
    fn nothing_that_folded_comes_back_as_the_bar_narrows() {
        let mut last = Stand::of(px(600.), STEP, 3, NAMING);
        for spare in (0..600).rev() {
            let stand = Stand::of(px(spare as f32), STEP, 3, NAMING);
            assert!(stand.extras <= last.extras, "{spare}");
            assert!(!stand.named || last.named, "{spare}");
            assert!(!stand.field || last.field, "{spare}");
            last = stand;
        }
    }
}
