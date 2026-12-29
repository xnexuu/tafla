use std::collections::HashSet;

use whatlang::{Detector, Lang};

use crate::catalog::{FIRST_OTHER_SCRIPT, Language};
use crate::lines::sung;

const FEWEST_LETTERS: usize = 12;
const LINE_LETTERS: usize = 8;
const SURE: f64 = 0.35;
const ALBANIAN: &[&str] = &[
    "asnjë", "dhe", "dua", "është", "janë", "jam", "kam", "më", "mua", "në", "nga", "një", "nuk",
    "për", "që", "s'ka", "se", "si", "të", "ti", "unë", "zemër", "zemra", "ç'",
];
const ENGLISH: &[&str] = &[
    "the", "you", "your", "my", "is", "it", "it's", "and", "of", "was", "when", "what", "what's",
    "this", "that", "that's", "with", "love", "got", "get", "gotta", "gonna", "wanna", "ain't",
    "don't", "can't", "i'm", "i'll", "i've", "we", "she", "he", "they", "down", "out", "up",
    "baby", "money", "bad", "feel", "lost", "how",
];
const POLISH: &[&str] = &[
    "się", "nie", "jest", "na", "że", "mnie", "co", "jak", "ten", "ta", "moja", "mój", "moje",
    "już", "bo", "po", "za", "tu", "wszystko", "jestem", "mam",
];
const SPANISH: &[&str] = &[
    "que", "qué", "el", "la", "y", "mi", "tu", "tú", "te", "con", "los", "las", "una", "un", "yo",
    "por", "para", "más", "eres", "está",
];
const SIMPLIFIED: &str = "们这说时爱梦个对来为没过还后里听见泪风让开关门问间觉记忆给边远进无会东车长飞热难欢乐谁变从现头发红绿灯离别伤";
const TRADITIONAL: &str = "們這說時愛夢個對來為沒過還後裡聽見淚風讓開關門問間覺記憶給邊遠進無會東車長飛熱難歡樂誰變從現頭髮紅綠燈離別傷";

pub fn song(lines: &[String]) -> Option<Language> {
    let mut seen = HashSet::new();
    let text = lines
        .iter()
        .map(|line| line.trim())
        .filter(|line| sung(line) && seen.insert(*line))
        .collect::<Vec<_>>()
        .join("\n");
    if text.chars().filter(|letter| letter.is_alphabetic()).count() < FEWEST_LETTERS {
        return None;
    }
    if albanian(&text) {
        return Some(Language::Albanian);
    }
    language(whatlang::detect_lang(&text)?, &text)
}

pub fn line(text: &str, song: Language, others: &[Language]) -> Language {
    if text.chars().filter(|letter| letter.is_alphabetic()).count() < LINE_LETTERS {
        return song;
    }
    let own: &[&str] = match song {
        Language::English => ENGLISH,
        Language::Polish => POLISH,
        Language::Spanish => SPANISH,
        _ => &[],
    };
    if words(text).iter().any(|word| own.contains(&word.as_str())) {
        return song;
    }
    let Some(own) = known(song) else {
        return song;
    };
    let foreign = text
        .chars()
        .any(|letter| letter.is_alphabetic() && letter >= FIRST_OTHER_SCRIPT);
    let others = others
        .iter()
        .filter(|other| !other.understood_by(song))
        .filter(|other| !(foreign && other.is_latin() && !song.is_latin()))
        .filter_map(|&other| Some((known(other)?, other)))
        .collect::<Vec<_>>();
    let choice = others
        .iter()
        .map(|(lang, _)| *lang)
        .chain([own])
        .collect::<Vec<_>>();
    Detector::with_allowlist(choice)
        .detect(text)
        .filter(|found| found.confidence() >= SURE)
        .and_then(|found| {
            others
                .iter()
                .find(|(lang, _)| *lang == found.lang())
                .map(|&(_, other)| other)
        })
        .unwrap_or(song)
}

fn words(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|word| {
            word.trim_matches(|letter: char| !letter.is_alphabetic())
                .replace('\u{2019}', "'")
                .to_lowercase()
        })
        .filter(|word| !word.is_empty())
        .collect()
}

