use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use rodio::{ChannelCount, SampleRate, Source};
use rtrb::{Consumer, Producer, RingBuffer};

use crate::audio::PublishedFormat;

pub(super) const CHANNELS: usize = 2;
pub(super) const LEAD: Duration = Duration::from_millis(40);
const ROOM: Duration = Duration::from_millis(400);
const EXCESS: Duration = Duration::from_millis(60);
const KEEP: Duration = Duration::from_millis(30);
const WINDOW: Duration = Duration::from_secs(2);
const JOIN: Duration = Duration::from_millis(8);
const RISE: Duration = Duration::from_millis(12);
const LOOK_EVERY: usize = 64;
const STEREO: ChannelCount = ChannelCount::new(CHANNELS as u16).unwrap();

type Frame = [f32; CHANNELS];

pub(super) struct Feeder {
    samples: Producer<f32>,
    ending: Arc<AtomicBool>,
}

pub(super) struct Live {
    samples: Consumer<f32>,
    ending: Arc<AtomicBool>,
    format: PublishedFormat,
    published: bool,
    rate: SampleRate,
    frame: Frame,
    channel: usize,
    waiting: bool,
    level: f32,
    step: f32,
    last: Frame,
    fall: f32,
    lead: usize,
    excess: usize,
    keep: usize,
    window: usize,
    watched: usize,
    lowest: usize,
    tail: Vec<Frame>,
    joined: usize,
    join: usize,
}

fn frames(span: Duration, rate: SampleRate) -> usize {
    (span.as_secs_f64() * f64::from(rate.get())).round() as usize
}

pub(super) fn line(rate: SampleRate, format: PublishedFormat) -> (Feeder, Live) {
    let (feeding, samples) = RingBuffer::new(frames(ROOM, rate) * CHANNELS);
    let ending = Arc::new(AtomicBool::new(false));
    let join = frames(JOIN, rate).max(1);
    let step = 1. / frames(RISE, rate).max(1) as f32;
    let live = Live {
        samples,
        ending: ending.clone(),
        format,
        published: false,
        rate,
        frame: [0.; CHANNELS],
        channel: 0,
        waiting: true,
        level: 0.,
        step,
        last: [0.; CHANNELS],
        fall: 1. - step * 4.,
        lead: frames(LEAD, rate),
        excess: frames(EXCESS, rate),
        keep: frames(KEEP, rate),
        window: frames(WINDOW, rate),
        watched: 0,
        lowest: usize::MAX,
        tail: Vec::with_capacity(join),
        joined: join,
        join,
    };
    (
        Feeder {
            samples: feeding,
            ending,
        },
        live,
    )
}

impl Feeder {
    pub(super) fn push(&mut self, samples: &[f32]) {
        let whole = samples.len().min(self.samples.slots()) / CHANNELS * CHANNELS;
        for sample in &samples[..whole] {
            self.samples.push(*sample).ok();
        }
    }

    pub(super) fn end(&self) {
        self.ending.store(true, Ordering::Relaxed);
    }
}

impl Live {
    fn waiting_frames(&self) -> usize {
        self.samples.slots() / CHANNELS
    }

    fn take(&mut self) -> Option<Frame> {
        if self.waiting_frames() == 0 {
            return None;
        }
        let mut frame = [0.; CHANNELS];
        for sample in &mut frame {
            *sample = self.samples.pop().ok()?;
        }
        Some(frame)
    }

    fn fade(&mut self) -> Frame {
        for sample in &mut self.last {
            *sample *= self.fall;
            if sample.abs() < 1e-7 {
                *sample = 0.;
            }
        }
        self.last
    }

    fn pull(&mut self) -> Frame {
        if self.waiting {
            if self.waiting_frames() < self.lead {
                return self.fade();
            }
            self.waiting = false;
            self.level = 0.;
            self.watched = 0;
            self.lowest = usize::MAX;
            self.joined = self.join;
        }
        self.trim();
        let Some(mut frame) = self.take() else {
            self.waiting = true;
            return self.fade();
        };
        if let Some(before) = self.tail.get(self.joined) {
            let share = (self.joined + 1) as f32 / (self.tail.len() + 1) as f32;
            for (sample, before) in frame.iter_mut().zip(before) {
                *sample = before + (*sample - before) * share;
            }
            self.joined += 1;
        }
        let step = match self.ending.load(Ordering::Relaxed) {
            true => -self.step,
            false => self.step,
        };
        self.level = (self.level + step).clamp(0., 1.);
        self.last = frame.map(|sample| sample * self.level);
        self.last
    }

