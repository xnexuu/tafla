use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{AnyElement, Context, Pixels, SharedString, Window, canvas, div, px, svg};
use i18n::t;
use router::{Destination, SettingsPage, navigate};
use ui::{ActiveTheme as _, Button, Label, OptionCard, TabBar, Theme, ThemeKind};

use super::rows::Announced as _;
use super::themes::Doomed;
use super::{Group, Layout, Row, SettingsView, Slot};
use crate::shared::row_button::RowButton as _;
use crate::shared::theme_miniature::{CARD, THUMB, sliced};

const GLYPH: Pixels = px(18.);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Shade {
    #[default]
    All,
    Dark,
    Light,
}

impl Shade {
    const ALL: [Self; 3] = [Self::All, Self::Dark, Self::Light];

    fn key(self) -> &'static str {
        match self {
            Self::All => "themes-all",
            Self::Dark => "themes-dark",
            Self::Light => "themes-light",
        }
    }

    pub(super) fn takes(self, light: bool) -> bool {
        match self {
            Self::All => true,
            Self::Dark => !light,
            Self::Light => light,
        }
    }
}

struct Piece {
    id: String,
    title: SharedString,
    palettes: Vec<Theme>,
}

impl SettingsView {
    pub(super) fn themes_groups(&self) -> Vec<Group> {
        let mut rows = vec![Slot::ThemeTools];
        if self.draft.is_some() {
            rows.insert(0, Slot::ThemeDraft);
        }
        vec![
            Group::untitled().rows(rows),
            Group::untitled().cards(Slot::ThemeGallery),
            Group::untitled().rows([Slot::ThemeFolder]),
        ]
    }

    pub(super) fn all_themes_row(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let count = self
            .settings
            .read(cx)
            .theme_families()
            .iter()
            .map(|family| family.variants.len())
            .sum::<usize>()
            + ThemeKind::ALL.len();

        let row = Button::new("all-themes")
            .label(t!("settings-all-themes"))
            .detail(t!("count-themes", count = count))
            .drill(cx)
            .on_click(|_, _, cx| navigate(Destination::Settings(SettingsPage::Themes), cx));
        self.reachable("all-themes", row, window, cx)
            .w_full()
            .flex()
            .flex_col()
            .into_any_element()
    }

    pub(super) fn theme_folder_row(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let settings = self.settings.clone();
        let row = Button::new("theme-folder")
            .label(t!("settings-theme-folder"))
            .outward(cx)
            .on_click(move |_, _, cx| {
                let path = settings.update(cx, |settings, _| settings.ensure_themes_directory());
                if let Err(error) = open::that_detached(&path) {
                    log::warn!("settings: cannot open {}: {error}", path.display());
                }
            });
        self.reachable("theme-folder", row, window, cx)
            .w_full()
            .flex()
            .flex_col()
            .into_any_element()
    }

