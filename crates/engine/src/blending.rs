use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Duration;

use music::{PlaybackEvent, TrackId};
use sound::blend::{self, Blended, Clip, Transition, Unfit};
use tokio::sync::mpsc::UnboundedSender;

use super::{AbortOnDrop, CHUNK, Fetch, Playing, abort_on_drop};

const EXTRA_CHUNKS: usize = 4;
const HEAD_CHUNKS: usize = 20;
const HEAD: Duration = Duration::from_secs(45);
const LEAST_MIXED: Duration = Duration::from_secs(60);

#[derive(Clone, Default)]
pub(super) struct Arrival {
    done: Arc<AtomicBool>,
    _task: Option<Arc<AbortOnDrop>>,
}

impl Arrival {
    pub(super) fn watch<F: Fetch>(fetch: &Arc<F>, id: &TrackId, loaded: &F::Loaded) -> Self {
        if id.is_station() {
            return Self::default();
        }
        let done = Arc::new(AtomicBool::new(false));
        let (fetch, loaded, arrived) = (fetch.clone(), loaded.clone(), done.clone());
        let task = tokio::spawn(async move {
            fetch.downloaded(&loaded).await;
            arrived.store(true, Ordering::Release);
        });
        Self {
            done,
            _task: Some(Arc::new(abort_on_drop(task.abort_handle()))),
        }
    }

    pub(super) fn complete(&self) -> bool {
        self.done.load(Ordering::Acquire)
    }
}

pub(super) struct Lined<F: Fetch> {
    pub(super) id: TrackId,
    pub(super) loaded: F::Loaded,
    pub(super) arrival: Arrival,
    pub(super) blends: bool,
}

impl<F: Fetch> Clone for Lined<F> {
    fn clone(&self) -> Self {
        Self {
            id: self.id.clone(),
            loaded: self.loaded.clone(),
            arrival: self.arrival.clone(),
            blends: self.blends,
        }
    }
}

pub(super) type Answer = Receiver<Result<Blended, Unfit>>;
pub(super) type Planner = Box<dyn Fn(Clip, Clip) -> io::Result<Answer> + Send>;

pub(super) fn plan(tail: Clip, head: Clip) -> io::Result<Answer> {
    let (tell, answer) = channel();
    std::thread::Builder::new()
        .name("song-mix".into())
        .spawn(move || {
            tell.send(blend::mix(&tail, &head)).ok();
        })?;
    Ok(answer)
}

struct Courting<F: Fetch> {
    next: Playing<F>,
    answer: Option<Answer>,
}

pub(super) enum Step<F: Fetch> {
    Write(usize),
    Join(Box<Playing<F>>),
}

pub(super) struct Blender<F: Fetch> {
    transition: Transition,
    courting: Option<Courting<F>>,
    agreed: Option<(Blended, Playing<F>)>,
    departing: bool,
    spare: Option<Playing<F>>,
    unmixable: bool,
    plain: bool,
    quiet: Option<usize>,
}

pub(super) struct Scene<'a, F: Fetch> {
    pub(super) fetch: &'a F,
    pub(super) events: &'a UnboundedSender<PlaybackEvent>,
    pub(super) normalise: bool,
    pub(super) follows_rate: &'a dyn Fn() -> bool,
    pub(super) plan: &'a Planner,
}

impl<F: Fetch> Blender<F> {
    pub(super) fn new(transition: Transition) -> Self {
        Self {
            transition,
            courting: None,
            agreed: None,
            departing: false,
            spare: None,
            unmixable: false,
            plain: false,
            quiet: None,
        }
    }

    pub(super) fn set(&mut self, transition: Transition) {
        self.transition = transition;
        if !self.departing {
            self.rest();
        }
    }

    pub(super) fn departing(&self) -> bool {
        self.departing
    }

    pub(super) fn rest(&mut self) {
        *self = Self::new(self.transition);
    }

    pub(super) fn step(
        &mut self,
        scene: &Scene<'_, F>,
        held: &mut Playing<F>,
        queued: Option<&Lined<F>>,
    ) -> Step<F> {
        if self.departing {
            return self.depart(held);
        }
        let Some(fade) = self.transition.fade().filter(|_| !self.plain) else {
            return Step::Write(CHUNK);
        };
        let Some(lined) = queued.filter(|lined| ready(scene.fetch, held, lined)) else {
            return Step::Write(CHUNK);
        };
        held.fill(self.transition.reach(), EXTRA_CHUNKS);
        let Some(left) = held.left() else {
            return Step::Write(CHUNK);
        };
        if self.mixing(held) {
            self.court(scene, held, lined);
            if let Some((blended, _)) = &self.agreed {
                match left.checked_sub(blended.leave) {
                    Some(0) => return self.depart(held),
                    Some(until) => return Step::Write(until.min(CHUNK)),
                    None => self.refuse(),
                }
            }
        }
        self.fade(scene, held, lined, fade, left)
    }

