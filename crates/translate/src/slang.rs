use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::OnceLock;

use crate::catalog::Language;

const ENTRIES: &str = include_str!("slang.tsv");
const SURE_PHRASES: usize = 3;

struct Entry {
    phrase: Vec<&'static str>,
    plain: &'static str,
    needs: Vec<Sign>,
    bars: Vec<Sign>,
    sure: bool,
}

enum Sign {
    Start,
    End,
    Slangy,
    Alone,
    PauseBefore,
    PauseAfter,
    Before(Vec<&'static str>),
    After(Vec<&'static str>),
    Within(Vec<&'static str>),
}

impl Sign {
    fn read(text: &'static str) -> Self {
        let words = |text: &'static str| text.split(' ').collect::<Vec<_>>();
        match text {
            "^" => Self::Start,
            "$" => Self::End,
            "*" => Self::Slangy,
            "~" => Self::Alone,
            "<~" => Self::PauseBefore,
            ">~" => Self::PauseAfter,
            _ => {
                if let Some(text) = text.strip_prefix('<') {
                    Self::Before(words(text))
                } else if let Some(text) = text.strip_prefix('>') {
                    Self::After(words(text))
                } else {
                    Self::Within(words(text))
                }
            }
        }
    }

    fn shows(&self, line: &str, words: &[Word], place: &Range<usize>, slangy: bool) -> bool {
        let same = |at: usize, sought: &[&str]| {
            words.get(at..at + sought.len()).is_some_and(|found| {
                found
                    .iter()
                    .zip(sought)
                    .all(|(word, sought)| word.is(sought))
            })
        };
        let pause_before = || {
            let before = line[..words[place.start].place.start].trim_end();
            before.is_empty() || before.ends_with(|letter: char| !letter.is_alphanumeric())
        };
        let pause_after = || {
            let after = line[words[place.end - 1].place.end..].trim_start();
            after.is_empty() || after.starts_with(|letter: char| !letter.is_alphanumeric())
        };
        match self {
            Self::Start => place.start == 0,
            Self::End => place.end == words.len(),
            Self::Slangy => slangy,
            Self::Alone => pause_before() && pause_after(),
            Self::PauseBefore => pause_before(),
            Self::PauseAfter => pause_after(),
            Self::Before(sought) => {
                place.start >= sought.len() && same(place.start - sought.len(), sought)
            }
            Self::After(sought) => same(place.end, sought),
            Self::Within(sought) => (0..words.len())
                .filter(|at| !place.contains(at))
                .any(|at| same(at, sought)),
        }
    }
}

struct Word {
    place: Range<usize>,
    text: String,
}

impl Word {
    fn is(&self, sought: &str) -> bool {
        self.text == sought || self.text.trim_matches('\'') == sought
    }
}

fn words(line: &str) -> Vec<Word> {
    let mut words: Vec<Word> = Vec::new();
    for (at, letter) in line.char_indices() {
        if !letter.is_alphanumeric() && letter != '\'' && letter != '\u{2019}' && letter != '$' {
            continue;
        }
        let end = at + letter.len_utf8();
        let letters = letter
            .to_lowercase()
            .map(|letter| if letter == '\u{2019}' { '\'' } else { letter });
        match words.last_mut() {
            Some(word) if word.place.end == at => {
                word.place.end = end;
                word.text.extend(letters);
            }
            _ => words.push(Word {
                place: at..end,
                text: letters.collect(),
            }),
        }
    }
    words
}

#[derive(Default)]
pub struct Glossary {
    entries: Vec<Entry>,
    starts: HashMap<&'static str, Vec<usize>>,
}

struct Hit<'a> {
    entry: &'a Entry,
    words: Range<usize>,
}

impl Glossary {
    pub fn of(language: Language) -> Option<&'static Self> {
        static GLOSSARIES: OnceLock<HashMap<Language, Glossary>> = OnceLock::new();
        GLOSSARIES.get_or_init(Self::read).get(&language)
    }

    fn read() -> HashMap<Language, Self> {
        let mut glossaries = HashMap::<_, Self>::new();
        for line in ENTRIES.lines() {
            let mut cells = line.split('\t');
            let (Some(tag), Some(phrases), Some(plain)) =
                (cells.next(), cells.next(), cells.next())
            else {
                continue;
            };
            let sure = tag.ends_with('!');
            let Some(language) = Language::read(tag.trim_end_matches('!')) else {
                continue;
            };
            let glossary = glossaries.entry(language).or_default();
            let needs = cells.next().unwrap_or_default();
            let bars = cells.next().unwrap_or_default();
            let signs = |cell: &'static str| {
                cell.split(',')
                    .filter(|sign| !sign.is_empty())
                    .map(Sign::read)
                    .collect::<Vec<_>>()
            };
            for phrase in phrases.split(',') {
                let phrase = phrase.split(' ').collect::<Vec<_>>();
                glossary
                    .starts
                    .entry(phrase[0])
                    .or_default()
                    .push(glossary.entries.len());
                glossary.entries.push(Entry {
                    phrase,
                    plain,
                    needs: signs(needs),
                    bars: signs(bars),
                    sure,
                });
            }
        }
        for places in glossaries.values_mut() {
            let entries = &places.entries;
            for start in places.starts.values_mut() {
                start.sort_by_key(|&at| std::cmp::Reverse(entries[at].phrase.len()));
            }
        }
        glossaries
    }

