use std::f64::consts::TAU;

use tokio::sync::mpsc::UnboundedReceiver;

use super::*;
use crate::audio::{Chain, Meter, Volume};
use crate::blend::band::{Noise, Song};
use crate::effects::{Dose, Effect, EffectsWriter, SILENT};
use crate::equalizer::{Curve, EqualizerWriter};
use crate::sink::{Bench, Cue, Paced, packet};
use crate::spectrum::{Analyzer, Spectrum};

const RATE: u32 = 48_000;
const PACKET: usize = 4_096;

fn tones(seconds: f64, rate: u32, pitches: &[f64]) -> Vec<f32> {
    let level = 0.5 / pitches.len() as f64;
    (0..(seconds * f64::from(rate)) as usize)
        .flat_map(|at| {
            let time = at as f64 / f64::from(rate);
            let sample: f64 = pitches.iter().map(|hz| (TAU * hz * time).sin()).sum();
            [(sample * level) as f32, (sample * level * 0.6) as f32]
        })
        .collect()
}

fn noise(seconds: f64, level: f64) -> Vec<f32> {
    let mut noise = Noise::new(5);
    (0..(seconds * f64::from(RATE)) as usize * 2)
        .map(|_| (noise.sample() * level) as f32)
        .collect()
}

fn left(samples: &[f32]) -> Vec<f64> {
    samples.iter().step_by(2).map(|s| f64::from(*s)).collect()
}

fn rest(samples: &[f64], rate: u32, pitches: &[f64]) -> f64 {
    let middle = &samples[samples.len() / 4..samples.len() * 3 / 4];
    let mut left = middle.to_vec();
    for hz in pitches {
        let turn = |at: usize| (TAU * hz * at as f64 / f64::from(rate)).sin_cos();
        let (mut a, mut b, mut whole) = (0., 0., 0.);
        for (at, sample) in middle.iter().enumerate() {
            let shape = 0.5 - 0.5 * (TAU * at as f64 / middle.len() as f64).cos();
            let (sin, cos) = turn(at);
            a += sample * sin * shape;
            b += sample * cos * shape;
            whole += shape;
        }
        for (at, sample) in left.iter_mut().enumerate() {
            let (sin, cos) = turn(at);
            *sample -= 2. / whole * (a * sin + b * cos);
        }
    }
    let power = |samples: &[f64]| samples.iter().map(|sample| sample * sample).sum::<f64>();
    10. * (power(&left) / power(middle)).log10()
}

fn steepest(samples: &[f32]) -> f32 {
    samples
        .windows(3)
        .fold(0., |most, near| most.max((near[2] - near[0]).abs()))
}

fn peak(samples: &[f32]) -> f32 {
    samples
        .iter()
        .fold(0., |most, sample| most.max(sample.abs()))
}

struct Rig {
    writer: SpeedWriter,
    effects: EffectsWriter,
    cue: Cue,
    paced: Paced,
    bench: Bench,
    waiting: Vec<f32>,
    channels: u16,
    at: usize,
    written: usize,
    live: bool,
    rate: u32,
    _heard: UnboundedReceiver<()>,
}

impl Rig {
    fn new(tempo: Tempo, samples: Vec<f32>) -> Self {
        Self::at(RATE, tempo, samples)
    }

    fn at(rate: u32, tempo: Tempo, samples: Vec<f32>) -> Self {
        let writer = SpeedWriter::new(tempo);
        let effects = EffectsWriter::new(SILENT);
        let equalizer = EqualizerWriter::new(false, false, Curve::bands(&[]));
        let chain = Chain {
            volume: Volume::new(1.),
            analyzer: Analyzer::default(),
            speed: writer.reader(),
            equalizer: equalizer.reader(),
            effects: effects.reader(),
            audition: Default::default(),
            spectrum: Spectrum::new(),
            meter: Meter::default(),
        };
        let (cue, heard) = Cue::new();
        let (mut paced, bench) = Paced::bench_through(cue.clone(), rate, &chain);
        paced.play().unwrap();
        Self {
            writer,
            effects,
            cue,
            paced,
            bench,
            waiting: samples,
            channels: 2,
            at: 0,
            written: 0,
            live: false,
            rate,
            _heard: heard,
        }
    }