    fn mixing(&self, held: &Playing<F>) -> bool {
        self.transition.mixes() && !self.unmixable && held.length() >= LEAST_MIXED
    }

    fn refuse(&mut self) {
        self.unmixable = true;
        self.spare = match (self.courting.take(), self.agreed.take()) {
            (Some(courting), _) => Some(courting.next),
            (None, Some((_, next))) => Some(next),
            (None, None) => self.spare.take(),
        };
    }

    fn court(&mut self, scene: &Scene<'_, F>, held: &Playing<F>, lined: &Lined<F>) {
        if self.agreed.is_some() {
            return;
        }
        let Some(courting) = &mut self.courting else {
            match open(scene, held, lined) {
                Some(next) => self.courting = Some(Courting { next, answer: None }),
                None => self.unmixable = true,
            }
            return;
        };
        let Some(answer) = &courting.answer else {
            courting.next.fill(HEAD, HEAD_CHUNKS);
            if courting.next.filled(HEAD) {
                match (scene.plan)(held.clip(), courting.next.clip()) {
                    Ok(answer) => courting.answer = Some(answer),
                    Err(error) => {
                        log::warn!("playback: cannot start mixing songs: {error}");
                        self.refuse();
                    }
                }
            }
            return;
        };
        match answer.try_recv() {
            Ok(Ok(blended)) => {
                log::debug!(
                    "playback: mixing over {} beats at {:.1} bpm, {:+.1}% faster",
                    blended.beats,
                    blended.tempo,
                    (blended.speed - 1.) * 100.
                );
                self.agreed = self
                    .courting
                    .take()
                    .map(|courting| (blended, courting.next));
            }
            Ok(Err(unfit)) => {
                log::debug!("playback: these songs do not mix, fading instead: {unfit:?}");
                self.refuse();
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => self.refuse(),
        }
    }

    fn depart(&mut self, held: &mut Playing<F>) -> Step<F> {
        if !self.departing
            && let Some((blended, _)) = &mut self.agreed
        {
            self.departing = true;
            held.replace_rest(std::mem::take(&mut blended.lead));
        }
        match held.left() {
            Some(left) if left > 0 => Step::Write(left.min(CHUNK)),
            _ => match self.agreed.take() {
                Some((blended, mut next)) => {
                    let entry = blended.entry_time(next.rate);
                    if held.channels == 2 {
                        next.widen();
                    }
                    next.start_with(blended.body, blended.used, entry);
                    self.rest();
                    Step::Join(Box::new(next))
                }
                None => {
                    self.rest();
                    Step::Write(CHUNK)
                }
            },
        }
    }

    fn fade(
        &mut self,
        scene: &Scene<'_, F>,
        held: &mut Playing<F>,
        lined: &Lined<F>,
        fade: Duration,
        left: usize,
    ) -> Step<F> {
        let quiet = *self
            .quiet
            .get_or_insert_with(|| left.saturating_sub(held.audible()));
        let sounding = left.saturating_sub(quiet);
        let left_for =
            |frames: usize| Duration::from_secs_f64(frames as f64 / f64::from(held.rate));
        let shortened = fade.min(left_for(sounding));
        let next_length = scene.fetch.length(&lined.loaded);
        let Some(fade) = blend::fit(shortened, held.length(), next_length) else {
            return self.give_up();
        };
        let frames = held.frames(fade);
        if let Some(until) = sounding.checked_sub(frames).filter(|until| *until > 0) {
            return Step::Write(until.min(CHUNK));
        }
        self.refuse();
        let next = self.spare.take().or_else(|| open(scene, held, lined));
        let Some(mut next) = next else {
            return self.give_up();
        };
        if held.channels == 2 {
            next.widen();
        }
        let wanted = next.frames(fade);
        next.fill(fade, usize::MAX);
        let mut tail = held.clip();
        tail.samples.truncate(held.samples(frames));
        let Some(gone) = tail.convert(next.channels, next.rate) else {
            return self.give_up();
        };
        let head = next.opening(wanted);
        let mixed = blend::crossfade(&gone, head, next.channels, next.rate);
        let used = head.len() / usize::from(next.channels).max(1);
        drop(gone);
        next.start_with(mixed, used, Duration::ZERO);
        self.rest();
        Step::Join(Box::new(next))
    }

    fn give_up(&mut self) -> Step<F> {
        self.rest();
        self.plain = true;
        Step::Write(CHUNK)
    }
}

fn ready<F: Fetch>(fetch: &F, held: &Playing<F>, lined: &Lined<F>) -> bool {
    lined.blends
        && held.arrival.complete()
        && lined.arrival.complete()
        && fetch.broken(&held.loaded).is_none()
        && fetch.broken(&lined.loaded).is_none()
        && !fetch.spoiled(&lined.loaded)
}

fn open<F: Fetch>(scene: &Scene<'_, F>, held: &Playing<F>, lined: &Lined<F>) -> Option<Playing<F>> {
    let next = Playing::open(
        scene.fetch,
        &lined.id,
        lined.loaded.clone(),
        lined.arrival.clone(),
        Duration::ZERO,
        0,
        scene.normalise,
        scene.events,
    )?;
    let plays = |channels: u16| (1..=2).contains(&channels);
    let fits = plays(next.channels) && plays(held.channels);
    let steady = next.rate == held.rate || !(scene.follows_rate)();
    (fits && steady && next.base.is_zero()).then_some(next)
}

#[derive(Default)]
pub(super) struct Ahead {
    samples: Vec<f32>,
    at: usize,
    ended: bool,
    decoded: u64,
    widened: bool,
}

impl<F: Fetch> Playing<F> {
    pub(super) fn take(&mut self, frames: usize, mut samples: Vec<f32>) -> Option<Vec<f32>> {
        let waiting = &self.ahead.samples[self.ahead.at..];
        if !waiting.is_empty() {
            let count = waiting.len().min(self.samples(frames));
            samples.extend_from_slice(&waiting[..count]);
            self.ahead.at += count;
            if self.ahead.at == self.ahead.samples.len() {
                self.ahead.samples = Vec::new();
                self.ahead.at = 0;
            }
            return Some(samples);
        }
        if self.ahead.ended {
            return None;
        }
        let samples = self.decode(frames, samples);
        (!samples.is_empty()).then_some(samples)
    }