    fn hits(&self, line: &str, words: &[Word], slangy: bool) -> Vec<Hit<'_>> {
        let mut hits = Vec::new();
        let mut at = 0;
        while at < words.len() {
            let own = words[at].text.as_str();
            let trimmed = own.trim_matches('\'');
            let found = [Some(own), (trimmed != own).then_some(trimmed)]
                .into_iter()
                .flatten()
                .filter_map(|start| self.starts.get(start))
                .flatten()
                .map(|&entry| &self.entries[entry])
                .find(|entry| fits(entry, line, words, at, slangy));
            match found {
                Some(entry) => {
                    let end = at + entry.phrase.len();
                    hits.push(Hit {
                        entry,
                        words: at..end,
                    });
                    at = end;
                }
                None => at += 1,
            }
        }
        hits
    }

    pub fn slangy<'a>(&self, lines: impl Iterator<Item = &'a str>) -> bool {
        let mut seen = HashSet::new();
        for line in lines {
            for hit in self.hits(line, &words(line), false) {
                if hit.entry.sure {
                    seen.insert(hit.entry.plain);
                }
            }
        }
        seen.len() >= SURE_PHRASES
    }

    pub fn plain(&self, line: &str, slangy: bool) -> String {
        let words = words(line);
        let mut out = String::with_capacity(line.len());
        let mut done = 0;
        let capital = line
            .chars()
            .find(|letter| letter.is_alphabetic())
            .is_some_and(char::is_uppercase);
        for hit in self.hits(line, &words, slangy) {
            let place = words[hit.words.start].place.start..words[hit.words.end - 1].place.end;
            out.push_str(&line[done..place.start]);
            done = place.end;
            if hit.entry.plain == "-" {
                let rest = &line[done..];
                done += rest.len()
                    - rest
                        .trim_start_matches([' ', ',', '!', '.', '?', '-', '\u{2026}'])
                        .len();
                if done == line.len() {
                    let kept = out.trim_end_matches([' ', ',', '-']).len();
                    out.truncate(kept);
                }
                continue;
            }
            let opens = out.chars().all(|letter| !letter.is_alphanumeric());
            match opens && capital {
                true => push_capital(&mut out, hit.entry.plain),
                false => out.push_str(hit.entry.plain),
            }
        }
        let rest = &line[done..];
        let opens = out.chars().all(|letter| !letter.is_alphanumeric());
        match opens && done > 0 && capital {
            true => push_capital(&mut out, rest),
            false => out.push_str(rest),
        }
        out
    }
}

fn fits(entry: &Entry, line: &str, words: &[Word], at: usize, slangy: bool) -> bool {
    let place = at..at + entry.phrase.len();
    let Some(found) = words.get(place.clone()) else {
        return false;
    };
    found
        .iter()
        .zip(&entry.phrase)
        .all(|(word, sought)| word.is(sought))
        && !glued(
            line,
            &(found[0].place.start..found[found.len() - 1].place.end),
        )
        && found.windows(2).all(|pair| {
            line[pair[0].place.end..pair[1].place.start]
                .chars()
                .all(|letter| letter.is_whitespace() || letter == '-')
        })
        && (entry.needs.is_empty()
            || entry
                .needs
                .iter()
                .any(|sign| sign.shows(line, words, &place, slangy)))
        && !entry
            .bars
            .iter()
            .any(|sign| sign.shows(line, words, &place, slangy))
}

fn glued(line: &str, place: &Range<usize>) -> bool {
    let joint = |letter: char| matches!(letter, '.' | '/' | '_' | '@' | ':' | '\\' | '#');
    let mut before = line[..place.start].chars().rev();
    let mut after = line[place.end..].chars();
    let stuck = |letters: &mut dyn Iterator<Item = char>| {
        letters.next().is_some_and(joint) && letters.next().is_some_and(char::is_alphanumeric)
    };
    stuck(&mut before) || stuck(&mut after)
}