    fn supply(&mut self) {
        while !self.paced.full() && self.at < self.waiting.len() {
            let end = (self.at + PACKET * usize::from(self.channels)).min(self.waiting.len());
            let samples = self.waiting[self.at..end].to_vec();
            self.at = end;
            let packet = packet(samples, self.channels, self.rate)
                .unwrap()
                .live(self.live);
            self.written += self.paced.write(packet).unwrap();
        }
    }

    fn follow(&mut self, samples: Vec<f32>, channels: u16) {
        while self.at < self.waiting.len() {
            let end = (self.at + PACKET * usize::from(self.channels)).min(self.waiting.len());
            let samples = self.waiting[self.at..end].to_vec();
            self.at = end;
            self.written += self
                .paced
                .write(packet(samples, self.channels, self.rate).unwrap())
                .unwrap();
        }
        self.waiting = samples;
        self.channels = channels;
        self.at = 0;
    }

    fn hear(&mut self, frames: usize) -> Vec<f32> {
        let mut heard = Vec::with_capacity(frames * 2);
        while heard.len() < frames * 2 {
            self.supply();
            let count = (frames * 2 - heard.len()).min(960);
            heard.extend(self.bench.pull(count));
        }
        heard
    }

    fn position(&self) -> f64 {
        self.cue.played() as f64 / f64::from(self.rate * 2)
    }
}

fn sped(speed: f32) -> Tempo {
    Tempo::tied(speed)
}

fn apart(speed: f32, pitch: f32) -> Tempo {
    Tempo::apart(speed, pitch)
}

#[test]
fn off_passes_every_bit_and_reports_every_sample() {
    let mut samples = noise(3., 0.9);
    samples.extend([0., -0., f32::MIN_POSITIVE / 2., 1., -1., 3.]);
    for tempo in [Tempo::USUAL, Tempo::apart(1., 0.)] {
        let mut rig = Rig::new(tempo, samples.clone());
        let heard = rig.hear(samples.len() / 2);
        let same = heard.iter().zip(&samples);
        assert!(same.clone().all(|(a, b)| a.to_bits() == b.to_bits()));
        rig.hear(10);
        assert_eq!(rig.cue.played(), samples.len() as u64);
    }
}

#[test]
fn a_record_turned_faster_or_slower_moves_every_pitch_alike_and_cleanly() {
    for rate in [44_100, 48_000, 96_000, 192_000] {
        for speed in [0.5f32, 0.8, 1.25, 1.5] {
            let out = render(&tones(4., rate, &[440., 5_000.]), rate, 2, sped(speed));
            let length = out.len() as f64 / f64::from(rate * 2);
            assert!((length * f64::from(speed) - 4.).abs() < 0.01, "{length}");
            let speed = f64::from(speed);
            let off = rest(&left(&out), rate, &[440. * speed, 5_000. * speed]);
            assert!(off < -95., "{rate} at {speed}: {off} dB");
        }
    }
}

#[test]
fn speeding_up_leaves_no_mirrored_treble() {
    let out = render(&tones(4., RATE, &[20_500.]), RATE, 2, sped(1.5));
    let level = peak(&out[out.len() / 4..out.len() * 3 / 4]);
    assert!(level < 0.5e-4, "{level}");
}

#[test]
fn an_untied_speed_keeps_the_pitch_and_an_untied_pitch_the_speed() {
    let music = tones(6., RATE, &[220., 554.4, 1_318.5]);
    for (speed, pitch) in [
        (0.5, 0.),
        (0.8, 0.),
        (1.25, 0.),
        (1.5, 0.),
        (1., 6.),
        (1., -6.),
        (0.9, 2.),
    ] {
        let out = render(&music, RATE, 2, apart(speed, pitch));
        let length = out.len() as f32 / (RATE * 2) as f32;
        assert!((length * speed - 6.).abs() < 0.05, "{speed}: {length}");
        let shift = f64::from((pitch / 12.).exp2());
        let pitches = [220., 554.4, 1_318.5].map(|hz| hz * shift);
        let off = rest(&left(&out), RATE, &pitches);
        assert!(off < -55., "{speed} and {pitch}: {off} dB");
        let (dry, wet) = (peak(&music), peak(&out));
        assert!((wet / dry - 1.).abs() < 0.12, "{speed} and {pitch}: {wet}");
    }
}

