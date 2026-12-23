use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use anyhow::{Context as _, Result};
use sound::effects::{Dose, Effect, EffectsWriter, SILENT, render_scratched, render_turned};

const RATE: u32 = 48_000;
const SECONDS: usize = 20;
const NOTES: [f64; 4] = [110., 146.83, 130.81, 98.];

type Scratch = fn(usize, &mut EffectsWriter);

fn main() -> Result<()> {
    let folder = folder()?;
    fs::create_dir_all(&folder)?;
    let music = music();
    let only = |effect: Effect| {
        let mut doses = SILENT;
        doses[effect as usize] = Dose::new(true, effect.usual_strength());
        doses
    };
    let usual = Effect::ALL.map(|effect| (effect.id(), only(effect), 0.));
    let every = SILENT.map(|_| Dose::new(true, 1.));
    let others = [
        ("dry", SILENT, 0.),
        ("knob_left", SILENT, -0.8),
        ("knob_right", SILENT, 0.8),
        ("all", every, 0.),
        ("all_and_knob", every, -0.3),
    ];
    for (name, doses, knob) in usual.into_iter().chain(others) {
        let mut samples = music.clone();
        let started = Instant::now();
        render_turned(&mut samples, RATE, 2, doses, knob);
        let spent = started.elapsed().as_secs_f64() * 1_000. / SECONDS as f64;
        let change = 10. * (power(&samples) / power(&music)).log10();
        println!("{name}: {spent:.3} ms for each second of sound, {change:+.1} dB");
        fs::write(folder.join(format!("{name}.wav")), wav(&samples))?;
    }
    let scratches: [(&str, Scratch); 4] = [
        ("deck_untouched", |_, _| {}),
        ("deck_held", |at, deck| grabbed(at, deck, |_| 0.)),
        ("deck_scratched", |at, deck| {
            grabbed(at, deck, |time| (time * 14.).sin() * 0.25 - 0.25)
        }),
        ("deck_wild", |at, deck| {
            grabbed(at, deck, |time| (time * 6.).sin() * 1.3 - 1.3)
        }),
    ];
    for (name, hand) in scratches {
        let mut samples = music.clone();
        let started = Instant::now();
        render_scratched(&mut samples, RATE, 2, hand);
        let spent = started.elapsed().as_secs_f64() * 1_000. / SECONDS as f64;
        println!("{name}: {spent:.3} ms for each second of sound");
        fs::write(folder.join(format!("{name}.wav")), wav(&samples))?;
    }
    println!("written to {}", folder.display());
    Ok(())
}

fn grabbed(at: usize, deck: &mut EffectsWriter, hand: impl Fn(f32) -> f32) {
    let second = RATE as usize;
    match at {
        _ if at == second => deck.grab_deck(),
        _ if at == second * 15 => deck.release_deck(),
        _ if at.is_multiple_of(second / 125) => {
            deck.move_deck(hand(at as f32 / RATE as f32 - 1.));
        }
        _ => {}
    }
}

fn folder() -> Result<PathBuf> {
    let program = std::env::current_exe()?;
    let examples = program.parent().context("the example has no folder")?;
    Ok(examples.join("rendered-effects"))
}

fn music() -> Vec<f32> {
    let mut seed = 1u32;
    (0..RATE as usize * SECONDS)
        .flat_map(|at| {
            let time = at as f64 / f64::from(RATE);
            let beat = (time * 2.).fract() / 2.;
            let note = NOTES[(time / 2.) as usize % NOTES.len()];
            let wave = |hz: f64| (std::f64::consts::TAU * hz * time).sin();
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let hiss = f64::from(seed >> 16) / 32_768. - 1.;
            let kick = (std::f64::consts::TAU * 55. * beat).sin() * (-beat * 12.).exp();
            let hat = hiss * (-((time * 4. + 0.5).fract() / 4.) * 60.).exp();
            let left = wave(note * 2.) + wave(note * 3.) * 0.5;
            let right = wave(note * 2.5) + wave(note * 4.) * 0.4;
            let fade = (SECONDS as f64 - 6. - time).clamp(0., 1.);
            [left, right].map(|side| (fade * (kick * 0.35 + hat * 0.08 + side * 0.09)) as f32)
        })
        .collect()
}

fn power(samples: &[f32]) -> f64 {
    samples
        .iter()
        .map(|sample| f64::from(*sample).powi(2))
        .sum()
}

fn wav(samples: &[f32]) -> Vec<u8> {
    let data = samples.len() as u32 * 4;
    let mut file = Vec::with_capacity(44 + data as usize);
    file.extend_from_slice(b"RIFF");
    file.extend_from_slice(&(36 + data).to_le_bytes());
    file.extend_from_slice(b"WAVEfmt ");
    file.extend_from_slice(&16u32.to_le_bytes());
    file.extend_from_slice(&3u16.to_le_bytes());
    file.extend_from_slice(&2u16.to_le_bytes());
    file.extend_from_slice(&RATE.to_le_bytes());
    file.extend_from_slice(&(RATE * 8).to_le_bytes());
    file.extend_from_slice(&8u16.to_le_bytes());
    file.extend_from_slice(&32u16.to_le_bytes());
    file.extend_from_slice(b"data");
    file.extend_from_slice(&data.to_le_bytes());
    for sample in samples {
        file.extend_from_slice(&sample.to_le_bytes());
    }
    file
}
