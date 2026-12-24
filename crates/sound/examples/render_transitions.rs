use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result, anyhow};
use sound::blend::band::{Ending, Song};
use sound::blend::{self, Clip};

const WINDOW: f64 = 45.;
const AROUND: f64 = 16.;

fn main() -> Result<()> {
    let folder: PathBuf = std::env::args_os()
        .nth(1)
        .context("name the folder to write to")?
        .into();
    fs::create_dir_all(&folder)?;

    let slow = Song {
        bpm: 96.,
        seconds: 75.,
        root: 196.,
        ending: Ending::FadeOut(7.),
        ..Song::default()
    };
    let quick = Song {
        bpm: 134.,
        root: 246.9,
        chords: [0, 5, 7, 3],
        swing: 0.06,
        seed: 21,
        ..Song::default()
    };
    let steady = Song {
        bpm: 122.,
        seconds: 90.,
        ..Song::default()
    };
    let related = Song {
        bpm: 126.,
        pickup: 0.4,
        chords: [0, 3, -4, -2],
        seed: 33,
        ..Song::default()
    };
    let distant = Song {
        bpm: 90.,
        root: 185.,
        chords: [0, 0, 5, 5],
        swing: 0.1,
        rate: 48_000,
        seed: 41,
        ..Song::default()
    };
    let relaxed = Song {
        bpm: 92.,
        seconds: 90.,
        root: 174.6,
        chords: [0, 0, 5, 0],
        ..Song::default()
    };

    faded(&folder, "1. Przenikanie 8 sekund", &slow, &quick, 8)?;
    mixed(
        &folder,
        "2. Miks DJ-a, ze 122 na 126 BPM",
        &steady,
        &related,
    )?;
    mixed(
        &folder,
        "3. Krótszy miks w obcych tonacjach, z 92 na 90 BPM",
        &relaxed,
        &distant,
    )?;
    Ok(())
}

fn faded(folder: &std::path::Path, name: &str, one: &Song, two: &Song, seconds: u64) -> Result<()> {
    let (tail, head) = (ending(one), opening(two));
    let length = tail.frames();
    let frames = blend::fit(Duration::from_secs(seconds), Duration::from_secs(60), None)
        .context("no room for a fade")?
        .as_secs() as usize
        * tail.rate as usize;
    let end = blend::audible_frames(&tail.samples, 2);
    let from = end - frames;
    let body = blend::crossfade(
        &tail.samples[from * 2..end * 2],
        &head.samples[..frames * 2],
        2,
        head.rate,
    );
    println!(
        "{name}: {} s before the end",
        (length - from) / tail.rate as usize
    );
    save(folder, name, &tail, from, &[], &body, &head, frames)
}

fn mixed(folder: &std::path::Path, name: &str, one: &Song, two: &Song) -> Result<()> {
    let (tail, head) = (ending(one), opening(two));
    let started = Instant::now();
    let blended = blend::mix(&tail, &head).map_err(|unfit| anyhow!("{name}: {unfit:?}"))?;
    println!(
        "{name}: {} beats at {:.2} bpm, the first song at {:.2}% speed, planned in {:.0} ms",
        blended.beats,
        blended.tempo,
        blended.speed * 100.,
        started.elapsed().as_secs_f64() * 1_000.
    );
    let from = tail.frames() - blended.leave;
    save(
        folder,
        name,
        &tail,
        from,
        &blended.lead,
        &blended.body,
        &head,
        blended.used,
    )
}

#[allow(clippy::too_many_arguments)]
fn save(
    folder: &std::path::Path,
    name: &str,
    tail: &Clip,
    from: usize,
    lead: &[f32],
    body: &[f32],
    head: &Clip,
    used: usize,
) -> Result<()> {
    let around = |rate: u32| (AROUND * f64::from(rate)) as usize;
    let before = Clip {
        samples: [
            &tail.samples[from.saturating_sub(around(tail.rate)) * 2..from * 2],
            lead,
        ]
        .concat(),
        channels: 2,
        rate: tail.rate,
    };
    let mut samples = before
        .convert(2, head.rate)
        .context("cannot convert the first song")?
        .into_owned();
    samples.extend_from_slice(body);
    let to = (used + around(head.rate)).min(head.frames());
    samples.extend_from_slice(&head.samples[used * 2..to * 2]);
    let ease = head.rate as usize;
    let frames = samples.len() / 2;
    for (frame, pair) in samples.chunks_mut(2).enumerate() {
        let level = (frame.min(frames - 1 - frame) as f32 / ease as f32).min(1.);
        pair.iter_mut().for_each(|sample| *sample *= level);
    }
    let path = folder.join(format!("{name}.wav"));
    fs::write(&path, wav(&samples, head.rate))
        .with_context(|| format!("cannot write {}", path.display()))
}

fn ending(song: &Song) -> Clip {
    let samples = song.play();
    let kept = (WINDOW * f64::from(song.rate)) as usize * 2;
    Clip {
        samples: samples[samples.len().saturating_sub(kept)..].to_vec(),
        channels: 2,
        rate: song.rate,
    }
}

fn opening(song: &Song) -> Clip {
    let mut samples = song.play();
    samples.truncate((WINDOW * f64::from(song.rate)) as usize * 2);
    Clip {
        samples,
        channels: 2,
        rate: song.rate,
    }
}

fn wav(samples: &[f32], rate: u32) -> Vec<u8> {
    let size = samples.len() as u32 * 2;
    let mut wav = Vec::with_capacity(44 + size as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + size).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&rate.to_le_bytes());
    wav.extend_from_slice(&(rate * 4).to_le_bytes());
    wav.extend_from_slice(&4u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&size.to_le_bytes());
    for sample in samples {
        wav.extend_from_slice(&((sample.clamp(-1., 1.) * 32_767.) as i16).to_le_bytes());
    }
    wav
}