#[test]
fn drums_stay_sharp_and_in_time_when_the_pitch_is_kept() {
    let song = Song {
        seconds: 12.,
        rate: RATE,
        tune: 0.,
        ..Song::default()
    };
    let dry = song.play();
    for speed in [0.75f32, 1.25] {
        let out = render(&dry, RATE, 2, apart(speed, 0.));
        let level = |from: f64, to: f64| {
            let place = |time: f64| (time * f64::from(RATE)) as usize * 2;
            let power: f32 = song.beats()[4..20]
                .iter()
                .map(|beat| beat / f64::from(speed))
                .flat_map(|beat| &out[place(beat + from)..place(beat + to)])
                .map(|sample| sample * sample)
                .sum();
            10. * (power / ((to - from) * f64::from(RATE) * 32.) as f32).log10()
        };
        let (before, after) = (level(-0.03, -0.004), level(0., 0.01));
        assert!(after - before > 25., "{speed}: {before} then {after} dB");
    }
}

#[test]
fn both_channels_turn_together() {
    let mono: Vec<f32> = noise(3., 0.3)
        .as_chunks::<2>()
        .0
        .iter()
        .flat_map(|pair| [pair[0], -0.5 * pair[0]])
        .collect();
    let out = render(&mono, RATE, 2, apart(0.8, 2.));
    for pair in out.as_chunks::<2>().0 {
        assert!((pair[1] + 0.5 * pair[0]).abs() < 1e-4, "{pair:?}");
    }
}

#[test]
fn moving_the_sliders_never_clicks() {
    let hz = 220.;
    let music = tones(40., RATE, &[hz]);
    let mut rig = Rig::new(Tempo::USUAL, music.clone());
    let own = steepest(&music);
    let moves: Vec<Tempo> = (0..40)
        .map(|at| sped(1. + 0.5 * (at as f32 * 0.4).sin()))
        .chain([sped(1.), Tempo::USUAL, sped(1.5), sped(0.5), sped(1.2)])
        .chain((0..60).map(|at| apart(1. + 0.4 * (at as f32 * 0.3).sin(), at as f32 * 0.2 - 6.)))
        .chain([
            apart(1.3, 0.),
            sped(1.3),
            apart(1.3, 0.),
            sped(0.7),
            Tempo::USUAL,
        ])
        .collect();
    let mut most = 0f32;
    for tempo in moves {
        rig.writer.set(tempo);
        for _ in 0..3 {
            let heard = rig.hear(2_400);
            assert!(heard.iter().all(|sample| sample.is_finite()));
            most = most.max(steepest(&heard));
        }
    }
    assert!(most < own * 1.5 * 1.25, "{most} over {own}");
}

#[test]
fn the_first_change_in_a_song_leaves_no_gap_and_no_click() {
    let stereo = tones(4., RATE, &[220.]);
    let mono: Vec<f32> = stereo.iter().step_by(2).copied().collect();
    for (music, channels) in [(stereo, 2u16), (mono, 1)] {
        let second = RATE as usize * usize::from(channels);
        let own = steepest(&music);
        for tempo in [sped(1.25), apart(1.25, 0.), apart(1., 2.)] {
            let mut rig = Rig::new(Tempo::USUAL, music.clone());
            rig.channels = channels;
            rig.bench_all(second);
            rig.writer.set(tempo);
            let heard = rig.bench_all(second);
            let gap = heard
                .split(|sample| *sample != 0.)
                .map(<[f32]>::len)
                .max()
                .unwrap();
            assert!(gap < 8, "{tempo:?} in {channels}: {gap} silent samples");
            let most = steepest(&heard);
            assert!(
                most < own * 1.5,
                "{tempo:?} in {channels}: {most} over {own}"
            );
        }
    }
}

#[test]
fn a_mono_song_follows_every_change_of_speed() {
    let music = tones(18., RATE, &[440.]).into_iter().step_by(2).collect();
    let mut rig = Rig::new(Tempo::USUAL, music);
    rig.channels = 1;
    for (tempo, hz) in [
        (sped(1.25), 550.),
        (sped(1.), 440.),
        (sped(1.25), 550.),
        (sped(1.), 440.),
        (sped(0.8), 352.),
    ] {
        rig.writer.set(tempo);
        rig.bench_all(RATE as usize * 2);
        let heard: Vec<f64> = rig
            .bench_all(RATE as usize)
            .iter()
            .map(|sample| f64::from(*sample))
            .collect();
        let off = rest(&heard, RATE, &[hz]);
        assert!(off < -60., "{tempo:?}: {off} dB");
    }
}

