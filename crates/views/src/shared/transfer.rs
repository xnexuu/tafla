use std::ops::Range;

use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Entity, Global, Render, SharedString, UniformListScrollHandle,
    Window, div, relative, svg, uniform_list,
};
use i18n::t;
use music::Track;
use router::{Destination, SettingsPage, navigate};
use state::{
    Candidate, Doubt, Shelf, Sonora, Standing, Target, Transfer, TransferProblem, TransferRow,
    TransferSource, TransferStage, TransferSummary, TransferTarget,
};
use ui::{
    ActiveTheme as _, Button, ClippedText, Field, Form, Input, LEADING, Label, Modal, ModalFocus,
    Scrollbar, Scroller, Spinner, TabBar, Text, clock,
};

use crate::shared::marks::ProviderMark;
use crate::shared::overlay::Overlay;

const WIDTH: f32 = 2.75;
const WIDE: f32 = 5.;
const LIST_SHARE: f32 = 0.42;
const FEWEST_ROWS: usize = 3;
const NAMED: usize = 5;
const BULLET: &str = "·";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shown {
    All,
    Only(Standing),
}

impl Shown {
    fn holds(self, row: &TransferRow) -> bool {
        match self {
            Self::All => true,
            Self::Only(standing) => row.standing() == standing,
        }
    }
}

pub(crate) struct TransferWindow {
    transfer: Entity<Transfer>,
    shown: Shown,
    picking: Option<usize>,
    named: bool,
    name: Entity<Input>,
    query: Entity<Input>,
    scroll: UniformListScrollHandle,
    scrollbar: Entity<Scrollbar>,
    focus: ModalFocus,
}

struct Installed(Entity<TransferWindow>);

impl Global for Installed {}

impl TransferWindow {
    pub(crate) fn entity(cx: &mut App) -> Entity<Self> {
        if cx.try_global::<Installed>().is_none() {
            let transfer = Sonora::global(cx).transfer.clone();
            let window = cx.new(|cx| Self::new(transfer, cx));
            cx.set_global(Installed(window));
        }
        cx.global::<Installed>().0.clone()
    }

    fn new(transfer: Entity<Transfer>, cx: &mut Context<Self>) -> Self {
        cx.observe(&transfer, |this, _, cx| this.follow(cx))
            .detach();
        let name = cx.new(|cx| Input::new("playlist-name-placeholder", cx));
        let query = cx.new(|cx| {
            Input::new("transfer-search-placeholder", cx)
                .icon("icons/search.svg")
                .clearable()
        });
        for input in [&name, &query] {
            cx.observe(input, |_, _, cx| cx.notify()).detach();
        }
        let scroll = UniformListScrollHandle::new();
        let me = cx.entity_id();
        let scrollbar =
            cx.new(|_| Scrollbar::new(scroll.0.borrow().base_handle.clone()).watching(me));
        Self {
            transfer,
            shown: Shown::All,
            picking: None,
            named: false,
            name,
            query,
            scroll,
            scrollbar,
            focus: ModalFocus::new(cx),
        }
    }

    pub(crate) fn offered(shelf: Shelf, cx: &App) -> bool {
        Sonora::global(cx)
            .session
            .read(cx)
            .client_of(shelf)
            .is_some()
    }

    pub(crate) fn open(source: TransferSource, cx: &mut App) {
        let transfer = Sonora::global(cx).transfer.clone();
        transfer.update(cx, |transfer, cx| transfer.start(source, cx));
    }

    fn follow(&mut self, cx: &mut Context<Self>) {
        let transfer = self.transfer.read(cx);
        match transfer.stage() {
            Some(TransferStage::Review) if !self.named => {
                let title = transfer.title().clone();
                self.named = true;
                self.name
                    .update(cx, |input, cx| input.set_text(title.to_string(), cx));
            }
            Some(TransferStage::Choosing) | None => {
                self.named = false;
                self.shown = Shown::All;
                self.picking = None;
            }
            Some(TransferStage::Review) => {}
            Some(_) => self.picking = None,
        }
        cx.notify();
    }

