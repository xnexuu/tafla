use std::collections::BTreeSet;

use super::fold_spaced;

const VERSIONS: &[(&str, &str)] = &[
    ("live", "live"),
    ("concert", "live"),
    ("koncert", "live"),
    ("unplugged", "live"),
    ("session", "session"),
    ("sessions", "session"),
    ("acoustic", "acoustic"),
    ("akustycznie", "acoustic"),
    ("akustyczna", "acoustic"),
    ("remix", "remix"),
    ("remixed", "remix"),
    ("remixes", "remix"),
    ("rmx", "remix"),
    ("refix", "remix"),
    ("flip", "remix"),
    ("bootleg", "remix"),
    ("rework", "remix"),
    ("reworked", "remix"),
    ("mashup", "mashup"),
    ("medley", "mashup"),
    ("mix", "mix"),
    ("vip", "vip"),
    ("dub", "dub"),
    ("edit", "edit"),
    ("radio", "edit"),
    ("extended", "extended"),
    ("instrumental", "instrumental"),
    ("karaoke", "karaoke"),
    ("acapella", "acapella"),
    ("cappella", "acapella"),
    ("acappella", "acapella"),
    ("cover", "cover"),
    ("covers", "cover"),
    ("covered", "cover"),
    ("tribute", "cover"),
    ("demo", "demo"),
    ("demos", "demo"),
    ("outtake", "demo"),
    ("rehearsal", "demo"),
    ("alternate", "alternate"),
    ("alternative", "alternate"),
    ("take", "alternate"),
    ("sped", "sped up"),
    ("speed", "sped up"),
    ("nightcore", "sped up"),
    ("slowed", "slowed"),
    ("daycore", "slowed"),
    ("reverb", "slowed"),
    ("8d", "8d"),
    ("boosted", "boosted"),
    ("chopped", "chopped"),
    ("screwed", "chopped"),
    ("orchestral", "orchestral"),
    ("symphonic", "orchestral"),
    ("piano", "piano"),
    ("lofi", "lofi"),
    ("reprise", "reprise"),
    ("interlude", "interlude"),
    ("intro", "intro"),
    ("outro", "outro"),
    ("skit", "skit"),
    ("mono", "mono"),
    ("drumless", "drumless"),
    ("rerecorded", "rerecorded"),
    ("recorded", "rerecorded"),
];

const ALBUM_VERSIONS: &[&str] = &[
    "live",
    "acoustic",
    "remix",
    "instrumental",
    "karaoke",
    "acapella",
    "cover",
    "demo",
    "sped up",
    "slowed",
    "orchestral",
    "piano",
    "lofi",
    "rerecorded",
];

const NEUTRAL: &[&str] = &[
    "remaster",
    "remastered",
    "remasterizado",
    "remasterizada",
    "remasterise",
    "remasterisee",
    "digital",
    "digitally",
    "version",
    "wersja",
    "ver",
    "album",
    "albumowa",
    "single",
    "original",
    "oryginalna",
    "deluxe",
    "expanded",
    "edition",
    "special",
    "anniversary",
    "bonus",
    "track",
    "official",
    "officiel",
    "oficial",
    "oficjalny",
    "oficjalne",
    "audio",
    "video",
    "videoclip",
    "teledysk",
    "clip",
    "music",
    "lyric",
    "lyrics",
    "lyrical",
    "tekst",
    "visualizer",
    "visualiser",
    "hd",
    "hq",
    "uhd",
    "4k",
    "mv",
    "m",
    "v",
    "stereo",
    "explicit",
    "uncensored",
    "dirty",
    "clean",
    "censored",
    "soundtrack",
    "ost",
    "motion",
    "picture",
    "the",
    "a",
    "an",
    "and",
    "with",
    "of",
    "in",
    "at",
    "from",
    "w",
    "z",
    "na",
    "by",
    "up",
    "re",
];

const REMASTERS: &[&str] = &[
    "remaster",
    "remastered",
    "remasterizado",
    "remasterizada",
    "remasterise",
    "remasterisee",
];

