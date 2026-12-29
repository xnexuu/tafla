use serde::Deserialize;
use serde_json::Value;

const MOST_CONTENT: usize = 128 * 1024;
const MOST_MISSES: usize = 64;
const LONGEST_NAME: usize = 64;
const MOST_DIGITS: usize = 6;
const PARTED: u8 = b'|';

#[derive(Debug, Deserialize, PartialEq, Eq)]
pub(super) struct Entry {
    pub(super) n: Value,
    #[serde(default)]
    pub(super) text: Option<String>,
}

#[derive(Debug, Default)]
pub(super) struct Reader {
    content: String,
    at: usize,
    scan: Scan,
    misses: usize,
    found: usize,
    most: usize,
    full: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct Scan {
    upto: usize,
    depth: usize,
    quoted: bool,
    escaped: bool,
}

enum Span {
    Open,
    Other,
    Broken,
    Closed(usize),
}

impl Reader {
    pub(super) fn new(most: usize) -> Self {
        Self {
            most,
            ..Self::default()
        }
    }

    pub(super) fn found(&self) -> usize {
        self.found
    }

    pub(super) fn full(&self) -> bool {
        self.full
    }

    pub(super) fn push(&mut self, piece: &str) -> Vec<Entry> {
        let room = MOST_CONTENT - self.content.len();
        self.full |= piece.len() > room;
        let kept = piece.floor_char_boundary(room);
        self.content.push_str(&piece[..kept]);
        self.read(false)
    }

    pub(super) fn end(&mut self) -> Vec<Entry> {
        self.read(true)
    }

    fn read(&mut self, ended: bool) -> Vec<Entry> {
        let mut entries = Vec::new();
        while self.found < self.most && self.misses <= MOST_MISSES {
            let rest = &self.content.as_bytes()[self.at..];
            let Some(next) = rest.iter().position(|letter| b"{\"".contains(letter)) else {
                self.go(rest.len());
                break;
            };
            if next > 0 {
                self.go(next);
            }
            let rest = &self.content[self.at..];
            let span = match rest.starts_with('{') {
                true => object(rest.as_bytes(), &mut self.scan),
                false => numbered(rest.as_bytes(), &mut self.scan),
            };
            match span {
                Span::Open if !ended => break,
                Span::Other => self.go(1),
                Span::Open | Span::Broken => self.miss(),
                Span::Closed(length) => match entry(&rest[..length]) {
                    Some(entry) => {
                        entries.push(entry);
                        self.found += 1;
                        self.go(length);
                    }
                    None => self.miss(),
                },
            }
        }
        entries
    }

    fn go(&mut self, on: usize) {
        self.at += on;
        self.scan = Scan::default();
    }