    fn change(
        &self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Transfer, &mut Context<Transfer>),
    ) {
        self.transfer.update(cx, change);
    }

    fn pick_for(&mut self, row: usize, cx: &mut Context<Self>) {
        let words = self
            .transfer
            .read(cx)
            .draft()
            .rows()
            .get(row)
            .map(|row| {
                let artist = row.track.artists.split(',').next().unwrap_or_default();
                format!("{} {}", artist.trim(), music::bare_title(&row.track.name))
            })
            .unwrap_or_default();
        self.query
            .update(cx, |input, cx| input.set_text(words.trim().to_owned(), cx));
        self.picking = Some(row);
        self.change(cx, |transfer, cx| transfer.forget_seek(cx));
    }

    fn seek(&mut self, cx: &mut Context<Self>) {
        if let Some(row) = self.picking {
            let query = self.query.read(cx).text().to_owned();
            self.change(cx, |transfer, cx| transfer.seek(row, query, cx));
        }
    }

    fn dismiss(&mut self, cx: &mut Context<Self>) {
        match self.picking.take() {
            Some(_) => cx.notify(),
            None => self.change(cx, |transfer, cx| transfer.hide(cx)),
        }
    }

    fn confirm(&mut self, cx: &mut Context<Self>) {
        let name = self.name.read(cx).text().to_owned();
        self.change(cx, |transfer, cx| transfer.confirm(&name, cx));
    }

    fn modal(&self, title: SharedString, wide: bool, cx: &mut Context<Self>) -> Modal {
        let covers = match wide {
            true => WIDE,
            false => WIDTH,
        };
        Modal::new("playlist-transfer", title)
            .focus(self.focus.handle())
            .close_button()
            .w(cx.theme().metrics.cover * covers)
            .on_dismiss(cx.listener(|this, _, _, cx| this.dismiss(cx)))
    }

    fn act(
        &self,
        id: &'static str,
        label: SharedString,
        change: fn(&mut Transfer, &mut Context<Transfer>),
        cx: &mut Context<Self>,
    ) -> Button {
        Button::new(id)
            .label(label)
            .on_click(cx.listener(move |this, _, _, cx| this.change(cx, change)))
    }

    fn choosing(&self, cx: &mut Context<Self>) -> Modal {
        let transfer = self.transfer.read(cx);
        let title = transfer.title().clone();
        let targets = transfer.targets().to_vec();
        let modal = self
            .modal(t!("transfer-title"), false, cx)
            .detail(t!("transfer-choose", name = &title));
        if targets.is_empty() {
            return modal
                .child(note("transfer-no-targets", t!("transfer-no-targets"), cx))
                .action(
                    Button::new("transfer-accounts")
                        .primary()
                        .label(t!("transfer-accounts"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.change(cx, |transfer, cx| transfer.finish(cx));
                            navigate(Destination::Settings(SettingsPage::Accounts), cx);
                        })),
                );
        }
        let rows = targets
            .into_iter()
            .map(|target| {
                let mark = ProviderMark::of(&target.slug);
                let icon = match target.local {
                    true => "icons/folder-open.svg",
                    false => mark.logo(),
                };
                let color = mark.brand(cx);
                let name = service(Some(&target));
                let label = target.label.clone().map(|label| match target.number {
                    Some(number) => {
                        t!("account-label-numbered", label = &label, number = number)
                    }
                    None => label,
                });
                Button::new(SharedString::from(format!("transfer-to-{}", target.slug)))
                    .ghost()
                    .leading(
                        svg()
                            .flex_none()
                            .path(icons::path(icon))
                            .size(cx.theme().text(Text::Heading))
                            .text_color(color),
                    )
                    .label(name)
                    .when_some(label, Button::detail)
                    .trailing("icons/chevron-right.svg")
                    .w_full()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let target = target.clone();
                        this.change(cx, |transfer, cx| transfer.aim(target, cx));
                    }))
            })
            .collect::<Vec<_>>();
        modal.child(div().flex().flex_col().gap_1().children(rows))
    }

    fn working(&self, stage: &TransferStage, cx: &mut Context<Self>) -> Modal {
        let theme = *cx.theme();
        let transfer = self.transfer.read(cx);
        let service = service(transfer.target());
        let name = transfer.playlist_name();
        let (done, all) = transfer.progress();
        let slowed = transfer.slowed();
        let opening = *stage == TransferStage::Opening;
        let limit = transfer
            .playlist_limit()
            .filter(|limit| *stage == TransferStage::Looking && all > *limit);
        let said = match stage {
            TransferStage::Looking => t!("transfer-looking", name = &name, service = &service),
            TransferStage::Copying => t!("transfer-copying", name = &name, service = &service),
            _ => t!("transfer-opening"),
        };
        let count = match opening {
            true => SharedString::default(),
            false => t!("transfer-progress", done = done, all = all),
        };
        let share = done as f32 / all.max(1) as f32;
        let stop = match stage {
            TransferStage::Copying => t!("transfer-stop"),
            _ => t!("common-cancel"),
        };
        self.modal(t!("transfer-title"), false, cx)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(Spinner::new("transfer-working"))
                            .child(
                                Label::new(said.clone())
                                    .status("transfer-said")
                                    .flex_1()
                                    .min_w_0(),
                            ),
                    )
                    .when(!opening, |this| {
                        this.child(
                            div()
                                .id("transfer-bar")
                                .role(Role::ProgressIndicator)
                                .aria_label(said)
                                .aria_value(count.clone())
                                .w_full()
                                .h(theme.metrics.pad / 2.)
                                .rounded_full()
                                .overflow_hidden()
                                .bg(theme.secondary)
                                .child(
                                    div()
                                        .h_full()
                                        .w(relative(share))
                                        .rounded_full()
                                        .bg(theme.primary),
                                ),
                        )
                        .child(note("transfer-count", count, cx))
                    })
                    .when_some(limit, |this, limit| {
                        this.child(limited(&service, limit, cx))
                    })
                    .when(slowed, |this| {
                        this.child(note(
                            "transfer-slowed",
                            t!("transfer-slowed", service = &service),
                            cx,
                        ))
                    }),
            )
            .action(self.act("transfer-stop", stop, Transfer::stop, cx).ghost())
            .action(
                self.act("transfer-hide", t!("transfer-hide"), Transfer::hide, cx)
                    .primary(),
            )
    }

    fn review(&self, window: &Window, cx: &mut Context<Self>) -> Modal {
        let transfer = self.transfer.read(cx);
        let title = transfer.title().clone();
        let service = service(transfer.target());
        let tally = transfer.tally();
        let all = transfer.draft().rows().len();
        let single = transfer.keeps_single_copies();
        let limit = transfer
            .playlist_limit()
            .filter(|limit| tally.found > *limit);
        let hidden = transfer.hides_playlist();
        let local = transfer.target().is_some_and(|target| target.local);
        let shown: Vec<usize> = transfer
            .draft()
            .rows()
            .iter()
            .enumerate()
            .filter(|(_, row)| self.shown.holds(row))
            .map(|(at, _)| at)
            .collect();
        let filters = [
            (Shown::All, t!("transfer-all", count = all), all),
            (
                Shown::Only(Standing::Found),
                t!("transfer-found", count = tally.found),
                tally.found,
            ),
            (
                Shown::Only(Standing::Unsure),
                t!("transfer-unsure", count = tally.unsure),
                tally.unsure,
            ),
            (
                Shown::Only(Standing::Missing),
                t!("transfer-missing", count = tally.missing),
                tally.missing,
            ),
            (
                Shown::Only(Standing::LeftOut),
                t!("transfer-left-out", count = tally.left_out),
                tally.left_out,
            ),
        ];
        let filters: Vec<_> = filters
            .into_iter()
            .filter(|(filter, _, count)| *count > 0 || *filter == self.shown)
            .map(|(filter, label, _)| (filter, label))
            .collect();
        let bar = TabBar::segmented(
            "transfer-filter",
            filters,
            self.shown,
            cx.listener(|this, shown: &Shown, _, cx| {
                this.shown = *shown;
                cx.notify();
            }),
        )
        .name(t!("transfer-filter"))
        .max_w_full();
        let row = row_height(cx);
        let room = window.viewport_size().height * LIST_SHARE;
        let height = (row * shown.len().max(FEWEST_ROWS) as f32).min(room);
        let count = shown.len();
        let list = div().w_full().h(height).child(
            Scroller::listing("transfer-rows", &self.scrollbar).child(
                uniform_list(
                    "transfer-rows",
                    count,
                    cx.processor(move |this, range: Range<usize>, _, cx| {
                        range
                            .map(|place| this.row(shown[place], place, count, cx))
                            .collect::<Vec<_>>()
                    }),
                )
                .track_scroll(&self.scroll)
                .size_full(),
            ),
        );
        let privacy = match (local, hidden) {
            (true, _) => None,
            (false, true) => Some(t!("transfer-private")),
            (false, false) => Some(t!("transfer-visibility", service = &service)),
        };
        let unnamed = self.name.read(cx).text().trim().is_empty();
        self.modal(t!("transfer-title"), true, cx)
            .detail(t!("transfer-review", name = &title, service = &service))
            .child(
                Form::new("transfer-form")
                    .field(Field::new(&self.name, cx).label(t!("transfer-name"))),
            )
            .child(bar)
            .child(list)
            .when(tally.unsure > 0, |modal| {
                modal.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            note(
                                "transfer-unsure-note",
                                t!("transfer-unsure-note", count = tally.unsure),
                                cx,
                            )
                            .flex_1()
                            .min_w_0(),
                        )
                        .child(
                            self.act(
                                "transfer-accept-unsure",
                                t!("transfer-accept-unsure"),
                                Transfer::accept_unsure,
                                cx,
                            )
                            .outline()
                            .small(),
                        ),
                )
            })
            .when_some(privacy, |modal, privacy| {
                modal.child(note("transfer-privacy", privacy, cx))
            })
            .when_some(limit, |modal, limit| {
                modal.child(limited(&service, limit, cx))
            })
            .when(single, |modal| {
                modal.child(note("transfer-single", t!("transfer-single"), cx))
            })
            .action(
                self.act("transfer-cancel", t!("common-cancel"), Transfer::finish, cx)
                    .ghost(),
            )
            .action(
                Button::new("transfer-create")
                    .primary()
                    .label(t!("transfer-create", count = limit.unwrap_or(tally.found)))
                    .disabled(tally.found == 0 || unnamed)
                    .on_click(cx.listener(|this, _, _, cx| this.confirm(cx))),
            )
    }

    fn row(&self, at: usize, place: usize, count: usize, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.theme();
        let transfer = self.transfer.read(cx);
        let Some(row) = transfer.draft().rows().get(at) else {
            return div().into_any_element();
        };
        let standing = row.standing();
        let (icon, color) = match standing {
            Standing::Found => ("icons/check.svg", theme.primary),
            Standing::Unsure => ("icons/circle-alert.svg", theme.status_warning),
            Standing::Missing | Standing::LeftOut | Standing::Waiting => {
                ("icons/x.svg", theme.muted_foreground)
            }
        };
        let match_of = row.picked().or_else(|| row.suggestion());
        let theirs = match (standing, match_of) {
            (Standing::Found | Standing::Unsure, Some(candidate)) => song(
                "theirs",
                &candidate.track,
                doubts(candidate),
                standing == Standing::Unsure,
                cx,
            ),
            (Standing::LeftOut, _) => quiet_line(t!("transfer-skipped"), cx),
            _ if row.unchecked() => quiet_line(t!("transfer-unchecked"), cx),
            _ => quiet_line(t!("transfer-nothing"), cx),
        };
        let spoken = match match_of {
            Some(candidate) if matches!(standing, Standing::Found | Standing::Unsure) => {
                format!(
                    "{}, {}. {}, {}",
                    row.track.name,
                    row.track.artists,
                    candidate.track.name,
                    candidate.track.artists
                )
            }
            _ => format!("{}, {}", row.track.name, row.track.artists),
        };
        let mine = song("mine", &row.track, None, false, cx);
        let button = |id: &'static str, icon, tip: &'static str| {
            Button::new((id, at))
                .ghost()
                .small()
                .icon(icon)
                .tooltip(tip)
        };
        let actions = div()
            .flex()
            .flex_none()
            .justify_end()
            .items_center()
            .w(theme.metrics.control_small * 3.)
            .when(standing == Standing::Unsure, |this| {
                this.child(
                    button("transfer-accept", "icons/check.svg", "transfer-accept").on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.change(cx, |transfer, cx| transfer.choose(at, 0, cx))
                        }),
                    ),
                )
            })
            .when(standing != Standing::LeftOut, |this| {
                this.child(
                    button("transfer-other", "icons/search.svg", "transfer-other")
                        .on_click(cx.listener(move |this, _, _, cx| this.pick_for(at, cx))),
                )
            })
            .when(
                matches!(standing, Standing::Found | Standing::Unsure),
                |this| {
                    this.child(
                        button("transfer-leave-out", "icons/x.svg", "transfer-leave-out").on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.change(cx, |transfer, cx| transfer.leave_out(at, cx))
                            }),
                        ),
                    )
                },
            )
            .when(standing == Standing::LeftOut, |this| {
                this.child(
                    button(
                        "transfer-bring-back",
                        "icons/undo-2.svg",
                        "transfer-bring-back",
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.change(cx, |transfer, cx| transfer.take_back(at, cx))
                    })),
                )
            });
        div()
            .id(("transfer-row", at))
            .role(Role::ListItem)
            .aria_label(SharedString::from(spoken))
            .aria_position_in_set(place + 1)
            .aria_size_of_set(count)
            .flex()
            .items_center()
            .w_full()
            .h(row_height(cx))
            .gap_3()
            .child(
                svg()
                    .flex_none()
                    .path(icons::path(icon))
                    .size(theme.text(Text::Body))
                    .text_color(color),
            )
            .child(mine)
            .child(theirs)
            .child(actions)
            .into_any_element()
    }

    fn picker(&self, at: usize, window: &Window, cx: &mut Context<Self>) -> Option<Modal> {
        let transfer = self.transfer.read(cx);
        let row = transfer.draft().rows().get(at)?;
        let seeking = transfer.seeking(at);
        let empty = transfer.sought_in_vain();
        let detail = format!(
            "{} {BULLET} {}",
            row.track.artists,
            clock(row.track.duration)
        );
        let title = t!("transfer-picker", name = row.track.name.as_str());
        let chosen = row.picked().and_then(|picked| picked.track.id.clone());
        let picks: Vec<Candidate> = row.picks().to_vec();
        let count = picks.len();
        let rows = picks
            .into_iter()
            .enumerate()
            .map(|(pick, candidate)| {
                let current = chosen.is_some() && candidate.track.id == chosen;
                let spoken = format!("{}, {}", candidate.track.name, candidate.track.artists);
                div()
                    .id(("transfer-pick", pick))
                    .role(Role::ListItem)
                    .aria_label(SharedString::from(spoken))
                    .aria_position_in_set(pick + 1)
                    .aria_size_of_set(count)
                    .flex()
                    .items_center()
                    .w_full()
                    .h(row_height(cx))
                    .gap_3()
                    .child(song(
                        "pick",
                        &candidate.track,
                        doubts(&candidate),
                        false,
                        cx,
                    ))
                    .child(
                        Button::new(("transfer-choose-this", pick))
                            .outline()
                            .small()
                            .label(match current {
                                true => t!("transfer-chosen"),
                                false => t!("transfer-choose-this"),
                            })
                            .selected(current)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.picking = None;
                                this.change(cx, |transfer, cx| transfer.choose(at, pick, cx));
                            })),
                    )
            })
            .collect::<Vec<_>>();
        let room = window.viewport_size().height * LIST_SHARE;
        Some(
            self.modal(title, true, cx)
                .detail(detail)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().flex_1().min_w_0().child(self.query.clone()))
                        .child(
                            Button::new("transfer-search")
                                .outline()
                                .label(t!("transfer-search"))
                                .disabled(seeking || self.query.read(cx).text().trim().is_empty())
                                .on_click(cx.listener(|this, _, _, cx| this.seek(cx))),
                        )
                        .when(seeking, |this| this.child(Spinner::new("transfer-seeking"))),
                )
                .when(empty || (count == 0 && !seeking), |modal| {
                    modal.child(note(
                        "transfer-search-empty",
                        t!("transfer-search-empty"),
                        cx,
                    ))
                })
                .child(
                    div()
                        .id("transfer-picks")
                        .role(Role::List)
                        .aria_label(t!("transfer-choices"))
                        .flex()
                        .flex_col()
                        .max_h(room)
                        .overflow_y_scroll()
                        .children(rows),
                )
                .action(
                    Button::new("transfer-back")
                        .ghost()
                        .label(t!("transfer-back"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.picking = None;
                            cx.notify();
                        })),
                )
                .on_submit(cx.listener(|this, _, _, cx| this.seek(cx))),
        )
    }

    fn paused(&self, problem: TransferProblem, cx: &mut Context<Self>) -> Modal {
        let transfer = self.transfer.read(cx);
        let service = service(transfer.troubled(cx).as_ref());
        let copying = transfer.copying();
        let (done, all) = transfer.progress();
        let name = transfer.playlist_name();
        let detail = transfer.detail().cloned();
        let said = match problem {
            TransferProblem::Busy => t!("transfer-paused-busy", service = &service),
            TransferProblem::Offline => t!("transfer-paused-offline", service = &service),
            TransferProblem::SignedOut => t!("transfer-paused-signed-out", service = &service),
            TransferProblem::Refused => t!("transfer-paused-refused", service = &service),
            TransferProblem::Empty => t!("transfer-paused-empty"),
            TransferProblem::Stopped => t!("transfer-paused-stopped"),
            TransferProblem::Interrupted => t!("transfer-paused-interrupted"),
        };
        let end = match copying {
            true => t!("transfer-end"),
            false => t!("common-cancel"),
        };
        self.modal(t!("transfer-title"), false, cx)
            .child(Label::new(said).status("transfer-paused"))
            .when(copying, |modal| {
                modal.child(note(
                    "transfer-kept",
                    t!("transfer-kept", done = done, all = all, name = &name),
                    cx,
                ))
            })
            .when_some(
                detail.filter(|_| problem == TransferProblem::Refused),
                |modal, detail| modal.child(note("transfer-detail", detail, cx)),
            )
            .action(self.act("transfer-end", end, Transfer::finish, cx).ghost())
            .when(problem != TransferProblem::Empty, |modal| {
                modal.action(
                    self.act(
                        "transfer-continue",
                        t!("transfer-continue"),
                        Transfer::resume,
                        cx,
                    )
                    .primary(),
                )
            })
    }

    fn done(&self, summary: &TransferSummary, cx: &mut Context<Self>) -> Modal {
        let transfer = self.transfer.read(cx);
        let service = service(transfer.target());
        let name = transfer.playlist_name();
        let page = transfer.target_page(cx);
        let refused = (!summary.refused.is_empty()).then(|| {
            let songs = summary
                .refused
                .iter()
                .take(NAMED)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ");
            match summary.refused.len().saturating_sub(NAMED) {
                0 => t!("transfer-refused", service = &service, songs = &songs),
                more => t!(
                    "transfer-refused-more",
                    service = &service,
                    songs = &songs,
                    count = more
                ),
            }
        });
        let open = page.map(|page| {
            Button::new("transfer-open")
                .primary()
                .label(t!("transfer-open"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.change(cx, |transfer, cx| transfer.finish(cx));
                    if let Target::Playlist(id) = page.clone() {
                        navigate(Destination::Playlist(id), cx);
                    }
                }))
        });
        self.modal(t!("transfer-title"), false, cx)
            .child(
                Label::new(t!(
                    "transfer-done",
                    count = summary.added,
                    name = &name,
                    service = &service
                ))
                .status("transfer-done"),
            )
            .when_some(refused, |modal, refused| {
                modal.child(note("transfer-refused", refused, cx))
            })
            .when(summary.short > 0, |modal| {
                modal.child(note(
                    "transfer-short",
                    t!("transfer-short", count = summary.short, service = &service),
                    cx,
                ))
            })
            .when(summary.exposed, |modal| {
                modal.child(note(
                    "transfer-exposed",
                    t!("transfer-exposed", service = &service),
                    cx,
                ))
            })
            .action(
                self.act("transfer-close", t!("common-dismiss"), Transfer::finish, cx)
                    .ghost(),
            )
            .when_some(open, Modal::action)
    }
}

