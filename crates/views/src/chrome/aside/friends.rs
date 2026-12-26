use std::time::{SystemTime, UNIX_EPOCH};

use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Entity, FontWeight, MouseButton, Pixels, Render, SharedString,
    Window, div, px, relative, svg,
};
use i18n::t;
use music::{FriendActivity, FriendContext, MediaKind};
use router::{Destination, navigate};
use state::{Friends, FriendsWatch, Network, Playback, Shelf, Sonora};
use ui::{
    ActiveTheme as _, Button, ClippedText, Glowing as _, InlineLink, InlineLinks, STACKED_LEADING,
    Scrollbar, Scroller, Separator, Skeleton, Tails as _, Text, Vacancy,
};

use super::PanelHeader;
use crate::chrome::comments::age;
use crate::chrome::{Chrome, jam, row_radius};
use crate::shared::artist_links::ArtistLinks as _;
use crate::shared::menus::{CardMenu, Item};
use crate::shared::{cells, trouble};

const FACE: Pixels = px(48.);
const FADE: Pixels = px(20.);
const PLACES: usize = 6;

pub(crate) struct FriendsPanel {
    friends: Entity<Friends>,
    playback: Entity<Playback>,
    scrollbar: Entity<Scrollbar>,
    watch: Option<FriendsWatch>,
}

