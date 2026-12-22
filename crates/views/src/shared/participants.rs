//! The people who share a playlist: the line of their faces and names under its title, and the
//! window that lists every one of them, narrows the page to what one added and leaves a playlist
//! of someone else's.

use std::sync::Arc;

use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Entity, Global, Hsla, Pixels, Render, SharedString, Window, div, px,
    relative,
};
use i18n::t;
use music::{Contributor, Departure, ItemId, MediaKind, MemberRole, Participants, PlaylistMember};
use router::navigate;
use state::{Detail, LeaveSettled, Outcome, PlaylistMembers, Shelf, Sonora, Toasts};
use ui::{
    ActiveTheme as _, Button, ClippedText, Glowing as _, LEADING, Label, Modal, ModalFocus, Perch,
    Skeleton, Text, Tipped as _, snapped,
};

use crate::chrome::jam;
use crate::shared::cells;
use crate::shared::confirm::{Confirm, Kind};
use crate::shared::overlay::Overlay;
use crate::shared::person_row::person_row;
use crate::shared::tracks::PickPerson;
use crate::shared::trouble;

/// How many faces the line under a title stacks, how large they are beside its text and how much
/// of a face the next one covers.
const FACES: usize = 4;
const FACE: f32 = 1.6;
const OVERLAP: f32 = 0.3;
/// How thick the ring that parts one face from the one under it is.
const RING: Pixels = px(1.5);
/// How many covers wide the window is.
const WIDTH: f32 = 3.;
/// How many rows stand in for the people while they are read.
const PENDING: usize = 3;
const PENDING_NAME: Pixels = px(140.);

/// Who shares the playlist `detail` shows, as far as its rows tell: its owner, then whoever
/// added tracks to it, the most first. It is empty for a playlist nobody else takes part in.
pub(crate) fn sharers(detail: &Detail) -> Vec<Arc<Contributor>> {
    let owner = detail.header().and_then(|header| header.owner.as_ref());
    let adders = detail
        .tracks()
        .iter()
        .filter_map(|track| track.meta.added_by.as_ref());
    ranked(owner, adders)
}

fn ranked<'a>(
    owner: Option<&Contributor>,
    adders: impl Iterator<Item = &'a Arc<Contributor>>,
) -> Vec<Arc<Contributor>> {
    let mut found: Vec<(Arc<Contributor>, usize)> = Vec::new();
    for adder in adders {
        match found.iter_mut().find(|(known, _)| known.id == adder.id) {
            Some((_, added)) => *added += 1,
            None => found.push((adder.clone(), 1)),
        }
    }
    if found.is_empty() {
        return Vec::new();
    }
    let owns = |person: &Contributor| owner.is_some_and(|owner| owner.id == person.id);
    // an owner who added nothing takes part all the same
    if let Some(owner) = owner
        && !found.iter().any(|(person, _)| owns(person))
    {
        found.push((Arc::new(owner.clone()), 0));
    }
    found.sort_by_key(|(person, added)| (!owns(person), std::cmp::Reverse(*added)));
    found.into_iter().map(|(person, _)| person).collect()
}

/// The faces and the names of the people who share a playlist, on one line of its hero. Given
/// something to open it is a button.
#[derive(IntoElement)]
pub(crate) struct PeopleLine {
    people: Vec<Arc<Contributor>>,
    open: Option<Open>,
}

type Open = Box<dyn Fn(&mut Window, &mut App)>;

impl PeopleLine {
    pub(crate) fn new(people: Vec<Arc<Contributor>>) -> Self {
        Self { people, open: None }
    }

    pub(crate) fn on_open(mut self, open: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.open = Some(Box::new(open));
        self
    }
}

impl RenderOnce for PeopleLine {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let text = theme.text(Text::Small);
        let size = snapped(text * FACE, window);
        let names = names(&self.people);
        // The faces stand taller than the line they are on and hand the difference back, so the
        // hero keeps the height its text gives it.
        let outer = size + snapped(RING, window) * 2.;
        let spill = ((outer - window.pixel_snap(text * LEADING)) / 2.).max(Pixels::ZERO);
        let line = div()
            .id("playlist-people")
            .flex()
            .items_center()
            .gap_1p5()
            .my(-spill)
            .child(stack(&self.people, size, theme.background, window))
            .child(names.clone());
        match self.open {
            Some(open) => line
                .role(Role::Button)
                .aria_label(names)
                .aria_description(t!("participants-open"))
                .cursor_pointer()
                .hover(|style| style.underline())
                .tip("participants-open", Perch::Below)
                .on_click(move |_, window, cx| open(window, cx)),
            None => line.role(Role::Label).aria_value(names),
        }
    }
}