impl Overlay for TransferWindow {
    fn open(&self, _: &Window, cx: &App) -> bool {
        self.transfer.read(cx).shown()
    }
}

impl Render for TransferWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let transfer = self.transfer.read(cx);
        let stage = transfer.stage().filter(|_| transfer.shown()).cloned();
        let Some(stage) = stage else {
            self.focus.leave(window, cx);
            return div().into_any_element();
        };
        self.focus.enter(window, cx);
        let modal = match &stage {
            TransferStage::Choosing => self.choosing(cx),
            TransferStage::Opening | TransferStage::Looking | TransferStage::Copying => {
                self.working(&stage, cx)
            }
            TransferStage::Review => {
                match self.picking.and_then(|row| self.picker(row, window, cx)) {
                    Some(picker) => picker,
                    None => self.review(window, cx),
                }
            }
            TransferStage::Paused(problem) => self.paused(*problem, cx),
            TransferStage::Done(summary) => self.done(summary, cx),
        };
        modal.into_any_element()
    }
}

fn service(target: Option<&TransferTarget>) -> SharedString {
    match target {
        Some(target) if target.local => t!("common-local-files"),
        Some(target) => target.name.clone(),
        None => SharedString::default(),
    }
}

fn row_height(cx: &App) -> gpui::Pixels {
    let theme = cx.theme();
    (theme.text(Text::Body) + theme.text(Text::Small)) * LEADING + theme.metrics.pad
}