#[test]
fn turning_it_off_ends_in_the_untouched_song() {
    let music = noise(30., 0.5);
    for tempo in [sped(1.25), sped(0.8), apart(0.85, 0.), apart(1., 3.)] {
        let mut rig = Rig::new(tempo, music.clone());
        rig.hear(RATE as usize * 2);
        rig.writer.set(tempo.plain());
        rig.hear(RATE as usize * 2);
        let place = rig.cue.played();
        let heard = rig.hear(4_096);
        let exact = (0..64).any(|on| {
            let from = place as usize + on;
            music[from..from + heard.len()] == heard[..]
        });
        assert!(exact, "{tempo:?} did not come back to the song itself");
    }
}

#[test]
fn everything_loud_at_once_stays_within_full_scale() {
    let mut music = Song {
        seconds: 6.,
        rate: RATE,
        ..Song::default()
    }
    .play();
    music
        .iter_mut()
        .for_each(|sample| *sample = (*sample * 4.).clamp(-1., 1.));
    music.extend([f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.]);
    music.extend(noise(2., 1.));
    for tempo in [
        sped(1.5),
        sped(0.5),
        apart(1.5, -6.),
        apart(0.5, 6.),
        apart(1.1, 1.),
    ] {
        let mut rig = Rig::new(tempo, music.clone());
        for effect in [Effect::Reverb, Effect::Circling, Effect::Subwoofer] {
            rig.effects.set(effect, Dose::new(true, 0.8));
        }
        rig.hear(RATE as usize / 20);
        let heard = rig.hear(RATE as usize * 5);
        assert!(
            heard
                .iter()
                .all(|sample| sample.is_finite() && sample.abs() <= 1.)
        );
        assert!(peak(&heard[RATE as usize * 6..]) > 0.05);
    }
}

#[test]
fn the_position_follows_the_song_through_an_hour_of_changing_speeds() {
    const SLOW: u32 = 8_000;
    let second = tones(1., SLOW, &[330.]);
    let mut rig = Rig::at(SLOW, sped(1.), Vec::new());
    let play = |rig: &mut Rig| {
        if rig.waiting.len() - rig.at < second.len() * 5 {
            rig.waiting.drain(..rig.at);
            rig.at = 0;
            rig.waiting.extend_from_slice(&second.repeat(5));
        }
        let before = rig.position();
        rig.hear(SLOW as usize);
        rig.position() - before
    };
    for minute in 0..60 {
        let speed = 0.5 + (minute * 7 % 11) as f32 * 0.1;
        let tempo = match minute % 3 {
            0 => apart(speed, (minute % 5) as f32 - 2.),
            _ => sped(speed),
        };
        rig.writer.set(tempo);
        play(&mut rig);
        let gone: f64 = (1..60).map(|_| play(&mut rig)).sum();
        let meant = 59. * f64::from(tempo.speed());
        assert!((gone - meant).abs() < 0.1, "{tempo:?}: {gone} of {meant}");
    }
    rig.waiting.resize(rig.waiting.len() + second.len() * 2, 0.);
    let ahead = rig.waiting.len() - rig.at;
    rig.waiting.extend([0.8; 400]);
    rig.waiting.resize(rig.waiting.len() + second.len() * 9, 0.);
    let click = (rig.written + ahead) as f64 / f64::from(SLOW * 2);
    let quiet = click - 1.;
    while rig.position() < quiet {
        rig.hear(64);
    }
    while peak(&rig.hear(16)) < 0.3 {
        assert!(rig.position() < click + 5., "the click never came");
    }
    let off = rig.position() - click;
    assert!(click > 3_000. && off.abs() < 0.08, "{off} s off at {click}");
}

#[test]
fn what_is_heard_is_where_the_position_says() {
    let mut music = vec![0f32; RATE as usize * 2 * 20];
    let click = RATE as usize * 10;
    music[click * 2..click * 2 + 200].fill(0.8);
    for tempo in [
        sped(1.4),
        sped(0.6),
        apart(1.3, 0.),
        apart(0.7, 0.),
        apart(1., -4.),
    ] {
        let mut rig = Rig::new(tempo, music.clone());
        let place = loop {
            let place = rig.position();
            assert!(place < 15., "{tempo:?} never clicked");
            if peak(&rig.hear(64)) > 0.3 {
                break place;
            }
        };
        assert!((place - 10.).abs() < 0.012, "{tempo:?}: heard at {place}");
    }
}

