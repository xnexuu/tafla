use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context as _, Result, ensure};

use crate::kernel::Kernel;
use crate::model::{Embedding, Matrix, Store};
use crate::vocabulary::Vocabulary;

const WIDEST: usize = 4096;
const DEEPEST: usize = 24;
const PATHS: usize = 4;

struct Norm {
    scale: Vec<f32>,
    bias: Vec<f32>,
}

impl Norm {
    fn read(store: &Store, name: &str, width: usize) -> Result<Self> {
        Ok(Self {
            scale: store.floats(&format!("{name}_ln_scale"), width)?,
            bias: store.floats(&format!("{name}_ln_bias"), width)?,
        })
    }

    fn apply(&self, kernel: Kernel, values: &mut [f32], add: &[f32]) {
        kernel.add_scaled(values, add, 1.0);
        for row in values.chunks_exact_mut(self.scale.len()) {
            kernel.normalize(row, &self.scale, &self.bias);
        }
    }
}

struct Attention {
    query: Matrix,
    key: Matrix,
    value: Matrix,
    out: Matrix,
    norm: Norm,
    heads: usize,
    width: usize,
}

struct Memory {
    keys: Vec<f32>,
    values: Vec<f32>,
}

impl Attention {
    fn read(store: &Store, name: &str, width: usize, heads: usize) -> Result<Self> {
        let matrix = |part: &str| {
            store.matrix(
                &format!("{name}_W{part}"),
                Some(&format!("{name}_b{part}")),
                (width, width),
            )
        };
        Ok(Self {
            query: matrix("q")?,
            key: matrix("k")?,
            value: matrix("v")?,
            out: matrix("o")?,
            norm: Norm::read(store, &format!("{name}_Wo"), width)?,
            heads,
            width,
        })
    }

    fn remember(&self, store: &Store, kernel: Kernel, input: &[f32]) -> Memory {
        Memory {
            keys: self.key.apply(store, kernel, input),
            values: self.value.apply(store, kernel, input),
        }
    }

    fn apply(&self, store: &Store, kernel: Kernel, input: &mut [f32], memory: &Memory) {
        let queries = self.query.apply(store, kernel, input);
        let head = self.width / self.heads;
        let factor = 1.0 / (head as f32).sqrt();
        let mut mixed = vec![0.0; queries.len()];
        let mut weights = vec![0.0; memory.keys.len() / self.width];
        for (query, mixed) in queries
            .chunks_exact(self.width)
            .zip(mixed.chunks_exact_mut(self.width))
        {
            for (at, (query, mixed)) in query
                .chunks_exact(head)
                .zip(mixed.chunks_exact_mut(head))
                .enumerate()
            {
                let part = at * head..(at + 1) * head;
                for (weight, key) in weights.iter_mut().zip(memory.keys.chunks_exact(self.width)) {
                    *weight = kernel.dot(query, &key[part.clone()]) * factor;
                }
                kernel.softmax(&mut weights);
                for (&weight, value) in weights.iter().zip(memory.values.chunks_exact(self.width)) {
                    kernel.add_scaled(mixed, &value[part.clone()], weight);
                }
            }
        }
        let out = self.out.apply(store, kernel, &mixed);
        self.norm.apply(kernel, input, &out);
    }
}

struct Feed {
    wide: Matrix,
    narrow: Matrix,
    norm: Norm,
}

impl Feed {
    fn read(store: &Store, name: &str, width: usize, inner: usize) -> Result<Self> {
        Ok(Self {
            wide: store.matrix(
                &format!("{name}_ffn_W1"),
                Some(&format!("{name}_ffn_b1")),
                (width, inner),
            )?,
            narrow: store.matrix(
                &format!("{name}_ffn_W2"),
                Some(&format!("{name}_ffn_b2")),
                (inner, width),
            )?,
            norm: Norm::read(store, &format!("{name}_ffn_ffn"), width)?,
        })
    }

    fn apply(&self, store: &Store, kernel: Kernel, input: &mut [f32]) {
        let mut wide = self.wide.apply(store, kernel, input);
        for value in &mut wide {
            *value = value.max(0.0);
        }
        let out = self.narrow.apply(store, kernel, &wide);
        self.norm.apply(kernel, input, &out);
    }
}

