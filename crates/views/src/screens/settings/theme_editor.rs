use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Entity, Global, Hsla, SharedString, Window, div};
use i18n::t;
use router::{Destination, SettingsPage, navigate};
use state::{AppSettings, AppStyle, ThemeDraft, ThemeVariant};
use ui::{
    ActiveTheme as _, Button, FORM_CONTEXT, Label, Look, NextField, PreviousField, Seed, Seeds,
    Submit, Text, Theme, ThemeKind, ThemeOverrides, write_hex,
};

use super::accent::{dot, framed};
use super::{Group, Row, SettingsView, Slot};
use crate::shared::confirm::{Confirm, Kind};

#[derive(Default)]
struct Kept(Option<Draft>);

impl Global for Kept {}

pub(super) struct Draft {
    id: Option<String>,
    base: Theme,
    start: Seeds,
    seeds: Seeds,
    named: String,
    name: String,
}

impl Draft {
    fn new(id: Option<String>, name: String, base: &Theme) -> Self {
        let seeds = base.seeds();
        Self {
            id,
            base: *base,
            start: seeds,
            seeds,
            named: name.clone(),
            name,
        }
    }

    fn palette(&self) -> Theme {
        self.base.reseeded(self.seeds)
    }

    fn touched(&self) -> bool {
        self.name != self.named
            || Seed::ALL
                .into_iter()
                .any(|seed| write_hex(self.seeds.get(seed)) != write_hex(self.start.get(seed)))
    }

    fn named(&self) -> bool {
        !self.name.trim().is_empty()
    }

    fn edits(&self, id: &str) -> bool {
        self.id.as_deref() == Some(id)
    }

    fn unsaved(&self) -> Option<SharedString> {
        let name = match self.named() {
            true => &self.name,
            false => &self.named,
        };
        self.touched().then(|| name.clone().into())
    }
}

fn seed_key(seed: Seed) -> &'static str {
    match seed {
        Seed::Background => "theme-color-background",
        Seed::Panel => "theme-color-panel",
        Seed::Text => "theme-color-text",
        Seed::Accent => "theme-color-accent",
        Seed::Border => "theme-color-border",
    }
}

impl SettingsView {
    pub(super) fn theme_editor_groups(&self) -> Vec<Group> {
        vec![Group::untitled().rows([Slot::OwnTheme])]
    }

    fn worn_palette(&self, cx: &Context<Self>) -> Theme {
        let settings = self.settings.read(cx);
        let palette = match settings.theme_variant() {
            Some((_, variant)) => variant.palette(),
            None => Theme::for_kind(ThemeKind::from_id(settings.theme()).resolved(cx)),
        };
        dressed(&palette, settings.accent())
    }

    fn fresh_draft(&self, cx: &Context<Self>) -> Draft {
        let settings = self.settings.read(cx);
        let wanted = match settings.theme_variant() {
            Some((_, variant)) if !variant.bundled => {
                t!("theme-copy-name", name = variant.shown_title().to_string()).to_string()
            }
            _ => t!("theme-own-name").to_string(),
        };
        let taken: Vec<_> = settings
            .theme_families()
            .iter()
            .flat_map(|family| &family.variants)
            .map(ThemeVariant::shown_title)
            .collect();
        let taken: Vec<&str> = taken.iter().map(AsRef::as_ref).collect();
        let name = free_title(&wanted, &taken);
        Draft::new(None, name, &self.worn_palette(cx))
    }

    fn open_draft(&mut self, draft: Draft, cx: &mut Context<Self>) {
        self.take_draft(draft, cx);
        navigate(Destination::Settings(SettingsPage::ThemeEditor), cx);
    }

    fn take_draft(&mut self, draft: Draft, cx: &mut Context<Self>) {
        self.seed = None;
        let name = draft.name.clone();
        self.draft = Some(draft);
        self.theme_name
            .update(cx, |input, cx| input.set_text(name, cx));
        self.remeasure(cx);
    }

    pub(super) fn pick_up_draft(&mut self, cx: &mut Context<Self>) {
        if let Some(draft) = cx.default_global::<Kept>().0.take() {
            self.take_draft(draft, cx);
        }
    }

    pub(super) fn leave_draft(&mut self, cx: &mut App) {
        cx.set_global(Kept(self.draft.take()));
        stop_preview(&self.settings, cx);
    }

