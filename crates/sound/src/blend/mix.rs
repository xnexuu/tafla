use std::f64::consts::TAU;
use std::time::Duration;

use super::beat::{self, Grid, likeness};
use super::stretch::stretch;
use super::{Clip, audible_frames, equal_power, hold_under, loudest};

const LONGEST_STRETCH: f64 = 0.04;
const UNHEARD_STRETCH: f64 = 0.0005;
const LONG: usize = 16;
const SHORT: usize = 8;
const LEAD: usize = 8;
const AGREEING: f32 = 0.45;
const BASS: f64 = 180.;
const LEVEL_BLOCK: f64 = 0.4;
const FADED: f32 = 0.2;
const LEAST_HEARD: f64 = 20.;
const MARGIN: f64 = 2.;
const CUT_SHORT: f64 = 20.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unfit {
    Format,
    Short,
    NoBeat,
    Tempo,
    Ending,
}

#[derive(Clone, Debug)]
pub struct Blended {
    pub leave: usize,
    pub lead: Vec<f32>,
    pub body: Vec<f32>,
    pub entry: usize,
    pub used: usize,
    pub beats: usize,
    pub tempo: f64,
    pub speed: f64,
}

pub fn mix(tail: &Clip, head: &Clip) -> Result<Blended, Unfit> {
    if !(1..=2).contains(&tail.channels) || !(1..=2).contains(&head.channels) {
        return Err(Unfit::Format);
    }
    let (out_rate, in_rate) = (f64::from(tail.rate), f64::from(head.rate));
    let ours = beat::mono(&tail.samples, tail.channels.into());
    let theirs = beat::mono(&head.samples, head.channels.into());
    let strong = strong_end(&ours, tail.rate);
    if strong < LEAST_HEARD || (theirs.len() as f64) < LEAST_HEARD * in_rate {
        return Err(Unfit::Short);
    }
    if tail.frames() as f64 / out_rate - strong > CUT_SHORT {
        return Err(Unfit::Ending);
    }
    let going =
        beat::listen(&ours[..(strong * out_rate) as usize], tail.rate).ok_or(Unfit::NoBeat)?;
    let coming = beat::listen(&theirs, head.rate).ok_or(Unfit::NoBeat)?;
    let period = matched(going.period, coming.period).ok_or(Unfit::Tempo)?;
    let speed = match going.period / period {
        speed if (speed - 1.).abs() < UNHEARD_STRETCH => 1.,
        speed => speed,
    };

    let opening = theirs
        .iter()
        .position(|sample| sample.abs() > super::INAUDIBLE);
    let entry_beat = first_beat(&coming, opening.unwrap_or_default() as f64 / in_rate);
    let entry = (coming.beat(entry_beat) * in_rate).round() as usize;

    let bars = going.bar.is_some() && coming.bar.is_some();
    let beats = {
        let last = going.at_or_after(strong).saturating_sub(1);
        let ending = beat::colour(&ours, tail.rate, &going, last.saturating_sub(LONG)..last);
        let opening = beat::colour(&theirs, head.rate, &coming, entry_beat..entry_beat + LONG);
        match likeness(&ending, &opening) >= AGREEING {
            true => LONG,
            false => SHORT,
        }
    };
    let start_beat = departure(&going, strong, beats, bars).ok_or(Unfit::Short)?;
    let start = going.beat(start_beat);
    let lead_in = match speed == 1. {
        true => 0.,
        false => LEAD as f64 * going.period,
    };
    if start - lead_in < MARGIN {
        return Err(Unfit::Short);
    }

    let leaving = ((start - lead_in) * out_rate).round() as usize;
    let lead_frames = (2. * lead_in / (1. + speed) * out_rate).round() as usize;
    let length = beats as f64 * period;
    let gone_frames = (length * out_rate).ceil() as usize;
    let channels = usize::from(tail.channels);
    let outgoing = &tail.samples[leaving * channels..];
    let stretched = stretch(
        outgoing,
        channels,
        tail.rate,
        lead_frames + gone_frames,
        |at| travelled(at as f64, lead_frames as f64, speed),
    );
    let (lead, gone) = stretched.split_at(lead_frames * channels);
    let shared = tail.channels.max(head.channels);
    let gone = Clip {
        samples: gone.to_vec(),
        channels: tail.channels,
        rate: tail.rate,
    };
    let gone = gone.convert(shared, head.rate).ok_or(Unfit::Format)?;
    let head_samples = head.convert(shared, head.rate).ok_or(Unfit::Format)?;
    let body_frames = (length * in_rate).round() as usize;
    let used = entry + body_frames;
    let shared = usize::from(shared);
    if head_samples.len() < used * shared {
        return Err(Unfit::Short);
    }
    let body = swap(
        &gone,
        &head_samples[entry * shared..used * shared],
        shared,
        head.rate,
        beats,
    );
    Ok(Blended {
        leave: tail.frames() - leaving,
        lead: lead.to_vec(),
        body,
        entry,
        used,
        beats,
        tempo: 60. / period,
        speed,
    })
}