#[test]
fn a_seek_starts_at_the_new_speed_and_drops_the_old_sound() {
    let one = tones(8., RATE, &[300.]);
    let other = tones(8., RATE, &[700.]);
    for (tempo, shift) in [(sped(1.25), 1.25), (apart(1.25, 0.), 1.)] {
        let mut rig = Rig::new(tempo, one.clone());
        rig.hear(RATE as usize);
        rig.cue.clear();
        assert_eq!(rig.cue.played(), 0);
        rig.cue.arm();
        rig.waiting = other.clone();
        rig.at = 0;
        let heard = rig.hear(RATE as usize * 3);
        let start = heard[960..]
            .iter()
            .position(|sample| sample.abs() > 1e-3)
            .unwrap()
            + 960;
        assert!(start < RATE as usize / 5, "{tempo:?}: silent for {start}");
        let after = left(&heard[RATE as usize / 2 * 2..]);
        let off = rest(&after, RATE, &[700. * shift]);
        assert!(off < -60., "{tempo:?}: {off} dB");
        assert!(
            (rig.position() - 3. * 1.25).abs() < 0.15,
            "{}",
            rig.position()
        );
    }
}

#[test]
fn a_pause_is_silent_at_once_and_loses_nothing() {
    let music = tones(12., RATE, &[300.]);
    for tempo in [sped(1.25), apart(0.8, 0.)] {
        let mut straight = Rig::new(tempo, music.clone());
        let meant = straight.hear(RATE as usize * 4);
        let mut rig = Rig::new(tempo, music.clone());
        let mut heard = rig.hear(RATE as usize * 2);
        rig.paced.pause();
        let paused = rig.hear(RATE as usize);
        let still = paused
            .iter()
            .rposition(|sample| *sample != 0.)
            .map_or(0, |at| at + 1);
        assert!(still < 2_048, "{tempo:?}: sounds for {still} samples");
        let place = rig.position();
        rig.hear(1_000);
        assert_eq!(rig.position(), place);
        rig.paced.play().unwrap();
        heard.extend_from_slice(&paused[..still.next_multiple_of(512)]);
        let rest = rig.hear(RATE as usize);
        let from = rest.iter().position(|sample| *sample != 0.).unwrap();
        let count = 20_000;
        let place = heard.len() - paused[..still.next_multiple_of(512)].len() + still;
        let near = (place.saturating_sub(2_048)..place + 2_048)
            .step_by(2)
            .map(|at| {
                rest[from / 2 * 2..][..count]
                    .iter()
                    .zip(&meant[at / 2 * 2..])
                    .fold(0f32, |most, (a, b)| most.max((a - b).abs()))
            })
            .fold(f32::MAX, f32::min);
        assert!(near < 0.02, "{tempo:?}: comes back {near} off");
    }
}

#[test]
fn songs_joined_without_a_gap_stay_joined_at_any_speed() {
    let whole = tones(8., RATE, &[300.]);
    let (one, other) = whole.split_at(RATE as usize * 2 * 3 + 2 * 777);
    for tempo in [sped(1.25), sped(0.8), apart(0.8, 0.)] {
        let mut straight = Rig::new(tempo, whole.clone());
        let mut rig = Rig::new(tempo, one.to_vec());
        rig.follow(other.to_vec(), 2);
        let frames = RATE as usize * 5;
        assert_eq!(rig.hear(frames), straight.hear(frames), "{tempo:?}");
    }
}

#[test]
fn a_song_in_mono_follows_one_in_stereo() {
    let one = tones(3., RATE, &[300.]);
    let other: Vec<f32> = tones(3., RATE, &[300.]).into_iter().step_by(2).collect();
    for tempo in [sped(1.25), apart(0.8, 0.)] {
        let mut rig = Rig::new(tempo, one.clone());
        rig.follow(other.clone(), 1);
        let length = |seconds: f64| (seconds * f64::from(RATE)) as usize * 2;
        let speed = f64::from(tempo.speed());
        let first = left(&rig.bench_all(length(2.5 / speed)));
        rig.bench_all(length(1. / speed));
        let second: Vec<f64> = rig
            .bench_all(length(1. / speed))
            .iter()
            .map(|sample| f64::from(*sample))
            .collect();
        let shift = match tempo.is_tied() {
            true => speed,
            false => 1.,
        };
        assert!(rest(&first, RATE, &[300. * shift]) < -60.);
        assert!(rest(&second, RATE, &[300. * shift]) < -60.);
    }
}

