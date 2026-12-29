use std::f64::consts::TAU;
use std::num::NonZero;

use rodio::buffer::SamplesBuffer;

use super::*;
use crate::audio::{Chain, Meter, PublishedFormat, Volume};
use crate::equalizer::{Edit, Equalizer, EqualizerWriter, Preamp, Preset, Tone};
use crate::spectrum::{Analyzer, Spectrum};

const FRAMES: usize = RATE as usize;

struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        f64::from(self.0) / f64::from(u32::MAX) * 2. - 1.
    }
}

#[derive(Clone, Copy, Default)]
struct Pink([f64; 3]);

impl Pink {
    fn next(&mut self, noise: &mut Noise) -> f64 {
        let white = noise.next();
        self.0[0] = 0.997_65 * self.0[0] + white * 0.099_046;
        self.0[1] = 0.963 * self.0[1] + white * 0.296_516_4;
        self.0[2] = 0.57 * self.0[2] + white * 1.052_691_3;
        self.0.iter().sum::<f64>() + white * 0.184_8
    }
}

#[derive(Clone, Copy, Default)]
struct Pole(f64);

impl Pole {
    fn low(&mut self, x: f64, hz: f64) -> f64 {
        self.0 += (x - self.0) * (1. - (-TAU * hz / f64::from(RATE)).exp());
        self.0
    }

    fn high(&mut self, x: f64, hz: f64) -> f64 {
        x - self.low(x, hz)
    }
}

fn peaked(mut samples: Vec<f32>, peak: f32) -> Vec<f32> {
    let highest = highest(&samples);
    samples
        .iter_mut()
        .for_each(|sample| *sample *= peak / highest);
    samples
}

fn highest(samples: &[f32]) -> f32 {
    samples
        .iter()
        .fold(0., |most, sample| most.max(sample.abs()))
}

fn decibels(level: f32) -> f64 {
    20. * f64::from(level).log10()
}

fn pink(seconds: usize) -> Vec<f32> {
    let mut noise = Noise(7);
    let mut sides = [Pink::default(); 2];
    let samples = (0..seconds * FRAMES)
        .flat_map(|_| {
            let [left, right] = &mut sides;
            [left.next(&mut noise) as f32, right.next(&mut noise) as f32]
        })
        .collect();
    peaked(samples, 0.97)
}

fn saw(hz: f64, time: f64) -> f64 {
    (hz * time).fract() * 2. - 1.
}

fn mix(seconds: usize, drive: f64) -> Vec<f32> {
    const ROOTS: [f64; 4] = [55., 43.65, 65.41, 49.];
    let mut noise = Noise(11);
    let mut poles = [[Pole::default(); 8]; 2];
    let mut bass = [Pole::default(); 2];
    let mut voice = [Pink::default(); 2];
    let samples: Vec<f32> = (0..seconds * FRAMES)
        .flat_map(|at| {
            let time = at as f64 / f64::from(RATE);
            let beat = (time * 2.).fract() / 2.;
            let root = ROOTS[(time / 2.) as usize % ROOTS.len()];
            let sweep = 50. * beat + 6. * (1. - (-beat * 30.).exp());
            let kick = (TAU * sweep).sin() * (-beat * 9.).exp();
            let click = noise.next() * (-beat * 300.).exp();
            let pluck = (time * 4.).fract() / 4.;
            let low = bass[0].low(saw(root, time), 220.);
            let low = bass[1].low(low, 400.) * (0.6 + 0.4 * (-pluck * 6.).exp());
            let sung = ((time * 1.7).fract() * TAU / 2.).sin().max(0.)
                * f64::from((time * 0.4).fract() < 0.8);
            let snare = noise.next() * (-(time + 0.5).fract() * 18.).exp();
            let hat = noise.next() * (-((time * 4. + 0.5).fract() / 4.) * 45.).exp();
            let mut frame = [0f32; 2];
            for (side, out) in frame.iter_mut().enumerate() {
                let wide = 1. + side as f64 * 0.004;
                let pole = &mut poles[side];
                let chord: f64 = [4., 5., 6., 8.]
                    .map(|part| saw(root * part * wide, time))
                    .iter()
                    .sum();
                let chord = pole[0].low(chord, 3_500.);
                let words = voice[side].next(&mut noise);
                let words = pole[1].high(words, 350.);
                let words = pole[2].low(words, 5_000.);
                let snare = pole[3].high(snare, 180.);
                let snare = pole[4].low(snare, 9_000.);
                let hat = pole[5].high(hat, 6_000.);
                let mixed = kick * 0.8
                    + click * 0.2
                    + low * 0.45
                    + chord * 0.11
                    + words * sung * 0.24
                    + snare * 0.5
                    + hat * 0.3;
                *out = (mixed * drive).tanh() as f32;
            }
            frame
        })
        .collect();
    peaked(samples, 0.985)
}

