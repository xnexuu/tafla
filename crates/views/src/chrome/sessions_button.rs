use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Entity, Pixels, SharedString, Window, div, px};
use i18n::t;
use input::ShowMembers;
use music::connect::{DeviceKind, Elsewhere};
use state::{Devices, Item, Listening, Sonora};
use ui::{
    ActiveTheme as _, Button, Menu, MenuItem, Picker, Popovers, Spin, Spinner, SubmenuState, Text,
};

use crate::chrome::jam;
use crate::chrome::members::gathered;

/// The key of the button's popover among the popovers it belongs to.
const KEY: &str = "sessions";
/// How many faces the Members item shows, and how much of a small control each one fills.
const MEMBER_FACES: usize = 3;
const MEMBER_FACE: f32 = 0.7;
/// The key of the popover the away strip opens, beside the button's own.
const AWAY_KEY: &str = "away";
/// How tall the away strip stands. It fits between the classic bar's controls and its foot.
pub(crate) const STRIP_HEIGHT: Pixels = px(22.);
/// The room the strip needs for its icon alone, for the device's name beside it and for the
/// button that plays here after the name. It grows no wider than `STRIP_MAX`.
const STRIP_ICON: Pixels = px(32.);
const STRIP_NAMED: Pixels = px(130.);
const STRIP_WHOLE: Pixels = px(250.);
const STRIP_MAX: Pixels = px(380.);
/// What the button that plays here takes of the strip.
const STRIP_HERE: Pixels = px(90.);
/// How strongly the strip's ground takes the primary colour.
const STRIP_GROUND: f32 = 0.12;

/// The player bar's Sessions button, for listening elsewhere and together: the account's other
/// devices and the Jam when the provider has a device network the listener keeps on, and Sonora
/// Sessions on every streaming provider. It draws nothing while no streaming provider is signed
/// in.
pub(crate) struct SessionsButton {
    devices: Entity<Devices>,
    listening: Entity<Listening>,
    popovers: Popovers,
    /// The Spotify Jams submenu, kept between frames so it stays open under the pointer.
    jams: SubmenuState,
    /// Turns the button's icon while playback is being handed to another device.
    spin: Spin,
    /// Turns the away strip's loader during the same handoff.
    strip_spin: Spin,
}

/// How much of the away strip fits the room it is given.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Strip {
    /// The device's icon alone.
    Icon,
    /// The icon and the line naming the device, `width` at most, with the button that plays here
    /// when `here`.
    Named { width: Pixels, here: bool },
}

impl Strip {
    /// What stands in `room`, or `None` when not even the icon does. `can_here` says whether
    /// there is a button that plays here to make room for.
    fn fitting(room: Pixels, can_here: bool) -> Option<Self> {
        if room < STRIP_ICON {
            return None;
        }
        if room < STRIP_NAMED {
            return Some(Self::Icon);
        }
        Some(Self::Named {
            width: room.min(STRIP_MAX),
            here: can_here && room >= STRIP_WHOLE,
        })
    }
}

impl SessionsButton {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let devices = Sonora::global(cx).devices.clone();
        let listening = Sonora::global(cx).listening.clone();
        cx.observe(&devices, |_, _, cx| cx.notify()).detach();
        cx.observe(&listening, |_, _, cx| cx.notify()).detach();