    fn replace_draft(
        &mut self,
        open: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let Some(name) = self.draft.as_ref().and_then(Draft::unsaved) else {
            open(self, cx);
            return;
        };
        let me = cx.weak_entity();
        Confirm::ask(
            Kind::ThemeDraft(name),
            move |cx| {
                me.update(cx, open).ok();
            },
            cx,
        );
    }

    pub(super) fn start_theme(&mut self, cx: &mut Context<Self>) {
        self.replace_draft(
            |this, cx| {
                let draft = this.fresh_draft(cx);
                this.open_draft(draft, cx);
            },
            cx,
        );
    }

    pub(super) fn edit_theme(&mut self, id: String, cx: &mut Context<Self>) {
        if self.draft.as_ref().is_some_and(|draft| draft.edits(&id)) {
            navigate(Destination::Settings(SettingsPage::ThemeEditor), cx);
            return;
        }
        self.replace_draft(move |this, cx| this.open_theme(id, cx), cx);
    }

    fn open_theme(&mut self, id: String, cx: &mut Context<Self>) {
        let Some(name) = self
            .settings
            .read(cx)
            .theme_variant()
            .filter(|(_, variant)| variant.id == id)
            .map(|(_, variant)| variant.shown_title().to_string())
        else {
            return;
        };
        let palette = self.worn_palette(cx);
        self.open_draft(Draft::new(Some(id), name, &palette), cx);
    }

    pub(super) fn resume_draft(&mut self, cx: &mut Context<Self>) {
        if self.draft.is_none() {
            let draft = self.fresh_draft(cx);
            self.take_draft(draft, cx);
        }
        self.show_draft(cx);
    }

    pub(super) fn suspend_draft(&mut self, cx: &mut Context<Self>) {
        if self.draft.as_ref().is_some_and(|draft| !draft.touched()) {
            self.draft = None;
            self.remeasure(cx);
        }
        self.clear_preview(cx);
    }

    fn drop_draft(&mut self, cx: &mut Context<Self>) {
        self.draft = None;
        self.seed = None;
        self.clear_preview(cx);
        self.remeasure(cx);
    }

    fn show_draft(&mut self, cx: &mut Context<Self>) {
        let Some(draft) = &self.draft else {
            return;
        };
        let overrides = ThemeOverrides::of(&draft.palette());
        self.settings.update(cx, |settings, cx| {
            settings.preview_theme(Some(overrides), cx)
        });
        self.repaint(false, cx);
    }

    fn clear_preview(&mut self, cx: &mut Context<Self>) {
        stop_preview(&self.settings, cx);
    }

    pub(super) fn rename_draft(&mut self, name: String, cx: &mut Context<Self>) {
        if let Some(draft) = &mut self.draft
            && draft.name != name
        {
            draft.name = name;
            cx.notify();
        }
    }

    pub(super) fn paint_seed(&mut self, color: Hsla, cx: &mut Context<Self>) {
        let (Some(seed), Some(draft)) = (self.seed, &mut self.draft) else {
            return;
        };
        draft.seeds.set(seed, color);
        self.show_draft(cx);
        self.remeasure(cx);
    }

    fn mend_text(&mut self, cx: &mut Context<Self>) {
        let Some(draft) = &mut self.draft else {
            return;
        };
        draft.seeds = draft.seeds.readable();
        let text = draft.seeds.text;
        if self.seed == Some(Seed::Text) {
            self.seed_picker
                .update(cx, |picker, cx| picker.set_color(text, cx));
        }
        self.show_draft(cx);
        self.remeasure(cx);
    }

    fn cancel_theme(&mut self, cx: &mut Context<Self>) {
        self.drop_draft(cx);
        router::up(Destination::Settings(SettingsPage::Themes), cx);
    }

    fn save_draft(&mut self, cx: &mut Context<Self>) {
        let Some(draft) = self.draft.as_ref().filter(|draft| draft.named()) else {
            return;
        };
        let made = ThemeDraft {
            id: draft.id.clone(),
            name: draft.name.clone(),
            overrides: ThemeOverrides::of(&draft.palette()),
        };
        let saved = self
            .settings
            .update(cx, |settings, cx| settings.save_theme(&made, cx));
        if saved.is_none() {
            return;
        }
        self.draft = None;
        self.seed = None;
        self.accent_open = false;
        self.repaint(false, cx);
        self.remeasure(cx);
        router::up(Destination::Settings(SettingsPage::Themes), cx);
    }

