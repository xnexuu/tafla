use std::collections::HashMap;
use std::ops::Range;

use anyhow::{Context as _, Result, ensure};

use crate::bytes::Reader;
use crate::kernel::Kernel;

const VERSION: u64 = 1;
const BYTES: u64 = 0x4101;
const FLOATS: u64 = 0x0404;
const TEXT: u64 = 0x0101;
const MOST_TENSORS: usize = 4096;
const SETTINGS: &str = "special:model.yml";

struct Entry {
    kind: u64,
    rows: usize,
    columns: usize,
    place: Range<usize>,
}

pub struct Store {
    bytes: Vec<u8>,
    entries: HashMap<String, Entry>,
}

impl Store {
    pub fn read(bytes: Vec<u8>) -> Result<Self> {
        let mut reader = Reader::new(&bytes);
        ensure!(reader.u64()? == VERSION, "the model has an unknown version");
        let count = reader.size()?;
        ensure!(count <= MOST_TENSORS, "the model has too many parts");
        let headers = (0..count)
            .map(|_| {
                Ok((
                    reader.size()?,
                    reader.u64()?,
                    reader.size()?,
                    reader.size()?,
                ))
            })
            .collect::<Result<Vec<_>>>()?;
        let names = headers
            .iter()
            .map(|&(length, ..)| {
                let name = reader.take(length)?;
                let name = name.strip_suffix(&[0]).unwrap_or(name);
                Ok(std::str::from_utf8(name)
                    .context("a part of the model has no name")?
                    .to_owned())
            })
            .collect::<Result<Vec<_>>>()?;
        let shapes = headers
            .iter()
            .map(|&(_, _, length, _)| {
                ensure!(length <= 4, "a part of the model has too many sides");
                let mut sides = Vec::with_capacity(length);
                for _ in 0..length {
                    sides.push(reader.u32()? as usize);
                }
                let columns = sides.pop().context("a part of the model has no size")?;
                let rows = sides
                    .into_iter()
                    .try_fold(1_usize, usize::checked_mul)
                    .context("a part of the model is too large")?;
                Ok((rows, columns))
            })
            .collect::<Result<Vec<_>>>()?;
        let gap = reader.size()?;
        reader.take(gap)?;

        let mut entries = HashMap::with_capacity(count);
        for ((header, name), (rows, columns)) in headers.iter().zip(names).zip(shapes) {
            let &(_, kind, _, length) = header;
            let start = reader.at();
            reader.take(length)?;
            entries.insert(
                name,
                Entry {
                    kind,
                    rows,
                    columns,
                    place: start..start + length,
                },
            );
        }
        Ok(Self { bytes, entries })
    }

    fn entry(&self, name: &str, kind: u64) -> Result<&Entry> {
        let entry = self
            .entries
            .get(name)
            .with_context(|| format!("the model has no {name}"))?;
        ensure!(entry.kind == kind, "{name} is of another kind");
        Ok(entry)
    }

    pub fn setting(&self, name: &str) -> Result<&str> {
        let entry = self.entry(SETTINGS, TEXT)?;
        std::str::from_utf8(&self.bytes[entry.place.clone()])
            .context("the settings of the model are not text")?
            .lines()
            .find_map(|line| line.strip_prefix(name)?.strip_prefix(": "))
            .with_context(|| format!("the model does not say its {name}"))
    }

    pub fn floats(&self, name: &str, count: usize) -> Result<Vec<f32>> {
        let entry = self.entry(name, FLOATS)?;
        ensure!(
            entry.rows.checked_mul(entry.columns) == Some(count),
            "{name} has a wrong size"
        );
        let mut reader = Reader::new(&self.bytes[entry.place.clone()]);
        let values = (0..count)
            .map(|_| reader.f32())
            .collect::<Result<Vec<_>>>()?;
        ensure!(
            values.iter().all(|value| value.is_finite()),
            "{name} holds something that is not a number"
        );
        Ok(values)
    }

    fn weights(&self, name: &str) -> Result<Weights> {
        let entry = self.entry(name, BYTES)?;
        let count = entry
            .rows
            .checked_mul(entry.columns)
            .with_context(|| format!("{name} is too large"))?;
        let mut reader = Reader::new(&self.bytes[entry.place.clone()]);
        reader.take(count)?;
        let scale = positive(name, reader.f32()?)?;
        Ok(Weights {
            rows: entry.rows,
            columns: entry.columns,
            place: entry.place.start..entry.place.start + count,
            scale,
        })
    }

