use std::collections::HashMap;

use anyhow::{Context as _, Result, ensure};

use crate::bytes::{Field, Reader, field};

const SPACE: char = '\u{2581}';
const UNKNOWN_COST: f32 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Text,
    Byte(u8),
    Unknown,
    Reserved,
}

struct Piece {
    text: Box<str>,
    score: f32,
    kind: Kind,
}

pub struct Vocabulary {
    pieces: Vec<Piece>,
    ids: HashMap<Box<str>, u32>,
    bytes: Option<Vec<u32>>,
    unknown: u32,
    longest: usize,
    unknown_score: f32,
    normalizer: Normalizer,
}

impl Vocabulary {
    pub const END: u32 = 0;

    pub fn read(file: &[u8]) -> Result<Self> {
        let mut pieces = Vec::new();
        let mut normalizer = Normalizer::default();
        let mut reader = Reader::new(file);
        while let Some((number, value)) = field(&mut reader)? {
            match (number, value) {
                (1, Field::Bytes(bytes)) => pieces.push(piece(bytes)?),
                (3, Field::Bytes(bytes)) => {
                    let mut reader = Reader::new(bytes);
                    while let Some((number, value)) = field(&mut reader)? {
                        if let (2, Field::Bytes(map)) = (number, value) {
                            normalizer = Normalizer::read(map)?;
                        }
                    }
                }
                _ => {}
            }
        }
        ensure!(
            pieces.first().is_some_and(|piece| &*piece.text == "</s>"),
            "the vocabulary does not start with the end of a line"
        );

        let mut ids = HashMap::with_capacity(pieces.len());
        let mut bytes = vec![None; 256];
        let mut unknown = None;
        let mut longest = 1;
        let mut lowest = 0.0_f32;
        for (id, piece) in pieces.iter().enumerate() {
            let id = u32::try_from(id).context("the vocabulary is too large")?;
            match piece.kind {
                Kind::Text => {
                    longest = longest.max(piece.text.chars().count());
                    lowest = lowest.min(piece.score);
                    ids.insert(piece.text.clone(), id);
                }
                Kind::Byte(byte) => bytes[usize::from(byte)] = Some(id),
                Kind::Unknown => unknown = Some(id),
                Kind::Reserved => {}
            }
        }

        Ok(Self {
            pieces,
            ids,
            bytes: bytes.into_iter().collect(),
            unknown: unknown.context("the vocabulary has no piece for unknown letters")?,
            longest,
            unknown_score: lowest - UNKNOWN_COST,
            normalizer,
        })
    }

    pub fn len(&self) -> usize {
        self.pieces.len()
    }

    pub fn writable(&self, id: u32) -> bool {
        id == Self::END
            || self
                .pieces
                .get(id as usize)
                .is_some_and(|piece| matches!(piece.kind, Kind::Text | Kind::Byte(_)))
    }

    pub fn knows(&self, word: &str) -> bool {
        self.ids.contains_key(format!("{SPACE}{word}").as_str())
    }

    pub fn encode(&self, line: &str) -> Vec<u32> {
        let text = self.normalizer.apply(line);
        let words = text.split_whitespace().collect::<Vec<_>>();
        if words.is_empty() {
            return Vec::new();
        }
        let mut escaped = String::with_capacity(text.len() + words.len() * SPACE.len_utf8());
        for word in words {
            escaped.push(SPACE);
            escaped.push_str(word);
        }

        let starts = escaped
            .char_indices()
            .map(|(at, _)| at)
            .chain([escaped.len()])
            .collect::<Vec<_>>();
        let count = starts.len() - 1;
        let mut best: Vec<(f32, usize, Option<u32>)> =
            vec![(f32::NEG_INFINITY, 0, None); count + 1];
        best[0].0 = 0.0;
        for from in 0..count {
            let score = best[from].0;
            let mut alone = false;
            for to in from + 1..=(from + self.longest).min(count) {
                let Some(&id) = self.ids.get(&escaped[starts[from]..starts[to]]) else {
                    continue;
                };
                alone |= to == from + 1;
                let score = score + self.pieces[id as usize].score;
                if score > best[to].0 {
                    best[to] = (score, from, Some(id));
                }
            }
            if !alone && score + self.unknown_score > best[from + 1].0 {
                best[from + 1] = (score + self.unknown_score, from, None);
            }
        }

        let mut tokens = Vec::new();
        let mut at = count;
        while at > 0 {
            let (_, from, id) = best[at];
            match (id, &self.bytes) {
                (Some(id), _) => tokens.push(id),
                (None, Some(bytes)) => tokens.extend(
                    escaped[starts[from]..starts[at]]
                        .bytes()
                        .rev()
                        .map(|byte| bytes[usize::from(byte)]),
                ),
                (None, None) if tokens.last() == Some(&self.unknown) => {}
                (None, None) => tokens.push(self.unknown),
            }
            at = from;
        }
        tokens.reverse();
        tokens
    }