    pub(super) fn theme_draft_row(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let name = self
            .draft
            .as_ref()
            .map(|draft| SharedString::from(draft.name.clone()))
            .unwrap_or_default();
        let back = self.reachable(
            "theme-draft-back",
            Button::new("theme-draft-back")
                .label(t!("theme-draft-back"))
                .small()
                .primary()
                .on_click(|_, _, cx| {
                    navigate(Destination::Settings(SettingsPage::ThemeEditor), cx)
                }),
            window,
            cx,
        );
        let drop = self.reachable(
            "theme-draft-drop",
            Button::new("theme-draft-drop")
                .label(t!("theme-draft-drop"))
                .small()
                .ghost()
                .on_click(cx.listener(|this, _, _, cx| this.drop_draft(cx))),
            window,
            cx,
        );
        Row::new(
            t!("theme-draft"),
            div().flex().items_center().gap_2().child(drop).child(back),
        )
        .status(name)
        .into_any_element()
    }

    pub(super) fn theme_editor(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(draft) = &self.draft else {
            return div().into_any_element();
        };
        let theme = *cx.theme();
        let seeds = draft.seeds;
        let named = draft.named();
        let shifted = write_hex(draft.palette().primary) != write_hex(seeds.accent);
        let capsule = self.settings.read(cx).style() == AppStyle::Capsule;
        let note = |id: &'static str, text: SharedString| {
            Label::new(text)
                .spoken(id)
                .text_size(theme.text(Text::Small))
                .text_color(theme.muted_foreground)
        };

        let name = Row::new(
            t!("theme-name"),
            div()
                .key_context(FORM_CONTEXT)
                .on_action(|_: &NextField, window, cx| window.focus_next(cx))
                .on_action(|_: &PreviousField, window, cx| window.focus_prev(cx))
                .on_action(cx.listener(|this, _: &Submit, _, cx| this.save_draft(cx)))
                .w(theme.metrics.cover * 1.6)
                .child(self.theme_name.clone()),
        )
        .yielding();

        let rows = Seed::ALL
            .into_iter()
            .map(|seed| self.seed_row(seed, seeds.get(seed), shifted, window, cx))
            .collect::<Vec<_>>();
        let warning = (!seeds.reads()).then(|| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_4()
                .min_h(theme.metrics.list_row)
                .child(
                    Label::new(t!("theme-text-faint"))
                        .icon("icons/triangle-alert.svg")
                        .status("theme-text-faint")
                        .min_w_0(),
                )
                .child(
                    self.reachable(
                        "theme-text-mend",
                        Button::new("theme-text-mend")
                            .label(t!("theme-text-mend"))
                            .small()
                            .outline()
                            .on_click(cx.listener(|this, _, _, cx| this.mend_text(cx))),
                        window,
                        cx,
                    ),
                )
        });
        let cancel = self.reachable(
            "theme-cancel",
            Button::new("theme-cancel")
                .ghost()
                .label(t!("common-cancel"))
                .on_click(cx.listener(|this, _, _, cx| this.cancel_theme(cx))),
            window,
            cx,
        );
        let save = self.reachable(
            "theme-save",
            Button::new("theme-save")
                .primary()
                .label(t!("common-save"))
                .disabled(!named)
                .reason(t!("theme-name-missing"))
                .on_click(cx.listener(|this, _, _, cx| this.save_draft(cx))),
            window,
            cx,
        );

        div()
            .flex()
            .flex_col()
            .child(note("theme-editor-note", t!("theme-editor-note")))
            .when(capsule, |this| {
                this.child(note("theme-editor-capsule", t!("theme-editor-capsule")).mt_1())
            })
            .child(div().mt_3().child(name))
            .children(rows)
            .children(warning)
            .child(
                div()
                    .mt_4()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(cancel)
                    .child(save),
            )
            .into_any_element()
    }

    fn seed_row(
        &self,
        seed: Seed,
        color: Hsla,
        shifted: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.theme();
        let key = seed_key(seed);
        let title = i18n::lookup(key, None);
        let open = self.seed == Some(seed);
        let button = self.reachable(
            key,
            Button::new(key)
                .label(write_hex(color))
                .name(title.clone())
                .leading(dot(color, theme.border))
                .small()
                .outline()
                .selected(open)
                .expanded(open)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.seed = (this.seed != Some(seed)).then_some(seed);
                    if this.seed.is_some() {
                        this.seed_picker
                            .update(cx, |picker, cx| picker.set_color(color, cx));
                    }
                    this.remeasure(cx);
                })),
            window,
            cx,
        );
        let detail = i18n::lookup(&format!("{key}-detail"), None);

        div()
            .flex()
            .flex_col()
            .child(Row::new(title, button).detail(detail).when_some(
                (seed == Seed::Accent && shifted).then(|| t!("theme-accent-shifted")),
                Row::status,
            ))
            .when(open, |this| {
                this.child(framed(cx).child(self.seed_picker.clone()))
            })
            .into_any_element()
    }
}

