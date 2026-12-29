use std::fmt::Write as _;
use std::fs::File;
use std::io::Read as _;
use std::path::Path;
use std::sync::atomic::AtomicBool;

use anyhow::{Context as _, Result, ensure};
use sha2::{Digest as _, Sha256};

use crate::catalog::{PackFile, Pair};
use crate::network::Network;
use crate::vocabulary::Vocabulary;

const MOST_TOKENS: usize = 200;

pub struct Pack {
    network: Network,
    source: Vocabulary,
    target: Option<Vocabulary>,
    words: Vec<u32>,
}

impl Pack {
    pub fn present(folder: &Path, pair: Pair) -> bool {
        let folder = folder.join(pair.folder());
        pair.exists()
            && pair.files().all(|file| {
                folder
                    .join(file.name)
                    .metadata()
                    .is_ok_and(|found| found.is_file() && found.len() == file.size)
            })
    }

    pub fn load(folder: &Path, pair: Pair) -> Result<Self> {
        let folder = folder.join(pair.folder());
        let mut model = None;
        let mut source = None;
        let mut target = None;
        for file in pair.files() {
            let bytes = checked(&folder, &file)?;
            match file.name {
                "model.bin" => model = Some(bytes),
                "target.spm" => target = Some(bytes),
                _ => source = Some(bytes),
            }
        }
        Self::read(
            model.context("there is no pack for these languages")?,
            &source.context("the pack has no vocabulary")?,
            target.as_deref(),
        )
    }

    pub fn read(model: Vec<u8>, source: &[u8], target: Option<&[u8]>) -> Result<Self> {
        let network = Network::read(model, target.is_none())?;
        let source = Vocabulary::read(source)?;
        let target = target.map(Vocabulary::read).transpose()?;
        let writer = target.as_ref().unwrap_or(&source);
        ensure!(
            network.words() == (source.len(), writer.len()),
            "the vocabulary belongs to another model"
        );
        let words = (0..writer.len() as u32)
            .filter(|&word| writer.writable(word))
            .collect();
        Ok(Self {
            network,
            source,
            target,
            words,
        })
    }

    fn writer(&self) -> &Vocabulary {
        self.target.as_ref().unwrap_or(&self.source)
    }

    pub(crate) fn knows(&self, word: &str) -> bool {
        self.source.knows(word)
    }

    pub fn translate(&self, line: &str, cancelled: &AtomicBool) -> Option<String> {
        let mut tokens = self.source.encode(line);
        if tokens.is_empty() || tokens.len() > MOST_TOKENS {
            return None;
        }
        tokens.push(Vocabulary::END);
        let most = tokens.len() * 3 + 8;
        let written = self.network.write(&tokens, &self.words, most, cancelled)?;
        let text = self.writer().decode(&written);
        (!text.is_empty()).then_some(text)
    }
}

