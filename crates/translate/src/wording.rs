use crate::catalog::Language;
use crate::lines::sung;
use crate::slang::push_capital;

const LONGEST_RUN: usize = 2;
const SHORTEST_DROPPED: usize = 4;
const GERMAN_SMALL: &[&str] = &[
    "ich", "du", "er", "sie", "es", "wir", "ihr", "der", "die", "das", "den", "ein", "eine",
    "mein", "meine", "dein", "deine", "kein", "keine", "nie", "nicht", "und", "wenn", "komm",
    "gib", "lass", "ruf", "bleib", "niemand", "immer", "nur", "so",
];
const FEWEST_CAPITALS: usize = 6;

pub struct Part {
    pub text: String,
    pub sung: bool,
}

pub fn parts(line: &str) -> Vec<Part> {
    let part = |text: &str| Part {
        text: text.to_owned(),
        sung: sung(text),
    };
    let line = line.trim();
    let whole = || vec![part(line)];
    if line.matches('(').count() != 1 || line.matches(')').count() != 1 {
        return whole();
    }
    let (Some(open), Some(close)) = (line.find('('), line.find(')')) else {
        return whole();
    };
    if close < open {
        return whole();
    }
    let inside = &line[open + 1..close];
    let (before, after) = (line[..open].trim(), line[close + 1..].trim());
    let bracket = |text: &str| {
        let inner = part(text);
        [
            Part {
                text: "(".to_owned(),
                sung: false,
            },
            inner,
            Part {
                text: ")".to_owned(),
                sung: false,
            },
        ]
    };
    let mut parts = Vec::new();
    if after.chars().any(char::is_alphanumeric) {
        if before.chars().any(char::is_alphanumeric) {
            return whole();
        }
        parts.extend(bracket(inside));
        parts.push(Part {
            text: " ".to_owned(),
            sung: false,
        });
        parts.push(part(after));
        return parts;
    }
    if before.chars().any(char::is_alphanumeric) {
        parts.push(part(before));
        parts.push(Part {
            text: " ".to_owned(),
            sung: false,
        });
    }
    parts.extend(bracket(inside));
    if !after.is_empty() {
        parts.push(Part {
            text: after.to_owned(),
            sung: false,
        });
    }
    parts
}

pub fn shouted(line: &str) -> bool {
    line.split_whitespace().nth(1).is_some()
        && line.chars().filter(|letter| letter.is_uppercase()).count() >= FEWEST_CAPITALS
        && !line.chars().any(char::is_lowercase)
}