        Self {
            devices,
            listening,
            popovers: Popovers::default(),
            jams: SubmenuState::default(),
            spin: Spin::default(),
            strip_spin: Spin::default(),
        }
    }

    /// Whether the button's menu is open.
    pub fn open(&self) -> bool {
        self.popovers.shows(KEY)
    }

    /// The strip that says which other device plays, or is being handed playback, in `room` at
    /// most. It opens the same menu as the button. `None` while music plays on this computer or
    /// there is no room. A Soloist player is this computer, so it never raises the strip.
    pub(crate) fn away_strip(
        &mut self,
        room: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let state = self.devices.read(cx);
        let connecting = state.connecting();
        let target = match connecting {
            Some(id) => state.devices().iter().find(|device| device.id == id),
            None => state.away().map(|elsewhere| &elsewhere.device),
        };
        let shown = target
            .filter(|_| state.available())
            .map(|device| (device.name.clone(), device.kind));
        let connecting = connecting.is_some();
        // Soloist is no transfer target, so there playback is fetched back rather than sent.
        let fetches = state.observes();
        let can_here = match fetches {
            true => state.away().is_some(),
            false => state.can_transfer_here(),
        };
        // An icon alone would only repeat the button beside it, which shows the same device.
        let doubled = Sonora::global(cx)
            .settings
            .read(cx)
            .panels()
            .holds(Item::Sessions);
        let fitting =
            Strip::fitting(room, can_here).filter(|strip| !(doubled && *strip == Strip::Icon));
        let Some(((name, kind), strip)) = shown.zip(fitting) else {
            self.strip_spin.stop();
            // a menu left open on a strip that went would reopen with the next one
            if self.popovers.shows(AWAY_KEY) {
                self.popovers.close();
            }
            return None;
        };

        match connecting {
            true => self.strip_spin.start(),
            false => self.strip_spin.stop(),
        }
        let turn = self.strip_spin.turn(window, cx);
        let glyph = match connecting || turn != 0. {
            true => "icons/loader-circle.svg",
            false => icon(kind),
        };
        let line = match connecting {
            true => t!("player-away-connecting", device = name.as_str()),
            false => t!("player-away", device = name.as_str()),
        };
        let theme = *cx.theme();
        let round = theme.radius > Pixels::ZERO;
        let button = |id: &'static str| {
            Button::new(id)
                .ghost()
                .h(STRIP_HEIGHT)
                .text_size(theme.text(Text::Small))
                .when(round, |button| button.rounded_full())
        };
        let face = button("away-picker").icon(glyph).tint(theme.primary);
        let (face, here) = match strip {
            Strip::Icon => (
                face.name(line.clone()).tooltip_above("player-sessions"),
                false,
            ),
            Strip::Named { width, here } => {
                let taken = match here {
                    true => STRIP_HERE,
                    false => Pixels::ZERO,
                };
                (face.label(line.clone()).max_w(width - taken), here)
            }
        };
        let items = self.menu_items(window, cx);
        let devices = self.devices.clone();

        Some(
            div()
                .id("away-strip")
                .role(Role::Status)
                .aria_label(line)
                .flex()
                .flex_none()
                .items_center()
                .h(STRIP_HEIGHT)
                .bg(theme.primary.opacity(STRIP_GROUND))
                .when(round, |this| this.rounded_full())
                .child(
                    Picker::face(AWAY_KEY, &self.popovers, face)
                        .turned(turn)
                        .width(Picker::WIDE)
                        .items(items),
                )
                .when(here, |this| {
                    this.child(button("away-here").label(t!("player-away-here")).on_click(
                        move |_, _, cx| {
                            devices.update(cx, |devices, cx| match fetches {
                                true => devices.take_back(cx),
                                false => devices.transfer_here(cx),
                            })
                        },
                    ))
                })
                .into_any_element(),
        )
    }

    /// Everything the menu lists: the devices, the Jam, the people and the Sonora Session.
    fn menu_items(&mut self, window: &Window, cx: &App) -> Vec<MenuItem> {
        // An item of the submenu closes the whole menu with the pointer still over it, which
        // the submenu never hears of, so it would come back open the next time.
        if !self.popovers.shows(KEY) && !self.popovers.shows(AWAY_KEY) {
            self.jams.reset();
        }

        let state = self.devices.read(cx);
        let connect = state.available();
        let elsewhere = state.away().filter(|_| connect);
        let mut items = match connect {
            true => self.connect_items(elsewhere, cx),
            false => Vec::new(),
        };
        if !items.is_empty() {
            items.push(MenuItem::separator("session-separator"));
        }
        if connect && state.jams() {
            items.push(self.jam_item(cx));
        }
        items.extend(self.members_item(window, cx));
        items.extend(self.session_items(cx));
        items
    }

    /// The account's other devices, with the one that plays marked. The paired Soloist player is
    /// this computer, so it never shows among them.
    fn connect_items(&self, elsewhere: Option<&Elsewhere>, cx: &App) -> Vec<MenuItem> {
        let state = self.devices.read(cx);
        let theme = cx.theme();
        let connecting = state.connecting();
        let devices = self.devices.clone();

        let mut items = Vec::new();
        if state.observes() {
            // Soloist plays as this computer, so it is only offered to bring playback back here
            if elsewhere.is_some() {
                items.push(
                    MenuItem::new("device-here", t!("devices-this-computer"))
                        .icon(icon(DeviceKind::Computer))
                        .on_click({
                            let devices = devices.clone();
                            move |_, _, cx| devices.update(cx, |devices, cx| devices.take_back(cx))
                        }),
                );
            }
        } else if state.can_transfer_here() {
            items.push(
                MenuItem::new("device-here", t!("devices-this-computer"))
                    .icon(icon(DeviceKind::Computer))
                    .selected(elsewhere.is_none())
                    .on_click({
                        let devices = devices.clone();
                        move |_, _, cx| devices.update(cx, |devices, cx| devices.transfer_here(cx))
                    }),
            );
        }
        for device in state.devices() {
            let id = device.id.clone();
            let playing = elsewhere.is_some_and(|elsewhere| elsewhere.device.id == device.id);
            let pending = connecting == Some(device.id.as_str());
            items.push(
                MenuItem::new(
                    SharedString::from(format!("device-{}", device.id)),
                    device.name.clone(),
                )
                .icon(icon(device.kind))
                .selected(playing && !pending)
                .when(pending, |item| {
                    item.detail(
                        div()
                            .text_color(theme.muted_foreground)
                            .text_size(theme.text(Text::Small))
                            .child(t!("devices-connecting")),
                    )
                    .trailing(Spinner::new(SharedString::from(format!(
                        "device-{}-connecting",
                        device.id
                    ))))
                })
                .on_click({
                    let devices = devices.clone();
                    move |_, _, cx| devices.update(cx, |devices, cx| devices.transfer(&id, cx))
                }),
            );
        }

        items
    }

    /// The Spotify Jam's items, folded into one submenu so they do not crowd the session's.
    fn jam_item(&self, cx: &App) -> MenuItem {
        let state = self.devices.read(cx);
        let devices = self.devices.clone();
        let mut entries = Vec::new();
        match state.jam() {
            Some(jam) => {
                if let Some(link) = jam.link.clone() {
                    entries.push(
                        MenuItem::new("jam-code", t!("devices-jam-code-menu"))
                            .icon("icons/qr-code.svg")
                            .on_click({
                                let devices = devices.clone();
                                move |_, _, cx| {
                                    devices.update(cx, |devices, cx| devices.show_code(true, cx))
                                }
                            }),
                    );
                    entries.push(
                        MenuItem::new("jam-copy", t!("devices-jam-copy"))
                            .icon("icons/copy.svg")
                            .on_click(move |_, _, cx| jam::copy_link(&link, cx)),
                    );
                }
                entries.push(
                    MenuItem::new(
                        "jam-leave",
                        match jam.owner {
                            true => t!("devices-jam-end"),
                            false => t!("devices-jam-leave"),
                        },
                    )
                    .icon("icons/log-out.svg")
                    .on_click(move |_, _, cx| devices.update(cx, |devices, cx| devices.leave(cx))),
                );
            }
            None => {
                entries.push(
                    MenuItem::new("jam-start", t!("devices-jam-start"))
                        .icon("icons/users-round-collaboration.svg")
                        .on_click({
                            let devices = devices.clone();
                            move |_, _, cx| devices.update(cx, |devices, _| devices.start_jam())
                        }),
                );
                entries.push(
                    MenuItem::new("jam-join", t!("devices-jam-join"))
                        .icon("icons/link.svg")
                        .on_click(move |_, _, cx| {
                            devices.update(cx, |devices, cx| devices.show_join(true, cx))
                        }),
                );
            }
        }
        MenuItem::new("spotify-jams", t!("devices-spotify-jams"))
            .icon("icons/spotify.svg")
            .submenu(
                Menu::new("spotify-jams-menu")
                    .w(Picker::WIDE)
                    .items(entries),
                self.jams.clone(),
            )
    }

    /// Opens the Members panel, with the first faces of the people in the session or Jam at the
    /// end of the row. `None` while the listener is in neither.
    fn members_item(&self, window: &Window, cx: &App) -> Option<MenuItem> {
        let people = gathered(cx);
        if people.is_empty() {
            return None;
        }
        let theme = *cx.theme();
        let faces = jam::faces(
            &people,
            MEMBER_FACES,
            theme.metrics.control_small * MEMBER_FACE,
            0.,
            window,
            &theme,
        );
        Some(
            MenuItem::new("members", t!("members-title"))
                .icon("icons/user.svg")
                .trailing(faces)
                .on_click(|_, window, cx| window.dispatch_action(Box::new(ShowMembers), cx)),
        )
    }

    /// Starting or joining a Sonora Session, or what to do with the one the listener is in.
    fn session_items(&self, cx: &App) -> Vec<MenuItem> {
        let listening = self.listening.clone();
        let state = listening.read(cx);
        let Some(room) = state.room() else {
            return vec![
                MenuItem::new("session-start", t!("devices-session-start"))
                    .icon("icons/users-round-collaboration.svg")
                    .when(state.asking(), MenuItem::disabled)
                    .on_click({
                        let listening = listening.clone();
                        move |_, _, cx| listening.update(cx, |listening, cx| listening.start(cx))
                    }),
                MenuItem::new("session-join", t!("devices-session-join"))
                    .icon("icons/rectangle-ellipsis.svg")
                    .when(state.asking(), MenuItem::disabled)
                    .on_click(move |_, _, cx| {
                        listening.update(cx, |listening, cx| listening.show_join(true, cx))
                    }),
            ];
        };
        vec![
            MenuItem::new("session-code", t!("devices-session-code-menu"))
                .icon("icons/rectangle-ellipsis.svg")
                .on_click({
                    let listening = listening.clone();
                    move |_, _, cx| {
                        listening.update(cx, |listening, cx| listening.show_code(true, cx))
                    }
                }),
            MenuItem::new(
                "session-leave",
                match room.hosting() {
                    true => t!("devices-session-end"),
                    false => t!("devices-session-leave"),
                },
            )
            .icon("icons/log-out.svg")
            .on_click(move |_, _, cx| listening.update(cx, |listening, cx| listening.leave(cx))),
        ]
    }
}