pub fn push_capital(out: &mut String, text: &str) {
    let mut letters = text.chars();
    if let Some(first) = letters.next() {
        out.extend(first.to_uppercase());
        out.push_str(letters.as_str());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORDINARY: &str = "He wore a red cap on his head
There is no cap on the bottle
The baby slept on me all night
You can sleep on my shoulder
He cracked the whip and the horses ran
The wind was whipping through the trees
She wrote my name on a piece of paper
He read the paper every morning
The drip in the kitchen kept me awake
Go to the bakery and get that bread
Put the bag in the car
There is ice on the road
The room was lit by a single candle
The goat ate the grass on the hill
He flexed his arm to show the muscle
The children slide on the ice
The football squad trained all day
Pull up your socks
He pulled up a chair and sat down
The plug is in the wall socket
We set a trap for the mouse
The knife is too blunt to cut the bread
To be blunt, I do not like it
The bird flies so high above the sea
Pull your hood up, it is raining
The baby is asleep in the crib
We drank in all the bars in town
I can hear the beat of my heart
We had beef for dinner
Do you want to smoke a cigarette
The soup is too salty
Dip the bread in the sauce
The meat is lean and tender
Love is a river
Is this love
You gave me love, you gave me hope
The cause of the fire is unknown
The farmer took his hoe to the field
Two bands are playing tonight
A glass of coke with ice
Molly and Jack went up the hill
She spilled the tea on the carpet
The waves were rolling deep
You are tripping over your shoelaces
The knight will slay the dragon
She stood me up against the wall
The ship ran on the rocks
She gave me a piece of cake
The doors are locked up tight
I'm a fool for you";

    fn glossary(language: Language) -> &'static Glossary {
        Glossary::of(language).unwrap()
    }

    #[test]
    fn ordinary_words_are_left_alone() {
        for line in ORDINARY.lines() {
            for slangy in [false, true] {
                assert_eq!(glossary(Language::English).plain(line, slangy), line);
            }
        }
        for (language, line) in [
            (Language::Polish, "Procesor liczy bity i bajty"),
            (Language::Polish, "Zioło na herbatę rośnie w ogrodzie"),
            (Language::Polish, "Nawijam makaron na widelec"),
            (Language::Polish, "Spadam jak liść"),
            (Language::Spanish, "Mi mami cocina muy bien"),
            (Language::Spanish, "La gata duerme en el tejado"),
            (Language::Spanish, "Dale un beso a tu madre"),
        ] {
            assert_eq!(glossary(language).plain(line, false), line);
        }
    }

    #[test]
    fn slang_becomes_plain_words() {
        for (language, line, plain) in [
            (
                Language::English,
                "No cap, I made it",
                "I'm not lying, I made it",
            ),
            (
                Language::English,
                "They slept on me",
                "They underestimated me",
            ),
            (
                Language::English,
                "Shorty said I\u{2019}m trouble",
                "That girl said I\u{2019}m trouble",
            ),
            (
                Language::English,
                "Yo, she finna leave",
                "She's about to leave",
            ),
            (
                Language::English,
                "Leave it on, love",
                "Leave it on, darling",
            ),
            (Language::English, "I see you, ayy", "I see you"),
            (
                Language::English,
                "These niggas talk too much",
                "These guys talk too much",
            ),
            (
                Language::English,
                "That is my nigga from day one",
                "That is my friend from day one",
            ),
            (
                Language::Polish,
                "Siema, wjeżdżam na bit",
                "Cześć, zaczynam rapować",
            ),
            (
                Language::Spanish,
                "Tú bailas pegada",
                "Tú bailas muy cerca de mí",
            ),
        ] {
            assert_eq!(glossary(language).plain(line, false), plain);
        }
    }

    #[test]
    fn a_doubtful_word_waits_for_a_song_full_of_slang() {
        let glossary = glossary(Language::English);
        let line = "All about the paper";
        assert_eq!(glossary.plain(line, false), line);
        assert_eq!(glossary.plain(line, true), "All about the money");
        assert!(!glossary.slangy(ORDINARY.lines()));
        assert!(glossary.slangy(["No cap, my drip is cold", "Deadass, the opps know"].into_iter()));
    }

    #[test]
    fn names_of_files_and_pages_are_not_slang() {
        let line = "Open spam.dat on example.fr";
        assert_eq!(glossary(Language::English).plain(line, true), line);
    }

    #[test]
    fn every_line_of_the_data_is_whole() {
        let mut seen = HashSet::new();
        for line in ENTRIES.lines() {
            let cells = line.split('\t').collect::<Vec<_>>();
            assert!((3..=5).contains(&cells.len()), "{line}");
            assert!(
                Language::read(cells[0].trim_end_matches('!')).is_some(),
                "{line}"
            );
            assert!(
                !cells[2].is_empty() && cells[2] == cells[2].trim(),
                "{line}"
            );
            for phrase in cells[1].split(',') {
                assert!(!phrase.is_empty() && phrase == phrase.trim(), "{line}");
                assert_eq!(phrase, phrase.to_lowercase(), "{line}");
                let bare = cells.get(3).is_none_or(|needs| needs.is_empty());
                assert!(
                    !bare || seen.insert((&cells[0][..2], phrase)),
                    "twice: {phrase}"
                );
            }
        }
    }
}
