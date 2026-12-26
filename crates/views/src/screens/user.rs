use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{AnyElement, Context, Entity, Render, ScrollHandle, SharedString, Window, div};
use i18n::t;
use router::{Destination, navigate};
use state::{Playback, Profile, Shelf, Sonora};
use ui::{ActiveTheme as _, Button, Card, Label, Scrollbar, Steady};

use crate::chrome::Chrome;
use crate::shared::album_grid::CardGrid;
use crate::shared::cards;
use crate::shared::format;
use crate::shared::hero::{HeroMetaStrip, PageHero};
use crate::shared::page::Page;
use crate::shared::trouble;

const FALLBACK: &str = "icons/user.svg";
const PENDING: usize = 6;

pub(crate) struct UserView {
    profile: Entity<Profile>,
    playback: Entity<Playback>,
    scrollbar: Entity<Scrollbar>,
    shown: Option<String>,
    width: Steady,
}

impl UserView {
    pub(crate) fn new(
        profile: Entity<Profile>,
        playback: Entity<Playback>,
        cx: &mut Context<Self>,
    ) -> Self {
        let id = cx.entity_id();

        cx.observe(&profile, |this, profile, cx| {
            let shown = profile.read(cx).id().map(str::to_owned);
            if this.shown != shown {
                this.shown = shown;
                this.scrollbar
                    .read(cx)
                    .scroll()
                    .set_offset(gpui::Point::default());
            }
            cx.notify();
        })
        .detach();
        cx.observe(&playback, |_, _, cx| cx.notify()).detach();
        let follows = Sonora::global(cx).follows.clone();
        cx.observe(&follows, |_, _, cx| cx.notify()).detach();

        let chrome = Chrome::entity(cx);
        cx.observe(&chrome, |_, _, cx| cx.notify()).detach();

        Self {
            profile,
            playback,
            scrollbar: cx.new(|_| Scrollbar::new(ScrollHandle::new()).watching(id)),
            shown: None,
            width: Steady::default(),
        }
    }

    fn own(&self, cx: &Context<Self>) -> bool {
        let session = Sonora::global(cx).session.read(cx);
        let shown = self.profile.read(cx).id();
        shown.is_some() && shown == session.own_page()
    }

    fn follow_button(&self, cx: &Context<Self>) -> Option<Button> {
        let profile = self.profile.read(cx);
        let id = profile.id()?.to_owned();
        let name = profile.user()?.name.clone();
        let follows = Sonora::global(cx).follows.clone();
        let following = follows.read(cx).following(&id, cx)?;

        let button = Button::new("user-follow")
            .outline()
            .toggled(following)
            .reserve([t!("user-follow"), t!("user-followed")]);
        Some(
            match following {
                true => button
                    .icon("icons/heart-filled.svg")
                    .label(t!("user-followed"))
                    .tooltip("user-unfollow")
                    .tint(cx.theme().primary),
                false => button.icon("icons/heart.svg").label(t!("user-follow")),
            }
            .on_click(move |_, _, cx| {
                follows.update(cx, |follows, cx| follows.set(&id, &name, !following, cx));
            }),
        )
    }

    fn header(&self, cx: &Context<Self>) -> impl IntoElement {
        let profile = self.profile.read(cx);
        let user = profile.user();
        let followers = profile.id().zip(user).and_then(|(id, user)| {
            let follows = Sonora::global(cx).follows.read(cx);
            follows.followers(id, user, cx)
        });
        let title = user
            .map(|user| SharedString::from(user.name.clone()))
            .or_else(|| profile.id().map(|id| SharedString::from(id.to_owned())))
            .unwrap_or_default();

        let mut strip = HeroMetaStrip::new();
        if let Some(followers) = followers {
            let value = format::count(followers);
            strip = strip.text(t!("user-followers", count = followers, value = &value));
        }
        if let Some(following) = user.and_then(|user| user.following) {
            let value = format::count(following);
            strip = strip.text(t!("user-following", count = following, value = &value));
        }

        PageHero::new("user-hero", title)
            .pending(user.is_none() && profile.is_loading())
            .cover(user.and_then(|user| user.avatar.clone()))
            .circle()
            .fallback(FALLBACK)
            .eyebrow(t!("user-eyebrow"))
            .meta(strip)
            .when_some(self.follow_button(cx), PageHero::action)
            .when(self.own(cx), |hero| {
                hero.action(
                    Button::new("user-statistics")
                        .outline()
                        .icon("icons/chart-column.svg")
                        .label(t!("statistics-title"))
                        .on_click(|_, _, cx| navigate(Destination::Statistics, cx)),
                )
            })
    }

    fn playlists(&self, window: &Window, cx: &Context<Self>) -> impl IntoElement {
        let profile = self.profile.read(cx);
        let loading = profile.is_loading();
        let listed = profile.playlists();
        let layout = CardGrid::layout(self.width.get(), window, cx);

        let total = listed.len();
        let cards = match loading {
            true => (0..PENDING)
                .map(|place| {
                    Card::skeleton(("user-pending", place))
                        .tile(layout.card)
                        .into_any_element()
                })
                .collect(),
            false => listed
                .iter()
                .enumerate()
                .map(|(place, playlist)| {
                    let id = SharedString::from(format!("user-playlist-{}", playlist.id));
                    let card = cards::playlist_card(id, playlist, &self.playback, cx)
                        .tile(layout.card)
                        .flat()
                        .aria_position_in_set(place + 1)
                        .aria_size_of_set(total);
                    ui::held(("user-playlist-card", place), card).into_any_element()
                })
                .collect::<Vec<_>>(),
        };
        let empty = cards.is_empty();

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child({
                let label = t!("user-playlists");
                Label::new(label)
                    .title()
                    .heading("user-playlists-heading", 2)
            })
            .when(empty, |this| {
                this.child(
                    Label::new(t!("user-playlists-empty"))
                        .vacant()
                        .status("user-playlists-empty"),
                )
            })
            .when(!empty, |this| {
                this.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .w_full()
                        .gap_x(layout.gap)
                        .gap_y_6()
                        .children(cards),
                )
            })
    }
}

impl UserView {
    /// The page a profile that did not load shows instead of its header and playlists. Opening
    /// the same profile again is the retry, since a failed load leaves the page empty.
    fn failure(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let id = self.profile.read(cx).id()?.to_owned();
        let reason = match trouble::unreachable(Shelf::Streaming, cx) {
            true => None,
            false => Some(self.profile.read(cx).error()?.to_owned()),
        };
        let profile = self.profile.clone();

        Some(
            trouble::lost(
                "user-lost",
                t!("trouble-not-loaded"),
                reason.as_deref(),
                move |_, _, cx| {
                    let id = id.clone();
                    profile.update(cx, |profile, cx| profile.open(&id, cx));
                },
                cx,
            )
            .size_full()
            .into_any_element(),
        )
    }
}

impl Render for UserView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(failure) = self.failure(cx) {
            return div()
                .id("user-failure")
                .role(Role::Alert)
                .flex()
                .flex_col()
                .size_full()
                .child(failure)
                .into_any_element();
        }

        let theme = *cx.theme();
        let pad = theme.metrics.inset;
        let room = Page::content_width(window, pad * 2., cx);
        self.width.follow(room);

        div()
            .flex()
            .flex_col()
            .size_full()
            .child(
                Page::new("user-page", &self.scrollbar)
                    .hold()
                    .side(pad)
                    .py(pad)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_8()
                            .child(self.header(cx))
                            .child(self.playlists(window, cx)),
                    ),
            )
            .into_any_element()
    }
}
