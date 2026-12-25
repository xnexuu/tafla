use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{Hsla, SharedString};
use i18n::t;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

pub(super) const VERSION: u32 = 1;
pub(super) const QUEUE: usize = 100;
pub(super) const MAX_ID: usize = 128;
const MAX_TEXT: usize = 300;
const COUNT: &str = "{count}";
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
    Browse(Browse),
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Browse {
    Library,
    Open { id: String, offset: usize },
    PlayList { id: String, shuffle: bool },
    PlayFrom { id: String, item: String },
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
    Seek {
        position_ms: f64,
    },
    Volume {
        level: f64,
    },
    Jump {
        id: String,
    },
    Library {},
    Open {
        id: String,
        #[serde(default)]
        offset: u32,
    },
    #[serde(rename = "play_list")]
    PlayList {
        id: String,
        #[serde(default)]
        shuffle: bool,
    },
    #[serde(rename = "play_from")]
    PlayFrom {
        id: String,
        item: String,
    },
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
            Asked::Jump { id } if named(&id) => Command::Jump(id),
            Asked::Library {} => Command::Browse(Browse::Library),
            Asked::Open { id, offset } if named(&id) => Command::Browse(Browse::Open {
                id,
                offset: offset as usize,
            }),
            Asked::PlayList { id, shuffle } if named(&id) => {
                Command::Browse(Browse::PlayList { id, shuffle })
            }
            Asked::PlayFrom { id, item } if named(&id) && named(&item) => {
                Command::Browse(Browse::PlayFrom { id, item })
            }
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
        item: Option<&'a str>,
    },
    Queue {
        items: &'a [Item],
        more: usize,
    },
    Theme {
        theme: &'a Palette,
    },
    Pong,
    Library {
        loading: bool,
        failed: bool,
        items: &'a [Listed],
        more: usize,
    },
    List(&'a Page<'a>),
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

pub(super) fn library(loading: bool, failed: bool, items: &[Listed], more: usize) -> String {
    Said::Library {
        loading,
        failed,
        items,
        more,
    }
    .text()
}

pub(super) fn list_failed(id: &str, offset: usize) -> String {
    Page {
        id,
        offset,
        loading: false,
        failed: true,
        total: None,
        more: false,
        items: &[],
    }
    .text()
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Kind {
    Liked,
    Playlist,
}

#[derive(Serialize)]
pub(super) struct Listed {
    pub(super) id: String,
    pub(super) kind: Kind,
    pub(super) title: String,
    pub(super) count: Option<usize>,
    pub(super) cover: Option<String>,
}

#[derive(Serialize)]
pub(super) struct Page<'a> {
    pub(super) id: &'a str,
    pub(super) offset: usize,
    pub(super) loading: bool,
    pub(super) failed: bool,
    pub(super) total: Option<usize>,
    pub(super) more: bool,
    pub(super) items: &'a [Entry],
}

impl Page<'_> {
    pub(super) fn text(&self) -> String {
        Said::List(self).text()
    }
}

#[derive(Serialize)]
pub(super) struct Entry {
    pub(super) id: String,
    pub(super) title: String,
    pub(super) artists: String,
    pub(super) duration_ms: u64,
    pub(super) playable: bool,
}

#[derive(Clone)]
pub(super) struct Moment {
    pub(super) shown: Arc<Shown>,
    pub(super) marks: Arc<HashMap<u64, String>>,
    pub(super) at: Duration,
    pub(super) stamp: Instant,
}

impl Moment {
    pub(super) fn position(&self) -> Duration {
        if !self.shown.playing || self.shown.loading || self.shown.duration_ms == 0 {
            return self.at;
        }
        self.at
            .saturating_add(self.stamp.elapsed().mul_f32(self.shown.rate))
            .min(Duration::from_millis(self.shown.duration_ms))
    }

    pub(super) fn text(&self, phone: u64) -> String {
        Said::State {
            shown: &self.shown,
            position_ms: millis(self.position()),
            item: self.marks.get(&phone).map(String::as_str),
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
    pub(super) rate: f32,
    pub(super) volume: f32,
    pub(super) can: Can,
    pub(super) list: Option<String>,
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

fn named(id: &str) -> bool {
    !id.is_empty() && id.len() <= MAX_ID
}

fn songs(count: u32) -> SharedString {
    t!("count-songs", count = count)
        .replace(&count.to_string(), COUNT)
        .into()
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
        ("queue_more", t!("phone-queue-more", count = COUNT)),
        ("busy", t!("phone-busy")),
        ("outdated", t!("phone-outdated")),
        ("live", t!("phone-live")),
        ("now_playing", t!("phone-now-playing")),
        ("library", t!("phone-library")),
        ("liked", t!("library-liked-songs")),
        ("back", t!("phone-back")),
        ("play_all", t!("phone-play-all")),
        ("shuffle", t!("phone-shuffle")),
        ("loading", t!("phone-loading")),
        ("failed", t!("phone-failed")),
        ("library_empty", t!("phone-library-empty")),
        ("list_empty", t!("phone-list-empty")),
        ("songs", t!("count-songs", count = COUNT)),
        ("songs_one", songs(1)),
        ("songs_few", songs(3)),
        ("songs_many", songs(5)),
        ("songs_other", t!("count-songs", count = COUNT)),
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
            r#"{"type":"open","id":"a","offset":-1}"#,
            r#"{"type":"open","id":"a","offset":1.5}"#,
            r#"{"type":"open","offset":0}"#,
            r#"{"type":"play_list","id":""}"#,
            r#"{"type":"play_from","id":"a"}"#,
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
        let labels = labels();
        assert!(labels["queue_more"].contains("{count}"));
        assert_eq!(labels["songs_one"], "{count} song");
        assert_eq!(labels["songs_other"], "{count} songs");
    }
}