fn albanian(text: &str) -> bool {
    let words = words(text);
    let marked = words.iter().filter(|word| word.contains('ë')).count();
    let known = words
        .iter()
        .filter(|word| ALBANIAN.contains(&word.as_str()))
        .count();
    marked * 12 >= words.len() && known * 12 >= words.len()
}

fn known(language: Language) -> Option<Lang> {
    Some(match language {
        Language::Albanian => return None,
        Language::Catalan => Lang::Cat,
        Language::ChineseSimplified | Language::ChineseTraditional => Lang::Cmn,
        Language::Czech => Lang::Ces,
        Language::English => Lang::Eng,
        Language::French => Lang::Fra,
        Language::German => Lang::Deu,
        Language::Indonesian => Lang::Ind,
        Language::Italian => Lang::Ita,
        Language::Japanese => Lang::Jpn,
        Language::Korean => Lang::Kor,
        Language::Persian => Lang::Pes,
        Language::Polish => Lang::Pol,
        Language::Portuguese => Lang::Por,
        Language::Russian => Lang::Rus,
        Language::Spanish => Lang::Spa,
        Language::Turkish => Lang::Tur,
        Language::Ukrainian => Lang::Ukr,
        Language::Vietnamese => Lang::Vie,
    })
}

fn language(found: Lang, text: &str) -> Option<Language> {
    if found == Lang::Cmn {
        let count = |set: &str| text.chars().filter(|&letter| set.contains(letter)).count();
        return Some(match count(TRADITIONAL) > count(SIMPLIFIED) {
            true => Language::ChineseTraditional,
            false => Language::ChineseSimplified,
        });
    }
    Language::ALL
        .into_iter()
        .find(|&language| known(language) == Some(found))
}

#[cfg(test)]
mod tests {
    use super::*;

    const POLISH: &str = "Siema, wjeżdżam na bit, robię to po swojemu\nMoney, money, everybody wants the money\nMama mówiła: synu, nie zadawaj się z nimi\n(yeah, yeah)\nNo stress, no drama, zawijam ten towar w rymy";

    fn lines(text: &str) -> Vec<String> {
        text.lines().map(str::to_owned).collect()
    }

    #[test]
    fn a_song_with_some_english_keeps_its_language() {
        assert_eq!(song(&lines(POLISH)), Some(Language::Polish));
        let found = POLISH
            .lines()
            .map(|text| line(text, Language::Polish, &[Language::English]))
            .collect::<Vec<_>>();
        assert_eq!(found[1], Language::English);
        assert_eq!(found[2], Language::Polish);
        assert_eq!(found[4], Language::Polish);
    }

    #[test]
    fn a_short_english_line_is_not_taken_for_another_language() {
        for text in [
            "Wanna smash?",
            "Homie, I got you",
            "I lost my love, my home, my name",
        ] {
            for to in Language::ALL {
                assert_eq!(line(text, Language::English, &[to]), Language::English);
            }
        }
        let numer = "Ten numer to sztos";
        assert_eq!(
            line(numer, Language::Polish, &[Language::English]),
            Language::Polish
        );
        let polish = "Wracam do domu nad ranem";
        assert_eq!(
            line(polish, Language::English, &[Language::Polish]),
            Language::Polish
        );
    }

    #[test]
    fn a_line_in_two_scripts_belongs_to_the_song() {
        let others = [Language::English, Language::Polish];
        let mixed = "Tonight, 우리 둘이서만";
        assert_eq!(line(mixed, Language::Korean, &others), Language::Korean);
        let whole = "I will never let you go tonight";
        assert_eq!(line(whole, Language::Korean, &others), Language::English);
    }

    #[test]
    fn songs_the_detector_does_not_know_are_told_apart() {
        let albanian =
            "Unë të dua më shumë se jetën\nDhe zemra ime është vetëm për ty\nNuk e di çfarë të bëj";
        assert_eq!(song(&lines(albanian)), Some(Language::Albanian));
        assert_eq!(
            song(&lines("我愛你\n這是夢\n讓我們離開這個世界")),
            Some(Language::ChineseTraditional)
        );
        assert_eq!(
            song(&lines("我爱你\n这是梦\n让我们离开这个世界")),
            Some(Language::ChineseSimplified)
        );
        assert_eq!(song(&lines("♪\nLa la la\n(yeah)")), None);
    }
}