impl Blended {
    pub fn entry_time(&self, rate: u32) -> Duration {
        Duration::from_secs_f64(self.entry as f64 / f64::from(rate.max(1)))
    }
}

fn travelled(at: f64, lead: f64, speed: f64) -> f64 {
    match at < lead {
        true => at + (speed - 1.) * at * at / (2. * lead),
        false => lead * (1. + speed) / 2. + (at - lead) * speed,
    }
}

fn matched(going: f64, coming: f64) -> Option<f64> {
    [coming, coming * 2., coming / 2.]
        .into_iter()
        .min_by(|a, b| {
            let gap = |period: f64| (going / period - 1.).abs();
            gap(*a).total_cmp(&gap(*b))
        })
        .filter(|period| (going / period - 1.).abs() <= LONGEST_STRETCH)
}

fn first_beat(grid: &Grid, opening: f64) -> usize {
    let soonest = grid.at_or_after(opening - 0.03);
    match grid.bar {
        Some(bar) => soonest + (bar + 4 - soonest % 4) % 4,
        None => soonest,
    }
}

fn departure(grid: &Grid, strong: f64, beats: usize, bars: bool) -> Option<usize> {
    let last = ((strong - grid.first) / grid.period + 0.1).floor();
    let start = (last as usize).checked_sub(beats)?;
    match grid.bar.filter(|_| bars) {
        Some(bar) => start.checked_sub((start + 4 - bar) % 4),
        None => Some(start),
    }
}

fn strong_end(mono: &[f32], rate: u32) -> f64 {
    let heard = &mono[..audible_frames(mono, 1)];
    let block = (f64::from(rate) * LEVEL_BLOCK) as usize;
    let levels: Vec<f32> = heard
        .chunks(block)
        .map(|block| {
            (block.iter().map(|sample| sample * sample).sum::<f32>() / block.len() as f32).sqrt()
        })
        .collect();
    let mut sorted = levels.clone();
    sorted.sort_by(f32::total_cmp);
    let usual = sorted
        .get(sorted.len() * 3 / 4)
        .copied()
        .unwrap_or_default();
    let last = levels.iter().rposition(|level| *level >= usual * FADED);
    let end = last.map_or(0, |last| ((last + 1) * block).min(heard.len()));
    end as f64 / f64::from(rate)
}

fn swap(gone: &[f32], coming: &[f32], channels: usize, rate: u32, beats: usize) -> Vec<f32> {
    let frames = coming.len() / channels;
    let gone_bass = bass(gone, channels, rate);
    let coming_bass = bass(coming, channels, rate);
    let mut body = Vec::with_capacity(coming.len());
    for frame in 0..frames {
        let progress = frame as f32 / frames as f32;
        let (falling, rising) = equal_power(progress);
        let turn = (progress - 0.5) * beats as f32 + 0.5;
        let (low_falling, low_rising) = equal_power(turn);
        for at in frame * channels..(frame + 1) * channels {
            let old = gone.get(at).copied().unwrap_or_default();
            let old_low = gone_bass.get(at).copied().unwrap_or_default();
            let (new, new_low) = (coming[at], coming_bass[at]);
            body.push(
                old * falling
                    + new * rising
                    + old_low * (low_falling - falling)
                    + new_low * (low_rising - rising),
            );
        }
    }
    let ceiling = loudest(gone).max(loudest(coming)).max(1.);
    hold_under(&mut body, channels, rate, ceiling);
    body
}

