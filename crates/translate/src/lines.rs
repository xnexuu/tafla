pub const LONGEST_LINE: usize = 600;
const SOUNDS: &[&str] = &[
    "a",
    "ah",
    "aha",
    "aj",
    "aw",
    "ay",
    "aye",
    "ba",
    "bam",
    "brr",
    "da",
    "di",
    "do",
    "doo",
    "du",
    "dum",
    "e",
    "eh",
    "ej",
    "ey",
    "ha",
    "haha",
    "hah",
    "he",
    "hej",
    "hey",
    "ho",
    "hm",
    "hu",
    "huh",
    "ja",
    "la",
    "lala",
    "li",
    "lo",
    "m",
    "mh",
    "mhm",
    "mm",
    "na",
    "nana",
    "ne",
    "o",
    "och",
    "oh",
    "oj",
    "ole",
    "olé",
    "oo",
    "ooh",
    "oh-oh",
    "ou",
    "ouh",
    "ow",
    "oy",
    "pa",
    "pam",
    "pow",
    "prr",
    "ra",
    "ram",
    "sha",
    "shalala",
    "skrt",
    "ta",
    "u",
    "uh",
    "uhu",
    "uu",
    "wo",
    "woah",
    "woo",
    "whoa",
    "wow",
    "ya",
    "yah",
    "ye",
    "yea",
    "yeah",
    "yee",
    "yo",
    "yoo",
    "yuh",
    "ah-ah",
    "гей",
    "ей",
    "ой",
    "ой-ой",
    "о",
    "а",
    "у",
    "е",
    "на",
    "ла",
    "ля",
    "да",
    "ага",
    "ух",
    "эй",
    "хей",
    "아",
    "야",
    "오",
    "우",
    "예",
    "워",
    "라라라",
    "나나나",
    "ああ",
    "あー",
    "おお",
    "うう",
    "ラララ",
    "ららら",
    "啊",
    "哦",
    "啦啦啦",
    "喔",
];

pub fn sung(line: &str) -> bool {
    let line = line.trim();
    if line.chars().count() > LONGEST_LINE || !line.chars().any(char::is_alphabetic) {
        return false;
    }
    if line.starts_with('[') && line.ends_with(']') {
        return false;
    }
    line.split(|letter: char| !letter.is_alphanumeric() && letter != '-' && letter != '\'')
        .filter(|word| word.chars().any(char::is_alphanumeric))
        .any(|word| !sound(word))
}

fn sound(word: &str) -> bool {
    let word = word
        .trim_matches(|letter: char| !letter.is_alphanumeric())
        .to_lowercase();
    let mut short = word.clone();
    let mut last = None;
    short.retain(|letter| {
        let kept = last != Some(letter);
        last = Some(letter);
        kept
    });
    let known = |word: &str| SOUNDS.contains(&word);
    known(&word)
        || known(&short)
        || word.contains('-')
            && word
                .split('-')
                .all(|part| known(part) || part.chars().count() == 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sounds_and_marks_are_not_sung_words() {
        for line in [
            "",
            "   ",
            "♪",
            "♪ ♪ ♪",
            "...",
            "(yeah, yeah)",
            "Ooooh, whoa-oh-oh",
            "Na na na na, hey hey hey",
            "[Chorus]",
            "[Verse 2: Somebody]",
            "1, 2, 3!",
            "(гей, гей)",
        ] {
            assert!(!sung(line), "{line}");
        }
        for line in ["Yeah, I know", "(don't go)", "Hello", "사랑해", "О, мама"] {
            assert!(sung(line), "{line}");
        }
        assert!(!sung(&"word ".repeat(1000)));
    }
}