fn old(seconds: usize) -> Vec<f32> {
    const NOTES: [f64; 4] = [261.6, 329.6, 392., 293.7];
    let mut noise = Noise(23);
    let mut hiss = Pink::default();
    let mut poles = [Pole::default(); 4];
    let samples: Vec<f32> = (0..seconds * FRAMES)
        .flat_map(|at| {
            let time = at as f64 / f64::from(RATE);
            let note = NOTES[(time * 2.) as usize % NOTES.len()];
            let struck = (-(time * 2.).fract() * 2.).exp();
            let band = saw(note, time) * struck
                + saw(note * 0.5, time) * 0.7
                + saw(note * 1.5, time) * 0.4;
            let band = poles[0].high(band, 150.);
            let band = poles[1].low(band, 3_500.);
            let band = poles[2].low(band, 4_500.);
            let both = band + hiss.next(&mut noise) * 0.02;
            let both = poles[3].high(both, 90.) as f32;
            [both, both]
        })
        .collect();
    peaked(samples, 0.25)
}

fn loudness(samples: &[f32]) -> f64 {
    let mut ears = [Ear::at(f64::from(RATE)); 2];
    let mut steps = vec![0f64; samples.len() / 2 / (FRAMES / 10)];
    for (at, frame) in samples.as_chunks::<2>().0.iter().enumerate() {
        let power: f64 = ears
            .iter_mut()
            .zip(frame)
            .map(|(ear, sample)| ear.hear(f64::from(*sample)).powi(2))
            .sum();
        if let Some(step) = steps.get_mut(at / (FRAMES / 10)) {
            *step += power / (FRAMES / 10) as f64;
        }
    }
    let blocks: Vec<f64> = steps
        .windows(4)
        .map(|four| four.iter().sum::<f64>() / 4.)
        .collect();
    let over = |floor: f64| {
        let kept: Vec<f64> = blocks
            .iter()
            .copied()
            .filter(|power| *power > floor)
            .collect();
        kept.iter().sum::<f64>() / kept.len().max(1) as f64
    };
    let level = |power: f64| 10. * power.log10() - 0.691;
    level(over(over(10f64.powf(-6.930_9)) / 10.))
}

struct Heard {
    samples: Vec<f32>,
    reduction: Vec<f64>,
}

impl Heard {
    fn steady(&self) -> &[f32] {
        &self.samples[FRAMES * 2..]
    }

    fn work(&self) -> &[f64] {
        &self.reduction[FRAMES..]
    }

    fn deepest(&self) -> f64 {
        self.work().iter().copied().fold(0., f64::max)
    }

    fn average(&self) -> f64 {
        self.work().iter().sum::<f64>() / self.work().len() as f64
    }

    fn lingering(&self) -> f64 {
        let mut swings: Vec<f64> = self
            .work()
            .as_chunks::<{ FRAMES / 2 }>()
            .0
            .iter()
            .map(|beat| {
                let rest = &beat[FRAMES / 10..];
                rest.iter().copied().fold(0., f64::max)
                    - rest.iter().copied().fold(f64::MAX, f64::min)
            })
            .collect();
        swings.sort_by(f64::total_cmp);
        swings[swings.len() / 2]
    }

    fn fastest(&self) -> f64 {
        self.work()
            .windows(49)
            .map(|span| (span[48] - span[0]).abs())
            .fold(0., f64::max)
    }
}

fn play(writer: &EqualizerWriter, volume: f32, music: &[f32]) -> Heard {
    play_changing(writer.reader(), volume, music, |_| {})
}