/// The names of the first two people and how many more there are.
fn names(people: &[Arc<Contributor>]) -> SharedString {
    match people {
        [] => SharedString::default(),
        [only] => SharedString::from(only.name.clone()),
        [first, second] => t!(
            "participants-two",
            first = first.name.as_str(),
            second = second.name.as_str()
        ),
        [first, second, rest @ ..] => t!(
            "participants-more",
            first = first.name.as_str(),
            second = second.name.as_str(),
            others = rest.len()
        ),
    }
}

/// The first faces of `people`, each `size` across and partly over the one before it, ringed in
/// `ring`, the colour behind them. They are placed by hand, since flex layout leaves a negative
/// margin out of its width.
fn stack(
    people: &[Arc<Contributor>],
    size: Pixels,
    ring: Hsla,
    window: &Window,
) -> impl IntoElement {
    let border = snapped(RING, window);
    let outer = size + border * 2.;
    let pitch = snapped(outer - size * OVERLAP, window);
    let shown = people.len().min(FACES);
    div()
        .relative()
        .flex_none()
        .h(outer)
        .w(outer + pitch * shown.saturating_sub(1) as f32)
        .children(people.iter().take(FACES).enumerate().map(|(at, person)| {
            div()
                .absolute()
                .top_0()
                .left(pitch * at as f32)
                .size(outer)
                .rounded_full()
                .border(border)
                .border_color(ring)
                .child(jam::adder_face(person, size))
        }))
}

/// The playlist the window is open for.
#[derive(Clone)]
struct Subject {
    playlist: ItemId,
    name: SharedString,
}

/// The window that lists the people of a playlist. It is one window-wide entity, drawn by the
/// root over whichever shell is up. `state::PlaylistMembers` reads the people and leaves.
pub(crate) struct ParticipantsWindow {
    subject: Option<Subject>,
    /// Narrows the playlist's page to what one of them added.
    pick: Option<PickPerson>,
    /// The name of the playlist being left, for the toast that says how it went.
    leaving: SharedString,
    members: Entity<PlaylistMembers>,
    focus: ModalFocus,
}

struct Installed(Entity<ParticipantsWindow>);

impl Global for Installed {}

impl ParticipantsWindow {
    pub(crate) fn entity(cx: &mut App) -> Entity<Self> {
        if cx.try_global::<Installed>().is_none() {
            let members = Sonora::global(cx).playlist_members.clone();
            let window = cx.new(|cx| {
                cx.observe(&members, |this: &mut Self, members, cx| {
                    // The people go once the account signs out or the playlist is left.
                    let held = members.read(cx).playlist().cloned();
                    if this.subject.as_ref().map(|subject| &subject.playlist) != held.as_ref() {
                        this.subject = None;
                        this.pick = None;
                    }
                    cx.notify();
                })
                .detach();
                cx.subscribe(
                    &members,
                    |this: &mut Self, _, settled: &LeaveSettled, cx| {
                        let name = std::mem::take(&mut this.leaving);
                        let (outcome, key) = said(&settled.outcome);
                        Toasts::about(outcome, key, name, cx);
                    },
                )
                .detach();
                Self {
                    subject: None,
                    pick: None,
                    leaving: SharedString::default(),
                    members,
                    focus: ModalFocus::new(cx),
                }
            });
            cx.set_global(Installed(window));
        }
        cx.global::<Installed>().0.clone()
    }

    /// Whether anything can tell who takes part in `playlist`, and so whether to offer the
    /// window.
    pub(crate) fn offered(playlist: &ItemId, cx: &App) -> bool {
        Sonora::global(cx)
            .playlist_members
            .read(cx)
            .available(playlist, cx)
    }

    /// Opens the window on the people of `playlist`, called `name`. `pick` runs with the one the
    /// listener picks to see only their tracks.
    pub(crate) fn open(
        playlist: ItemId,
        name: SharedString,
        pick: PickPerson,
        window: &mut Window,
        cx: &mut App,
    ) {
        Self::entity(cx).update(cx, |this, cx| {
            // people read before stay up while they are read again, since tracks come and go
            this.members.update(cx, |members, cx| {
                match members.playlist() == Some(&playlist) {
                    true => members.reload(cx),
                    false => members.open(&playlist, cx),
                }
            });
            this.focus.take_own(window, cx);
            this.subject = Some(Subject { playlist, name });
            this.pick = Some(pick);
            cx.notify();
        });
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.subject = None;
        self.pick = None;
        self.focus.release(window, cx);
        cx.notify();
    }

    /// Asks before leaving the playlist, since only a new invitation brings the listener back.
    fn ask_to_leave(&mut self, cx: &mut Context<Self>) {
        let Some(subject) = self.subject.clone() else {
            return;
        };
        let this = cx.entity();
        Confirm::ask(
            Kind::LeavePlaylist(subject.name.clone()),
            move |cx| {
                this.update(cx, |this, cx| {
                    let started = this
                        .members
                        .update(cx, |members, cx| members.leave(&subject.playlist, cx));
                    match started {
                        true => this.leaving = subject.name,
                        false => Toasts::about(
                            Outcome::Failed,
                            "toast-playlist-leave-failed",
                            subject.name,
                            cx,
                        ),
                    }
                    cx.notify();
                });
            },
            cx,
        );
    }