impl Rig {
    fn bench_all(&mut self, samples: usize) -> Vec<f32> {
        let mut heard = Vec::new();
        while heard.len() < samples {
            self.supply();
            heard.extend(self.bench.pull(256.min(samples - heard.len())));
        }
        heard
    }
}

#[test]
fn a_dry_queue_ends_the_song_and_a_late_packet_goes_on() {
    let music = tones(2., RATE, &[300.]);
    for tempo in [sped(1.25), apart(1.25, 0.)] {
        let mut rig = Rig::new(tempo, music.clone());
        let heard = rig.hear(RATE as usize * 3);
        let last = heard
            .iter()
            .rposition(|sample| sample.abs() > 1e-3)
            .unwrap()
            / 2;
        let length = last as f64 / f64::from(RATE);
        assert!((length - 1.6).abs() < 0.08, "{tempo:?}: {length} s");
        assert_eq!(rig.cue.played(), music.len() as u64);
        rig.waiting = music.clone();
        rig.at = 0;
        let heard = rig.hear(RATE as usize);
        assert!(peak(&heard) > 0.3);
        assert!((rig.position() - 2. - 1.25).abs() < 0.1);
    }
}

#[test]
fn left_and_right_stay_in_place_after_a_dry_end() {
    for tempo in [sped(1.25), sped(0.8), apart(1.25, 0.)] {
        for odd in 0..5 {
            let mut music = tones(1., RATE, &[300.]);
            music.truncate(music.len() - odd * 2);
            let mut rig = Rig::new(tempo, music.clone());
            rig.hear(RATE as usize * 2);
            for _ in 0..2 {
                rig.waiting = music.clone();
                rig.at = 0;
                let heard = rig.hear(RATE as usize * 2);
                let side = |from: usize| {
                    let samples: Vec<f32> = heard[from..].iter().step_by(2).copied().collect();
                    peak(&samples)
                };
                let (left, right) = (side(0), side(1));
                assert!(left > right * 1.4, "{tempo:?} {odd}: {left} and {right}");
            }
        }
    }
}

#[test]
fn a_live_stream_keeps_its_own_speed() {
    let music = noise(4., 0.4);
    let mut rig = Rig::new(sped(1.4), music.clone());
    rig.live = true;
    assert_eq!(rig.hear(RATE as usize * 3), music[..RATE as usize * 6]);
    let mut rig = Rig::new(sped(1.4), music.clone());
    rig.writer.hold(true);
    assert_eq!(rig.hear(RATE as usize * 3), music[..RATE as usize * 6]);
    assert_eq!(rig.writer.tempo(), sped(1.4));
}

#[test]
fn a_motor_is_only_built_once_it_is_wanted() {
    let mut writer = SpeedWriter::new(Tempo::USUAL);
    let garage = writer.reader().garage(RATE);
    assert!(garage.take().is_none());
    writer.set(sped(1.));
    assert!(garage.take().is_none());
    writer.set(sped(1.2));
    assert!(garage.take().is_some());
    assert!(writer.reader().garage(RATE).take().is_some());
}

#[test]
fn a_tied_pitch_and_speed_say_the_same() {
    let tempo = Tempo::USUAL.at_speed(1.5);
    assert!(tempo.changes() && (tempo.pitch() - 7.02).abs() < 0.01);
    let tempo = tempo.at_pitch(-6.);
    assert_eq!(tempo.speed(), 0.71);
    let tempo = tempo.tie(false);
    assert_eq!((tempo.pitch(), tempo.ratios().pitch), (0., 1.));
    let tempo = tempo.at_pitch(3.).at_speed(1.);
    assert!(tempo.changes() && tempo.speed() == 1. && tempo.pitch() == 3.);
    assert!(!tempo.at_pitch(0.).changes());
    assert!(!tempo.plain().changes() && !tempo.plain().is_tied());
    assert_eq!(Tempo::apart(f32::NAN, 90.).pitch(), 6.);
    assert_eq!(Tempo::apart(9., f32::NAN).speed(), 1.5);
}
