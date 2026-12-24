use std::collections::BTreeMap;

use anyhow::Context as _;
use jiff::{SignedDuration, Timestamp};
use reqwest::Url;
use serde::Deserialize;
use serde_json::Value;

use crate::updates::ordered;

pub(super) const LARGEST: usize = 16 * 1024;
const TITLE: usize = 80;
const TEXT: usize = 280;
const ID: usize = 80;
const PROVIDER: usize = 32;
const LINK: usize = 300;
const AHEAD: SignedDuration = SignedDuration::from_hours(8 * 24);
const SITE: &str = "tafla.pages.dev";
const FORGE: &str = "github.com";
const REPOSITORY: &str = "/xnexuu/tafla";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnnouncementKind {
    Outage,
    Info,
    Update,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Announcement {
    pub id: String,
    pub kind: AnnouncementKind,
    pub link: Option<String>,
    until: Timestamp,
    provider: Option<String>,
    min_version: Option<Release>,
    max_version: Option<Release>,
    update_below: Option<Release>,
    title: BTreeMap<String, String>,
    text: BTreeMap<String, String>,
}

type Release = (u64, u64, u64);

#[derive(Deserialize)]
struct Published {
    id: String,
    kind: Option<String>,
    until: String,
    provider: Option<String>,
    min_version: Option<String>,
    max_version: Option<String>,
    update_below: Option<String>,
    title: BTreeMap<String, Option<String>>,
    text: Option<BTreeMap<String, Option<String>>>,
    link: Option<String>,
}

impl Announcement {
    pub fn title(&self, language: &str) -> &str {
        worded(&self.title, language)
    }

    pub fn text(&self, language: &str) -> Option<&str> {
        Some(worded(&self.text, language)).filter(|text| !text.is_empty())
    }

    pub(super) fn lasting(&self, now: Timestamp) -> Option<std::time::Duration> {
        std::time::Duration::try_from(now.duration_until(self.until))
            .ok()
            .filter(|left| !left.is_zero())
    }

    pub(super) fn meant_for(
        &self,
        now: Timestamp,
        version: &str,
        signed_in: impl Fn(&str) -> bool,
    ) -> bool {
        if self.lasting(now).is_none() {
            return false;
        }
        if self
            .provider
            .as_deref()
            .is_some_and(|kind| !signed_in(kind))
        {
            return false;
        }
        if self.min_version.is_none() && self.max_version.is_none() && self.update_below.is_none() {
            return true;
        }
        let Some(running) = release(version) else {
            return false;
        };
        self.min_version.is_none_or(|least| running >= least)
            && self.max_version.is_none_or(|most| running <= most)
            && self.update_below.is_none_or(|good| running < good)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Reading {
    Nothing,
    Refused,
    Announced(Box<Announcement>),
}

pub(super) fn parse(body: &[u8], now: Timestamp) -> anyhow::Result<Reading> {
    anyhow::ensure!(body.len() <= LARGEST, "the announcement is too large");
    let value: Value = serde_json::from_slice(body)?;
    let object = value
        .as_object()
        .context("the announcement is not an object")?;
    if object.is_empty() {
        return Ok(Reading::Nothing);
    }
    Ok(serde_json::from_value(value)
        .ok()
        .and_then(|published| accepted(published, now))
        .map_or(Reading::Refused, |announcement| {
            Reading::Announced(Box::new(announcement))
        }))
}

fn accepted(published: Published, now: Timestamp) -> Option<Announcement> {
    let until: Timestamp = published.until.parse().ok()?;
    if until <= now || now.duration_until(until) > AHEAD {
        return None;
    }
    let id = Some(plain(&published.id, ID)).filter(|id| !id.is_empty())?;
    let title = wording(published.title, TITLE);
    if title.is_empty() {
        return None;
    }
    let provider = published
        .provider
        .map(|kind| plain(&kind, PROVIDER))
        .filter(|kind| !kind.is_empty());
    let update_below = bound(published.update_below)?;
    Some(Announcement {
        id,
        kind: match published.kind.as_deref() {
            _ if update_below.is_some() => AnnouncementKind::Update,
            Some("outage") => AnnouncementKind::Outage,
            _ => AnnouncementKind::Info,
        },
        link: published.link.as_deref().and_then(allowed_link),
        until,
        provider,
        min_version: bound(published.min_version)?,
        max_version: bound(published.max_version)?,
        update_below,
        title,
        text: wording(published.text.unwrap_or_default(), TEXT),
    })
}

fn bound(written: Option<String>) -> Option<Option<Release>> {
    match written {
        None => Some(None),
        Some(written) => release(&written).map(Some),
    }
}

fn release(version: &str) -> Option<Release> {
    ordered(version).map(|(major, minor, patch, _)| (major, minor, patch))
}

fn wording(written: BTreeMap<String, Option<String>>, limit: usize) -> BTreeMap<String, String> {
    written
        .into_iter()
        .filter_map(|(language, words)| Some((language, plain(&words?, limit))))
        .filter(|(_, words)| !words.is_empty())
        .collect()
}

fn worded<'a>(written: &'a BTreeMap<String, String>, language: &str) -> &'a str {
    written
        .get(language)
        .or_else(|| written.get("en"))
        .or_else(|| written.values().next())
        .map_or("", String::as_str)
}

fn plain(written: &str, limit: usize) -> String {
    let kept: String = written
        .chars()
        .filter_map(|letter| match letter {
            '\n' | '\r' | '\t' | '\u{2028}' | '\u{2029}' => Some(' '),
            '\u{061C}' | '\u{200E}' | '\u{200F}' => None,
            '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' => None,
            letter if letter.is_control() => None,
            letter => Some(letter),
        })
        .collect();
    let cut: String = kept.trim().chars().take(limit).collect();
    cut.trim_end().to_owned()
}

fn allowed_link(written: &str) -> Option<String> {
    if written.chars().count() > LINK {
        return None;
    }
    let url = Url::parse(written).ok()?;
    let bare = url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none();
    let path = url.path();
    let escaped = path.to_ascii_lowercase();
    let allowed = match url.host_str()? {
        SITE => true,
        FORGE => {
            !escaped.contains("%2f")
                && !escaped.contains("%5c")
                && path
                    .strip_prefix(REPOSITORY)
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        }
        _ => false,
    };
    (bare && allowed).then(|| url.to_string())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn now() -> Timestamp {
        "2026-12-24T12:00:00Z".parse().unwrap()
    }

    fn published() -> Value {
        json!({
            "id": "spotify-1",
            "kind": "outage",
            "until": "2026-12-24T18:00:00Z",
            "provider": null,
            "min_version": null,
            "max_version": null,
            "title": {"pl": "Awaria", "en": "Outage"},
            "text": {"pl": "To nie Tafla.", "en": "It is not Tafla."},
            "link": null,
        })
    }

    fn read(published: &Value) -> Option<Announcement> {
        match parse(published.to_string().as_bytes(), now()).unwrap() {
            Reading::Announced(announcement) => Some(*announcement),
            Reading::Nothing | Reading::Refused => None,
        }
    }

    fn with(field: &str, value: Value) -> Option<Announcement> {
        let mut published = published();
        published[field] = value;
        read(&published)
    }

    fn published_plain() -> Announcement {
        read(&published()).unwrap()
    }

    fn plainly() -> Announcement {
        with("extra", json!({"ignored": true})).unwrap()
    }

    #[test]
    fn a_full_announcement_is_read_and_unknown_fields_are_ignored() {
        let announcement = plainly();
        assert_eq!(announcement.id, "spotify-1");
        assert_eq!(announcement.kind, AnnouncementKind::Outage);
        assert_eq!(announcement.title("pl"), "Awaria");
        assert_eq!(announcement.text("en"), Some("It is not Tafla."));
        assert_eq!(announcement.link, None);
    }

    #[test]
    fn an_unknown_or_missing_kind_is_information() {
        for kind in [json!("party"), Value::Null] {
            assert_eq!(with("kind", kind).unwrap().kind, AnnouncementKind::Info);
        }
    }

    #[test]
    fn a_language_falls_back_to_english_and_then_to_any() {
        let announcement = plainly();
        assert_eq!(announcement.title("de"), "Outage");

        let polish = with("title", json!({"pl": "Awaria", "en": null})).unwrap();
        assert_eq!(polish.title("de"), "Awaria");

        let silent = with("text", Value::Null).unwrap();
        assert_eq!(silent.text("pl"), None);
        assert_eq!(with("title", json!({"pl": " "})), None);
    }

    #[test]
    fn an_end_that_is_missing_past_or_too_far_drops_it() {
        assert_eq!(with("until", Value::Null), None);
        assert_eq!(with("until", json!("soon")), None);
        assert_eq!(with("until", json!("2026-12-24T12:00:00Z")), None);
        assert_eq!(with("until", json!("2027-01-01T12:00:01Z")), None);
        assert!(with("until", json!("2026-12-31T12:00:30Z")).is_some());
        assert!(with("until", json!("2027-01-01T12:00:00Z")).is_some());
        assert!(with("until", json!("2026-12-24T19:00:00+01:00")).is_some());
    }

    #[test]
    fn it_stops_being_shown_when_it_ends() {
        let announcement = plainly();
        let before = "2026-12-24T17:59:59Z".parse().unwrap();
        let after = "2026-12-24T18:00:00Z".parse().unwrap();
        assert!(announcement.meant_for(before, "1.10.0", |_| false));
        assert!(!announcement.meant_for(after, "1.10.0", |_| false));
    }

    #[test]
    fn the_version_range_is_inclusive() {
        let mut ranged = published();
        ranged["min_version"] = json!("1.9.0");
        ranged["max_version"] = json!("1.10.2");
        let ranged = read(&ranged).unwrap();
        let shown = |version| ranged.meant_for(now(), version, |_| false);
        assert!(!shown("1.8.9"));
        assert!(shown("1.9.0"));
        assert!(shown("1.10.2"));
        assert!(shown("1.10.2-nightly.20261224"));
        assert!(!shown("1.10.3"));
        assert!(!shown("unknown"));
        assert_eq!(with("min_version", json!("newest")), None);
    }

    #[test]
    fn an_answer_from_before_important_updates_reads_as_it_did() {
        let old = plainly();
        assert_eq!(old.kind, AnnouncementKind::Outage);
        assert!(old.meant_for(now(), "1.12.0", |_| false));
        let explicit = with("update_below", Value::Null).unwrap();
        assert_eq!(explicit.kind, AnnouncementKind::Outage);
        assert_eq!(explicit, published_plain());
    }

    #[test]
    fn an_important_update_is_for_copies_below_the_lowest_good_version() {
        let mut important = published();
        important["kind"] = json!("info");
        important["update_below"] = json!("1.10.0");
        important["max_version"] = json!("1.9.9999");
        let important = read(&important).unwrap();
        assert_eq!(important.kind, AnnouncementKind::Update);
        let shown = |version| important.meant_for(now(), version, |_| false);
        assert!(shown("1.9.0"));
        assert!(shown("1.9.12"));
        assert!(shown("0.44.2-nightly.20261026"));
        assert!(!shown("1.10.0"));
        assert!(!shown("1.10.0-nightly.20261224"));
        assert!(!shown("1.10.1"));
        assert!(!shown("2.0.0"));
        assert!(!shown("unknown"));
    }

    #[test]
    fn the_lowest_good_version_alone_decides_and_nine_is_below_ten() {
        let alone = with("update_below", json!("1.10.0")).unwrap();
        assert_eq!(alone.kind, AnnouncementKind::Update);
        assert!(alone.meant_for(now(), "1.9.0", |_| false));
        assert!(!alone.meant_for(now(), "1.10.0", |_| false));
        assert!(release("1.9.0") < release("1.10.0"));
        assert!(release("1.10.0") < release("1.10.1"));
        assert!(release("1.99.99") < release("2.0.0"));
    }

    #[test]
    fn an_unreadable_lowest_good_version_drops_the_announcement() {
        for written in [json!("newest"), json!("1.10"), json!(""), json!(110)] {
            assert_eq!(with("update_below", written), None);
        }
    }

    #[test]
    fn a_provider_limits_it_to_people_signed_in_there() {
        let spotify = with("provider", json!("spotify")).unwrap();
        assert!(spotify.meant_for(now(), "1.10.0", |kind| kind == "spotify"));
        assert!(!spotify.meant_for(now(), "1.10.0", |kind| kind == "youtube"));
    }

    #[test]
    fn nothing_and_wrong_shapes_are_no_announcement() {
        assert_eq!(parse(b"{}", now()).unwrap(), Reading::Nothing);
        let refused = br#"{"id":"a","until":"soon","title":{"en":"A"}}"#;
        assert_eq!(parse(refused, now()).unwrap(), Reading::Refused);
        assert_eq!(with("title", json!("Awaria")), None);
        assert_eq!(with("id", json!("")), None);
    }

    #[test]
    fn broken_and_oversize_bodies_are_refused() {
        assert!(parse(b"{\"id\":", now()).is_err());
        assert!(parse(b"[]", now()).is_err());
        assert!(parse(b"<html></html>", now()).is_err());
        let mut large = published().to_string().into_bytes();
        large.resize(LARGEST + 1, b' ');
        assert!(parse(&large, now()).is_err());
        large.pop();
        assert!(matches!(
            parse(&large, now()).unwrap(),
            Reading::Announced(_)
        ));
    }

    #[test]
    fn control_characters_and_direction_overrides_are_stripped_and_text_is_cut() {
        let dirty = with(
            "title",
            json!({"pl": " A\u{0}w\u{202E}a\u{2066}r\u{200F}i\u{1b}a\nSpotify "}),
        )
        .unwrap();
        assert_eq!(dirty.title("pl"), "Awaria Spotify");

        let long = with("title", json!({"pl": "ż".repeat(200)})).unwrap();
        assert_eq!(long.title("pl").chars().count(), TITLE);
        let long = with("text", json!({"pl": "ż".repeat(900)})).unwrap();
        assert_eq!(long.text("pl").unwrap().chars().count(), TEXT);
    }

    #[test]
    fn a_link_may_be_three_hundred_characters_long() {
        let base = "https://tafla.pages.dev/";
        let longest = format!("{base}{}", "a".repeat(LINK - base.len()));
        assert!(with("link", json!(longest)).unwrap().link.is_some());
        assert_eq!(
            with("link", json!(format!("{longest}a"))).unwrap().link,
            None
        );
    }

    #[test]
    fn only_the_two_homes_of_tafla_can_be_linked() {
        for link in [
            "https://github.com/xnexuu/tafla",
            "https://github.com/xnexuu/tafla/releases/latest",
            "https://tafla.pages.dev",
            "https://tafla.pages.dev/status?from=app",
        ] {
            assert!(with("link", json!(link)).unwrap().link.is_some(), "{link}");
        }
        for link in [
            "http://tafla.pages.dev",
            "https://tafla.pages.dev.example.com",
            "https://tafla.pages.dev@example.com",
            "https://someone@tafla.pages.dev",
            "https://tafla.pages.dev:8443",
            "https://github.com.example.com/xnexuu/tafla",
            "https://github.com/xnexuu/tafla-other",
            "https://github.com/xnexuu/tafla/../other",
            "https://github.com/xnexuu/tafla/%2e%2e/other",
            "https://github.com/xnexuu/tafla/..%2fother",
            "https://github.com/other/tafla",
            "https://example.com/?to=https://github.com/xnexuu/tafla",
            "https://gіthub.com/xnexuu/tafla",
            "file:///C:/Windows/System32/calc.exe",
            "javascript:alert(1)",
            "tafla://open",
        ] {
            assert_eq!(with("link", json!(link)).unwrap().link, None, "{link}");
        }
    }
}
