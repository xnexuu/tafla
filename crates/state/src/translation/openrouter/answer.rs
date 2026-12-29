use std::collections::HashMap;

use serde::Deserialize;
use serde_json::Value;
use translate::{Language, detect_line, detect_song, sung};

use super::request::Order;
use crate::translation::text::Flat;

const QUIET_WORDS: usize = 3;
const NAME_WORDS: usize = 4;
const MOST_SPREAD: usize = 4;
const SPARE_LETTERS: usize = 60;
const FIRST_WIDE: char = '\u{2e80}';
const MARKS: [&str; 11] = [
    "```", "**", "__", "{\"", "\"n\":", "</", "<br", "&amp;", "&quot;", "&#", "://",
];
const BRACKETS: &[char] = &['(', '[', '{', '（', '【', '［'];
const TURNS: std::ops::RangeInclusive<char> = '\u{202a}'..='\u{202e}';
const ISOLATES: std::ops::RangeInclusive<char> = '\u{2066}'..='\u{2069}';

#[derive(Clone, Debug, PartialEq, Eq)]
enum Slot {
    Waiting,
    Quiet,
    Told(String),
}

pub(super) struct Draft<'a> {
    order: &'a Order,
    sent: Vec<usize>,
    slots: Vec<Slot>,
    asked: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub(in crate::translation) struct Told {
    pub(in crate::translation) flat: Flat,
    pub(in crate::translation) missing: Vec<usize>,
}

#[derive(Deserialize)]
struct Entry {
    n: Value,
    #[serde(default)]
    text: Option<String>,
}

impl<'a> Draft<'a> {
    pub(super) fn new(order: &'a Order) -> Self {
        let worded = |line: &&usize| order.lines[**line].chars().any(char::is_alphabetic);
        let all = (0..order.lines.len()).collect::<Vec<_>>();
        let slots = order
            .lines
            .iter()
            .enumerate()
            .map(|(at, line)| match order.known.get(at).cloned().flatten() {
                Some(known) => Slot::Told(known),
                None if sung(line) => Slot::Waiting,
                None => Slot::Quiet,
            })
            .collect();
        Self {
            order,
            sent: all.iter().filter(worded).copied().collect(),
            slots,
            asked: 0,
        }
    }

    pub(super) fn sent(&self) -> &[usize] {
        &self.sent
    }

    pub(super) fn missing(&self) -> Vec<usize> {
        self.sent
            .iter()
            .copied()
            .filter(|&line| self.slots[line] == Slot::Waiting)
            .collect()
    }

    pub(super) fn take(&mut self, content: &str) {
        self.asked += 1;
        let mut told = HashMap::<usize, Option<String>>::new();
        for entry in entries(content, self.sent.len() * 4) {
            let Some(&line) = numbered(&entry.n).and_then(|at| self.sent.get(at)) else {
                continue;
            };
            let text = entry.text.unwrap_or_default();
            told.entry(line)
                .and_modify(|had| {
                    if had.as_ref().is_some_and(|had| had.trim() != text.trim()) {
                        *had = None;
                    }
                })
                .or_insert(Some(text));
        }
        let mut fresh = Vec::new();
        for line in self.missing() {
            let Some(Some(text)) = told.get(&line) else {
                continue;
            };
            let slot = self.weighed(&self.order.lines[line], text);
            if slot != Slot::Waiting {
                fresh.push((line, slot));
            }
        }
        if self.astray(&fresh) {
            return;
        }
        for (line, slot) in fresh {
            self.slots[line] = slot;
        }
        self.repeat();
    }

    pub(super) fn finish(self) -> Option<Told> {
        let told = |slot: &Slot| matches!(slot, Slot::Told(_));
        if !self.slots.iter().any(told) {
            return None;
        }
        Some(Told {
            missing: self.missing(),
            flat: self
                .slots
                .into_iter()
                .map(|slot| match slot {
                    Slot::Told(text) => Some(text),
                    Slot::Waiting | Slot::Quiet => None,
                })
                .collect(),
        })
    }

    fn repeat(&mut self) {
        let known = self
            .order
            .lines
            .iter()
            .zip(&self.slots)
            .filter(|(line, slot)| sung(line) && **slot != Slot::Waiting)
            .map(|(line, slot)| (line.trim(), slot.clone()))
            .collect::<HashMap<_, _>>();
        for (line, slot) in self.order.lines.iter().zip(&mut self.slots) {
            if *slot == Slot::Waiting
                && let Some(known) = known.get(line.trim())
            {
                *slot = known.clone();
            }
        }
    }

