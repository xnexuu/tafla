use super::tape::Tape;
use crate::equalizer::MAX_CHANNELS;

const CROSSINGS: usize = 32;
const FINENESS: usize = 512;
const SHAPE: f64 = 9.6;

pub(super) struct Kernel {
    crossings: usize,
    table: Box<[f32]>,
}

impl Kernel {
    pub(super) fn new(scale: usize) -> Self {
        let crossings = (CROSSINGS / scale).max(CROSSINGS / 2);
        let table = (0..=crossings * FINENESS + 1)
            .map(|step| {
                let at = step as f64 / FINENESS as f64;
                let inside = 1. - (at / crossings as f64).powi(2);
                match step {
                    0 => 1.,
                    _ if inside <= 0. || step % FINENESS == 0 => 0.,
                    _ => {
                        let turn = std::f64::consts::PI * at;
                        (turn.sin() / turn * bessel(SHAPE * inside.sqrt()) / bessel(SHAPE)) as f32
                    }
                }
            })
            .collect();
        Self { crossings, table }
    }

    pub(super) fn reach(&self, pace: f64) -> i64 {
        (self.crossings as f64 * pace.max(1.)).ceil() as i64 + 1
    }

    pub(super) fn read(&self, tape: &Tape, place: f64, pace: f64) -> [f32; MAX_CHANNELS] {
        let mut heard = [0f32; MAX_CHANNELS];
        let width = tape.width();
        let whole = place.floor();
        if pace <= 1. && place == whole {
            for (channel, heard) in heard[..width].iter_mut().enumerate() {
                *heard = tape.get(whole as i64, channel);
            }
            return heard;
        }
        let narrow = 1. / pace.max(1.);
        let reach = self.reach(pace);
        let first = whole as i64 - reach + 1;
        let frames = 2 * reach as usize;
        let step = narrow * FINENESS as f64;
        let level = narrow as f32;
        let mut offset = (first as f64 - place) * step;
        let mut take = |frame: &[f32]| {
            let at = offset.abs();
            offset += step;
            let index = at as usize;
            let Some(&[near, far]) = self.table.get(index..index + 2) else {
                return;
            };
            let weight = (near + (far - near) * (at - index as f64) as f32) * level;
            for (heard, sample) in heard.iter_mut().zip(frame) {
                *heard += sample * weight;
            }
        };
        match tape.span(first, frames) {
            Some(span) => span.chunks_exact(width).for_each(take),
            None => {
                let mut frame = [0f32; MAX_CHANNELS];
                for at in first..first + frames as i64 {
                    for (channel, sample) in frame[..width].iter_mut().enumerate() {
                        *sample = tape.get(at, channel);
                    }
                    take(&frame[..width]);
                }
            }
        }
        heard
    }
}

fn bessel(x: f64) -> f64 {
    let quarter = x * x / 4.;
    let mut term = 1.;
    let mut sum = 1.;
    for step in 1..60 {
        term *= quarter / f64::from(step * step);
        sum += term;
    }
    sum
}