impl Render for SessionsButton {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let connect = self.devices.read(cx).available();
        if !connect && !self.listening.read(cx).available(cx) {
            return div().into_any_element();
        }

        let items = self.menu_items(window, cx);
        let state = self.devices.read(cx);
        let theme = *cx.theme();
        let elsewhere = state.away().cloned().filter(|_| connect);
        let together = self.listening.read(cx).room().is_some();
        // an accent dot over the icon says a session or a Jam is under way, or that playback is on
        // another device
        let busy = together || state.jam().is_some_and(|_| connect) || elsewhere.is_some();

        // while playback is handed to another device the button turns a loader, and otherwise
        // wears the icon of the device that plays
        let connecting = connect && state.connecting().is_some();
        match connecting {
            true => self.spin.start(),
            false => self.spin.stop(),
        }
        let turn = self.spin.turn(window, cx);
        // the loader stays until it has sprung back to rest, so no device icon turns
        let glyph = match connecting || turn != 0. {
            true => "icons/loader-circle.svg",
            false => elsewhere
                .as_ref()
                .map_or("icons/monitor-speaker.svg", |elsewhere| {
                    icon(elsewhere.device.kind)
                }),
        };
        Picker::icon(KEY, &self.popovers, glyph)
            .tooltip_above("player-sessions")
            .tint(match busy {
                true => theme.foreground,
                false => theme.muted_foreground,
            })
            .when(busy, |picker| picker.status(theme.primary))
            .turned(turn)
            .width(Picker::WIDE)
            .items(items)
            .into_any_element()
    }
}

fn icon(kind: DeviceKind) -> &'static str {
    match kind {
        DeviceKind::Computer => "icons/monitor.svg",
        DeviceKind::Phone => "icons/smartphone.svg",
        DeviceKind::Tablet => "icons/tablet.svg",
        DeviceKind::Tv => "icons/tv.svg",
        DeviceKind::Speaker | DeviceKind::Console | DeviceKind::Car | DeviceKind::Other => {
            "icons/speaker.svg"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_away_strip_gives_way_as_its_room_narrows() {
        let named = |width, here| Some(Strip::Named { width, here });
        assert_eq!(Strip::fitting(px(900.), true), named(STRIP_MAX, true));
        assert_eq!(Strip::fitting(px(200.), true), named(px(200.), false));
        assert_eq!(Strip::fitting(px(300.), false), named(px(300.), false));
        assert_eq!(Strip::fitting(px(60.), true), Some(Strip::Icon));
        assert_eq!(Strip::fitting(px(20.), true), None);
    }
}