fn bass(samples: &[f32], channels: usize, rate: u32) -> Vec<f32> {
    let mut low = samples.to_vec();
    for channel in 0..channels {
        pass(low.iter_mut().skip(channel).step_by(channels), rate);
        pass(low.iter_mut().skip(channel).step_by(channels).rev(), rate);
    }
    low
}

fn pass<'a>(samples: impl Iterator<Item = &'a mut f32>, rate: u32) {
    let turn = TAU * BASS / f64::from(rate);
    let (sin, cos) = turn.sin_cos();
    let slope = sin / std::f64::consts::SQRT_2;
    let whole = 1. + slope;
    let (gain, a1, a2) = (
        (1. - cos) / 2. / whole,
        -2. * cos / whole,
        (1. - slope) / whole,
    );
    let (mut one, mut two) = (0., 0.);
    for sample in samples {
        let input = f64::from(*sample);
        let output = gain * input + one;
        one = 2. * gain * input - a1 * output + two;
        two = gain * input - a2 * output;
        *sample = output as f32;
    }
}

#[cfg(test)]
mod tests {
    use super::super::band::{Ending, Song};
    use super::*;

    const WINDOW: f64 = 45.;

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

    fn drums(song: Song) -> Song {
        Song { seed: 11, ..song }
    }

    fn apart(a: f64, b: f64, period: f64) -> f64 {
        let gap = (a - b).rem_euclid(period);
        gap.min(period - gap)
    }

    #[test]
    fn beats_fall_together_while_both_songs_play() {
        for (first, second, in_rate) in [
            (120., 120., 44_100),
            (124., 128., 44_100),
            (100., 98., 48_000),
            (90., 87.5, 44_100),
        ] {
            let one = Song {
                bpm: first,
                seconds: 90.,
                ..Song::default()
            };
            let two = drums(Song {
                bpm: second,
                rate: in_rate,
                pickup: 0.35,
                ..Song::default()
            });
            let (tail, head) = (ending(&one), opening(&two));
            let mixed = mix(&tail, &head).unwrap_or_else(|unfit| panic!("{first}: {unfit:?}"));
            assert!(
                (mixed.speed - second / first).abs() < 0.002,
                "{mixed:?}",
                mixed = mixed.speed
            );
            assert!((mixed.tempo - second).abs() < 0.3);

            let mono = beat::mono(&mixed.lead, 2);
            let started = tail.frames() - mixed.leave;
            let from = 45. - started as f64 / f64::from(tail.rate);
            assert!(from > 5. && from < 30., "leaves {from} s before the end");
            assert!(mono.len() < tail.rate as usize * 6);

            let period = 60. / second;
            let entry = mixed.entry as f64 / f64::from(in_rate);
            let own = apart(entry, 0.35, period);
            assert!(
                own < 0.012,
                "{first} to {second}: enters {own} s off its beat"
            );
        }
    }

    #[test]
    fn a_stretched_song_keeps_step_with_the_next_one() {
        for (first, second) in [(120., 120.), (124., 128.), (100., 97.), (90., 92.5)] {
            let drummer = |bpm: f64| Song {
                bpm,
                seconds: 90.,
                tune: 0.,
                ..Song::default()
            };
            let one = Song {
                pickup: 0.2,
                ..drummer(first)
            };
            let tail = ending(&one);
            let mixed = mix(&tail, &opening(&drummer(second))).unwrap();
            let lead = mixed.lead.len() / 2;
            let from = (tail.frames() - mixed.leave) * 2;
            let period = 60. / second;
            let frames = (mixed.beats as f64 * period * f64::from(tail.rate)) as usize;
            let heard = stretch(&tail.samples[from..], 2, tail.rate, lead + frames, |at| {
                travelled(at as f64, lead as f64, mixed.speed)
            });
            let kicks = kicks(&heard[lead * 2..], tail.rate);
            assert!(kicks.len() + 2 >= mixed.beats, "{} kicks", kicks.len());
            for kick in kicks {
                let off = apart(kick, 0., period);
                assert!(off < 0.015, "{first} to {second}: a kick is {off} s off");
            }
        }
    }