    /// The way out of someone else's playlist: leaving it, or its page on the service where
    /// leaving it is not offered here. The listener's own playlist has none.
    fn way_out(
        &self,
        subject: &Subject,
        found: &Participants,
        cx: &mut Context<Self>,
    ) -> Option<Button> {
        let members = self.members.read(cx);
        if members.can_leave(&subject.playlist, cx) {
            let leaving = members.leaving().is_some();
            return Some(
                Button::new("leave-playlist")
                    .ghost()
                    .icon("icons/log-out.svg")
                    .label(t!("playlist-leave"))
                    .disabled(leaving)
                    .on_click(cx.listener(|this, _, _, cx| this.ask_to_leave(cx))),
            );
        }
        let joined = found
            .people
            .iter()
            .any(|member| member.me && member.role != MemberRole::Owner);
        if !joined {
            return None;
        }
        let session = Sonora::global(cx).session.read(cx);
        let service = session.provider_name()?;
        let link = session
            .client_of(Shelf::of(&subject.playlist))?
            .share_url(MediaKind::Playlist, subject.playlist.as_str())?;
        Some(
            Button::new("open-playlist-elsewhere")
                .ghost()
                .icon("icons/external-link.svg")
                .label(t!("participants-open-in", service = service))
                .on_click(move |_, _, cx| cx.open_url(&link)),
        )
    }

    /// One person: their face, their name and role, how much they added and the way to their
    /// profile. A press shows only their tracks.
    fn row(
        &self,
        member: &PlaylistMember,
        place: usize,
        count: usize,
        shelf: Shelf,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.theme();
        let person = Arc::new(member.person.clone());
        let name = match member.me {
            true => t!("participants-you", name = person.name.as_str()),
            false => SharedString::from(person.name.clone()),
        };
        let role = role_key(member).map(|key| i18n::lookup(key, None));
        let added = t!("participants-added", count = member.added);
        let spoken = role
            .iter()
            .chain([&added])
            .map(|part| part.as_ref())
            .collect::<Vec<_>>()
            .join(", ");
        let id = SharedString::from(format!("participant-{}", person.id));
        let profile = cells::account(person.id.clone(), shelf, cx);

        let row = person_row(id, cx)
            .aria_label(name.clone())
            .aria_description(SharedString::from(spoken))
            .aria_position_in_set(place + 1)
            .aria_size_of_set(count)
            .child(
                div()
                    .flex_none()
                    .child(jam::adder_face(&person, theme.metrics.field)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .line_height(relative(LEADING))
                    .child(div().truncate().child(ClippedText::new("name", name)))
                    .children(role.map(|role| {
                        div()
                            .truncate()
                            .text_size(theme.text(Text::Small))
                            .text_color(theme.muted_foreground)
                            .child(role)
                    })),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(theme.text(Text::Small))
                    .text_color(theme.muted_foreground)
                    .child(added),
            )
            .child(
                Button::new(("participant-profile", place))
                    .ghost()
                    .small()
                    .icon("icons/user-round.svg")
                    .tooltip("participants-profile")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.close(window, cx);
                        navigate(profile.clone(), cx);
                    })),
            );
        // nobody's list of nothing is worth showing
        let Some(pick) = self.pick.clone().filter(|_| member.added > 0) else {
            return row.role(Role::ListItem).into_any_element();
        };
        let only = t!("list-person-only", name = person.name.as_str());
        row.role(Role::Button)
            .cursor_pointer()
            .tip_label(only, Perch::Above)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.close(window, cx);
                pick(person.clone(), cx);
            }))
            .glowed(theme.secondary_hover)
            .into_any_element()
    }

    /// The people as rows, stepped out so their faces line up with the title above them.
    fn list(&self, subject: &Subject, found: &Participants, cx: &mut Context<Self>) -> AnyElement {
        let pad = cx.theme().metrics.pad;
        let muted = cx.theme().muted_foreground;
        let small = cx.theme().text(Text::Small);
        let shelf = Shelf::of(&subject.playlist);
        let count = found.people.len();
        let rows = found
            .people
            .iter()
            .enumerate()
            .map(|(place, member)| self.row(member, place, count, shelf, cx))
            .collect::<Vec<_>>();
        div()
            .flex()
            .flex_col()
            .gap(pad)
            .child(
                div()
                    .id("participants-list")
                    .role(Role::List)
                    .aria_label(t!("participants-title"))
                    .flex()
                    .flex_col()
                    .mx(-pad)
                    .children(rows),
            )
            .when(!found.complete, |this| {
                this.child(
                    Label::new(t!("participants-incomplete"))
                        .spoken("participants-incomplete")
                        .text_size(small)
                        .text_color(muted),
                )
            })
            .into_any_element()
    }

    /// Rows standing in for the people while they are read.
    fn pending(&self, cx: &App) -> AnyElement {
        let theme = *cx.theme();
        div()
            .flex()
            .flex_col()
            .children((0..PENDING).map(|row| {
                div()
                    .id(("participant-pending", row))
                    .flex()
                    .items_center()
                    .gap_3()
                    .py(theme.metrics.pad / 2.)
                    .child(
                        Skeleton::new()
                            .circle()
                            .flex_none()
                            .size(theme.metrics.field),
                    )
                    .child(Skeleton::new().w(PENDING_NAME).h(theme.metrics.pad * 1.5))
            }))
            .into_any_element()
    }
}

