use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::Hsla;
use i18n::t;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

pub(super) const VERSION: u32 = 1;
pub(super) const QUEUE: usize = 100;
pub(super) const MAX_ID: usize = 128;
const MAX_TEXT: usize = 300;
const MAX_POSITION: f64 = 7. * 24. * 3600. * 1000.;

pub(super) mod close {
    pub(crate) const AWAY: u16 = 1001;
    pub(crate) const PROTOCOL: u16 = 1002;
    pub(crate) const MALFORMED: u16 = 1008;
    pub(crate) const TOO_BIG: u16 = 1009;
    pub(crate) const FAILED: u16 = 1011;
    pub(crate) const UNPAIRED: u16 = 4401;
    pub(crate) const SILENT: u16 = 4408;
    pub(crate) const VERSION: u16 = 4426;
    pub(crate) const TOO_MANY: u16 = 4429;
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Command {
    Play,
    Pause,
    Next,
    Previous,
    Seek(Duration),
    Volume(f32),
    Jump(String),
}

#[derive(Debug, PartialEq)]
pub(super) enum Heard {
    Ping,
    Command(Command),
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Asked {
    Ping {},
    Play {},
    Pause {},
    Next {},
    Previous {},
    Seek { position_ms: f64 },
    Volume { level: f64 },
    Jump { id: String },
}

impl Heard {
    pub(super) fn read(text: &str) -> Option<Self> {
        Some(Self::Command(match object(text)? {
            Asked::Ping {} => return Some(Self::Ping),
            Asked::Play {} => Command::Play,
            Asked::Pause {} => Command::Pause,
            Asked::Next {} => Command::Next,
            Asked::Previous {} => Command::Previous,
            Asked::Seek { position_ms } if (0. ..=MAX_POSITION).contains(&position_ms) => {
                Command::Seek(Duration::from_millis(position_ms as u64))
            }
            Asked::Volume { level } if (0. ..=1.).contains(&level) => Command::Volume(level as f32),
            Asked::Jump { id } if !id.is_empty() && id.len() <= MAX_ID => Command::Jump(id),
            _ => return None,
        }))
    }
}

#[derive(Deserialize)]
pub(super) struct Hello {
    #[serde(rename = "type")]
    kind: String,
    pub(super) version: u32,
    #[serde(default)]
    pub(super) token: String,
}

impl Hello {
    pub(super) fn read(text: &str) -> Option<Self> {
        object(text).filter(|hello: &Self| hello.kind == "hello")
    }
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Said<'a> {
    Welcome {
        version: u32,
        lang: &'static str,
        labels: BTreeMap<&'static str, String>,
        theme: &'a Palette,
    },
    State {
        #[serde(flatten)]
        shown: &'a Shown,
        position_ms: u64,
    },
    Queue {
        items: &'a [Item],
        more: usize,
    },
    Theme {
        theme: &'a Palette,
    },
    Pong,
}

impl Said<'_> {
    fn text(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

pub(super) fn welcome(theme: &Palette) -> String {
    Said::Welcome {
        version: VERSION,
        lang: i18n::language().id(),
        labels: labels(),
        theme,
    }
    .text()
}

pub(super) fn pong() -> String {
    Said::Pong.text()
}

pub(super) fn queue(items: &[Item], more: usize) -> String {
    Said::Queue { items, more }.text()
}

pub(super) fn theme(theme: &Palette) -> String {
    Said::Theme { theme }.text()
}

#[derive(Clone)]
pub(super) struct Moment {
    pub(super) shown: Arc<Shown>,
    pub(super) at: Duration,
    pub(super) stamp: Instant,
}

impl Moment {
    pub(super) fn position(&self) -> Duration {
        if !self.shown.playing || self.shown.loading || self.shown.duration_ms == 0 {
            return self.at;
        }
        self.at
            .saturating_add(self.stamp.elapsed())
            .min(Duration::from_millis(self.shown.duration_ms))
    }

    pub(super) fn text(&self) -> String {
        Said::State {
            shown: &self.shown,
            position_ms: millis(self.position()),
        }
        .text()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct Shown {
    pub(super) playing: bool,
    pub(super) loading: bool,
    pub(super) track: Option<Song>,
    pub(super) duration_ms: u64,
    pub(super) volume: f32,
    pub(super) can: Can,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct Song {
    pub(super) title: String,
    pub(super) artists: String,
    pub(super) cover: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub(super) struct Can {
    pub(super) play: bool,
    pub(super) seek: bool,
    pub(super) volume: bool,
    pub(super) next: bool,
    pub(super) previous: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct Item {
    pub(super) id: String,
    pub(super) title: String,
    pub(super) artists: String,
    pub(super) duration_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(super) struct Palette {
    dark: bool,
    glass: bool,
    background: String,
    surface: String,
    text: String,
    muted: String,
    accent: String,
    on_accent: String,
    border: String,
}

impl Palette {
    pub(super) fn of(theme: &ui::Theme) -> Self {
        let page = Hsla {
            a: 1.,
            ..theme.background
        };
        let flat = |color: Hsla| ui::write_hex(page.blend(color));
        Self {
            dark: theme.is_dark(),
            glass: theme.blur,
            background: ui::write_hex(page),
            surface: flat(theme.secondary),
            text: flat(theme.foreground),
            muted: flat(theme.muted_foreground),
            accent: flat(theme.primary),
            on_accent: flat(theme.primary_foreground),
            border: flat(theme.border),
        }
    }
}

fn object<T: DeserializeOwned>(text: &str) -> Option<T> {
    text.starts_with('{')
        .then(|| serde_json::from_str(text).ok())
        .flatten()
}

pub(super) fn millis(time: Duration) -> u64 {
    time.as_millis().try_into().unwrap_or(u64::MAX)
}

pub(super) fn clipped(text: &str) -> String {
    text.chars().take(MAX_TEXT).collect()
}

fn labels() -> BTreeMap<&'static str, String> {
    [
        ("connected", t!("phone-connected")),
        ("connecting", t!("phone-connecting")),
        ("lost", t!("phone-lost")),
        ("retry", t!("phone-retry")),
        ("unpaired", t!("phone-unpaired")),
        ("unpaired_detail", t!("phone-unpaired-detail")),
        ("nothing", t!("phone-nothing")),
        ("play", t!("phone-play")),
        ("pause", t!("phone-pause")),
        ("next", t!("phone-next")),
        ("previous", t!("phone-previous")),
        ("volume", t!("phone-volume")),
        ("position", t!("phone-position")),
        ("queue", t!("phone-queue")),
        ("queue_empty", t!("phone-queue-empty")),
        ("queue_more", t!("phone-queue-more", count = "{count}")),
        ("busy", t!("phone-busy")),
        ("outdated", t!("phone-outdated")),
        ("live", t!("phone-live")),
    ]
    .into_iter()
    .map(|(name, text)| (name, text.to_string()))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_outside_their_range_are_refused() {
        let read = |text: &str| match Heard::read(text)? {
            Heard::Command(command) => Some(command),
            Heard::Ping => panic!("{text} is no ping"),
        };
        assert_eq!(Heard::read(r#"{"type":"ping"}"#), Some(Heard::Ping));
        assert_eq!(read(r#"{"type":"play","extra":1}"#), Some(Command::Play));
        assert_eq!(
            read(r#"{"type":"seek","position_ms":72000}"#),
            Some(Command::Seek(Duration::from_secs(72)))
        );
        assert_eq!(
            read(r#"{"type":"volume","level":1}"#),
            Some(Command::Volume(1.))
        );

        let long = format!(r#"{{"type":"jump","id":"{}"}}"#, "a".repeat(MAX_ID + 1));
        for text in [
            r#"{"type":"seek","position_ms":-1}"#,
            r#"{"type":"seek","position_ms":1e300}"#,
            r#"{"type":"seek","position_ms":"1"}"#,
            r#"{"type":"volume","level":1.5}"#,
            r#"{"type":"volume","level":-0.1}"#,
            r#"{"type":"volume"}"#,
            r#"{"type":"jump","id":""}"#,
            r#"{"type":"hello","version":1,"token":""}"#,
            r#"{"type":"quit"}"#,
            r#"["play"]"#,
            "play",
            "",
            &long,
        ] {
            assert_eq!(read(text), None, "{text}");
        }
    }

    #[test]
    fn a_see_through_theme_reaches_the_phone_as_solid_colours() {
        let mut theme = ui::Theme::dark();
        theme.background.a = 0.4;
        theme.border.a = 0.1;
        theme.blur = false;
        let palette = serde_json::to_value(Palette::of(&theme)).unwrap();

        assert_eq!(palette["dark"], true);
        assert_eq!(palette["glass"], false);
        for name in [
            "background",
            "surface",
            "text",
            "muted",
            "accent",
            "on_accent",
            "border",
        ] {
            assert_eq!(palette[name].as_str().unwrap().len(), 7, "{name}");
        }
        assert_ne!(palette["border"], palette["background"]);
    }

    #[test]
    fn the_page_gets_the_place_for_the_count_to_fill_in() {
        assert!(labels()["queue_more"].contains("{count}"));
    }
}