    fn kicks(samples: &[f32], rate: u32) -> Vec<f64> {
        let mut low = samples.to_vec();
        pass(low.iter_mut().step_by(2), rate);
        let level: Vec<f32> = low
            .chunks(rate as usize / 1_000 * 2)
            .map(|chunk| {
                chunk
                    .iter()
                    .step_by(2)
                    .fold(0f32, |most, s| most.max(s.abs()))
            })
            .collect();
        let most = level.iter().copied().fold(0., f32::max);
        let mut kicks = Vec::new();
        let mut rested = 0;
        for (at, level) in level.iter().enumerate() {
            match *level > most * 0.12 {
                true if rested > 60 => {
                    kicks.push(
                        at as f64 / 1_000. * (rate as usize / 1_000 * 1_000) as f64
                            / f64::from(rate),
                    );
                    rested = 0;
                }
                true => rested = 0,
                false => rested += 1,
            }
        }
        kicks
    }

    #[test]
    fn the_seams_are_the_songs_themselves() {
        let one = Song {
            bpm: 124.,
            seconds: 90.,
            ..Song::default()
        };
        let two = drums(Song {
            bpm: 126.,
            ..Song::default()
        });
        let (tail, head) = (ending(&one), opening(&two));
        let mixed = mix(&tail, &head).unwrap();
        let start = (tail.frames() - mixed.leave) * 2;
        assert_eq!(mixed.lead[..64], tail.samples[start..start + 64]);
        let last = mixed.body.len() - 2;
        for channel in 0..2 {
            let meant = head.samples[mixed.used * 2 - 2 + channel];
            assert!((mixed.body[last + channel] - meant).abs() < 0.01);
        }
        assert_eq!(mixed.body.len() / 2, mixed.used - mixed.entry);
    }

    #[test]
    fn the_mix_is_never_louder_or_quieter_than_the_songs() {
        let one = Song {
            seconds: 90.,
            ..Song::default()
        };
        let two = drums(Song {
            bpm: 122.,
            ..Song::default()
        });
        let (tail, head) = (ending(&one), opening(&two));
        let mixed = mix(&tail, &head).unwrap();
        let level = |samples: &[f32]| {
            10. * (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).log10()
        };
        let usual = level(&head.samples);
        let bar = (4. * 60. / mixed.tempo * 44_100.) as usize * 2;
        for (at, stretch) in mixed.body.chunks_exact(bar).enumerate() {
            let off = level(stretch) - usual;
            assert!(off.abs() < 2., "bar {at} is {off} dB off");
        }
        assert!(
            loudest(&mixed.body)
                <= loudest(&tail.samples).max(loudest(&head.samples)).max(1.) + 1e-3
        );
    }

    #[test]
    fn songs_that_do_not_fit_are_refused() {
        let steady = Song {
            seconds: 90.,
            ..Song::default()
        };
        let refused = |one: Song, two: Song| mix(&ending(&one), &opening(&two)).unwrap_err();
        assert_eq!(
            refused(
                steady,
                Song {
                    bpm: 133.,
                    ..steady
                }
            ),
            Unfit::Tempo
        );
        assert_eq!(
            refused(
                steady,
                Song {
                    wander: 0.08,
                    ..steady
                }
            ),
            Unfit::NoBeat
        );
        assert_eq!(
            refused(
                Song {
                    wander: 0.08,
                    ..steady
                },
                steady
            ),
            Unfit::NoBeat
        );
        assert_eq!(
            refused(
                steady,
                Song {
                    seconds: 12.,
                    ..steady
                }
            ),
            Unfit::Short
        );
        assert_eq!(
            refused(
                Song {
                    ending: Ending::Silence(30.),
                    ..steady
                },
                steady
            ),
            Unfit::Short
        );
    }

    #[test]
    fn songs_in_clashing_keys_overlap_for_less_time() {
        let song = |root: f64| Song {
            seconds: 90.,
            root,
            chords: [0, 0, 5, 0],
            ..Song::default()
        };
        let beats = |root: f64| {
            mix(&ending(&song(174.6)), &opening(&drums(song(root))))
                .unwrap()
                .beats
        };
        assert_eq!(beats(174.6), LONG);
        assert_eq!(beats(185.), SHORT);
    }

    #[test]
    fn a_long_fade_out_is_left_while_it_can_still_be_heard() {
        let one = Song {
            seconds: 90.,
            ending: Ending::FadeOut(14.),
            ..Song::default()
        };
        let tail = ending(&one);
        let mixed = mix(&tail, &opening(&drums(Song::default()))).unwrap();
        let left = mixed.leave as f64 / 44_100.;
        assert!(left > 12. && left < 32., "{left}");
    }
}