fn stop_preview(settings: &Entity<AppSettings>, cx: &mut App) {
    if !settings.read(cx).previews_theme() {
        return;
    }
    let (look, overrides) = settings.update(cx, |settings, cx| {
        settings.preview_theme(None, cx);
        (settings.look(), settings.theme_overrides())
    });
    let look = Look {
        tint: cx.theme().tint,
        tint_secondary: cx.theme().tint_secondary,
        ..look
    };
    Theme::set(look, &overrides, cx);
}

fn dressed(palette: &Theme, accent: Option<Hsla>) -> Theme {
    match accent {
        Some(accent) => Theme {
            own_accent: None,
            ..palette.accented(accent)
        },
        None => *palette,
    }
}

fn free_title(wanted: &str, taken: &[&str]) -> String {
    let used = |title: &str| taken.contains(&title);
    if !used(wanted) {
        return wanted.to_owned();
    }
    (2..)
        .map(|number| format!("{wanted} {number}"))
        .find(|title| !used(title))
        .unwrap_or_else(|| wanted.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draft_counts_as_touched_only_after_a_change() {
        let mut draft = Draft::new(None, "Mój motyw".to_owned(), &Theme::dark());
        assert!(!draft.touched());
        assert_eq!(
            ThemeOverrides::of(&draft.palette()),
            ThemeOverrides::of(&Theme::dark())
        );

        draft
            .seeds
            .set(Seed::Accent, ui::read_hex("#3fa95b").unwrap());
        assert!(draft.touched());
        draft.seeds = draft.start;
        assert!(!draft.touched());
        draft.name = "  ".to_owned();
        assert!(draft.touched() && !draft.named());
    }

    #[test]
    fn only_a_changed_draft_is_asked_about_by_name() {
        let mut draft = Draft::new(
            Some("own".to_owned()),
            "Mój motyw".to_owned(),
            &Theme::dark(),
        );
        assert!(draft.edits("own") && !draft.edits("nord"));
        assert_eq!(draft.unsaved(), None);
        draft.name = "Noc".to_owned();
        assert_eq!(draft.unsaved(), Some(SharedString::from("Noc")));
        draft.name = "  ".to_owned();
        assert_eq!(draft.unsaved(), Some(SharedString::from("Mój motyw")));
    }

    #[test]
    fn an_edited_theme_keeps_the_accent_worn_over_it() {
        let accent = ui::read_hex("#4fc3a1");
        let worn = dressed(&Theme::dark(), accent);
        let mut draft = Draft::new(Some("own".to_owned()), "Mój motyw".to_owned(), &worn);
        assert!(!draft.touched());
        draft
            .seeds
            .set(Seed::Background, ui::read_hex("#101820").unwrap());
        let saved = ThemeOverrides::of(&draft.palette());
        assert_eq!(saved.primary.as_deref(), Some("#4fc3a1"));
        assert_eq!(dressed(&Theme::dark(), None).primary, Theme::dark().primary);
    }

    #[test]
    fn every_name_the_looks_pages_build_has_words() {
        let mut keys: Vec<String> = super::super::accent::PRESETS
            .iter()
            .map(|(key, _)| (*key).to_owned())
            .collect();
        for seed in Seed::ALL {
            keys.push(seed_key(seed).to_owned());
            keys.push(format!("{}-detail", seed_key(seed)));
        }
        keys.extend(SettingsPage::ALL.map(|page| page.key().to_owned()));
        for key in keys {
            assert_ne!(i18n::lookup(&key, None).as_ref(), key);
        }
    }

    #[test]
    fn a_new_theme_gets_a_name_of_its_own() {
        assert_eq!(free_title("Mój motyw", &[]), "Mój motyw");
        assert_eq!(
            free_title("Mój motyw", &["Mój motyw", "Mój motyw 2", "Nord"]),
            "Mój motyw 3"
        );
    }
}
