use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{Context as _, Result};
use sound::blend::band::Song;
use sound::effects::{self, Dose, Effect, SILENT};
use sound::speed::{self, FASTER, SLOWER, Tempo};

const RATE: u32 = 44_100;
const LEVEL: f32 = 0.45;
const LENGTH: f64 = 13.;
const REVERB: f32 = 0.45;
const FADE: f64 = 0.4;

fn main() -> Result<()> {
    let folder: PathBuf = std::env::args_os()
        .nth(1)
        .context("name the folder to write to")?
        .into();
    fs::create_dir_all(&folder)?;
    let song = Song {
        bpm: 108.,
        seconds: 24.,
        rate: RATE,
        root: 207.65,
        chords: [0, -4, 3, -2],
        swing: 0.05,
        seed: 12,
        ..Song::default()
    };
    let song: Vec<f32> = song.play().iter().map(|sample| sample * LEVEL).collect();

    save(&folder, "1. Bez zmian", song.clone())?;
    let fast = Tempo::tied(FASTER);
    save(&folder, "2. Przyspieszone", timed(&song, fast))?;
    let mut slowed = timed(&song, Tempo::tied(SLOWER));
    let mut doses = SILENT;
    doses[Effect::Reverb as usize] = Dose::new(true, REVERB);
    effects::render(&mut slowed, RATE, 2, doses);
    save(&folder, "3. Zwolnione z pogłosem", slowed)?;
    let kept = Tempo::apart(FASTER, 0.);
    save(&folder, "4. Szybciej, ta sama wysokość", timed(&song, kept))?;

    for rate in [48_000, 192_000] {
        let song = Song {
            seconds: 30.,
            rate,
            ..Song::default()
        }
        .play();
        for (name, tempo) in [
            ("faster like a record", Tempo::tied(1.5)),
            ("slower like a record", Tempo::tied(0.8)),
            ("faster at the same pitch", Tempo::apart(1.5, 0.)),
            ("slower at the same pitch", Tempo::apart(0.8, 0.)),
            ("faster and lower", Tempo::apart(1.5, -6.)),
        ] {
            let began = Instant::now();
            let heard = speed::render(&song, rate, 2, tempo);
            let share = began.elapsed().as_secs_f64() * f64::from(rate * 2) / heard.len() as f64;
            println!("{rate} Hz, {name}: {:.2}% of a core", share * 100.);
        }
    }
    Ok(())
}

fn timed(song: &[f32], tempo: Tempo) -> Vec<f32> {
    speed::render(song, RATE, 2, tempo)
}

fn save(folder: &Path, name: &str, mut samples: Vec<f32>) -> Result<()> {
    let rate = f64::from(RATE);
    samples.truncate((LENGTH * rate) as usize * 2);
    let fade = (FADE * rate) as usize;
    let frames = samples.len() / 2;
    for (frame, pair) in samples.chunks_mut(2).enumerate() {
        let level = ((frames - frame) as f32 / fade as f32).min(1.);
        pair.iter_mut().for_each(|sample| *sample *= level);
    }
    let peak = samples
        .iter()
        .fold(0f32, |most, sample| most.max(sample.abs()));
    println!("{name}: {:.1} s, peak {peak:.2}", frames as f64 / rate);
    let data = samples.len() as u32 * 2;
    let mut wav = Vec::with_capacity(44 + data as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    for half in [1u16, 2] {
        wav.extend_from_slice(&half.to_le_bytes());
    }
    wav.extend_from_slice(&RATE.to_le_bytes());
    wav.extend_from_slice(&(RATE * 4).to_le_bytes());
    for half in [4u16, 16] {
        wav.extend_from_slice(&half.to_le_bytes());
    }
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data.to_le_bytes());
    for sample in samples {
        let sample = (sample.clamp(-1., 1.) * 32_767.).round() as i16;
        wav.extend_from_slice(&sample.to_le_bytes());
    }
    fs::write(folder.join(format!("{name}.wav")), wav).context("cannot write a sample")
}