    pub fn matrix(&self, name: &str, bias: Option<&str>, sides: (usize, usize)) -> Result<Matrix> {
        let weights = self.weights(name)?;
        ensure!(
            (weights.rows, weights.columns) == sides,
            "{name} has a wrong size"
        );
        let input_scale = positive(name, self.floats(&format!("{name}_QuantMultA"), 1)?[0])?;
        Ok(Matrix {
            inputs: weights.rows,
            outputs: weights.columns,
            place: weights.place,
            input_scale,
            output_scale: 1.0 / (input_scale * weights.scale),
            bias: bias
                .map(|bias| self.floats(bias, sides.1))
                .transpose()?
                .unwrap_or_default(),
        })
    }

    pub fn output_scale(&self, name: &str) -> Result<f32> {
        let name = format!("{name}_QuantMultA");
        let weights = self.weights(&name)?;
        let value = self.values(&weights.place).first().copied().unwrap_or(0);
        positive(&name, f32::from(value) / weights.scale)
    }

    pub fn embedding(&self, name: &str, width: usize) -> Result<Embedding> {
        let weights = self.weights(name)?;
        ensure!(
            weights.columns == width && weights.rows > 0,
            "{name} has a wrong size"
        );
        Ok(Embedding {
            words: weights.rows,
            width,
            place: weights.place,
            scale: weights.scale,
        })
    }

    fn values(&self, place: &Range<usize>) -> &[i8] {
        bytemuck::cast_slice(&self.bytes[place.clone()])
    }
}

fn positive(name: &str, scale: f32) -> Result<f32> {
    ensure!(
        scale.is_normal() && scale > 1e-6 && scale < 1e9,
        "{name} has a wrong scale"
    );
    Ok(scale)
}

struct Weights {
    rows: usize,
    columns: usize,
    place: Range<usize>,
    scale: f32,
}

pub struct Matrix {
    inputs: usize,
    outputs: usize,
    place: Range<usize>,
    input_scale: f32,
    output_scale: f32,
    bias: Vec<f32>,
}

impl Matrix {
    pub fn apply(&self, store: &Store, kernel: Kernel, input: &[f32]) -> Vec<f32> {
        let count = input.len() / self.inputs;
        let mut small = vec![0; count * self.inputs];
        kernel.quantize(input, self.input_scale, &mut small);
        let weights = store.values(&self.place);
        let mut out = vec![0.0; count * self.outputs];
        for start in (0..self.outputs).step_by(4) {
            let row = |at: usize| {
                let at = (start + at).min(self.outputs - 1) * self.inputs;
                &weights[at..at + self.inputs]
            };
            let rows = [row(0), row(1), row(2), row(3)];
            let width = (self.outputs - start).min(4);
            for (input, out) in small
                .chunks_exact(self.inputs)
                .zip(out.chunks_exact_mut(self.outputs))
            {
                let sums = kernel.dot4(input, rows);
                for (out, sum) in out[start..start + width].iter_mut().zip(sums) {
                    *out = sum as f32 * self.output_scale;
                }
            }
        }
        if !self.bias.is_empty() {
            for out in out.chunks_exact_mut(self.outputs) {
                kernel.add_scaled(out, &self.bias, 1.0);
            }
        }
        out
    }
}

pub struct Embedding {
    words: usize,
    width: usize,
    place: Range<usize>,
    scale: f32,
}

impl Embedding {
    pub fn words(&self) -> usize {
        self.words
    }

    pub fn write(&self, store: &Store, word: u32, out: &mut [f32]) {
        let start = word as usize * self.width;
        let factor = (self.width as f32).sqrt() / self.scale;
        let row = &store.values(&self.place)[start..start + self.width];
        for (out, &value) in out.iter_mut().zip(row) {
            *out = f32::from(value) * factor;
        }
    }

    pub fn scores(
        &self,
        store: &Store,
        kernel: Kernel,
        input: (&[f32], f32),
        words: &[u32],
        bias: &[f32],
    ) -> Vec<f32> {
        let (input, input_scale) = input;
        let mut small = vec![0; input.len()];
        kernel.quantize(input, input_scale, &mut small);
        let factor = 1.0 / (input_scale * self.scale);
        let weights = store.values(&self.place);
        let mut scores = vec![0.0; input.len() / self.width * words.len()];
        for (at, chunk) in words.chunks(4).enumerate() {
            let row = |at: usize| {
                let start = chunk[at.min(chunk.len() - 1)] as usize * self.width;
                &weights[start..start + self.width]
            };
            let rows = [row(0), row(1), row(2), row(3)];
            for (input, scores) in small
                .chunks_exact(self.width)
                .zip(scores.chunks_exact_mut(words.len()))
            {
                let sums = kernel.dot4(input, rows);
                for ((score, sum), &word) in scores[at * 4..].iter_mut().zip(sums).zip(chunk) {
                    *score = sum as f32 * factor + bias[word as usize];
                }
            }
        }
        scores
    }
}