const GUEST_WORDS: &[&str] = &["feat", "ft", "featuring", "with", "w"];
const CREDIT_WORDS: &[&str] = &["prod", "produced"];
const HEAD_GUESTS: &[&str] = &[" feat. ", " feat ", " ft. ", " ft ", " featuring "];
const DASHES: &[&str] = &[" - ", " – ", " — ", " | "];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Reading {
    pub head: String,
    pub base: String,
    pub full: String,
    pub stem: String,
    pub script: String,
    pub asides: Vec<String>,
    pub guests: Vec<String>,
    pub versions: BTreeSet<&'static str>,
    pub trailing: BTreeSet<&'static str>,
    pub details: BTreeSet<String>,
    pub extras: BTreeSet<String>,
    pub numbers: BTreeSet<String>,
    pub remaster: bool,
    pub explicit: Option<bool>,
    pub version_text: Vec<String>,
    masked: String,
}

enum Piece {
    Guests(Vec<String>),
    Version {
        kinds: BTreeSet<&'static str>,
        details: BTreeSet<String>,
    },
    Neutral {
        remaster: bool,
        explicit: Option<bool>,
    },
    Extra,
}

impl Reading {
    pub fn of(title: &str) -> Self {
        let (mut head, mut brackets) = split_brackets(&straightened(title));
        if head.trim().is_empty() {
            head = title.trim().to_owned();
            brackets.clear();
        }
        let mut segments = split_dashes(&head).into_iter();
        let mut reading = Self::default();
        let mut head = segments.next().unwrap_or_default();
        let rest: Vec<String> = segments.collect();

        if let Some((before, guests)) = cut_guests(&head) {
            reading.guests.extend(people(&guests));
            head = before;
        }
        for piece in &rest {
            reading.take(piece, true);
        }
        for piece in &brackets {
            reading.take(piece, false);
        }

        let words = words(&head);
        reading.base = joined(&words);
        let mut stem = words.as_slice();
        while let Some((kind, left)) = trailing(stem) {
            reading.trailing.insert(kind);
            stem = left;
        }
        reading.stem = joined(stem);
        let mut full = words.clone();
        full.extend(
            brackets
                .iter()
                .filter(|piece| matches!(classify(piece), Piece::Extra))
                .flat_map(|piece| self::words(piece)),
        );
        reading
            .numbers
            .extend(full.iter().filter(|word| numeric(word)).cloned());
        reading.full = joined(&full);
        reading.script = scripted(&head);
        reading.masked = masked(&head);
        reading.head = head.trim().to_owned();
        reading
    }

    fn take(&mut self, piece: &str, dashed: bool) {
        match classify(piece) {
            Piece::Guests(guests) => self.guests.extend(guests),
            Piece::Version { kinds, details } => {
                self.versions.extend(kinds);
                self.details.extend(details);
                self.version_text.push(piece.trim().to_owned());
                if let Some((_, guests)) = cut_guests(&format!(" {piece} ")) {
                    self.guests.extend(people(&guests));
                }
            }
            Piece::Neutral { remaster, explicit } => {
                self.remaster |= remaster;
                self.explicit = self.explicit.or(explicit);
            }
            Piece::Extra => {
                let words = words(piece);
                self.numbers
                    .extend(words.iter().filter(|word| numeric(word)).cloned());
                match dashed {
                    true => self.asides.push(piece.trim().to_owned()),
                    false => drop(self.extras.insert(joined(&words))),
                }
            }
        }
    }

    pub fn names_exactly(&self, other: &Self) -> bool {
        if self.full.is_empty() || other.full.is_empty() {
            return !self.head.is_empty() && self.head.to_lowercase() == other.head.to_lowercase();
        }
        self.full == other.full
            || (self.base == other.base && self.extras == other.extras)
            || (self.stem == other.stem
                && self.extras == other.extras
                && self.told_against(other) == other.told_against(self))
            || (self.extras == other.extras && self.censors(other))
    }

    pub fn censors(&self, other: &Self) -> bool {
        censored_match(&self.masked, &other.masked)
    }

    pub fn with(&self, extras: impl IntoIterator<Item = String>) -> Self {
        let mut reading = self.clone();
        for extra in extras {
            reading.full.push_str(&extra);
            reading.extras.insert(extra);
        }
        reading
    }

    pub fn told_against(&self, other: &Self) -> BTreeSet<&'static str> {
        match self.base == other.base {
            true => self.versions.clone(),
            false => self.versions.union(&self.trailing).copied().collect(),
        }
    }

    pub fn same_script(&self, other: &Self) -> bool {
        !(foreign(&self.script) && foreign(&other.script)) || self.script == other.script
    }
}