fn checked(folder: &Path, file: &PackFile) -> Result<Vec<u8>> {
    let mut bytes = Vec::with_capacity(usize::try_from(file.size)?);
    File::open(folder.join(file.name))
        .and_then(|found| found.take(file.size + 1).read_to_end(&mut bytes))
        .with_context(|| format!("cannot read {}", file.name))?;
    let mut hash = String::with_capacity(64);
    for byte in Sha256::digest(&bytes) {
        write!(hash, "{byte:02x}")?;
    }
    ensure!(
        bytes.len() as u64 == file.size && hash == file.hash,
        "{} is damaged",
        file.name
    );
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: usize = 8;
    const INNER: usize = 16;

    fn noise(seed: &mut u32) -> u32 {
        *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        *seed >> 8
    }

    fn vocabulary(bytes: u32) -> Vec<u8> {
        let mut pieces = vec![("</s>".to_owned(), 0.0, 3), ("<unk>".to_owned(), 0.0, 2)];
        pieces.extend((0..bytes).map(|byte| (format!("<0x{byte:02X}>"), 0.0, 6)));
        for (at, text) in ["\u{2581}", "a", "b", "\u{2581}ab", "ż"].iter().enumerate() {
            pieces.push(((*text).to_owned(), -1.0 - at as f32, 1));
        }
        let mut file = Vec::new();
        for (text, score, kind) in pieces {
            let mut piece = vec![0x0a, text.len() as u8];
            piece.extend(text.as_bytes());
            piece.push(0x15);
            piece.extend(score_bytes(score));
            piece.extend([0x18, kind]);
            file.extend([0x0a, piece.len() as u8]);
            file.extend(piece);
        }
        file
    }

    fn score_bytes(score: f32) -> [u8; 4] {
        score.to_le_bytes()
    }

    fn model(words: usize) -> Vec<u8> {
        let mut seed = 11;
        let mut parts: Vec<(String, u64, [usize; 2], Vec<u8>)> = Vec::new();
        let mut matrix = |name: String, bias: Option<String>, sides: [usize; 2]| {
            let mut data = (0..sides[0] * sides[1])
                .map(|_| (noise(&mut seed) % 255) as u8)
                .map(|value| if value == 128 { 0 } else { value })
                .collect::<Vec<_>>();
            data.extend(64.0_f32.to_le_bytes());
            parts.push((name.clone(), 0x4101, sides, data));
            let floats = |count: usize| {
                (0..count)
                    .flat_map(|at| (1.0 + at as f32 / 16.0).to_le_bytes())
                    .collect::<Vec<_>>()
            };
            if let Some(bias) = bias {
                parts.push((bias, 0x404, [1, sides[1]], floats(sides[1])));
            }
            match name == "Wemb" {
                true => {
                    let mut scale = vec![127];
                    scale.extend(16.0_f32.to_le_bytes());
                    parts.push((format!("{name}_QuantMultA"), 0x4101, [1, 1], scale));
                }
                false => {
                    parts.push((format!("{name}_QuantMultA"), 0x404, [1, 1], floats(1)));
                    for part in ["scale", "bias"] {
                        let name = format!("{name}_ln_{part}");
                        parts.push((name, 0x404, [1, WIDTH], floats(WIDTH)));
                    }
                }
            }
        };
        let square = [WIDTH; 2];
        matrix(
            "Wemb".into(),
            Some("decoder_ff_logit_out_b".into()),
            [words, WIDTH],
        );
        for layer in ["encoder_l1", "decoder_l1"] {
            let attention = match layer {
                "encoder_l1" => "self",
                _ => "context",
            };
            for part in ["q", "k", "v", "o"] {
                let name = |kind: &str| format!("{layer}_{attention}_{kind}{part}");
                matrix(name("W"), Some(name("b")), square);
            }
            let bias = |part: &str| Some(format!("{layer}_ffn_b{part}"));
            matrix(format!("{layer}_ffn_W1"), bias("1"), [WIDTH, INNER]);
            matrix(format!("{layer}_ffn_W2"), bias("2"), [INNER, WIDTH]);
            matrix(format!("{layer}_ffn_ffn"), None, square);
        }
        matrix("decoder_l1_rnn_W".into(), None, square);
        matrix(
            "decoder_l1_rnn_Wf".into(),
            Some("decoder_l1_rnn_bf".into()),
            square,
        );
        matrix("decoder_l1_rnn_ffn".into(), None, square);
        parts.iter_mut().for_each(|part| {
            if part.0 == "decoder_ff_logit_out_b" {
                part.2 = [1, words];
                part.3 = vec![0; words * 4];
            }
        });
        let settings = format!(
            "type: transformer\ndec-cell: ssru\ntransformer-decoder-autoreg: rnn\ndim-emb: {WIDTH}\ntransformer-dim-ffn: {INNER}\ntransformer-heads: 2\nenc-depth: 1\ndec-depth: 1\n"
        );
        let length = settings.len();
        parts.push((
            "special:model.yml".into(),
            0x101,
            [1, length],
            settings.into_bytes(),
        ));

        let mut file = Vec::new();
        file.extend(1_u64.to_le_bytes());
        file.extend((parts.len() as u64).to_le_bytes());
        for (name, kind, _, data) in &parts {
            for number in [name.len() as u64 + 1, *kind, 2, data.len() as u64] {
                file.extend(number.to_le_bytes());
            }
        }
        for (name, ..) in &parts {
            file.extend(name.as_bytes());
            file.push(0);
        }
        for (_, _, sides, _) in &parts {
            for &side in sides {
                file.extend((side as u32).to_le_bytes());
            }
        }
        file.extend(0_u64.to_le_bytes());
        for (.., data) in &parts {
            file.extend(data);
        }
        file
    }

    fn pack() -> (Vec<u8>, Vec<u8>) {
        let words = vocabulary(256);
        let count = Vocabulary::read(&words).unwrap().len();
        (model(count), words)
    }

    #[test]
    fn strange_lines_always_come_to_an_end() {
        let (model, words) = pack();
        let pack = Pack::read(model, &words, None).unwrap();
        let off = AtomicBool::new(false);
        let long = "ab ".repeat(100_000);
        for line in [
            "",
            " ",
            "ab a",
            "\0\u{1}",
            "🔥🔥",
            "ż\u{301}\u{301}\u{301}",
            "\u{202e}ab",
            &long,
        ] {
            _ = pack.translate(line, &off);
        }
        assert_eq!(pack.translate(&long, &off), None);
        assert_eq!(pack.translate("ab a", &AtomicBool::new(true)), None);
    }

    #[test]
    fn a_word_nobody_knows_is_written_in_bytes() {
        let words = Vocabulary::read(&vocabulary(256)).unwrap();
        for line in ["ab", "ab żab", "ab 🔥", "Ж"] {
            assert_eq!(words.decode(&words.encode(line)), line);
        }
        let words = Vocabulary::read(&vocabulary(0)).unwrap();
        assert_eq!(words.decode(&words.encode("ab 🔥")), "ab");
    }

    #[test]
    fn a_damaged_pack_is_refused_or_harmless() {
        let (model, words) = pack();
        let off = AtomicBool::new(false);
        for cut in (0..model.len()).step_by(7) {
            assert!(Pack::read(model[..cut].to_vec(), &words, None).is_err());
        }
        for cut in 0..words.len() {
            assert!(Pack::read(model.clone(), &words[..cut], None).is_err());
        }
        let mut seed = 5;
        for _ in 0..4000 {
            let (mut model, mut words) = (model.clone(), words.clone());
            for _ in 0..1 + noise(&mut seed) % 3 {
                let file = match noise(&mut seed) % 4 {
                    0 => &mut words,
                    _ => &mut model,
                };
                let reach = match noise(&mut seed) % 2 {
                    0 => file.len(),
                    _ => file.len().min(3000),
                };
                let at = noise(&mut seed) as usize % reach;
                file[at] = noise(&mut seed) as u8;
            }
            if let Ok(pack) = Pack::read(model, &words, None) {
                _ = pack.translate("ab żab 🔥", &off);
            }
        }
    }

    #[test]
    fn a_file_with_a_wrong_hash_is_refused() {
        let folder = std::env::temp_dir().join(format!("translate-test-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("model.bin"), b"model").unwrap();
        let file = |size, hash| PackFile {
            name: "model.bin",
            size,
            hash,
        };
        let right = "9372c470eeadd5ecd9c3c74c2b3cb633f8e2f2fad799250a0f70d652b6b825e4";
        let found = [
            checked(&folder, &file(5, right)).is_ok(),
            checked(&folder, &file(4, right)).is_ok(),
            checked(&folder, &file(5, &right.replace('9', "8").leak()[..])).is_ok(),
        ];
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(found, [true, false, false]);
    }
}
