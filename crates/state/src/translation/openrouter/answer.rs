use std::collections::{BTreeMap, HashMap, HashSet};

use serde_json::Value;
use translate::{LONGEST_LINE, Language, detect_line, detect_song, sung};

use super::reader::{Entry, Reader};
use super::request::Order;
use crate::translation::text::Flat;

const MOST_ENTRIES: usize = 4;
const TELLING_LETTERS: usize = 12;
const MOST_ACCENTS: usize = 2;
const NAME_WORDS: usize = 4;
const MOST_SPREAD: usize = 4;
const SPARE_LETTERS: usize = 60;
const FIRST_WIDE: char = '\u{2e80}';
const MARKS: [&str; 12] = [
    "```", "**", "__", "{\"", "\"n\":", "</", "<br", "&amp;", "&quot;", "&#", "://", "|",
];
const BRACKETS: &[char] = &['(', '[', '{', '（', '【', '［'];
const TURNS: std::ops::RangeInclusive<char> = '\u{202a}'..='\u{202e}';
const ISOLATES: std::ops::RangeInclusive<char> = '\u{2066}'..='\u{2069}';
const UNSEEN: [char; 8] = [
    '\u{200e}', '\u{200f}', '\u{61c}', '\u{200b}', '\u{2060}', '\u{feff}', '\u{ad}', '\u{fffd}',
];
const JOINERS: [char; 2] = ['\u{200c}', '\u{200d}'];
const ACCENTS: [std::ops::RangeInclusive<char>; 6] = [
    '\u{300}'..='\u{36f}',
    '\u{64b}'..='\u{65f}',
    '\u{1ab0}'..='\u{1aff}',
    '\u{1dc0}'..='\u{1dff}',
    '\u{20d0}'..='\u{20ff}',
    '\u{fe20}'..='\u{fe2f}',
];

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
    before: Vec<Slot>,
    reader: Reader,
    told: BTreeMap<usize, Answer>,
    asked: usize,
}

struct Answer {
    text: String,
    slot: Slot,
    twice: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::translation) struct Told {
    pub(in crate::translation) flat: Flat,
    pub(in crate::translation) missing: Vec<usize>,
}

impl<'a> Draft<'a> {
    pub(super) fn new(order: &'a Order) -> Self {
        let slots = order
            .lines
            .iter()
            .enumerate()
            .map(|(at, line)| match order.known.get(at).cloned().flatten() {
                Some(known) if known.is_empty() => Slot::Quiet,
                Some(known) => Slot::Told(known),
                None if sung(line) => Slot::Waiting,
                None => Slot::Quiet,
            })
            .collect::<Vec<_>>();
        Self {
            order,
            sent: sendable(&order.lines),
            before: slots.clone(),
            slots,
            reader: Reader::default(),
            told: BTreeMap::new(),
            asked: 0,
        }
    }

    pub(super) fn order(&self) -> &'a Order {
        self.order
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

    pub(super) fn wanted(&self) -> Vec<usize> {
        let mut asked = HashSet::new();
        let mut wanted = self.missing();
        wanted.retain(|&line| asked.insert(self.order.lines[line].trim()));
        wanted
    }

    pub(super) fn begin(&mut self) {
        self.asked += 1;
        self.before = self.slots.clone();
        self.reader = Reader::new(self.sent.len() * MOST_ENTRIES);
        self.told.clear();
    }

    pub(super) fn push(&mut self, piece: &str) -> bool {
        let entries = self.reader.push(piece);
        !entries.is_empty() && self.enter(entries, false)
    }

    pub(super) fn end(&mut self) -> bool {
        let entries = self.reader.end();
        self.enter(entries, true)
    }

    pub(super) fn answered(&self) -> bool {
        self.reader.found() > 0
    }

    pub(super) fn full(&self) -> bool {
        self.reader.full()
    }

    #[cfg(test)]
    pub(super) fn take(&mut self, content: &str) {
        self.begin();
        self.push(content);
        self.end();
    }

    fn enter(&mut self, entries: Vec<Entry>, ended: bool) -> bool {
        for entry in entries {
            let Some(&line) = numbered(&entry.n).and_then(|at| self.sent.get(at)) else {
                continue;
            };
            let text = entry.text.unwrap_or_default();
            if let Some(had) = self.told.get_mut(&line) {
                had.twice |= had.text.trim() != text.trim();
                continue;
            }
            let slot = match self.before[line] {
                Slot::Waiting => self.weighed(&self.order.lines[line], &text),
                _ => Slot::Waiting,
            };
            let answer = Answer {
                text,
                slot,
                twice: false,
            };
            self.told.insert(line, answer);
        }
        let fresh = self
            .told
            .iter()
            .filter(|(_, answer)| !answer.twice && answer.slot != Slot::Waiting)
            .map(|(&line, answer)| (line, answer.slot.clone()))
            .collect::<Vec<_>>();
        let slots = match self.trusted(&fresh, ended) {
            Some(false) => self.before.clone(),
            None => return false,
            Some(true) => {
                let mut slots = self.before.clone();
                for (line, slot) in fresh {
                    slots[line] = slot;
                }
                self.repeated(slots)
            }
        };
        let changed = slots != self.slots;
        self.slots = slots;
        changed
    }

    pub(super) fn told(&self) -> Told {
        Told {
            missing: self.missing(),
            flat: self
                .slots
                .iter()
                .map(|slot| match slot {
                    Slot::Told(text) => Some(text.clone()),
                    Slot::Waiting | Slot::Quiet => None,
                })
                .collect(),
        }
    }