    fn trim(&mut self) {
        if self.watched.is_multiple_of(LOOK_EVERY) {
            self.lowest = self.lowest.min(self.waiting_frames());
        }
        self.watched += 1;
        if self.watched < self.window {
            return;
        }
        let spare = self.lowest;
        self.watched = 0;
        self.lowest = usize::MAX;
        if spare <= self.excess {
            return;
        }
        let drop = spare - self.keep;
        self.tail.clear();
        for index in 0..drop {
            let Some(frame) = self.take() else {
                break;
            };
            if index < self.join {
                self.tail.push(frame);
            }
        }
        self.joined = 0;
    }
}

impl Iterator for Live {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.channel == 0 {
            if !self.published {
                self.published = true;
                self.format.publish(self.rate, STEREO, true, 1);
            }
            self.frame = self.pull();
        }
        let sample = self.frame[self.channel];
        self.channel = (self.channel + 1) % CHANNELS;
        Some(sample)
    }
}

impl Source for Live {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        STEREO
    }

    fn sample_rate(&self) -> SampleRate {
        self.rate
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: SampleRate = SampleRate::new(48_000).unwrap();
    const PACKET: usize = 480;

    fn open() -> (Feeder, Live) {
        line(RATE, PublishedFormat::default())
    }

    fn feed(feeder: &mut Feeder, from: usize, frames: usize) -> usize {
        let samples: Vec<f32> = (from..from + frames)
            .flat_map(|at| {
                let value = (at as f32 * 0.02).sin() * 0.5;
                [value, -value]
            })
            .collect();
        feeder.push(&samples);
        from + frames
    }

    fn play(live: &mut Live, frames: usize) -> Vec<Frame> {
        (0..frames)
            .map(|_| [live.next().unwrap(), live.next().unwrap()])
            .collect()
    }

    fn smooth(heard: &[Frame]) {
        for pair in heard.windows(2) {
            assert!((pair[1][0] - pair[0][0]).abs() < 0.03, "{pair:?}");
            assert!((pair[1][0] + pair[1][1]).abs() < 1e-6);
        }
    }

    #[test]
    fn nothing_sounds_before_there_is_a_lead() {
        let (mut feeder, mut live) = open();
        feed(&mut feeder, 0, live.lead - 1);
        assert!(play(&mut live, 100).iter().all(|frame| *frame == [0.; 2]));
        feed(&mut feeder, live.lead - 1, PACKET);
        assert!(play(&mut live, 200).iter().any(|frame| *frame != [0.; 2]));
    }

    #[test]
    fn steady_sound_comes_out_as_it_went_in() {
        let (mut feeder, mut live) = open();
        let mut at = feed(&mut feeder, 0, live.lead);
        play(&mut live, PACKET * 2);
        for turn in 0..500 {
            at = feed(&mut feeder, at, PACKET);
            let heard = play(&mut live, PACKET);
            let from = PACKET * (turn + 2);
            for (index, frame) in heard.iter().enumerate() {
                let sent = ((from + index) as f32 * 0.02).sin() * 0.5;
                assert_eq!(*frame, [sent, -sent]);
            }
        }
    }

    #[test]
    fn a_gap_fades_out_and_back_in_without_a_click() {
        let (mut feeder, mut live) = open();
        let at = feed(&mut feeder, 0, live.lead + 100);
        let long = live.lead + 4_000;
        let mut heard = play(&mut live, long);
        assert_eq!(heard.last(), Some(&[0.; 2]));
        feed(&mut feeder, at, live.lead);
        heard.extend(play(&mut live, 1_000));
        assert_ne!(heard.last(), Some(&[0.; 2]));
        smooth(&heard);
    }

    #[test]
    fn a_lag_that_built_up_is_taken_back_smoothly() {
        let (mut feeder, mut live) = open();
        let mut at = feed(&mut feeder, 0, live.lead + 9_600);
        let mut heard = Vec::new();
        for _ in 0..250 {
            at = feed(&mut feeder, at, PACKET);
            heard.extend(play(&mut live, PACKET));
        }
        assert!(live.waiting_frames() <= live.excess + PACKET);
        for pair in heard.windows(2) {
            assert!((pair[1][0] - pair[0][0]).abs() < 0.03);
        }
    }

    #[test]
    fn ending_fades_to_silence() {
        let (mut feeder, mut live) = open();
        feed(&mut feeder, 0, live.lead + 4_800);
        let mut heard = play(&mut live, 2_000);
        feeder.end();
        heard.extend(play(&mut live, 700));
        assert_eq!(heard.last(), Some(&[0.; 2]));
        smooth(&heard);
    }

    #[test]
    fn an_overfull_line_keeps_whole_frames() {
        let (mut feeder, mut live) = open();
        feed(&mut feeder, 0, 40_000);
        smooth(&play(&mut live, 10_000));
    }
}