    pub(super) fn theme_tools_row(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let (title, own) = {
            let settings = self.settings.read(cx);
            match settings.theme_variant() {
                Some((_, variant)) => (
                    SharedString::from(variant.title.clone()),
                    (!variant.bundled).then(|| variant.id.clone()),
                ),
                None => (ThemeKind::from_id(settings.theme()).label(), None),
            }
        };
        let tool = |id: &'static str, icon: &'static str, key: &'static str| {
            Button::new(id).icon(icon).tooltip(key).small().outline()
        };
        let buttons = match own {
            None => vec![
                self.reachable(
                    "theme-make-own",
                    Button::new("theme-make-own")
                        .icon("icons/palette.svg")
                        .label(t!("theme-make-own"))
                        .small()
                        .outline()
                        .on_click(cx.listener(|this, _, _, cx| this.start_theme(cx))),
                    window,
                    cx,
                ),
            ],
            Some(id) => {
                let file = self.settings.read(cx).theme_file(&id);
                let (edited, doomed) = (id.clone(), id);
                vec![
                    self.reachable(
                        "theme-edit",
                        Button::new("theme-edit")
                            .icon("icons/pencil.svg")
                            .label(t!("theme-edit"))
                            .small()
                            .outline()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.edit_theme(edited.clone(), cx)
                            })),
                        window,
                        cx,
                    ),
                    self.reachable(
                        "theme-copy",
                        tool("theme-copy", "icons/copy.svg", "theme-copy")
                            .on_click(cx.listener(|this, _, _, cx| this.start_theme(cx))),
                        window,
                        cx,
                    ),
                    self.reachable(
                        "theme-file",
                        tool("theme-file", "icons/folder-open.svg", "theme-show-file")
                            .on_click(move |_, _, cx| cx.reveal_path(&file)),
                        window,
                        cx,
                    ),
                    self.reachable(
                        "theme-delete",
                        tool("theme-delete", "icons/trash-2.svg", "settings-theme-delete")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.deleting_theme = Some(Doomed::Variant(doomed.clone()));
                                cx.notify();
                            })),
                        window,
                        cx,
                    ),
                ]
            }
        };

        Row::new(title, div().flex().items_center().gap_2().children(buttons))
            .status(t!("theme-current"))
            .into_any_element()
    }

    pub(super) fn theme_gallery(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.theme();
        let shade = self.shade;
        let (chosen, own, bundled) = {
            let settings = self.settings.read(cx);
            let (mut own, mut bundled) = (Vec::new(), Vec::new());
            for variant in settings
                .theme_families()
                .iter()
                .flat_map(|family| &family.variants)
                .filter(|variant| shade.takes(variant.is_light()))
            {
                let piece = Piece {
                    id: variant.id.clone(),
                    title: variant.title.clone().into(),
                    palettes: vec![variant.palette()],
                };
                match variant.bundled {
                    true => bundled.push(piece),
                    false => own.push(piece),
                }
            }
            (settings.theme().to_owned(), own, bundled)
        };
        let plain = ThemeKind::ALL
            .into_iter()
            .filter(|kind| match kind {
                ThemeKind::System => shade == Shade::All,
                kind => shade.takes(*kind == ThemeKind::Light),
            })
            .map(|kind| Piece {
                id: kind.id().to_owned(),
                title: kind.label(),
                palettes: match kind {
                    ThemeKind::System => vec![Theme::dark(), Theme::light()],
                    kind => vec![Theme::for_kind(kind)],
                },
            })
            .collect::<Vec<_>>();
        let count = own.len() + plain.len() + bundled.len();

        let mut place = 0;
        let mut drawn = |pieces: Vec<Piece>, cx: &mut Context<Self>| {
            pieces
                .into_iter()
                .map(|piece| {
                    let card = self.gallery_card(piece, &chosen, (place, count), window, cx);
                    place += 1;
                    card
                })
                .collect::<Vec<_>>()
        };
        let mut mine = drawn(own, cx);
        let plain = drawn(plain, cx);
        let bundled = drawn(bundled, cx);
        mine.push(
            self.reachable(
                "theme-new",
                OptionCard::new("theme-new")
                    .w(CARD)
                    .thumb_height(THUMB)
                    .dashed()
                    .thumb(
                        div()
                            .size_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                svg()
                                    .path(icons::path("icons/plus.svg"))
                                    .size(GLYPH)
                                    .text_color(theme.muted_foreground),
                            ),
                    )
                    .label(t!("theme-new"))
                    .on_click(cx.listener(|this, _, _, cx| this.start_theme(cx))),
                window,
                cx,
            )
            .into_any_element(),
        );

        let filters = TabBar::new("theme-shades")
            .name(t!("themes-filter"))
            .items(Shade::ALL.map(|choice| {
                let handle = self.stop(choice.key(), cx);
                Button::new(choice.key())
                    .label(i18n::lookup(choice.key(), None))
                    .small()
                    .ghost()
                    .selected(choice == shade)
                    .track_focus(&handle)
                    .when(window.last_input_was_keyboard(), |button| {
                        button.key_context(ui::CONTROL_CONTEXT)
                    })
                    .focus_visible(move |style| style.bg(theme.primary.opacity(0.35)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.shade = choice;
                        this.remeasure(cx);
                    }))
            }));
        let shelf = |key: &'static str, cards: Vec<AnyElement>| {
            (!cards.is_empty()).then(|| {
                let name = i18n::lookup(key, None);
                div()
                    .flex()
                    .flex_col()
                    .gap(theme.metrics.pad * 1.5)
                    .child(
                        Label::new(name.clone())
                            .eyebrow()
                            .heading(SharedString::from(format!("{key}-heading")), 2),
                    )
                    .child(
                        div()
                            .id(key)
                            .role(Role::RadioGroup)
                            .aria_label(name)
                            .flex()
                            .flex_wrap()
                            .gap_3()
                            .children(cards),
                    )
            })
        };

        div()
            .flex()
            .flex_col()
            .gap(theme.metrics.inset)
            .child(div().flex().child(filters))
            .children(shelf("themes-own", mine))
            .children(shelf("themes-plain", plain))
            .children(shelf("themes-bundled", bundled))
            .into_any_element()
    }

    fn gallery_card(
        &self,
        piece: Piece,
        chosen: &str,
        (place, count): (usize, usize),
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Piece {
            id,
            title,
            palettes,
        } = piece;
        let selected = id == chosen;
        let radius = cx.theme().radius;
        let key = format!("theme-card:{id}");
        let card = OptionCard::new(SharedString::from(key.clone()))
            .choice(title.clone(), selected, place, count)
            .w(CARD)
            .thumb_height(THUMB)
            .thumb(sliced(&palettes, radius, 1.))
            .label(title)
            .selected(selected)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.settings
                    .update(cx, |settings, cx| settings.set_theme(id.clone(), cx));
                this.repaint(true, cx);
                cx.notify();
            }));
        self.reachable(&key, card, window, cx).into_any_element()
    }

    pub(super) fn stop(&self, key: &str, cx: &Context<Self>) -> gpui::FocusHandle {
        self.stops
            .borrow_mut()
            .entry(SharedString::from(key.to_owned()))
            .or_insert_with(|| cx.focus_handle().tab_index(0).tab_stop(true))
            .clone()
    }

    pub(super) fn following(
        &self,
        key: &str,
        focused: bool,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let mut followed = self.followed.borrow_mut();
        let already = followed.as_deref() == Some(key);
        match (focused, already) {
            (false, true) => *followed = None,
            (true, false) => {
                *followed = Some(key.to_owned());
                let bar = self.scrollbar.clone();
                let foot = cx.theme().metrics.inset;
                return Some(
                    canvas(
                        move |bounds, window, cx| {
                            let lead = Layout::of(window, cx).clear();
                            let scroll = bar.read(cx).scroll().clone();
                            let view = scroll.bounds();
                            let at = scroll.offset().y;
                            let to = scrolled_to(
                                at,
                                bounds.top() - view.top(),
                                bounds.bottom() - view.top(),
                                lead,
                                view.size.height - foot,
                                scroll.max_offset().y,
                            );
                            if (to - at).abs() < px(0.5) {
                                return;
                            }
                            window.on_next_frame(move |window, cx| {
                                bar.update(cx, |bar, _| bar.place(to));
                                window.refresh();
                            });
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0()
                    .into_any_element(),
                );
            }
            _ => {}
        }
        None
    }
}

fn scrolled_to(
    at: Pixels,
    top: Pixels,
    bottom: Pixels,
    lead: Pixels,
    foot: Pixels,
    most: Pixels,
) -> Pixels {
    let to = match (top < lead, bottom > foot) {
        (true, _) => at + (lead - top),
        (false, true) => at - (bottom - foot).min(top - lead),
        (false, false) => at,
    };
    to.min(Pixels::ZERO).max(-most)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_focused_card_comes_into_view_and_a_visible_one_stays() {
        let scroll = |at: f32, top: f32| {
            scrolled_to(
                px(at),
                px(top),
                px(top + 120.),
                px(150.),
                px(600.),
                px(900.),
            )
        };
        assert_eq!(scroll(-100., 200.), px(-100.));
        assert_eq!(scroll(-100., 560.), px(-180.));
        assert_eq!(scroll(-300., 50.), px(-200.));
        assert_eq!(scroll(-20., 50.), px(0.), "never past the start");
        assert_eq!(scroll(-880., 700.), px(-900.), "never past the end");
    }

    #[test]
    fn the_filter_splits_light_from_dark() {
        assert!(Shade::All.takes(true) && Shade::All.takes(false));
        assert!(Shade::Dark.takes(false) && !Shade::Dark.takes(true));
        assert!(Shade::Light.takes(true) && !Shade::Light.takes(false));
    }
}