    pub(super) fn finish(self) -> Option<Told> {
        Some(self.told()).filter(|told| told.flat.iter().any(Option::is_some))
    }

    fn repeated(&self, mut slots: Vec<Slot>) -> Vec<Slot> {
        let known = self
            .order
            .lines
            .iter()
            .zip(&slots)
            .filter(|(line, slot)| sung(line) && **slot != Slot::Waiting)
            .map(|(line, slot)| (line.trim(), slot.clone()))
            .collect::<HashMap<_, _>>();
        for (line, slot) in self.order.lines.iter().zip(&mut slots) {
            if *slot == Slot::Waiting
                && let Some(known) = known.get(line.trim())
            {
                *slot = known.clone();
            }
        }
        slots
    }

    fn weighed(&self, source: &str, told: &str) -> Slot {
        let source = source.trim();
        let told = told.split_whitespace().collect::<Vec<_>>().join(" ");
        let words = source.split_whitespace().count();
        if told.is_empty() {
            return Slot::Quiet;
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
            && !marked(source, &told, self.order.to)
        {
            true => Slot::Told(told),
            false => Slot::Waiting,
        }
    }

    fn trusted(&self, fresh: &[(usize, Slot)], ended: bool) -> Option<bool> {
        let to = self.order.to;
        let texts = fresh
            .iter()
            .filter_map(|(_, slot)| match slot {
                Slot::Told(text) => Some(text.clone()),
                Slot::Waiting | Slot::Quiet => None,
            })
            .collect::<Vec<_>>();
        let letters = texts.iter().flat_map(|text| text.chars());
        let letters = letters.filter(|letter| letter.is_alphabetic());
        if !ended && !texts.is_empty() && letters.take(TELLING_LETTERS).count() < TELLING_LETTERS {
            return None;
        }
        let astray = detect_song(&texts)
            .filter(|found| !found.understood_by(to))
            .is_some_and(|found| foreign(&texts, to, found) * 2 > texts.len());
        match (astray, ended) {
            (true, false) => None,
            (astray, _) => Some(!astray),
        }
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

pub(super) fn sendable(lines: &[String]) -> Vec<usize> {
    let worded = |line: &String| {
        line.chars().any(char::is_alphabetic) && line.chars().count() <= LONGEST_LINE
    };
    (0..lines.len())
        .filter(|&line| worded(&lines[line]))
        .collect()
}

fn room(source: &str) -> usize {
    let weight = |letter: char| match letter >= FIRST_WIDE {
        true => MOST_SPREAD,
        false => 1,
    };
    source.chars().map(weight).sum::<usize>() * MOST_SPREAD + SPARE_LETTERS
}

fn piled(told: &str) -> bool {
    let mut pile = 0;
    told.chars().any(|letter| {
        pile = match ACCENTS.iter().any(|accents| accents.contains(&letter)) {
            true => pile + 1,
            false => 0,
        };
        pile > MOST_ACCENTS
    })
}

fn marked(source: &str, told: &str, to: Language) -> bool {
    let joins = to == Language::Persian;
    let steers = |letter: char| {
        letter.is_control()
            || TURNS.contains(&letter)
            || ISOLATES.contains(&letter)
            || UNSEEN.contains(&letter)
            || JOINERS.contains(&letter) && !joins && !source.contains(letter)
    };
    let tagged = told.contains('<') && told.contains('>') && !source.contains('<');
    tagged
        || piled(told)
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
            gate: Default::default(),
            tries: Default::default(),
            parts: Default::default(),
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
            "...",
            "Nikt mi nie\u{200e} mówił",
            "Nikt mi nie\u{200f} mówił",
            "Nikt mi nie\u{61c} mówił",
            "Nikt mi nie\u{200b} mówił",
            "Nikt mi nie\u{200c} mówił",
            "Nikt mi nie\u{feff} mówił",
            "Nikt mi ni\u{301}\u{302}\u{303}\u{304}e mówił",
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
    fn a_line_answered_with_nothing_is_answered() {
        let order = order(&[
            "Skrrt pow brra bada boom",
            "Nobody told me that the bridge was closed",
        ]);
        let mut draft = Draft::new(&order);
        draft.take(&told(&[(1, ""), (2, BRIDGE)]));
        assert!(draft.missing().is_empty());
        assert_eq!(draft.finish().unwrap().flat[0], None);
    }

    #[test]
    fn a_language_keeps_the_marks_it_needs() {
        let mut order = order(&["Nobody told me that the bridge was closed"]);
        order.to = Language::Persian;
        let mut draft = Draft::new(&order);
        draft.take(&told(&[(1, "هیچ‌کس به من نگفت که پل بسته است")]));
        assert!(draft.missing().is_empty());
        order.to = Language::Vietnamese;
        let mut draft = Draft::new(&order);
        draft.take(&told(&[(
            1,
            "Không ai nói với tôi là cầu đã đóng ê\u{301}",
        )]));
        assert!(draft.missing().is_empty());
    }

    #[test]
    fn a_line_too_long_to_be_sung_is_not_sent() {
        let long = "la nuit ".repeat(100);
        let order = order(&[SONG[0], &long]);
        assert_eq!(Draft::new(&order).sent(), [0]);
    }

    #[test]
    fn a_hostile_answer_is_given_up_soon() {
        let order = order(&SONG);
        let good = told(&[(1, LAMPS), (3, BRIDGE), (4, TOWN)]);
        for before in ["{\"x\": 1} ".repeat(500), " ".repeat(200_000)] {
            let mut draft = Draft::new(&order);
            draft.take(&format!("{before}{good}"));
            assert_eq!(draft.missing().len(), 4);
        }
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
