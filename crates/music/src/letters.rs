use unicode_normalization::char::decompose_canonical;

pub fn plain(text: &str) -> impl Iterator<Item = char> + '_ {
    text.chars().flat_map(char::to_lowercase).filter_map(bare)
}

fn bare(letter: char) -> Option<char> {
    match letter {
        '\u{0}'..='\u{7f}' => Some(letter),
        '\u{300}'..='\u{36f}' => None,
        'ł' => Some('l'),
        'ø' => Some('o'),
        'đ' | 'ð' => Some('d'),
        'ħ' => Some('h'),
        'ı' => Some('i'),
        'ς' => Some('σ'),
        '\u{c0}'..='\u{24f}' | '\u{386}'..='\u{3ce}' | '\u{1e00}'..='\u{1fff}' => {
            let mut base = None;
            decompose_canonical(letter, |part| {
                base.get_or_insert(part);
            });
            base.or(Some(letter))
        }
        _ => Some(letter),
    }
}

#[cfg(test)]
mod tests {
    use super::plain;

    fn read(text: &str) -> String {
        plain(text).collect()
    }

    #[test]
    fn letters_lose_their_marks_and_case() {
        assert_eq!(read("Zażółć GĘŚLĄ jaźń"), "zazolc gesla jazn");
        assert_eq!(
            read("Beyoncé, Björk, Sigur Rós"),
            "beyonce, bjork, sigur ros"
        );
        assert_eq!(read("Beyonce\u{301}"), "beyonce");
        assert_eq!(read("ΟΔΥΣΣΕΥΣ"), read("Οδυσσεύς"));
    }

    #[test]
    fn other_scripts_stay_whole() {
        assert_eq!(read("Зимний 한국 がく"), "зимний 한국 がく");
    }
}
