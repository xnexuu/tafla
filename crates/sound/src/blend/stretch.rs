const OVERLAP: f64 = 0.024;
const SEARCH: f64 = 0.008;
const COARSE: usize = 4;
const STAY: f64 = 0.15;
const DRIFT: f64 = 0.003;

pub(super) fn stretch(
    samples: &[f32],
    channels: usize,
    rate: u32,
    frames_out: usize,
    source: impl Fn(usize) -> f64,
) -> Vec<f32> {
    let hop = ((f64::from(rate) * OVERLAP) as usize).max(COARSE * 4);
    let search = (f64::from(rate) * SEARCH) as isize;
    let drift = (f64::from(rate) * DRIFT) as isize;
    let mono: Vec<f32> = samples
        .chunks(channels)
        .map(|frame| frame.iter().sum::<f32>())
        .collect();
    let mut out = Vec::with_capacity((frames_out + hop) * channels);
    let mut playing = 0isize;
    let mut done = 0;
    while done < frames_out {
        let wanted = source(done).round() as isize;
        let next = match (wanted - playing).abs() <= drift {
            true => playing,
            false => wanted + best_shift(&mono, playing, wanted, hop, search),
        };
        for step in 0..hop {
            let rising = 0.5 - 0.5 * (std::f32::consts::PI * step as f32 / hop as f32).cos();
            for channel in 0..channels {
                let read = |start: isize| {
                    let frame = start + step as isize;
                    usize::try_from(frame)
                        .ok()
                        .and_then(|frame| samples.get(frame * channels + channel))
                        .copied()
                        .unwrap_or_default()
                };
                let sample = match next == playing {
                    true => read(playing),
                    false => read(playing) * (1. - rising) + read(next) * rising,
                };
                out.push(sample);
            }
        }
        playing = next + hop as isize;
        done += hop;
    }
    out.truncate(frames_out * channels);
    out
}

fn best_shift(mono: &[f32], playing: isize, wanted: isize, hop: usize, search: isize) -> isize {
    let likeness = |shift: isize, step: usize| {
        let (mut both, mut ours, mut theirs) = (0f64, 0f64, 0f64);
        for at in (0..hop as isize).step_by(step) {
            let read = |frame: isize| {
                usize::try_from(frame)
                    .ok()
                    .and_then(|frame| mono.get(frame))
                    .map_or(0., |sample| f64::from(*sample))
            };
            let (a, b) = (read(playing + at), read(wanted + shift + at));
            both += a * b;
            ours += a * a;
            theirs += b * b;
        }
        let alike = match ours > 0. && theirs > 0. {
            true => both / (ours * theirs).sqrt(),
            false => 0.,
        };
        alike - STAY * (shift as f64 / search as f64).abs()
    };
    let best = |shifts: &mut dyn Iterator<Item = isize>, step: usize| {
        shifts
            .map(|shift| (shift, likeness(shift, step)))
            .max_by(|(_, a), (_, b)| a.total_cmp(b))
            .map_or(0, |(shift, _)| shift)
    };
    let coarse = best(&mut (-search..=search).step_by(COARSE), COARSE);
    let near = COARSE as isize;
    best(&mut (coarse - near..=coarse + near), 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 44_100;

    fn tone(pitch: f64, seconds: f64) -> Vec<f32> {
        (0..(seconds * f64::from(RATE)) as usize)
            .map(|at| {
                (std::f64::consts::TAU * pitch * at as f64 / f64::from(RATE)).sin() as f32 * 0.5
            })
            .collect()
    }

    fn pitch(samples: &[f32]) -> f64 {
        let crossings = samples
            .windows(2)
            .filter(|pair| pair[0] < 0. && pair[1] >= 0.)
            .count();
        crossings as f64 * f64::from(RATE) / samples.len() as f64
    }

    #[test]
    fn an_unchanged_speed_changes_nothing() {
        let samples = tone(330., 1.);
        let out = stretch(&samples, 1, RATE, samples.len(), |at| at as f64);
        assert_eq!(out, samples);
    }

    #[test]
    fn a_new_speed_keeps_the_pitch_and_makes_no_clicks() {
        let samples = tone(330., 6.);
        let steepest = 330. * std::f32::consts::TAU / RATE as f32 * 0.5;
        for speed in [0.96, 0.985, 1.02, 1.04] {
            let out = stretch(&samples, 1, RATE, RATE as usize * 5, |at| at as f64 * speed);
            assert!((pitch(&out) - 330.).abs() < 1.5, "{speed}: {}", pitch(&out));
            let jump = out
                .windows(2)
                .fold(0f32, |most, pair| most.max((pair[1] - pair[0]).abs()));
            assert!(jump < steepest * 1.6, "{speed}: jumps by {jump}");
        }
    }
}