impl FriendsPanel {
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        let sonora = Sonora::global(cx);
        let (friends, playback) = (sonora.friends.clone(), sonora.playback.clone());
        cx.observe(&friends, |_, _, cx| cx.notify()).detach();
        cx.observe(&Network::global(cx), |_, _, cx| cx.notify())
            .detach();
        let me = cx.entity_id();
        Self {
            friends,
            playback,
            scrollbar: cx.new(|_| Scrollbar::inset().watching(me)),
            watch: None,
        }
    }

    pub(crate) fn set_shown(&mut self, shown: bool, cx: &mut Context<Self>) {
        if self.watch.is_some() == shown {
            return;
        }
        self.watch = shown.then(|| self.friends.update(cx, |friends, cx| friends.watch(cx)));
        cx.notify();
    }

    fn standing(&self, cx: &mut Context<Self>) -> AnyElement {
        let friends = self.friends.read(cx);
        let retry = cx.listener(|this, _, _, cx| {
            this.friends.update(cx, |friends, cx| friends.retry(cx));
        });
        if Network::lost(cx) {
            return trouble::lost("friends-retry", t!("friends-failed"), None, retry, cx)
                .flex_1()
                .into_any_element();
        }
        if friends.failed() {
            return Vacancy::new(t!("friends-failed"))
                .detail(t!("friends-failed-detail"))
                .icon("icons/circle-alert.svg")
                .spoken("friends-failed")
                .action(
                    Button::new("friends-retry")
                        .label(t!("trouble-retry"))
                        .icon("icons/refresh-cw.svg")
                        .outline()
                        .on_click(retry),
                )
                .flex_1()
                .into_any_element();
        }
        if friends.loaded() {
            return Vacancy::new(t!("friends-empty"))
                .detail(t!("friends-empty-detail"))
                .icon("icons/user-round.svg")
                .spoken("friends-empty")
                .flex_1()
                .into_any_element();
        }
        places(cx).into_any_element()
    }

    fn row(
        &self,
        friend: &FriendActivity,
        place: Option<(usize, usize)>,
        now: i64,
        cx: &App,
    ) -> AnyElement {
        let theme = *cx.theme();
        let FriendActivity {
            who,
            track,
            context,
            at,
            own,
            ..
        } = friend;
        let own = *own;
        let friends = self.friends.read(cx);
        let here = own && friends.sounding_here(track);
        let playing = Friends::playing(friend, now) && (here || !friends.lapsed(cx));
        let when = match playing {
            true => t!("friends-now"),
            false => age(Some(*at)),
        };
        let song = SharedString::from(track.name.clone());
        let spoken = match own {
            true => t!(
                "friends-own-row",
                name = who.name.as_str(),
                title = song.as_ref(),
                artists = track.artists.as_ref()
            ),
            false => t!(
                "friends-row",
                name = who.name.as_str(),
                title = song.as_ref(),
                artists = track.artists.as_ref()
            ),
        };
        let about = match context {
            Some(context) => SharedString::from(format!("{}, {when}", context.name)),
            None => when.clone(),
        };
        let small = theme.text(Text::Small);
        let id = |part: &str| SharedString::from(format!("friend-{part}-{}", who.id));

        let profile = cells::account(who.id.clone(), Shelf::Streaming, cx);
        let name = InlineLinks::new(
            id("name"),
            [InlineLink::new(
                who.name.clone(),
                Some(who.id.clone().into()),
            )],
            who.name.clone(),
            theme.foreground,
        )
        .on_click(move |_, cx| navigate(profile.clone(), cx))
        .truncate()
        .map(|this| match own {
            true => this.min_w_0(),
            false => this.flex_1(),
        })
        .font_weight(FontWeight::SEMIBOLD);
        let headline = div()
            .flex()
            .items_center()
            .gap_2()
            .min_w_0()
            .child(name)
            .when(own, |this| {
                this.child(
                    div()
                        .flex_none()
                        .text_size(small)
                        .text_color(theme.muted_foreground)
                        .child(t!("friends-you")),
                )
                .child(div().flex_1())
            })
            .child(
                div()
                    .flex_none()
                    .text_size(small)
                    .text_color(match playing {
                        true => theme.primary,
                        false => theme.muted_foreground,
                    })
                    .child(when),
            );
        let playable = track.playable;
        let clickable = playable && !here;
        let title = div()
            .flex()
            .min_w_0()
            .gap_1()
            .text_size(small)
            .text_color(theme.muted_foreground)
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .when(playable, |this| this.text_color(theme.foreground))
                    .child(ClippedText::new("title", song)),
            )
            .when(!track.artists.is_empty(), |this| {
                this.child(div().flex_none().child("·")).child(
                    InlineLinks::artists(
                        id("artists"),
                        &*track.artist_refs,
                        track.artists.clone(),
                        theme.muted_foreground,
                    )
                    .truncate(),
                )
            });

        let played = track.clone();
        let playback = self.playback.clone();
        let opened = track.clone();
        let menu_playback = self.playback.clone();
        let row = div()
            .id(id("row"))
            .aria_label(spoken)
            .aria_description(about)
            .role(match clickable {
                true => Role::Button,
                false => Role::Group,
            })
            .flex()
            .items_center()
            .gap_3()
            .w_full()
            .min_w_0()
            .p(theme.metrics.pad)
            .rounded(row_radius(cx))
            .when(clickable, |this| {
                this.cursor_pointer().on_click(move |_, _, cx| {
                    playback.update(cx, |playback, cx| playback.play(&played, cx));
                })
            })
            .when(track.id.is_some(), |this| {
                let person = who.id.clone();
                let item = match own {
                    true => Item::Track(opened),
                    false => Item::Friend(who.clone(), opened),
                };
                let open = CardMenu::opener(item, menu_playback);
                this.on_mouse_down(MouseButton::Right, move |event, window, cx| {
                    window.prevent_default();
                    cx.stop_propagation();
                    if !own {
                        let follows = Sonora::global(cx).follows.clone();
                        follows.update(cx, |follows, cx| follows.learn(&person, cx));
                    }
                    open(event, window, cx);
                })
            })
            .child(div().flex_none().child(jam::adder_face(who, FACE)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .tails()
                    .line_height(relative(STACKED_LEADING))
                    .gap_1()
                    .child(headline)
                    .child(title)
                    .children(
                        context
                            .as_ref()
                            .map(|context| source(id("source"), context, cx)),
                    ),
            )
            .glowed(theme.table_hover);

        div()
            .id(SharedString::from(format!("friend-{}", who.id)))
            .map(|this| match place {
                Some((place, count)) => this
                    .role(Role::ListItem)
                    .aria_position_in_set(place + 1)
                    .aria_size_of_set(count),
                None => this.role(Role::Group).aria_label(t!("friends-you")),
            })
            .flex_none()
            .w_full()
            .min_w_0()
            .child(row)
            .into_any_element()
    }

    fn top(&self, own: &FriendActivity, now: i64, cx: &App) -> AnyElement {
        let theme = *cx.theme();
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w_full()
            .min_w_0()
            .child(self.row(own, None, now, cx))
            .child(Separator::horizontal().mx(theme.metrics.pad))
            .into_any_element()
    }
}