pub(super) fn album_versions(album: &str) -> BTreeSet<&'static str> {
    words(album)
        .iter()
        .filter_map(|word| version(word))
        .filter(|kind| ALBUM_VERSIONS.contains(kind))
        .collect()
}

pub(super) fn foreign(text: &str) -> bool {
    text.chars().any(|letter| {
        letter.is_alphabetic()
            && u32::from(letter) > 0x24f
            && !(0x1e00..=0x1eff).contains(&u32::from(letter))
    })
}

pub(super) fn scripted(text: &str) -> String {
    music::letters::plain(text)
        .filter(|letter| letter.is_alphanumeric())
        .collect()
}

pub(super) fn words(text: &str) -> Vec<String> {
    let text = text.replace(['\'', '’', '‘', '`'], "");
    fold_spaced(&text)
        .split_whitespace()
        .map(|word| match word {
            "pt" | "pts" | "parts" | "czesc" | "cz" => "part".to_owned(),
            "vol" => "volume".to_owned(),
            word => word.to_owned(),
        })
        .collect()
}

pub(super) fn joined(words: &[String]) -> String {
    words
        .iter()
        .filter(|word| *word != "and")
        .map(String::as_str)
        .collect()
}

fn numeric(word: &str) -> bool {
    word.bytes().all(|byte| byte.is_ascii_digit())
}

fn year(word: &str) -> bool {
    word.len() == 4 && numeric(word) && (word.starts_with("19") || word.starts_with("20"))
}

fn ordinal(word: &str) -> bool {
    let digits = word.trim_end_matches(|letter: char| letter.is_ascii_alphabetic());
    !digits.is_empty()
        && digits.len() < word.len()
        && numeric(digits)
        && matches!(&word[digits.len()..], "st" | "nd" | "rd" | "th")
}

fn version(word: &str) -> Option<&'static str> {
    VERSIONS
        .iter()
        .find(|(known, _)| *known == word)
        .map(|(_, kind)| *kind)
}

fn trailing(words: &[String]) -> Option<(&'static str, &[String])> {
    let (last, left) = words.split_last()?;
    let (word, left) = match last.as_str() {
        "up" => left
            .split_last()
            .filter(|(word, _)| matches!(word.as_str(), "sped" | "speed"))?,
        "version" => left.split_last()?,
        _ => (last, left),
    };
    let kind = version(word)?;
    (!left.is_empty()).then_some((kind, left))
}

fn classify(piece: &str) -> Piece {
    let words = words(piece);
    let Some(first) = words.first().map(String::as_str) else {
        return Piece::Neutral {
            remaster: false,
            explicit: None,
        };
    };
    if CREDIT_WORDS.contains(&first) {
        return Piece::Neutral {
            remaster: false,
            explicit: None,
        };
    }
    let known = |word: &String| {
        NEUTRAL.contains(&word.as_str()) || year(word) || ordinal(word) || version(word).is_some()
    };
    if GUEST_WORDS.contains(&first) && words.len() > 1 && !words[1..].iter().all(known) {
        let guests = piece
            .trim_start()
            .split_once(|letter: char| letter.is_whitespace() || letter == '.' || letter == '/')
            .map_or("", |(_, rest)| rest.trim_start_matches(['.', '/', ' ']));
        return Piece::Guests(people(guests));
    }
    let kinds: BTreeSet<&'static str> = words
        .iter()
        .filter_map(|word| version(word))
        .filter(|kind| *kind != "mix" || !words.iter().any(|word| word == "original"))
        .collect();
    let remaster = words.iter().any(|word| REMASTERS.contains(&word.as_str()));
    let explicit = words.iter().find_map(|word| match word.as_str() {
        "explicit" | "uncensored" | "dirty" => Some(true),
        "clean" | "censored" => Some(false),
        _ => None,
    });
    if !kinds.is_empty() {
        let details = words
            .iter()
            .filter(|word| !NEUTRAL.contains(&word.as_str()) && version(word).is_none())
            .cloned()
            .collect();
        return Piece::Version { kinds, details };
    }
    let plain = |word: &String| {
        NEUTRAL.contains(&word.as_str())
            || year(word)
            || ordinal(word)
            || (word == "mix" && words.iter().any(|other| other == "original"))
    };
    if words.iter().all(plain) || first == "from" || first == "soundtrack" {
        return Piece::Neutral { remaster, explicit };
    }
    Piece::Extra
}

