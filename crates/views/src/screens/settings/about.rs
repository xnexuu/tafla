use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

use gpui::prelude::*;
use gpui::{AnyElement, App, Context, FontWeight, SharedString, Window, div, img};
use i18n::t;
use state::UpdateState;
use ui::{ActiveTheme as _, Avatar, Button, Glowing as _, Label, Switch, Text};

use super::rows::Row;
use super::{Beside, Group, SettingsView, Slot};
use crate::shared::confirm::Confirm;
use crate::shared::format::relative_stamp;
use crate::shared::row_button::RowButton as _;

/// How large the app icon stands, in covers.
const MARK_TILE: f32 = 0.5;
/// The app icon as this platform shows it, registered by the binary's asset source.
const APP_ICON: &str = "brand/sonora.svg";
/// How large a team member's avatar draws, as a share of a list thumbnail.
const AVATAR: f32 = 1.2;
const LICENSE_URL: &str = "https://www.gnu.org/licenses/gpl-3.0.html";
const SOURCE_URL: &str = "https://github.com/xnexuu/tafla";
const ORIGIN_URL: &str = "https://github.com/sonorahq/sonora";
const AUTHOR: &str = "xNexu";
const AUTHOR_URL: &str = "https://github.com/xnexuu";
const AUTHOR_AVATAR: &str = "https://github.com/xnexuu.png";

impl SettingsView {
    pub(super) fn about_groups(&self) -> Vec<Group> {
        let itself = state::updates_itself().then_some(Slot::AutoUpdate);
        vec![
            Group::new("settings-group-updates").rows(
                [Slot::Version, Slot::Updates]
                    .into_iter()
                    .chain(itself)
                    .chain([Slot::Announcements]),
            ),
            Group::new("settings-group-project").rows([Slot::Log, Slot::License, Slot::Source]),
        ]
    }

    /// The version row: the build running, which for a nightly also names its commit, what
    /// the last look for updates found, and the button that looks again now.
    pub(super) fn version_row(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let version: SharedString = match state::commit() {
            Some(commit) => t!(
                "settings-version-commit",
                version = state::version(),
                commit = commit
            ),
            None => state::version().into(),
        };
        let updates = self.updates.read(cx);
        let checking = updates.checking();
        let named = |version: &str| match updates.percent() {
            Some(percent) => format!("{version} · {percent}%"),
            None => version.to_owned(),
        };
        let status = match (updates.state(), checking) {
            _ if let Some(version) = updates.staging() => {
                t!("update-downloading", name = named(version))
            }
            (_, true) => t!("settings-update-status-checking"),
            (UpdateState::Offered(release), false) => t!(
                "settings-update-status-found",
                version = release.version.as_str()
            ),
            (UpdateState::Ready(release), false) => t!(
                "settings-update-status-ready",
                version = release.version.as_str()
            ),
            (UpdateState::Fetching(release), false) => {
                t!("update-downloading", name = named(&release.version))
            }
            (UpdateState::Failed, false) => t!("update-failed"),
            (UpdateState::Quiet, false) if !updates.can_check() => {
                t!("settings-update-status-managed")
            }
            (UpdateState::Quiet, false) if updates.check_failed() => {
                t!("settings-update-status-failed")
            }
            (UpdateState::Quiet, false) if updates.found().is_some() => t!(
                "settings-update-status-found",
                version = updates.found().unwrap_or_default()
            ),
            (UpdateState::Quiet, false) => match updates.checked_at() {
                Some(at) => {
                    let when = relative_stamp(Some(at));
                    t!("settings-update-status-latest", when = when.as_ref())
                }
                None => t!("settings-update-status-never"),
            },
        };
        let can_check = updates.can_check()
            && !matches!(
                updates.state(),
                UpdateState::Fetching(_) | UpdateState::Ready(_)
            );

        let turn = {
            let mut spin = self.update_spin.borrow_mut();
            match checking {
                true => spin.start(),
                false => spin.stop(),
            }
            spin.turn(window, cx)
        };
        let check = Button::new("check-updates-now")
            .outline()
            .small()
            .icon("icons/refresh-cw.svg")
            .turned(turn)
            .label(t!("settings-check-updates"))
            .disabled(checking || !can_check)
            .on_click(cx.listener(|this, _, _, cx| {
                this.updates.update(cx, |updates, cx| updates.check(cx));
            }));

        Row::new(
            t!("settings-version-title", version = version.as_ref()),
            check.into_any_element(),
        )
        .status(status)
        .into_any_element()
    }

    pub(super) fn updates_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let on = self.settings.read(cx).check_updates();

