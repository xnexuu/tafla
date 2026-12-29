use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::Arc;

use gpui::SharedString;
use music::Lyrics as Sheet;
use sha2::{Digest as _, Sha256};
use translate::Language;

pub(super) type Flat = Vec<Option<String>>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Key(String);

pub(super) struct Page<'a> {
    pub(super) song: u64,
    pub(super) take: u64,
    pub(super) sheet: &'a Sheet,
}

#[derive(Clone)]
pub(super) struct Text {
    pub(super) song: u64,
    pub(super) take: u64,
    pub(super) key: Key,
    pub(super) lines: Arc<[String]>,
    starts: Arc<[usize]>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Translation {
    flat: Vec<Option<SharedString>>,
    starts: Arc<[usize]>,
}

impl Key {
    pub(super) fn as_str(&self) -> &str {
        &self.0
    }

    fn new(lines: &[String], to: Language) -> Self {
        let mut hash = Sha256::new();
        for line in lines {
            hash.update((line.len() as u64).to_le_bytes());
            hash.update(line);
        }
        let mut key = String::with_capacity(72);
        for byte in hash.finalize() {
            write!(key, "{byte:02x}").ok();
        }
        key.push(':');
        key.push_str(to.code());
        Self(key)
    }
}

impl Text {
    pub(super) fn new(page: &Page<'_>, to: Language) -> Self {
        let mut starts = Vec::new();
        let mut lines = Vec::new();
        match page.sheet {
            Sheet::Plain { text, .. } => {
                lines.extend(text.lines().map(str::to_owned));
                starts.extend(0..lines.len());
            }
            Sheet::Synced { lines: sung } => {
                for line in sung.iter() {
                    starts.push(lines.len());
                    lines.push(line.text.clone());
                    lines.extend(line.secondary.iter().map(|lane| lane.text.clone()));
                }
            }
        }
        Self {
            song: page.song,
            take: page.take,
            key: Key::new(&lines, to),
            lines: lines.into(),
            starts: starts.into(),
        }
    }

    pub(super) fn told(&self, flat: Flat) -> Option<Arc<Translation>> {
        let flat = flat
            .into_iter()
            .map(|line| line.filter(|line| !line.is_empty()))
            .map(|line| line.map(SharedString::from))
            .collect();
        self.laid(flat)
    }

    pub(super) fn over(&self, new: Vec<Option<SharedString>>, old: &Translation) -> Flat {
        new.into_iter()
            .zip(&old.flat)
            .map(|(new, old)| new.or_else(|| old.clone()).map(|line| line.to_string()))
            .collect()
    }

    pub(super) fn flat_lines(&self, row: usize) -> std::ops::Range<usize> {
        let end = self.lines.len();
        let start = |row: usize| self.starts.get(row).copied().unwrap_or(end);
        start(row)..start(row + 1)
    }

    pub(super) fn laid(&self, flat: Vec<Option<SharedString>>) -> Option<Arc<Translation>> {
        let whole = flat.len() == self.lines.len() && flat.iter().any(Option::is_some);
        whole.then(|| {
            Arc::new(Translation {
                flat,
                starts: self.starts.clone(),
            })
        })
    }

    pub(super) fn borrowed(
        &self,
        from: &Self,
        translation: &Translation,
    ) -> (Vec<Option<SharedString>>, bool) {
        let known = from
            .lines
            .iter()
            .map(|line| line.trim())
            .zip(&translation.flat)
            .collect::<HashMap<_, _>>();
        let mut whole = true;
        let flat = self
            .lines
            .iter()
            .map(|line| {
                let found = known.get(line.trim());
                whole &= found.is_some() || !translate::sung(line);
                found.copied().cloned().flatten()
            })
            .collect();
        (flat, whole)
    }
}

impl Translation {
    pub fn line(&self, line: usize) -> Option<&SharedString> {
        self.flat.get(*self.starts.get(line)?)?.as_ref()
    }

    pub fn lane(&self, line: usize, lane: usize) -> Option<&SharedString> {
        let at = self.starts.get(line)? + 1 + lane;
        let inside = self.starts.get(line + 1).is_none_or(|next| at < *next);
        self.flat.get(at).filter(|_| inside)?.as_ref()
    }

    pub fn alike(&self, other: &Self, row: usize) -> bool {
        self.told(row)
            .is_some_and(|told| other.told(row) == Some(told))
    }

    fn told(&self, row: usize) -> Option<&[Option<SharedString>]> {
        let end = self.starts.get(row + 1).copied();
        self.flat
            .get(*self.starts.get(row)?..end.unwrap_or(self.flat.len()))
    }