struct Recurrent {
    gate: Matrix,
    input: Matrix,
    norm: Norm,
}

impl Recurrent {
    fn read(store: &Store, name: &str, width: usize) -> Result<Self> {
        Ok(Self {
            gate: store.matrix(
                &format!("{name}_rnn_Wf"),
                Some(&format!("{name}_rnn_bf")),
                (width, width),
            )?,
            input: store.matrix(&format!("{name}_rnn_W"), None, (width, width))?,
            norm: Norm::read(store, &format!("{name}_rnn_ffn"), width)?,
        })
    }

    fn apply(&self, store: &Store, kernel: Kernel, state: &mut [f32], input: &mut [f32]) {
        let mut gate = self.gate.apply(store, kernel, input);
        kernel.sigmoid(&mut gate);
        let fresh = self.input.apply(store, kernel, input);
        for ((state, gate), fresh) in state.iter_mut().zip(&gate).zip(&fresh) {
            *state = gate * *state + (1.0 - gate) * fresh;
        }
        let shown = state.iter().map(|value| value.max(0.0)).collect::<Vec<_>>();
        self.norm.apply(kernel, input, &shown);
    }
}

struct EncoderLayer {
    attention: Attention,
    feed: Feed,
}

struct DecoderLayer {
    recurrent: Recurrent,
    attention: Attention,
    feed: Feed,
}

#[derive(Default)]
struct Path {
    written: Vec<u32>,
    score: f32,
}

pub struct Network {
    store: Store,
    kernel: Kernel,
    width: usize,
    source: Embedding,
    target: Embedding,
    encoder: Vec<EncoderLayer>,
    decoder: Vec<DecoderLayer>,
    out_scale: f32,
    out_bias: Vec<f32>,
}

impl Network {
    pub fn read(file: Vec<u8>, shared: bool) -> Result<Self> {
        let store = Store::read(file)?;
        ensure!(
            store.setting("type")? == "transformer"
                && store.setting("dec-cell")? == "ssru"
                && store.setting("transformer-decoder-autoreg")? == "rnn",
            "the model is of a kind this program cannot read"
        );
        let number = |name: &str, most: usize| {
            let value = store
                .setting(name)?
                .parse::<usize>()
                .with_context(|| format!("{name} is not a number"))?;
            ensure!((1..=most).contains(&value), "{name} is out of range");
            Ok(value)
        };
        let width = number("dim-emb", WIDEST)?;
        let inner = number("transformer-dim-ffn", 4 * WIDEST)?;
        let heads = number("transformer-heads", 64)?;
        ensure!(
            width.is_multiple_of(heads) && width.is_multiple_of(2),
            "the heads do not fit the width"
        );
        let (source_name, target_name) = match shared {
            true => ("Wemb", "Wemb"),
            false => ("encoder_Wemb", "decoder_Wemb"),
        };
        let source = store.embedding(source_name, width)?;
        let target = store.embedding(target_name, width)?;
        let encoder = (1..=number("enc-depth", DEEPEST)?)
            .map(|layer| {
                let name = format!("encoder_l{layer}");
                Ok(EncoderLayer {
                    attention: Attention::read(&store, &format!("{name}_self"), width, heads)?,
                    feed: Feed::read(&store, &name, width, inner)?,
                })
            })
            .collect::<Result<_>>()?;
        let decoder = (1..=number("dec-depth", DEEPEST)?)
            .map(|layer| {
                let name = format!("decoder_l{layer}");
                Ok(DecoderLayer {
                    recurrent: Recurrent::read(&store, &name, width)?,
                    attention: Attention::read(&store, &format!("{name}_context"), width, heads)?,
                    feed: Feed::read(&store, &name, width, inner)?,
                })
            })
            .collect::<Result<_>>()?;
        let out_scale = store.output_scale(target_name)?;
        let out_bias = store.floats("decoder_ff_logit_out_b", target.words())?;
        Ok(Self {
            store,
            kernel: Kernel::best(),
            width,
            source,
            target,
            encoder,
            decoder,
            out_scale,
            out_bias,
        })
    }

    pub fn words(&self) -> (usize, usize) {
        (self.source.words(), self.target.words())
    }