fn note(id: &'static str, text: SharedString, cx: &App) -> ui::SpokenLabel {
    let theme = cx.theme();
    Label::new(text)
        .spoken(id)
        .text_size(theme.text(Text::Small))
        .text_color(theme.muted_foreground)
}

fn limited(service: &SharedString, limit: usize, cx: &App) -> ui::SpokenLabel {
    let said = t!("transfer-limit", service = service, count = limit);
    note("transfer-limit", said, cx)
}

fn quiet_line(text: SharedString, cx: &App) -> AnyElement {
    div()
        .flex_1()
        .min_w_0()
        .truncate()
        .text_color(cx.theme().muted_foreground)
        .child(text)
        .into_any_element()
}

fn doubts(candidate: &Candidate) -> Option<SharedString> {
    let said: Vec<SharedString> = candidate
        .doubts
        .iter()
        .map(|doubt| match doubt {
            Doubt::Title => t!("transfer-doubt-title"),
            Doubt::Artist => t!("transfer-doubt-artist"),
            Doubt::Guest => t!("transfer-doubt-guest"),
            Doubt::Version => t!("transfer-doubt-version"),
            Doubt::Length => t!("transfer-doubt-length"),
            Doubt::Explicit => t!("transfer-doubt-explicit"),
        })
        .collect();
    (!said.is_empty()).then(|| said.join(", ").into())
}

fn song(
    id: &'static str,
    track: &Track,
    doubts: Option<SharedString>,
    muted: bool,
    cx: &App,
) -> AnyElement {
    let theme = *cx.theme();
    let about = std::iter::once(track.artists.to_string())
        .chain([clock(track.duration).to_string()])
        .chain(doubts.map(|doubts| doubts.to_string()))
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(&format!(" {BULLET} "));
    div()
        .id(id)
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .line_height(relative(LEADING))
        .child(
            div()
                .truncate()
                .when(muted, |this| this.text_color(theme.muted_foreground))
                .child(ClippedText::new("title", track.name.clone())),
        )
        .child(
            div()
                .truncate()
                .text_size(theme.text(Text::Small))
                .text_color(theme.muted_foreground)
                .child(ClippedText::new("about", about)),
        )
        .into_any_element()
}