    fn weighed(&self, source: &str, told: &str) -> Slot {
        let source = source.trim();
        let told = told.split_whitespace().collect::<Vec<_>>().join(" ");
        let words = source.split_whitespace().count();
        if told.is_empty() {
            return match words <= QUIET_WORDS && !source.chars().any(|letter| letter >= FIRST_WIDE)
            {
                true => Slot::Quiet,
                false => Slot::Waiting,
            };
        }
        if told.to_lowercase() == source.to_lowercase() {
            let own = detect_line(source, self.order.from, &[self.order.to]) == self.order.to;
            return match words < NAME_WORDS || own || self.asked > 1 {
                true => Slot::Quiet,
                false => Slot::Waiting,
            };
        }
        match told.chars().any(char::is_alphanumeric)
            && told.chars().count() <= room(source)
            && !marked(source, &told)
        {
            true => Slot::Told(told),
            false => Slot::Waiting,
        }
    }

    fn astray(&self, fresh: &[(usize, Slot)]) -> bool {
        let to = self.order.to;
        let texts = fresh
            .iter()
            .filter_map(|(_, slot)| match slot {
                Slot::Told(text) => Some(text.clone()),
                Slot::Waiting | Slot::Quiet => None,
            })
            .collect::<Vec<_>>();
        detect_song(&texts)
            .filter(|found| !found.understood_by(to))
            .is_some_and(|found| foreign(&texts, to, found) * 2 > texts.len())
    }
}

fn foreign(texts: &[String], to: Language, found: Language) -> usize {
    texts
        .iter()
        .filter(|text| detect_line(text, to, &[found]) == found)
        .count()
}

fn numbered(told: &Value) -> Option<usize> {
    let number = match told {
        Value::String(text) => text.trim().parse().ok()?,
        told => told.as_u64()?,
    };
    usize::try_from(number).ok()?.checked_sub(1)
}

fn entries(content: &str, most: usize) -> Vec<Entry> {
    let mut found = Vec::new();
    let mut rest = content;
    while found.len() < most
        && let Some(at) = rest.find('{')
    {
        rest = &rest[at..];
        let mut stream = serde_json::Deserializer::from_str(rest).into_iter::<Entry>();
        match stream.next() {
            Some(Ok(entry)) => {
                found.push(entry);
                rest = &rest[stream.byte_offset()..];
            }
            _ => rest = &rest[1..],
        }
    }
    found
}

fn room(source: &str) -> usize {
    let weight = |letter: char| match letter >= FIRST_WIDE {
        true => MOST_SPREAD,
        false => 1,
    };
    source.chars().map(weight).sum::<usize>() * MOST_SPREAD + SPARE_LETTERS
}