fn play_changing(
    equalizer: Equalizer,
    volume: f32,
    music: &[f32],
    mut change: impl FnMut(usize),
) -> Heard {
    let chain = Chain {
        volume: Volume::new(volume),
        analyzer: Analyzer::default(),
        speed: Default::default(),
        equalizer,
        effects: Default::default(),
        audition: Default::default(),
        spectrum: Spectrum::new(),
        meter: Meter::default(),
    };
    let (rate, channels) = (NonZero::new(RATE).unwrap(), NonZero::new(2).unwrap());
    let format = PublishedFormat::default();
    format.publish(rate, channels, false, 1);
    let source = SamplesBuffer::new(channels, rate, music);
    let mut chain = chain.apply(source, format, RATE, false);
    let mut heard = Heard {
        samples: Vec::with_capacity(music.len()),
        reduction: Vec::new(),
    };
    for at in 0..music.len() {
        if at % 2 == 0 {
            change(at / 2);
        }
        heard.samples.push(chain.next().unwrap());
        if at % 2 == 1 {
            heard
                .reduction
                .push(-20. * f64::from(chain.reduction()).log10());
        }
    }
    heard
}

fn signals() -> [(&'static str, Vec<f32>); 4] {
    [
        ("pink", pink(12)),
        ("modern", mix(16, 0.8)),
        ("crushed", mix(16, 1.5)),
        ("old", old(12)),
    ]
}

fn held(curve: &Curve, preamp: f64, limiter: bool) -> EqualizerWriter {
    let curve = Curve::new(Preamp::Manual(preamp), curve.filters().to_vec()).unwrap();
    EqualizerWriter::new(true, limiter, curve)
}

#[test]
fn a_ready_sound_is_as_loud_as_the_music_without_it() {
    for (name, music) in signals() {
        let (nearly, volumes) = match name {
            "modern" => (1., vec![1., 0.3]),
            "old" => (2.2, vec![1.]),
            _ => (1.7, vec![1.]),
        };
        for (volume, limiter) in volumes
            .iter()
            .flat_map(|volume| [true, false].map(|limiter| (*volume, limiter)))
        {
            let plain = loudness(&music[FRAMES * 2..]) + decibels(volume);
            for preset in Preset::ALL {
                let writer = EqualizerWriter::new(true, limiter, preset.curve());
                let change = loudness(play(&writer, volume, &music).steady()) - plain;
                assert!(
                    change.abs() < nearly,
                    "{name} at {volume}, limiter {limiter}, {preset:?}: {change:+.2} dB"
                );
            }
        }
    }
}

#[test]
fn without_the_limiter_only_what_is_over_full_scale_is_cut() {
    let music = mix(4, 1.5);
    let loud = held(&Preset::BassBoost.curve(), 6., false);
    let quiet = play(&loud, 0.1, &music).samples;
    let out = play(&loud, 1., &music);
    assert!(out.reduction.iter().all(|reduction| *reduction == 0.));
    let mut cut = 0;
    for (sample, quiet) in out.samples.iter().zip(quiet) {
        let whole = quiet * 10.;
        assert!(
            (sample - whole.clamp(-1., 1.)).abs() < 1e-5,
            "{sample} {whole}"
        );
        cut += usize::from(whole.abs() > 1.);
    }
    assert!(cut > 1_000);
}

#[test]
fn a_flat_sound_leaves_music_untouched_without_the_limiter() {
    for (name, music) in signals() {
        let writer = EqualizerWriter::new(true, false, Preset::Flat.curve());
        assert!(play(&writer, 1., &music).samples == music, "{name}");
    }
}

#[test]
fn the_limiter_catches_peaks_without_pumping() {
    let ready = Preset::ALL.map(|preset| (preset.curve(), Tone::default()));
    let heavy = [
        (Curve::bands(&[12.; 3]), Tone::default()),
        (Curve::bands(&[0., 0., 0., 12., 12.]), Tone::default()),
        (Preset::BassBoost.curve(), Tone::new(12., 12.)),
    ];
    for (name, music) in signals() {
        let (deepest, lingering) = match name {
            "crushed" => (3.5, 2.1),
            _ => (1.5, 1.),
        };
        for (curve, tone) in ready.iter().chain(&heavy) {
            let mut writer = EqualizerWriter::new(true, true, curve.clone());
            writer.set_tone(*tone, Edit::Replace);
            let out = play(&writer, 1., &music);
            assert!(
                highest(&out.samples) <= 1.,
                "{name}: {}",
                highest(&out.samples)
            );
            assert!(
                out.deepest() < deepest,
                "{name}, {curve:?}: {:.2}",
                out.deepest()
            );
            assert!(
                out.lingering() < lingering,
                "{name}, {curve:?}: {:.2}",
                out.lingering()
            );
        }
    }
}

#[test]
fn changing_the_sound_while_music_plays_makes_no_jump() {
    let music = pink(Preset::ALL.len() + 1);
    let mut writer = EqualizerWriter::new(true, true, Preset::Loudness.curve());
    let equalizer = writer.reader();
    let out = play_changing(equalizer, 1., &music, |frame| {
        if frame % FRAMES == 0 && frame > 0 {
            writer.set_curve(Preset::ALL[frame / FRAMES - 1].curve(), Edit::Replace);
        }
    });
    let span = FRAMES / 10 * 2;
    let change = |at: usize| {
        let power = |samples: &[f32]| -> f64 {
            let mut ear = Ear::at(f64::from(RATE));
            let heard = samples[at - span..at + span * 2].iter().step_by(2);
            let heard: Vec<f64> = heard.map(|sample| ear.hear(f64::from(*sample))).collect();
            heard[span / 2..span]
                .iter()
                .map(|sample| sample * sample)
                .sum()
        };
        10. * (power(&out.samples) / power(&music)).log10()
    };
    for second in 1..=Preset::ALL.len() {
        let turn = second * FRAMES * 2;
        let (before, after) = (change(turn - span * 2), change(turn + span * 4));
        let (low, high) = (before.min(after), before.max(after));
        for at in [turn, turn + span, turn + span * 2] {
            let during = change(at);
            assert!(
                during > low - 2.5 && during < high + 0.5,
                "{second}: {during:+.2} dB"
            );
        }
    }
    assert!(highest(&out.samples) <= 1.);
}

#[test]
fn only_so_much_is_made_up_for_a_sound_that_only_cuts() {
    for limiter in [true, false] {
        assert_eq!(Preset::Flat.curve().level_db(limiter), 0.);
        let reduced = Preset::BassReducer.curve().level_db(limiter);
        assert!(reduced > 0. && reduced < MOST_RAISED, "{reduced}");
        assert_eq!(Curve::bands(&[-12.; 10]).level_db(limiter), MOST_RAISED);
    }
}

#[test]
#[ignore]
fn table() {
    for (name, music) in signals() {
        let plain = loudness(&music[FRAMES * 2..]);
        println!(
            "\n{name}: {plain:.1} LUFS, {:.1} dBFS",
            decibels(highest(&music))
        );
        for preset in Preset::ALL {
            let curve = preset.curve();
            print!("| {} ", preset.id());
            let kinds = [
                (-curve.boost(), held(&curve, -curve.boost(), false)),
                (0., held(&curve, 0., true)),
                (
                    curve.level_db(true),
                    EqualizerWriter::new(true, true, curve.clone()),
                ),
            ];
            for (level, writer) in kinds {
                let out = play(&writer, 1., &music);
                print!(
                    "| {level:+.1} | {:+.1} | {:.1} | {:.1} / {:.2} | {:.1} | {:.1} ",
                    loudness(out.steady()) - plain,
                    decibels(highest(out.steady())),
                    out.deepest(),
                    out.average(),
                    out.lingering(),
                    out.fastest(),
                );
            }
            println!("|");
        }
    }
}

#[test]
#[ignore]
fn table_without_the_limiter() {
    for (name, music) in signals() {
        let plain = loudness(&music[FRAMES * 2..]);
        println!(
            "\n{name}: {plain:.1} LUFS, {:.1} dBFS",
            decibels(highest(&music))
        );
        for preset in Preset::ALL {
            let writer = EqualizerWriter::new(true, false, preset.curve());
            let out = play(&writer, 1., &music);
            let whole: Vec<f32> = play(&writer, 0.1, &music)
                .steady()
                .iter()
                .map(|sample| sample * 10.)
                .collect();
            let cut = whole.iter().filter(|sample| sample.abs() > 1.).count();
            println!(
                "| {} | {:+.1} | {:+.1} | {:.1} | {:.3} |",
                preset.id(),
                writer.preamp_db(),
                loudness(out.steady()) - plain,
                decibels(highest(&whole)).max(0.),
                cut as f64 / whole.len() as f64 * 100.,
            );
        }
    }
}