pub fn calm(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    push_capital(&mut out, &line.to_lowercase());
    out.split(' ')
        .map(|word| match word {
            "i" => "I",
            "i'm" => "I'm",
            "i'll" => "I'll",
            "i've" => "I've",
            "i'd" => "I'd",
            _ => word,
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn shout(text: &str, language: Language) -> String {
    match language {
        Language::Turkish => text.replace('i', "\u{130}").to_uppercase(),
        _ => text.to_uppercase(),
    }
}

pub fn spelled(line: &str, language: Language, knows: impl Fn(&str) -> bool) -> String {
    let mut out = String::with_capacity(line.len());
    let mut word = String::new();
    for letter in line.chars().map(Some).chain([None]) {
        match letter {
            Some(letter) if letter.is_alphabetic() => word.push(letter),
            _ => {
                let quote = matches!(letter, Some('\'' | '\u{2019}'));
                let first = !out.chars().any(char::is_alphanumeric);
                let word = std::mem::take(&mut word);
                let known = |word: &str| knows(word) || knows(&word.to_lowercase());
                let short = unstretched(&word, known).unwrap_or(word);
                let dropped = language == Language::English
                    && short.len() > SHORTEST_DROPPED
                    && short.ends_with("in")
                    && (first || !short.starts_with(char::is_uppercase));
                let full = format!("{short}g");
                match dropped && known(&full) && (quote || !known(&short)) {
                    true => {
                        out.push_str(&full);
                        if quote {
                            continue;
                        }
                    }
                    false => out.push_str(&short),
                }
                out.extend(letter);
            }
        }
    }
    out
}

fn unstretched(word: &str, known: impl Fn(&str) -> bool) -> Option<String> {
    let mut runs: Vec<(char, usize)> = Vec::new();
    for letter in word.chars() {
        match runs.last_mut() {
            Some((last, count)) if *last == letter => *count += 1,
            _ => runs.push((letter, 1)),
        }
    }
    if runs.len() < 2
        || !runs
            .iter()
            .any(|(letter, count)| *count > LONGEST_RUN && letter.is_lowercase())
    {
        return None;
    }
    [1, LONGEST_RUN]
        .map(|kept| {
            runs.iter()
                .flat_map(|&(letter, count)| {
                    let count = match count > LONGEST_RUN {
                        true => kept,
                        false => count,
                    };
                    std::iter::repeat_n(letter, count)
                })
                .collect::<String>()
        })
        .into_iter()
        .find(|word| known(word))
}

pub fn repeated(line: &str) -> Option<(&str, Vec<&str>)> {
    let mut places: Vec<std::ops::Range<usize>> = Vec::new();
    for (at, letter) in line.char_indices() {
        if !letter.is_alphanumeric() && letter != '\'' && letter != '\u{2019}' {
            continue;
        }
        let end = at + letter.len_utf8();
        match places.last_mut() {
            Some(place) if place.end == at => place.end = end,
            _ => places.push(at..end),
        }
    }
    let words = places
        .iter()
        .map(|place| line[place.clone()].to_lowercase())
        .collect::<Vec<_>>();
    let count = words.len();
    let length = (2..=count / 2).find(|&length| {
        count.is_multiple_of(length)
            && words
                .iter()
                .zip(&words[length..])
                .all(|(word, next)| word == next)
    })?;
    let unit = &line[places[0].start..places[length - 1].end];
    let mut gaps = vec![&line[..places[0].start]];
    for start in (length..count).step_by(length) {
        gaps.push(&line[places[start - 1].end..places[start].start]);
    }
    gaps.push(&line[places[count - 1].end..]);
    Some((unit, gaps))
}

pub fn small(text: &str, language: Language) -> String {
    let first = text.split_whitespace().next().unwrap_or_default();
    if language == Language::German && !GERMAN_SMALL.contains(&first.to_lowercase().as_str()) {
        return text.to_owned();
    }
    let mut letters = text.chars();
    letters
        .next()
        .map(|first| first.to_lowercase().chain(letters).collect())
        .unwrap_or_default()
}

pub fn repeat(unit: &str, gaps: &[&str], language: Language) -> String {
    let mut out = String::new();
    let last = gaps.len().saturating_sub(1);
    for (at, gap) in gaps.iter().enumerate() {
        out.push_str(gap);
        if at < last {
            match at {
                0 => out.push_str(unit),
                _ => out.push_str(&small(unit, language)),
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spell(line: &str) -> String {
        let words = [
            "so", "good", "no", "running", "nothing", "berlin", "love", "talking",
        ];
        spelled(line, Language::English, |word| words.contains(&word))
    }

    #[test]
    fn stretched_and_shortened_words_get_their_letters_back() {
        assert_eq!(spell("Sooooo goooood"), "So good");
        assert_eq!(
            spell("Runnin' from nothin, no love"),
            "Running from nothing, no love"
        );
        assert_eq!(spell("talkin\u{2019} in Berlin"), "talking in Berlin");
        assert_eq!(spell("www.xyzzz.com Part III"), "www.xyzzz.com Part III");
    }

    #[test]
    fn a_repeated_phrase_is_found_with_its_gaps() {
        let (unit, gaps) = repeated("Never stop, never stop, never stop!").unwrap();
        assert_eq!(unit, "Never stop");
        let shown = repeat("Nie przestawaj", &gaps, Language::Polish);
        assert_eq!(shown, "Nie przestawaj, nie przestawaj, nie przestawaj!");
        assert!(repeated("Never stop, never go").is_none());
        assert!(repeated("Money, money, money").is_none());
        assert!(repeated("").is_none());
    }

    #[test]
    fn a_bracket_at_the_edge_is_a_part_of_its_own() {
        let shown = |line: &str| {
            parts(line)
                .into_iter()
                .map(|part| (part.text, part.sung))
                .collect::<Vec<_>>()
        };
        let part = |text: &str, sung| (text.to_owned(), sung);
        assert_eq!(
            shown("I want you (yeah)"),
            [
                part("I want you", true),
                part(" ", false),
                part("(", false),
                part("yeah", false),
                part(")", false)
            ]
        );
        assert_eq!(
            shown("I (really) want you"),
            [part("I (really) want you", true)]
        );
        assert_eq!(shown(")I want you("), [part(")I want you(", true)]);
    }

    #[test]
    fn a_shouted_line_is_read_calmly() {
        assert!(shouted("I'M NEVER GOING HOME"));
        assert!(!shouted("NASA"));
        assert_eq!(calm("I'M SURE I'LL WIN"), "I'm sure I'll win");
        assert_eq!(shout("istanbul", Language::Turkish), "\u{130}STANBUL");
    }
}