    pub(super) fn at(&self, flat: usize) -> Option<&SharedString> {
        self.flat.get(flat)?.as_ref()
    }

    pub(super) fn flat(&self) -> Flat {
        let line = |line: &Option<SharedString>| line.as_ref().map(ToString::to_string);
        self.flat.iter().map(line).collect()
    }

    pub fn lines(&self) -> usize {
        self.starts.len()
    }
}

#[cfg(test)]
mod tests {
    use music::{LyricsLane, LyricsLine};

    use super::*;

    fn page(sheet: &Sheet) -> Text {
        let page = Page {
            song: 1,
            take: 1,
            sheet,
        };
        Text::new(&page, Language::Polish)
    }

    fn sung(lines: &[(&str, &[&str])]) -> Sheet {
        Sheet::Synced {
            lines: lines
                .iter()
                .map(|(text, lanes)| LyricsLine {
                    text: (*text).to_owned(),
                    secondary: lanes
                        .iter()
                        .map(|lane| LyricsLane {
                            text: (*lane).to_owned(),
                            ..LyricsLane::default()
                        })
                        .collect(),
                    ..LyricsLine::default()
                })
                .collect(),
        }
    }

    fn told(lines: &[&str]) -> Flat {
        lines
            .iter()
            .map(|line| (!line.is_empty()).then(|| (*line).to_owned()))
            .collect()
    }

    #[test]
    fn every_voice_keeps_its_own_translation() {
        let text = page(&sung(&[
            ("one", &["back", "far"]),
            ("two", &[]),
            ("three", &["low"]),
        ]));
        let told = text.told(told(&["1", "", "f", "2", "3", "l"])).unwrap();
        assert_eq!(told.line(0).unwrap(), "1");
        assert_eq!(told.lane(0, 0), None);
        assert_eq!(told.lane(0, 1).unwrap(), "f");
        assert_eq!(told.lane(0, 2), None);
        assert_eq!(told.line(1).unwrap(), "2");
        assert_eq!(told.lane(1, 0), None);
        assert_eq!(told.lane(2, 0).unwrap(), "l");
        assert_eq!(told.lane(2, 1), None);
        assert_eq!((told.line(3), told.lines()), (None, 3));
    }

    #[test]
    fn a_row_changes_with_any_of_its_voices() {
        let text = page(&sung(&[
            ("one", &["back"]),
            ("two", &[]),
            ("three", &["low"]),
        ]));
        let old = text.told(told(&["1", "", "2", "", ""])).unwrap();
        let new = text.told(told(&["1", "b", "2", "3", ""])).unwrap();
        let alike = (0..4).map(|row| old.alike(&new, row)).collect::<Vec<_>>();
        assert_eq!(alike, [false, true, false, false]);
    }

    #[test]
    fn plain_lyrics_are_told_line_by_line() {
        let text = page(&lyrics::plain("one\n\ntwo"));
        let told = text.told(told(&["1", "", "2"])).unwrap();
        let lines = (0..3).map(|line| told.line(line)).collect::<Vec<_>>();
        assert_eq!(lines, [Some(&"1".into()), None, Some(&"2".into())]);
        assert_eq!(told.lane(0, 0), None);
    }

    #[test]
    fn a_translation_with_nothing_in_it_or_of_other_lyrics_is_none() {
        let text = page(&lyrics::plain("one\ntwo"));
        assert!(text.told(told(&["", ""])).is_none());
        assert!(text.told(told(&["1"])).is_none());
    }

    #[test]
    fn the_key_tells_lines_and_languages_apart() {
        let key = |lines: &str, to| {
            let sheet = lyrics::plain(lines);
            let page = Page {
                song: 1,
                take: 1,
                sheet: &sheet,
            };
            Text::new(&page, to).key
        };
        let one = key("ab\nc", Language::Polish);
        assert_eq!(one, key("ab\nc", Language::Polish));
        assert_ne!(one, key("a\nbc", Language::Polish));
        assert_ne!(one, key("ab\nc", Language::German));
    }

    #[test]
    fn lyrics_from_another_source_borrow_the_lines_they_share() {
        let old = page(&lyrics::plain("one\ntwo\nyeah"));
        let told = old.told(told(&["1", "2", ""])).unwrap();
        let same = page(&sung(&[("two ", &[]), ("oh oh", &[]), ("one", &[])]));
        let (flat, whole) = same.borrowed(&old, &told);
        assert!(whole);
        assert_eq!(flat, [Some("2".into()), None, Some("1".into())]);
        let other = page(&lyrics::plain("one\nthree"));
        let (flat, whole) = other.borrowed(&old, &told);
        assert!(!whole);
        assert_eq!(flat, [Some("1".into()), None]);
    }
}
