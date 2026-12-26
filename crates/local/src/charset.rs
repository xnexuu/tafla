use std::borrow::Cow;

use encoding_rs::{Encoding, WINDOWS_1250, WINDOWS_1251, WINDOWS_1252};

const TYPOGRAPHY: [char; 13] = [
    '¡', '¿', '«', '»', '–', '—', '‘', '’', '“', '”', '„', '…', '♪',
];

pub(super) fn decoded(bytes: &[u8]) -> Option<String> {
    decoded_on(system(), bytes)
}

fn decoded_on(system: &'static Encoding, bytes: &[u8]) -> Option<String> {
    if let Some((encoding, mark)) = Encoding::for_bom(bytes) {
        let (text, _) = encoding.decode_without_bom_handling(&bytes[mark..]);
        return Some(text.into_owned());
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        return Some(text.to_owned());
    }
    [system, WINDOWS_1250, WINDOWS_1251]
        .into_iter()
        .filter_map(|encoding| encoding.decode_without_bom_handling_and_without_replacement(bytes))
        .find(|text| readable(text))
        .map(Cow::into_owned)
}

#[cfg(windows)]
fn system() -> &'static Encoding {
    let label = match unsafe { windows::Win32::Globalization::GetACP() } {
        932 => "shift_jis".to_owned(),
        936 => "gbk".to_owned(),
        949 => "euc-kr".to_owned(),
        950 => "big5".to_owned(),
        page => format!("windows-{page}"),
    };
    Encoding::for_label(label.as_bytes()).unwrap_or(WINDOWS_1252)
}

#[cfg(not(windows))]
fn system() -> &'static Encoding {
    WINDOWS_1252
}

fn readable(text: &str) -> bool {
    let (words, wrong) = text
        .split(|letter: char| !letter.is_alphabetic())
        .filter(|word| !word.is_empty())
        .fold((0usize, 0usize), |(words, wrong), word| {
            (words + 1, wrong + usize::from(garbled(word)))
        });
    let (letters, strays) = text
        .chars()
        .fold((0usize, 0usize), |(letters, strays), letter| {
            (
                letters + usize::from(letter.is_alphabetic()),
                strays + usize::from(stray(letter)),
            )
        });
    wrong * 10 <= words && strays * 100 <= letters
}

fn garbled(word: &str) -> bool {
    match word.chars().any(|letter| letter.is_ascii_alphabetic()) {
        true => word
            .chars()
            .any(|letter| ('\u{370}'..'\u{530}').contains(&letter)),
        false => {
            word.chars().count() > 2
                && word
                    .chars()
                    .all(|letter| ('\u{80}'..'\u{250}').contains(&letter))
        }
    }
}

fn stray(letter: char) -> bool {
    let known = letter.is_ascii()
        || letter.is_alphabetic()
        || letter.is_whitespace()
        || TYPOGRAPHY.contains(&letter)
        || ('\u{3000}'..='\u{30ff}').contains(&letter)
        || ('\u{ff00}'..='\u{ffef}').contains(&letter);
    letter == '\0' || !known
}

#[cfg(test)]
mod tests {
    use encoding_rs::{EUC_KR, GBK, SHIFT_JIS};

    use super::*;

    const POLISH: &str = "[ar:Ktoś]\n[00:01.00]Gdy płonie ląd, nie pytaj mnie\n\
        [00:04.00]dlaczego wciąż tu jestem – żółty liść już spadł";
    const RUSSIAN: &str = "[00:01.00]Только небо, только ветер\n[00:04.00]Hey, человек идёт";
    const FRENCH: &str = "[00:01.00]Où es-tu, mon père\n[00:04.00]¿ Qué ? C’est la même forêt";
    const JAPANESE: &str = "[00:01.00]夜の空に、星が光る\n[00:04.00]もう一度だけ会いたい";

    fn written(encoding: &'static Encoding, text: &str) -> Vec<u8> {
        let (bytes, _, lost) = encoding.encode(text);
        assert!(!lost, "{text}");
        bytes.into_owned()
    }

    #[test]
    fn a_file_in_an_older_code_page_is_read() {
        for system in [WINDOWS_1250, WINDOWS_1251, WINDOWS_1252] {
            for (encoding, text) in [(WINDOWS_1250, POLISH), (WINDOWS_1251, RUSSIAN)] {
                let read = decoded_on(system, &written(encoding, text));
                assert_eq!(read.as_deref(), Some(text), "{}", system.name());
            }
        }
        let read = decoded_on(WINDOWS_1252, &written(WINDOWS_1252, FRENCH));
        assert_eq!(read.as_deref(), Some(FRENCH));
        let read = decoded_on(SHIFT_JIS, &written(SHIFT_JIS, JAPANESE));
        assert_eq!(read.as_deref(), Some(JAPANESE));
    }

    #[test]
    fn a_file_no_known_page_fits_is_left_alone() {
        for (encoding, text) in [
            (SHIFT_JIS, JAPANESE),
            (
                GBK,
                "[00:01.00]夜空中最亮的星\n[00:04.00]能否听清那仰望的人",
            ),
            (
                EUC_KR,
                "[00:01.00]안녕 내 사랑\n[00:04.00]너를 기다리고 있어",
            ),
        ] {
            assert_eq!(decoded_on(WINDOWS_1250, &written(encoding, text)), None);
        }
    }

    #[test]
    fn a_marked_or_plain_unicode_file_is_read_as_such() {
        let little: Vec<u8> = [0xFF, 0xFE]
            .into_iter()
            .chain(POLISH.encode_utf16().flat_map(u16::to_le_bytes))
            .collect();
        let big: Vec<u8> = [0xFE, 0xFF]
            .into_iter()
            .chain(POLISH.encode_utf16().flat_map(u16::to_be_bytes))
            .collect();
        let marked = format!("\u{feff}{POLISH}").into_bytes();

        for bytes in [little, big, marked, POLISH.as_bytes().to_vec()] {
            assert_eq!(decoded(&bytes).as_deref(), Some(POLISH));
        }
    }
}