    fn miss(&mut self) {
        self.misses += 1;
        self.go(1);
    }
}

fn entry(told: &str) -> Option<Entry> {
    if told.starts_with('{') {
        return serde_json::from_str(told).ok();
    }
    let told = serde_json::from_str::<String>(told).ok()?;
    let (number, text) = told.split_once(char::from(PARTED))?;
    Some(Entry {
        n: Value::from(number.parse::<u64>().ok()?),
        text: Some(text.to_owned()),
    })
}

fn numbered(rest: &[u8], scan: &mut Scan) -> Span {
    let digits = rest[1..].iter().take_while(|one| one.is_ascii_digit());
    let digits = digits.take(MOST_DIGITS + 1).count();
    match rest.get(1 + digits) {
        _ if digits > MOST_DIGITS => Span::Other,
        None => Span::Open,
        Some(&PARTED) if digits > 0 => closed(rest, scan),
        Some(_) => Span::Other,
    }
}

fn object(rest: &[u8], scan: &mut Scan) -> Span {
    let blank = |from: usize| {
        let blank = rest[from..]
            .iter()
            .take_while(|one| one.is_ascii_whitespace());
        from + blank.count()
    };
    let name = blank(1);
    match rest.get(name) {
        None => return Span::Open,
        Some(b'"') => {}
        Some(_) => return Span::Broken,
    }
    let length = rest[name + 1..].iter().take(LONGEST_NAME);
    let length = length.take_while(|one| **one != b'"').count();
    if length == LONGEST_NAME {
        return Span::Broken;
    }
    let colon = blank((name + length + 2).min(rest.len()));
    match rest.get(colon) {
        None => return Span::Open,
        Some(b':') => {}
        Some(_) => return Span::Broken,
    }
    match rest.get(blank(colon + 1)) {
        None => Span::Open,
        Some(b'[' | b'{') => Span::Broken,
        Some(_) => closed(rest, scan),
    }
}

fn closed(rest: &[u8], scan: &mut Scan) -> Span {
    while let Some(&letter) = rest.get(scan.upto) {
        scan.upto += 1;
        match letter {
            _ if scan.escaped => scan.escaped = false,
            b'\\' if scan.quoted => scan.escaped = true,
            b'"' => scan.quoted = !scan.quoted,
            0..0x20 if scan.quoted => return Span::Broken,
            _ if scan.quoted => {}
            b'{' => scan.depth += 1,
            b'}' => scan.depth = scan.depth.saturating_sub(1),
            _ => {}
        }
        if scan.depth == 0 && !scan.quoted {
            return Span::Closed(scan.upto);
        }
    }
    Span::Open
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(pieces: &[&str]) -> Vec<(String, String)> {
        let mut reader = Reader::new(100);
        let mut entries = Vec::new();
        for piece in pieces {
            entries.extend(reader.push(piece));
        }
        entries.extend(reader.end());
        entries
            .into_iter()
            .map(|entry| (entry.n.to_string(), entry.text.unwrap_or_default()))
            .collect()
    }

    const ANSWERS: [&str; 7] = [
        r#"{"lines":["1|Żółw \"śpi\"","12|\u017b\ud83d\ude00 {x} \\","3|","4|a|b"]}"#,
        r#"{"lines":[{"n":1,"text":"Żółw {\"n\":7}"},{"text":"b","n":"12"},{"n":3}]}"#,
        "Here is 5\" of \"text\":\n```json\n{\"lines\": [\n \"1|a\",\n \"2|b\"\n]}\n```\nBye {",
        "{\"lines\":[\"1|a\n\"2|b\",\"3|c\"]}",
        "{\"lines\":[\"1|\\ud83d\",\"2|b\",{\"n\":3,\"text\":\"c\"",
        "{{{\"n\":1,\"text\":\"a\"}}} \"1234567|x\" \"|y\" \"7\"",
        r#"{"note":{"n":1,"text":"a"},"n":5,"text":"b"}"#,
    ];

    #[test]
    fn it_reads_the_same_wherever_the_answer_is_cut() {
        for answer in ANSWERS {
            let whole = read(&[answer]);
            for (at, _) in answer.char_indices() {
                assert_eq!(
                    read(&[&answer[..at], &answer[at..]]),
                    whole,
                    "{answer} {at}"
                );
            }
            let letters = answer.char_indices();
            let letters = letters.map(|(at, letter)| &answer[at..at + letter.len_utf8()]);
            assert_eq!(read(&letters.collect::<Vec<_>>()), whole, "{answer}");
        }
    }

    #[test]
    fn it_reads_numbered_lines_and_objects() {
        let told = |answer: usize| {
            let read = read(&[ANSWERS[answer]]).into_iter();
            read.map(|(n, text)| format!("{n}:{text}"))
                .collect::<Vec<_>>()
        };
        assert_eq!(told(0), ["1:Żółw \"śpi\"", "12:Ż😀 {x} \\", "3:", "4:a|b"]);
        assert_eq!(told(1), ["1:Żółw {\"n\":7}", "\"12\":b", "3:"]);
        assert_eq!(told(2), ["1:a", "2:b"]);
        assert_eq!(told(3), ["2:b", "3:c"]);
        assert_eq!(told(4), ["2:b"]);
        assert_eq!(told(5), ["1:a"]);
        assert_eq!(told(6), ["1:a"]);
    }

    #[test]
    fn a_line_is_told_the_moment_it_ends() {
        let mut reader = Reader::new(100);
        assert!(reader.push(r#"{"lines":["1|Czajnik śpi"#).is_empty());
        assert_eq!(reader.push("ewa\"").len(), 1);
        assert!(reader.push(r#","2|Nikogo \"#).is_empty());
        assert!(reader.push(r#"" nie ma"#).is_empty());
        assert_eq!(reader.push(r#"",{"n":3,"text":"c"}"#).len(), 2);
        assert!(reader.end().is_empty());
        assert_eq!(reader.found(), 3);
    }

    #[test]
    fn too_much_is_not_read() {
        let mut reader = Reader::new(100);
        reader.push(&" ".repeat(MOST_CONTENT - 3));
        assert!(!reader.full());
        assert!(reader.push("ąą\"1|a\"").is_empty());
        assert!(reader.full() && reader.end().is_empty());
        let mut reader = Reader::new(2);
        assert_eq!(reader.push(r#""1|a","2|b","3|c""#).len(), 2);
    }
}