fn marked(source: &str, told: &str) -> bool {
    let steers =
        |letter: char| letter.is_control() || TURNS.contains(&letter) || ISOLATES.contains(&letter);
    let tagged = told.contains('<') && told.contains('>') && !source.contains('<');
    tagged
        || told.chars().any(steers)
        || told.contains(BRACKETS) && !source.contains(BRACKETS)
        || MARKS
            .iter()
            .any(|mark| told.contains(mark) && !source.contains(mark))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const SONG: [&str; 6] = [
        "I count the lamps along the empty road",
        "(ooh, ooh)",
        "Nobody told me that the bridge was closed",
        "",
        "Man, this whole damn town is fast asleep",
        "I count the lamps along the empty road",
    ];

    fn order(lines: &[&str]) -> Order {
        Order {
            title: "Lamps".to_owned(),
            artist: "Nobody".to_owned(),
            from: Language::English,
            to: Language::Polish,
            lines: lines.iter().map(|line| (*line).to_owned()).collect(),
            known: Vec::new(),
        }
    }

    fn told(lines: &[(usize, &str)]) -> String {
        let lines = lines
            .iter()
            .map(|(n, text)| json!({ "n": n, "text": text }))
            .collect::<Vec<_>>();
        json!({ "lines": lines }).to_string()
    }

    const LAMPS: &str = "Liczę latarnie przy pustej drodze";
    const BRIDGE: &str = "Nikt mi nie mówił, że most jest zamknięty";
    const TOWN: &str = "Stary, całe to cholerne miasto śpi";

    #[test]
    fn lines_are_matched_by_number_in_any_order() {
        let order = order(&SONG);
        let mut draft = Draft::new(&order);
        assert_eq!(draft.sent(), [0, 1, 2, 4, 5]);
        assert_eq!(draft.missing(), [0, 2, 4, 5]);
        draft.take(&told(&[
            (4, TOWN),
            (3, BRIDGE),
            (1, LAMPS),
            (2, "uu"),
            (5, LAMPS),
        ]));
        let told = draft.finish().unwrap();
        assert!(told.missing.is_empty());
        let flat = [
            Some(LAMPS),
            None,
            Some(BRIDGE),
            None,
            Some(TOWN),
            Some(LAMPS),
        ];
        assert_eq!(told.flat, flat.map(|line| line.map(str::to_owned)));
    }

    #[test]
    fn a_line_left_out_or_made_up_changes_no_other() {
        let order = order(&SONG);
        let mut draft = Draft::new(&order);
        draft.take(&told(&[
            (1, LAMPS),
            (0, "zero"),
            (9, "nikt o to nie pytał"),
            (3, BRIDGE),
        ]));
        assert_eq!(draft.missing(), [4]);
        draft.take(&told(&[(4, TOWN), (1, "coś zupełnie innego")]));
        let told = draft.finish().unwrap();
        assert_eq!(told.flat[0].as_deref(), Some(LAMPS));
        assert_eq!(told.flat[5].as_deref(), Some(LAMPS));
        assert!(told.missing.is_empty());
    }

    #[test]
    fn a_number_told_twice_is_not_believed() {
        let order = order(&SONG);
        let mut draft = Draft::new(&order);
        draft.take(&told(&[(1, LAMPS), (3, BRIDGE), (3, TOWN), (4, TOWN)]));
        assert_eq!(draft.missing(), [2]);
    }

    #[test]
    fn strange_lines_are_not_shown() {
        let order = order(&SONG);
        let long = "bardzo ".repeat(60);
        for strange in [
            "",
            "...",
            "<b>Nikt mi nie mówił</b>",
            "**Nikt** mi nie mówił",
            "Nikt mi nie mówił (przypis: most to przenośnia)",
            "Zobacz https://example.com",
            "Nikt mi nie\u{202e} mówił",
            "Nikt mi nie\u{7} mówił",
            SONG[2],
            long.as_str(),
        ] {
            let mut draft = Draft::new(&order);
            draft.take(&told(&[(1, LAMPS), (3, strange), (4, TOWN)]));
            assert_eq!(draft.missing(), [2], "{strange}");
        }
    }

    #[test]
    fn a_short_line_of_sound_may_stay_empty() {
        let order = order(&["Skrrt pow", "Nobody told me that the bridge was closed"]);
        let mut draft = Draft::new(&order);
        draft.take(&told(&[(1, ""), (2, BRIDGE)]));
        assert!(draft.missing().is_empty());
        assert_eq!(draft.finish().unwrap().flat[0], None);
    }

    #[test]
    fn an_answer_in_another_language_is_no_answer() {
        let order = order(&SONG);
        let mut draft = Draft::new(&order);
        draft.take(&told(&[
            (1, "Ich zähle die Laternen an der leeren Straße"),
            (3, "Niemand hat mir gesagt, dass die Brücke zu ist"),
            (4, "Mann, diese ganze verdammte Stadt schläft tief"),
        ]));
        assert_eq!(draft.missing(), [0, 2, 4, 5]);
        assert!(draft.finish().is_none());
    }

    #[test]
    fn an_answer_around_the_list_or_cut_short_still_gives_its_lines() {
        let order = order(&SONG);
        let whole = told(&[(1, LAMPS), (3, BRIDGE), (4, TOWN)]);
        let fenced = format!("Here you are:\n```json\n{whole}\n```\nEnjoy!");
        let mut draft = Draft::new(&order);
        draft.take(&fenced);
        assert!(draft.missing().is_empty());
        let mut draft = Draft::new(&order);
        draft.take(&whole[..whole.len() - 12]);
        assert_eq!(draft.missing(), [4]);
    }

    #[test]
    fn what_is_not_json_gives_nothing() {
        let order = order(&SONG);
        let nested = "{\"a\":".repeat(5_000);
        for content in ["", "Sorry, no.", "{{{{", "[1, 2", "null", nested.as_str()] {
            let mut draft = Draft::new(&order);
            draft.take(content);
            assert_eq!(draft.missing().len(), 4);
            assert!(draft.finish().is_none());
        }
    }

    #[test]
    fn lines_known_before_are_not_asked_for() {
        let mut order = order(&SONG);
        order.known = vec![Some(LAMPS.to_owned()), None, None, None, None, None];
        let draft = Draft::new(&order);
        assert_eq!(draft.missing(), [2, 4, 5]);
        assert_eq!(draft.finish().unwrap().flat[0].as_deref(), Some(LAMPS));
    }
}