impl Overlay for ParticipantsWindow {
    fn open(&self, _: &Window, _: &App) -> bool {
        self.subject.is_some()
    }
}

impl Render for ParticipantsWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(subject) = self.subject.clone() else {
            self.focus.leave(window, cx);
            return div().into_any_element();
        };
        let width = cx.theme().metrics.cover * WIDTH;
        let found = self.members.read(cx).participants().cloned();
        let error = self.members.read(cx).error().map(str::to_owned);
        let way_out = found
            .as_ref()
            .and_then(|found| self.way_out(&subject, found, cx));
        let body = match (&found, error) {
            (Some(found), _) => self.list(&subject, found, cx),
            (None, Some(reason)) => {
                let members = self.members.clone();
                trouble::lost(
                    "participants-lost",
                    t!("trouble-not-loaded"),
                    Some(&reason),
                    move |_, _, cx| members.update(cx, |members, cx| members.reload(cx)),
                    cx,
                )
                .compact()
                .into_any_element()
            }
            (None, None) => self.pending(cx),
        };

        Modal::new("participants", t!("participants-title"))
            .detail(subject.name)
            .focus(self.focus.handle())
            .close_button()
            .w(width)
            .child(body)
            .when_some(way_out, Modal::action)
            .on_dismiss(cx.listener(|this, _, window, cx| this.close(window, cx)))
            .into_any_element()
    }
}

/// The Fluent key of what someone is to the playlist. Someone the service no longer names is
/// still a contributor while their tracks are there, and unnamed otherwise.
fn role_key(member: &PlaylistMember) -> Option<&'static str> {
    match member.role {
        MemberRole::Owner => Some("participants-creator"),
        MemberRole::Contributor => Some("participants-contributor"),
        MemberRole::Viewer => Some("participants-viewer"),
        MemberRole::Unknown if member.added > 0 => Some("participants-contributor"),
        MemberRole::Unknown => None,
    }
}

/// What a toast says about how leaving a playlist went.
fn said(outcome: &Result<Departure, String>) -> (Outcome, &'static str) {
    match outcome {
        Ok(Departure::Left) => (Outcome::Done, "toast-playlist-left"),
        Ok(Departure::Unconfirmed) => (Outcome::Info, "toast-playlist-leave-unconfirmed"),
        Ok(Departure::Owned | Departure::NotAllowed) => {
            (Outcome::Failed, "toast-playlist-leave-refused")
        }
        Err(_) => (Outcome::Failed, "toast-playlist-leave-failed"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(id: &str) -> Arc<Contributor> {
        Arc::new(Contributor::unnamed(id))
    }

    fn ids(people: &[Arc<Contributor>]) -> Vec<&str> {
        people.iter().map(|person| person.id.as_str()).collect()
    }

    #[test]
    fn the_owner_leads_and_the_rest_follow_by_what_they_added() {
        let owner = Contributor::unnamed("ann");
        let adders = ["bob", "eve", "eve", "ann"].map(person);
        assert_eq!(
            ids(&ranked(Some(&owner), adders.iter())),
            ["ann", "eve", "bob"]
        );
    }

    #[test]
    fn an_owner_who_added_nothing_is_still_among_them() {
        let owner = Contributor::unnamed("ann");
        let adders = [person("bob")];
        assert_eq!(ids(&ranked(Some(&owner), adders.iter())), ["ann", "bob"]);
        assert!(ranked(Some(&owner), [].iter()).is_empty());
    }

    #[test]
    fn someone_no_longer_named_is_a_contributor_only_with_tracks_there() {
        let member = |role, added| PlaylistMember {
            role,
            added,
            ..PlaylistMember::default()
        };
        let contributor = Some("participants-contributor");
        assert_eq!(role_key(&member(MemberRole::Unknown, 2)), contributor);
        assert_eq!(role_key(&member(MemberRole::Unknown, 0)), None);
    }
}