fn straightened(title: &str) -> String {
    title
        .chars()
        .map(|letter| match letter {
            '（' | '【' | '「' | '『' | '［' | '{' | '〈' | '《' => '(',
            '）' | '】' | '」' | '』' | '］' | '}' | '〉' | '》' => ')',
            '[' => '(',
            ']' => ')',
            '\u{a0}' | '\u{3000}' => ' ',
            letter => letter,
        })
        .collect()
}

fn split_brackets(title: &str) -> (String, Vec<String>) {
    let mut head = String::new();
    let mut pieces = Vec::new();
    let mut piece = String::new();
    let mut depth = 0usize;
    for letter in title.chars() {
        match (letter, depth) {
            ('(', 0) => depth = 1,
            ('(', _) => {
                depth += 1;
                piece.push(' ');
            }
            (')', 1) => {
                depth = 0;
                settle(&mut head, &mut pieces, std::mem::take(&mut piece));
            }
            (')', 0) => head.push(' '),
            (')', _) => {
                depth -= 1;
                piece.push(' ');
            }
            (letter, 0) => head.push(letter),
            (letter, _) => piece.push(letter),
        }
    }
    if !piece.trim().is_empty() {
        settle(&mut head, &mut pieces, piece);
    }
    (head, pieces)
}

fn settle(head: &mut String, pieces: &mut Vec<String>, piece: String) {
    let opens = head.trim().is_empty() && matches!(classify(&piece), Piece::Extra);
    match opens {
        true => {
            head.push_str(piece.trim());
            head.push(' ');
        }
        false => {
            pieces.push(piece);
            head.push(' ');
        }
    }
}

fn split_dashes(head: &str) -> Vec<String> {
    let mut parts = vec![format!("{head} ")];
    for dash in DASHES {
        parts = parts
            .iter()
            .flat_map(|part| part.split(dash).map(str::to_owned))
            .collect();
    }
    let kept: Vec<String> = parts
        .into_iter()
        .map(|part| part.trim().to_owned())
        .filter(|part| !part.is_empty())
        .collect();
    match kept.is_empty() {
        true => vec![head.trim().to_owned()],
        false => kept,
    }
}

fn cut_guests(head: &str) -> Option<(String, String)> {
    let lowered = head.to_ascii_lowercase();
    let (at, mark) = HEAD_GUESTS
        .iter()
        .filter_map(|mark| Some((lowered.find(mark)?, mark)))
        .min_by_key(|(at, _)| *at)?;
    let before = head[..at].trim();
    (!before.is_empty()).then(|| (before.to_owned(), head[at + mark.len()..].trim().to_owned()))
}

fn people(text: &str) -> Vec<String> {
    split_people(text)
        .iter()
        .map(|part| super::fold(part))
        .filter(|part| !part.is_empty())
        .collect()
}

pub(super) fn split_people(text: &str) -> Vec<String> {
    let mut parts = vec![text.to_owned()];
    for mark in [
        ",", ";", "&", " + ", " and ", " x ", " X ", " i ", " y ", " et ",
    ] {
        parts = parts
            .iter()
            .flat_map(|part| part.split(mark).map(str::to_owned))
            .collect();
    }
    parts
}

fn masked(head: &str) -> String {
    deunicode::deunicode(head)
        .chars()
        .filter(|letter| letter.is_ascii_alphanumeric() || *letter == '*')
        .map(|letter| letter.to_ascii_lowercase())
        .collect()
}

fn censored_match(left: &str, right: &str) -> bool {
    let (pattern, text) = match (left.contains('*'), right.contains('*')) {
        (true, false) => (left, right),
        (false, true) => (right, left),
        _ => return false,
    };
    let letters = pattern.chars().filter(|letter| *letter != '*').count();
    letters >= 2
        && pattern.len() == text.len()
        && pattern
            .chars()
            .zip(text.chars())
            .all(|(mask, letter)| mask == '*' || mask == letter)
}
