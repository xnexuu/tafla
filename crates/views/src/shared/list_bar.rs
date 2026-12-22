//! The toolbar of a page that is about one list: Play and what else is done with the whole list
//! at its start, and the search, the filters and the sort at its end. The page's hero carries it
//! and says how it stands, see `PageHero::bar`.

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

/// The narrowest a field stands beside the other controls before it folds into its button.
const FIELD_LEAST: Pixels = px(180.);
/// How wide the button that names whose songs are shown grows, and how large its face is beside
/// the text of a button.
const PERSON_WIDEST: Pixels = px(220.);
const PERSON_FACE: f32 = 1.3;
/// The space a button leaves between its face and its label.
const PERSON_GAP: Pixels = px(6.);
/// What a folded hero keeps for its cover and its title before the buttons at its edge.
const TITLE_LEAST: Pixels = px(200.);

/// Sorts the list by a column's key.
type Rank = Rc<dyn Fn(&'static str, &mut App)>;
type Clear = Box<dyn Fn(&mut App)>;

/// The toolbar of a page's list. It draws once, as the hero that carries it stands.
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
    /// How wide the bar stands at rest.
    room: Pixels,
}

/// What a bar at rest has room for besides the controls that always stand in it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stand {
    /// How many of the buttons its overflow menu also offers stand on their own.
    extras: usize,
    /// Whether the sort says what the list is ordered by.
    named: bool,
    /// Whether the search field stands open rather than folded into its button.
    field: bool,
}

impl Stand {
    /// Shares out `spare` room, what the controls that always stand leave with the search and
    /// the sort as icons. The `extras`, each `step` wide with its gap, come first, then the
    /// `naming` the sort's label adds, then what opens the field.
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
    /// A bar `room` wide at rest, whose field is the one of `search`, a docked toolbar.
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

    /// The button that keeps the list in the library or takes it out.
    pub(crate) fn save(mut self, save: Option<Button>) -> Self {
        self.save = save.map(Button::ghost);
        self
    }

    pub(crate) fn download(mut self, download: Option<Button>) -> Self {
        self.download = download.map(Button::ghost);
        self
    }

    /// The button that opens the window of the people who share the list.
    pub(crate) fn people(mut self, people: Option<Button>) -> Self {
        self.people = people.map(Button::ghost);
        self
    }

    /// The menu behind More. A Shuffle the bar has no room for leads it.
    pub(crate) fn menu(mut self, menu: Option<Menu>) -> Self {
        self.menu = menu;
        self
    }

    pub(crate) fn filters(mut self, filters: Option<Picker>) -> Self {
        self.filters = filters.map(Picker::large);
        self
    }

    /// The columns the list sorts by, and what sorts it by one.
    pub(crate) fn sorts(
        mut self,
        axes: Vec<SortAxis>,
        rank: impl Fn(&'static str, &mut App) + 'static,
    ) -> Self {
        self.sorts = (!axes.is_empty()).then(|| (axes, Rc::new(rank) as Rank));
        self
    }

    /// Whose songs alone the list shows, with what brings everyone's back.
    pub(crate) fn person(
        mut self,
        person: Option<Arc<Contributor>>,
        clear: impl Fn(&mut App) + 'static,
    ) -> Self {
        self.person = person.map(|person| (person, Box::new(clear) as Clear));
        self
    }

    /// How tall the bar stands at rest, as tall as its Play button.
    pub(super) fn height(theme: &Theme) -> Pixels {
        theme.metrics.title_control
    }

    /// The bar across the page, under a hero at rest.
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
            true, // the search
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
        // A field opened where only its button had room takes the row, all but Play.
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
                // the field gives way before the space does, down to the room `Stand` kept for it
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

    /// The bar's controls for the right edge of a folded hero, the last of them first, since the
    /// hero stands them there in the reverse order with Play at the end.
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

        // what the menu has as well goes first when room runs out, and the menu itself last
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

    /// The bar stacked in the column of an upright hero: the buttons, the search with the
    /// filters, and the sort under them.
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

    /// The buttons at the start of the bar, with as many of those the menu also offers as
    /// `extras` allows.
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

    /// The control that sorts the list, taken out of the bar. `left` opens its menu from its
    /// start, for one that stands at the start of the page.
    fn sort(&mut self, named: bool, left: bool, cx: &App) -> Option<Picker> {
        let (axes, rank) = self.sorts.take()?;
        let picker = sort_control(axes, rank, named, &self.popovers, cx);
        Some(match left {
            true => picker.left(),
            false => picker,
        })
    }
}

/// How wide a button that only shows an icon draws.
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
    Picker::icon("detail-overflow", popovers, "icons/ellipsis.svg")
        .tooltip("common-more")
        .large()
        .menu(menu)
}

/// The button that says whose songs the list is narrowed to and shows everyone's again. Without
/// room to be `named` it is their face alone.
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

/// How wide [`person_button`] draws with its name.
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