    fn decode(&mut self, frames: usize, samples: Vec<f32>) -> Vec<f32> {
        let before = samples.len();
        let samples = match self.ahead.widened {
            true => {
                let mono = self.source.take(frames, self.gain, Vec::new());
                let mut samples = samples;
                samples.extend(blend::widen(&mono));
                samples
            }
            false => {
                let wanted = self.samples(frames);
                self.source.take(wanted, self.gain, samples)
            }
        };
        let channels = usize::from(self.channels).max(1);
        self.ahead.decoded += ((samples.len() - before) / channels) as u64;
        samples
    }

    fn fill(&mut self, reach: Duration, chunks: usize) {
        for _ in 0..chunks {
            if self.filled(reach) {
                return;
            }
            let mut samples = std::mem::take(&mut self.ahead.samples);
            if self.ahead.at > samples.len() / 2 {
                samples.drain(..std::mem::take(&mut self.ahead.at));
            }
            let before = samples.len();
            let samples = self.decode(CHUNK, samples);
            self.ahead.ended = samples.len() - before < self.samples(CHUNK);
            self.ahead.samples = samples;
        }
    }

    fn filled(&self, reach: Duration) -> bool {
        self.ahead.ended || self.waiting() >= self.frames(reach)
    }

    fn waiting(&self) -> usize {
        (self.ahead.samples.len() - self.ahead.at) / usize::from(self.channels).max(1)
    }

    fn left(&self) -> Option<usize> {
        self.ahead.ended.then(|| self.waiting())
    }

    fn audible(&self) -> usize {
        blend::audible_frames(&self.ahead.samples[self.ahead.at..], self.channels)
    }

    fn frames(&self, length: Duration) -> usize {
        (length.as_secs_f64() * f64::from(self.rate)).round() as usize
    }

    fn length(&self) -> Duration {
        self.base + Duration::from_secs_f64(self.ahead.decoded as f64 / f64::from(self.rate.max(1)))
    }

    fn clip(&self) -> Clip {
        Clip {
            samples: self.ahead.samples[self.ahead.at..].to_vec(),
            channels: self.channels,
            rate: self.rate,
        }
    }

    fn opening(&self, frames: usize) -> &[f32] {
        let waiting = &self.ahead.samples[self.ahead.at..];
        &waiting[..self.samples(frames).min(waiting.len())]
    }

    fn widen(&mut self) {
        if self.channels != 1 {
            return;
        }
        self.channels = 2;
        self.ahead.widened = true;
        self.ahead.samples = blend::widen(&self.ahead.samples);
        self.ahead.at *= 2;
    }

    fn replace_rest(&mut self, samples: Vec<f32>) {
        self.ahead.samples = samples;
        self.ahead.at = 0;
    }

    fn start_with(&mut self, mut mixed: Vec<f32>, used: usize, entry: Duration) {
        let rest = self.ahead.at + self.samples(used);
        mixed.extend_from_slice(self.ahead.samples.get(rest..).unwrap_or_default());
        self.replace_rest(mixed);
        self.base = entry;
    }

    pub(super) fn forget_ahead(&mut self) {
        self.ahead = Ahead {
            widened: self.ahead.widened,
            ..Ahead::default()
        };
    }

    pub(super) fn finished(&self) -> bool {
        self.ahead.ended
    }

    pub(super) fn regain(&mut self, gain: f32) {
        if self.gain > 0. {
            let change = gain / self.gain;
            self.ahead
                .samples
                .iter_mut()
                .for_each(|sample| *sample *= change);
        }
        self.gain = gain;
    }
}