    pub fn decode(&self, tokens: &[u32]) -> String {
        let mut bytes = Vec::new();
        for &token in tokens {
            let Some(piece) = self.pieces.get(token as usize) else {
                continue;
            };
            match piece.kind {
                Kind::Text => bytes.extend_from_slice(piece.text.as_bytes()),
                Kind::Byte(byte) => bytes.push(byte),
                Kind::Unknown | Kind::Reserved => {}
            }
        }
        String::from_utf8_lossy(&bytes)
            .replace(SPACE, " ")
            .trim()
            .to_owned()
    }
}

fn piece(bytes: &[u8]) -> Result<Piece> {
    let mut text = "";
    let mut score = 0.0;
    let mut kind = 1;
    let mut reader = Reader::new(bytes);
    while let Some((number, value)) = field(&mut reader)? {
        match (number, value) {
            (1, Field::Bytes(bytes)) => {
                text = std::str::from_utf8(bytes).context("a piece is not text")?;
            }
            (2, Field::Float(value)) => score = value,
            (3, Field::Number(value)) => kind = value,
            _ => {}
        }
    }
    ensure!(score.is_finite(), "a piece has no score");
    let kind = match kind {
        1 if !text.is_empty() => Kind::Text,
        2 => Kind::Unknown,
        6 => {
            let digits = text
                .strip_prefix("<0x")
                .and_then(|rest| rest.strip_suffix('>'))
                .context("a byte piece has a wrong name")?;
            Kind::Byte(u8::from_str_radix(digits, 16).context("a byte piece has a wrong name")?)
        }
        _ => Kind::Reserved,
    };
    Ok(Piece {
        text: text.into(),
        score,
        kind,
    })
}

#[derive(Default)]
struct Normalizer {
    units: Vec<u32>,
    texts: Vec<u8>,
}

impl Normalizer {
    fn read(map: &[u8]) -> Result<Self> {
        if map.is_empty() {
            return Ok(Self::default());
        }
        let mut reader = Reader::new(map);
        let size = reader.u32()? as usize;
        let units = reader
            .take(size)?
            .as_chunks::<4>()
            .0
            .iter()
            .map(|unit| u32::from_le_bytes(*unit))
            .collect();
        let texts = reader.take(reader.left())?.to_vec();
        Ok(Self { units, texts })
    }

    fn apply(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(first) = rest.chars().next() {
            match self.replacement(rest) {
                Some((length, replacement)) => {
                    out.push_str(replacement);
                    rest = &rest[length..];
                }
                None => {
                    out.push(first);
                    rest = &rest[first.len_utf8()..];
                }
            }
        }
        out
    }

    fn replacement(&self, text: &str) -> Option<(usize, &str)> {
        let mut found = None;
        let mut node = offset(*self.units.first()?);
        for (at, byte) in text.bytes().enumerate() {
            node ^= usize::from(byte);
            let Some(&unit) = self.units.get(node) else {
                break;
            };
            if unit & 0x8000_00ff != u32::from(byte) {
                break;
            }
            node ^= offset(unit);
            if unit >> 8 & 1 == 1 {
                let value = self.units.get(node)? & 0x7fff_ffff;
                found = Some((at + 1, value as usize));
            }
        }
        let (length, start) = found?;
        let tail = self.texts.get(start..)?;
        let end = tail.iter().position(|&byte| byte == 0)?;
        let replacement = std::str::from_utf8(&tail[..end]).ok()?;
        text.is_char_boundary(length)
            .then_some((length, replacement))
    }
}

fn offset(unit: u32) -> usize {
    ((unit >> 10) << ((unit & 0x200) >> 6)) as usize
}