    fn encode(&self, tokens: &[u32], cancelled: &AtomicBool) -> Option<Vec<f32>> {
        let mut values = vec![0.0; tokens.len() * self.width];
        for (at, (&token, row)) in tokens
            .iter()
            .zip(values.chunks_exact_mut(self.width))
            .enumerate()
        {
            self.source.write(&self.store, token, row);
            place(row, at);
        }
        for layer in &self.encoder {
            if cancelled.load(Ordering::Relaxed) {
                return None;
            }
            let memory = layer.attention.remember(&self.store, self.kernel, &values);
            layer
                .attention
                .apply(&self.store, self.kernel, &mut values, &memory);
            layer.feed.apply(&self.store, self.kernel, &mut values);
        }
        Some(values)
    }

    pub fn write(
        &self,
        tokens: &[u32],
        words: &[u32],
        most: usize,
        cancelled: &AtomicBool,
    ) -> Option<Vec<u32>> {
        let context = self.encode(tokens, cancelled)?;
        let memories = self
            .decoder
            .iter()
            .map(|layer| layer.attention.remember(&self.store, self.kernel, &context))
            .collect::<Vec<_>>();
        let mut states = vec![vec![0.0; self.width]; self.decoder.len()];
        let mut paths = vec![Path::default()];
        let mut done: Option<Path> = None;
        for at in 0..most {
            if cancelled.load(Ordering::Relaxed) {
                return None;
            }
            let mut values = vec![0.0; paths.len() * self.width];
            for (path, value) in paths.iter().zip(values.chunks_exact_mut(self.width)) {
                if let Some(&last) = path.written.last() {
                    self.target.write(&self.store, last, value);
                }
                place(value, at);
            }
            for ((layer, state), memory) in self.decoder.iter().zip(&mut states).zip(&memories) {
                layer
                    .recurrent
                    .apply(&self.store, self.kernel, state, &mut values);
                layer
                    .attention
                    .apply(&self.store, self.kernel, &mut values, memory);
                layer.feed.apply(&self.store, self.kernel, &mut values);
            }
            let scores = self.target.scores(
                &self.store,
                self.kernel,
                (&values, self.out_scale),
                words,
                &self.out_bias,
            );
            let mut next = Vec::with_capacity(PATHS * PATHS);
            for (from, scores) in scores.chunks_exact(words.len()).enumerate() {
                next.extend(
                    self.kernel
                        .likeliest(scores, PATHS)
                        .into_iter()
                        .map(|(word, chance)| (paths[from].score + chance, from, words[word])),
                );
            }
            next.sort_by(|a, b| b.0.total_cmp(&a.0));
            next.truncate(PATHS);
            let mut kept = Vec::with_capacity(PATHS);
            for (score, from, token) in next {
                let mut path = Path {
                    written: paths[from].written.clone(),
                    score,
                };
                if token == Vocabulary::END {
                    path.score /= (at + 1) as f32;
                    if done.as_ref().is_none_or(|done| path.score > done.score) {
                        done = Some(path);
                    }
                    continue;
                }
                path.written.push(token);
                kept.push((from, path));
            }
            let top = kept
                .first()
                .map_or(f32::NEG_INFINITY, |(_, path)| path.score);
            if done
                .as_ref()
                .is_some_and(|done| done.score >= top / (at + 2) as f32)
            {
                break;
            }
            if kept.is_empty() {
                break;
            }
            for state in &mut states {
                *state = kept
                    .iter()
                    .flat_map(|(from, _)| &state[from * self.width..(from + 1) * self.width])
                    .copied()
                    .collect();
            }
            paths = kept.into_iter().map(|(_, path)| path).collect();
        }
        done.map(|path| path.written)
    }
}

fn place(row: &mut [f32], at: usize) {
    let half = row.len() / 2;
    let step = 10_000_f32.ln() / (half as f32 - 1.0).max(1.0);
    let (sines, cosines) = row.split_at_mut(half);
    for (index, (sine, cosine)) in sines.iter_mut().zip(cosines).enumerate() {
        let angle = at as f32 * (index as f32 * -step).exp();
        *sine += angle.sin();
        *cosine += angle.cos();
    }
}