        Row::switch(
            t!("settings-auto-check"),
            Switch::new("check-updates", on).on_click(cx.listener(move |this, _, _, cx| {
                this.settings
                    .update(cx, |settings, cx| settings.set_check_updates(!on, cx));
            })),
        )
        .into_any_element()
    }

    pub(super) fn auto_update_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let on = self.settings.read(cx).auto_update();

        Row::switch(
            t!("settings-auto-update"),
            Switch::new("auto-update", on).on_click(cx.listener(move |this, _, _, cx| {
                this.settings
                    .update(cx, |settings, cx| settings.set_auto_update(!on, cx));
            })),
        )
        .into_any_element()
    }

    pub(super) fn announcements_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let on = self.settings.read(cx).announcements();

        Row::switch(
            t!("settings-announcements"),
            Switch::new("announcements", on).on_click(cx.listener(move |this, _, _, cx| {
                this.settings
                    .update(cx, |settings, cx| settings.set_announcements(!on, cx));
            })),
        )
        .detail(t!("settings-announcements-detail"))
        .into_any_element()
    }

    /// The row that opens a copy of the current log file in whatever the system reads text
    /// with. It is disabled when the platform names no state or cache folder to log into.
    pub(super) fn log_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let path = state::log_file();

        Button::new("open-log")
            .label(t!("settings-log-open"))
            .outward(cx)
            .disabled(path.is_none())
            .on_click(move |_, _, _| {
                let Some(path) = &path else { return };
                if let Err(error) = snapshot(path).and_then(open::that_detached) {
                    log::warn!(
                        "settings: cannot open a copy of {}: {error}",
                        path.display()
                    );
                }
            })
            .into_any_element()
    }

    pub(super) fn license_row(&self, cx: &mut Context<Self>) -> AnyElement {
        Button::new("license")
            .label(t!("settings-license"))
            .detail(t!("settings-license-short"))
            .outward(cx)
            .on_click(|_, _, cx| cx.open_url(LICENSE_URL))
            .into_any_element()
    }

    pub(super) fn source_row(&self, cx: &mut Context<Self>) -> AnyElement {
        Button::new("source")
            .label(t!("settings-source"))
            .outward(cx)
            .on_click(|_, _, cx| cx.open_url(SOURCE_URL))
            .into_any_element()
    }

    /// Opens About with the app icon beside its name, aligned with the settings below. The icon
    /// is the one this platform shows, in its own colours whatever the theme.
    pub(super) fn mark(&self, cx: &Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let tile = theme.metrics.cover * MARK_TILE;

        div()
            .flex()
            .items_center()
            .gap_5()
            .child(img(APP_ICON).size(tile).flex_none())
            .child(
                Label::new(t!("common-sonora"))
                    .title()
                    .heading("settings-about-name", 2),
            )
    }

    pub(super) fn notice(&self, cx: &Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();

        let paragraph = |id: &'static str, text: SharedString| {
            div()
                .id(id)
                .role(gpui::accesskit::Role::Paragraph)
                .aria_label(text.clone())
                .child(text)
        };
        div()
            .flex()
            .flex_col()
            .gap_2()
            .text_color(theme.muted_foreground)
            .text_size(theme.text(Text::Small))
            .child(paragraph("settings-notice", t!("settings-notice")))
            .child(paragraph(
                "settings-translation-credit",
                t!("settings-translation-credit"),
            ))
    }

    pub(super) fn team(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let heading = Label::new(t!("settings-team"))
            .eyebrow()
            .flex_1()
            .min_w_0()
            .heading("settings-team", 2);
        Beside::new(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_4()
                .child(author(cx))
                .child(
                    Button::new("settings-origin")
                        .ghost()
                        .small()
                        .tint(theme.muted_foreground)
                        .label(t!("settings-origin"))
                        .trailing("icons/external-link.svg")
                        .on_click(|_, _, cx| Confirm::website(ORIGIN_URL, cx)),
                ),
        )
        .label(heading)
        .indent(true)
    }
}

/// Notepad on Windows refuses a file that Sonora still writes to, so the button opens a copy.
/// `File::open` shares write access, and `fs::copy` documents no share mode.
fn snapshot(log: &Path) -> io::Result<PathBuf> {
    let copy = log.with_file_name("tafla.copy.log");
    io::copy(&mut File::open(log)?, &mut File::create(&copy)?)?;
    Ok(copy)
}

fn author(cx: &App) -> impl IntoElement {
    let theme = *cx.theme();
    div()
        .id("settings-author")
        .role(gpui::accesskit::Role::Link)
        .aria_label(AUTHOR)
        .flex()
        .flex_col()
        .items_center()
        .gap_2()
        .py_2()
        .px_4()
        .rounded(theme.radius)
        .cursor_pointer()
        .on_click(|_, _, cx| Confirm::website(AUTHOR_URL, cx))
        .child(Avatar::new(Some(AUTHOR_AVATAR)).size(theme.metrics.thumb * AVATAR))
        .child(
            Label::new(AUTHOR)
                .text_size(theme.text(Text::Small))
                .font_weight(FontWeight::MEDIUM),
        )
        .glowed(theme.secondary_hover)
}