impl Render for FriendsPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let friends = self.friends.read(cx).list().to_vec();
        let count = friends.len();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |now| now.as_secs());
        let now = i64::try_from(now).unwrap_or(i64::MAX);
        let own = self.friends.read(cx).own(cx);
        let top = own.map(|own| self.top(&own, now, cx));
        let body = match friends.is_empty() {
            true => {
                let standing = self.standing(cx);
                match top {
                    Some(top) => div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_h_0()
                        .child(top)
                        .child(standing)
                        .into_any_element(),
                    None => standing,
                }
            }
            false => {
                let rows: Vec<_> = friends
                    .iter()
                    .enumerate()
                    .map(|(place, friend)| self.row(friend, Some((place, count)), now, cx))
                    .collect();
                Scroller::new("friends-scroll", &self.scrollbar)
                    .fade_ends(FADE)
                    .bottom_inset(Chrome::sidebar_bottom(cx))
                    .children(top)
                    .child(
                        div()
                            .id("friends-list")
                            .role(Role::List)
                            .aria_label(t!("friends-title"))
                            .flex()
                            .flex_col()
                            .children(rows),
                    )
                    .into_any_element()
            }
        };

        div()
            .id("friends")
            .role(Role::Complementary)
            .aria_label(t!("friends-title"))
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .min_w_0()
            .child(PanelHeader::new("friends-title"))
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .child(body),
            )
    }
}

fn source(id: SharedString, context: &FriendContext, cx: &App) -> AnyElement {
    let theme = *cx.theme();
    let page = context.page.as_ref().and_then(|(kind, id)| {
        let id = id.text().into();
        match kind {
            MediaKind::Album => Some(Destination::Album(id)),
            MediaKind::Artist => Some(Destination::Artist(id)),
            MediaKind::Playlist => Some(Destination::Playlist(id)),
            MediaKind::Track => None,
        }
    });
    let icon = match context.page {
        Some((MediaKind::Album, _)) => "icons/disc-3.svg",
        Some((MediaKind::Artist, _)) => "icons/mic-vocal.svg",
        _ => "icons/list-music.svg",
    };
    let link = InlineLink::new(
        context.name.clone(),
        page.is_some().then(|| context.name.clone().into()),
    );

    div()
        .flex()
        .items_center()
        .gap_1()
        .min_w_0()
        .child(
            svg()
                .path(icons::path(icon))
                .size(theme.text(Text::Tiny))
                .flex_none()
                .text_color(theme.muted_foreground),
        )
        .child(
            InlineLinks::new(id, [link], context.name.clone(), theme.muted_foreground)
                .when_some(page, |this, page| {
                    this.on_click(move |_, cx| navigate(page.clone(), cx))
                })
                .text_size(theme.text(Text::Small))
                .truncate(),
        )
        .into_any_element()
}

fn places(cx: &App) -> impl IntoElement {
    let theme = *cx.theme();
    div()
        .id("friends-loading")
        .role(Role::Status)
        .aria_label(t!("friends-loading"))
        .flex()
        .flex_col()
        .children((0..PLACES).map(|_| {
            div()
                .flex()
                .items_center()
                .gap_3()
                .p(theme.metrics.pad)
                .child(Skeleton::new().circle().flex_none().size(FACE))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .gap_2()
                        .child(Skeleton::new().h(theme.text(Text::Small)).w_1_2())
                        .child(Skeleton::new().h(theme.text(Text::Tiny)).w_3_4()),
                )
        }))
}
