use std::num::NonZero;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::time::Duration;

use rodio::source::SeekError;
use rodio::{ChannelCount, SampleRate, Source};

use crate::audition::{Audition, AuditionStage};
use crate::effects::{DeckStage, Effects, EffectsStage};
use crate::equalizer::{Equalizer, FilterStage, Limiter};
use crate::spectrum::{Analyzer, Probe, Spectrum, Tap};
use crate::speed::{Speed, SpeedStage};

pub const RAMP: Duration = Duration::from_millis(25);
/// How long the outputs keep feeding the meter after it was last read, in audio. A screen reads
/// it many times a second, so this only bounds how long a meter nobody reads still costs.
pub(crate) const METER_HOLD: Duration = Duration::from_secs(2);
/// The loudest sample an integer device takes: the largest `f32` below one, since one itself
/// overflows a 24-bit sample and wraps to the far end of the scale.
const FULL_SCALE: f32 = 1. - f32::EPSILON / 2.;
const LIFTING: Duration = Duration::from_millis(100);
#[derive(Clone)]
pub struct Volume(Arc<AtomicU32>);

impl Volume {
    pub fn new(gain: f32) -> Self {
        Self(Arc::new(AtomicU32::new(gain.to_bits())))
    }

    pub fn set(&self, gain: f32) {
        self.0.store(gain.to_bits(), Ordering::Relaxed);
    }

    fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }
}

/// The shared peak level after volume and the limiter and before clamping. Each read enables recording for
/// `METER_HOLD` of audio.
#[derive(Clone, Debug, Default)]
pub struct Meter(Arc<MeterState>);

#[derive(Debug, Default)]
struct MeterState {
    /// The loudest sample's bits, as `record` keeps them.
    peak: AtomicU32,
    /// How many times the meter was read, which every output watches to know it is wanted.
    reads: AtomicU32,
}

impl Meter {
    /// The loudest absolute sample recorded since the last call, as a linear amplitude, and a
    /// fresh start for the next one. The outputs record for `METER_HOLD` of audio after each
    /// call, so after a longer gap it holds only the start of it.
    pub fn take(&self) -> f32 {
        self.0.reads.fetch_add(1, Ordering::Relaxed);
        f32::from_bits(self.0.peak.swap(0, Ordering::Relaxed))
    }

    /// How many times the meter was read so far, which moves on with every read.
    fn reads(&self) -> u32 {
        self.0.reads.load(Ordering::Relaxed)
    }

    /// Keeps the largest finite amplitude. Non-negative floats and their bit patterns sort
    /// in the same order.
    fn record(&self, sample: f32) {
        let bits = sample.abs().to_bits();
        // A plain load first, since a new loudest sample is rare once the meter has warmed up.
        if sample.is_finite() && bits > self.0.peak.load(Ordering::Relaxed) {
            self.0.peak.fetch_max(bits, Ordering::Relaxed);
        }
    }
}

/// The rate, channel count and cue generation each chunk publishes as it yields its first sample.
/// Zero tells the chain to pass through queue silence without processing it.
#[derive(Clone, Default)]
pub(crate) struct PublishedFormat(Arc<Published>);

#[derive(Default)]
struct Published {
    word: AtomicU64,
    cuts: AtomicU32,
    paused: AtomicBool,
    unheard: AtomicU32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Format(u64);

impl Format {
    const LIVE: u16 = 1 << 15;

    fn new(rate: SampleRate, channels: ChannelCount, live: bool, born: u32) -> Self {
        let channels = channels.get() & !Self::LIVE
            | match live {
                true => Self::LIVE,
                false => 0,
            };
        Self(u64::from(born as u16) << 48 | u64::from(rate.get()) << 16 | u64::from(channels))
    }

    pub(crate) fn played(rate: u32, channels: u16) -> Self {
        Self(1 << 48 | u64::from(rate) << 16 | u64::from(channels & !Self::LIVE))
    }

    pub(crate) fn rate(self) -> u32 {
        (self.0 >> 16) as u32
    }

    pub(crate) fn channels(self) -> u16 {
        self.0 as u16 & !Self::LIVE
    }

    pub(crate) fn width(self) -> usize {
        usize::from(self.channels())
    }

    pub(crate) fn live(self) -> bool {
        self.0 as u16 & Self::LIVE != 0
    }

    pub(crate) fn continues(self, other: Self) -> bool {
        self.0 >> 48 == other.0 >> 48
    }
}

impl PublishedFormat {
    pub(crate) fn publish(&self, rate: SampleRate, channels: ChannelCount, live: bool, born: u32) {
        let format = Format::new(rate, channels, live, born);
        self.0.word.store(format.0, Ordering::Relaxed);
    }

    /// Marks the queue empty on the audio thread. The chain passes silence through until
    /// another chunk publishes its format.
    pub(crate) fn clear(&self) {
        self.0.word.store(0, Ordering::Relaxed);
    }

    fn read(&self) -> Format {
        Format(self.0.word.load(Ordering::Relaxed))
    }

    pub(crate) fn cut(&self) {
        self.0.cuts.fetch_add(1, Ordering::Release);
        self.0.unheard.store(0, Ordering::Relaxed);
    }

    pub(crate) fn cuts(&self) -> u32 {
        self.0.cuts.load(Ordering::Acquire)
    }

    pub(crate) fn pause(&self, paused: bool) {
        self.0.paused.store(paused, Ordering::Relaxed);
    }

    pub(crate) fn paused(&self) -> bool {
        self.0.paused.load(Ordering::Relaxed)
    }

    pub(crate) fn hold_back(&self, samples: u32) {
        self.0.unheard.store(samples, Ordering::Relaxed);
    }

    pub(crate) fn unheard(&self) -> u32 {
        self.0.unheard.load(Ordering::Relaxed)
    }
}

/// Which channel of its frame each sample a chain stage pulls belongs to, counted from the
/// format the playing chunk published. A change of format starts a new frame, and so does the
/// first chunk after the queue ran dry.
pub(crate) struct Frames {
    format: PublishedFormat,
    /// The word last read, so a change is noticed on the sample that brings it.
    seen: Format,
    /// The format and cue generation the stages last took up. A queue that runs dry and comes
    /// back in both keeps their state, so an underrun adds no click to its gap.
    taken: Format,
    channel: u16,
}

/// Where the sample just pulled sits in its frame.
pub(crate) struct Place {
    pub channel: u16,
    /// Whether this sample brought a format or cue generation other than the one last taken up,
    /// which the stage takes up before using it.
    pub changed: bool,
}

impl Frames {
    pub(crate) fn new(format: PublishedFormat) -> Self {
        Self {
            format,
            seen: Format::default(),
            taken: Format::default(),
            channel: 0,
        }
    }

    /// Pulls the next sample from `input` and places it in its frame. The place is `None` while
    /// no chunk has a format published, and the stage passes those samples through untouched.
    pub(crate) fn pull(
        &mut self,
        input: &mut impl Iterator<Item = f32>,
    ) -> Option<(f32, Option<Place>)> {
        let sample = input.next()?;
        // The chunk publishes during the pull, so the word is read after it.
        let word = self.format.read();
        if word != self.seen {
            self.seen = word;
            self.channel = 0;
        }
        let channels = self.channels();
        if channels == 0 {
            return Some((sample, None));
        }
        let changed = word != self.taken;
        self.taken = word;

        let channel = self.channel;
        self.channel += 1;
        if self.channel >= channels {
            self.channel = 0;
        }
        Some((sample, Some(Place { channel, changed })))
    }

    fn channels(&self) -> u16 {
        self.seen.channels()
    }

    pub(crate) fn format(&self) -> Format {
        self.seen
    }

    pub(crate) fn between(&self) -> bool {
        self.channel == 0
    }
}

/// What sits between the queue and the device: the analyzer listening ahead of the equalizer,
/// then the equalizer, the volume ramp and the limiter, with the spectrum tap and the meter
/// listening at the end. Every engine builds one and hands it to the output.
pub struct Chain {
    pub volume: Volume,
    /// Hears the music ahead of the equalizer for the equalizer screen, shared like `meter`.
    pub analyzer: Analyzer,
    pub speed: Speed,
    pub equalizer: Equalizer,
    pub effects: Effects,
    pub audition: Audition,
    pub spectrum: Spectrum,
    pub meter: Meter,
}

impl Chain {
    /// `source` run through the equalizer and then the volume ramp, with the spectrum tap at the
    /// end, ready for the mixer. Every chunk queued on `source` publishes into `format`, and
    /// `clamped` holds it within full scale, for a device whose integer samples would wrap.
    /// `rate` is what the device runs at, which every chunk is resampled to before it is queued.
    pub(crate) fn apply<S: Source>(
        &self,
        source: S,
        format: PublishedFormat,
        rate: u32,
        clamped: bool,
    ) -> Chained<S> {
        Chained::new(source, self, format, rate, clamped)
    }
}

struct Lift {
    value: f32,
    target: f32,
    step: f32,
    left: u32,
    frames: u32,
}

impl Lift {
    fn new() -> Self {
        Self {
            value: 1.,
            target: 1.,
            step: 1.,
            left: 0,
            frames: 1,
        }
    }

    fn settle(&mut self, target: f32, rate: u32) {
        self.value = target;
        self.target = target;
        self.left = 0;
        self.frames = (LIFTING.as_secs_f64() * f64::from(rate)).round().max(1.) as u32;
    }

    fn follow(&mut self, target: f32) {
        if target != self.target {
            self.target = target;
            self.left = self.frames;
            self.step = (target / self.value).powf(1. / self.frames as f32);
        }
        if self.left > 0 {
            self.left -= 1;
            self.value = match self.left {
                0 => self.target,
                _ => self.value * self.step,
            };
        }
    }
}

/// A player's queue run through its `Chain`: the probe hears it, the equalizer filters it, the
/// volume ramps it and the limiter holds it under full scale, then the tap and the meter hear it, and an integer device gets it held
/// within full scale. One frame count places every sample for all of them.
pub(crate) struct Chained<I> {
    input: I,
    speed: SpeedStage,
    probe: Probe,
    equalizer: FilterStage,
    effects: EffectsStage,
    deck: DeckStage,
    audition: AuditionStage,
    limiter: Limiter,
    volume: Volume,
    tap: Tap,
    /// Whether the tap hears the samples from before the gain. It is read once per frame so
    /// every channel of a frame agrees.
    unscaled: bool,
    lift: Lift,
    meter: Meter,
    /// Whether the frame under way feeds the meter, decided at its first sample.
    metering: bool,
    /// The meter's read count as last seen, and how many frames it is fed for since.
    meter_reads: u32,
    meter_left: u32,
    /// How many frames `METER_HOLD` lasts at the format playing.
    meter_hold: u32,
    /// Whether the output is held within full scale, for a device whose integer samples would
    /// wrap. The tap and the meter hear the sample before the clamp, so they still see the over.
    clamped: bool,
    /// The device's rate, reported while no chunk has played yet. rodio's empty queue reports a
    /// 48 kHz default, and the mixer then resamples the silence of a player that never plays,
    /// such as the idle local engine's, which takes a third of a core on a 44.1 kHz device.
    idle_rate: Option<SampleRate>,

    current: f32,
    target: f32,
    step: f32,
    frames_left: u32,
    ramp_frames: u32,
}

impl<I: Source> Chained<I> {
    fn new(input: I, chain: &Chain, format: PublishedFormat, rate: u32, clamped: bool) -> Self {
        let gain = chain.volume.get();
        Self {
            input,
            speed: SpeedStage::new(chain.speed.clone(), format, rate),
            probe: chain.analyzer.probe(),
            equalizer: FilterStage::new(chain.equalizer.clone()),
            effects: EffectsStage::new(chain.effects.clone()),
            deck: DeckStage::new(chain.effects.clone(), rate),
            audition: AuditionStage::new(chain.audition.clone()),
            limiter: Limiter::new(),
            volume: chain.volume.clone(),
            tap: chain.spectrum.attach(),
            unscaled: false,
            lift: Lift::new(),
            meter: chain.meter.clone(),
            metering: false,
            meter_reads: chain.meter.reads(),
            meter_left: 0,
            meter_hold: 0,
            clamped,
            idle_rate: SampleRate::new(rate),
            current: gain,
            target: gain,
            step: 0.0,
            frames_left: 0,
            ramp_frames: 1,
        }
    }

    #[cfg(test)]
    pub(crate) fn reduction(&self) -> f32 {
        self.limiter.reduction()
    }

    /// Takes up a new format. Every stage learns it, and the ramp keeps its length in time.
    fn resync(&mut self) {
        let rate = self.speed.rate();
        let channels = self.speed.channels();
        self.equalizer.set_format(rate, channels);
        self.effects.set_format(rate, channels);
        self.deck.set_format(rate, channels);
        self.audition.set_format(rate, channels);
        self.limiter.set_format(rate, channels);
        if self.equalizer.limiting() {
            self.limiter.start();
        }
        self.probe.format(rate, channels);
        self.tap.format(rate, channels);
        self.lift.settle(self.tap.lifted(), rate);
        self.ramp_frames = (RAMP.as_secs_f64() * rate as f64).round().max(1.0) as u32;
        self.frames_left = self.frames_left.min(self.ramp_frames);
        self.meter_hold = (METER_HOLD.as_secs_f64() * rate as f64) as u32;
        self.meter_left = self.meter_left.min(self.meter_hold);
    }

    /// Whether the frame starting now feeds the meter: for `METER_HOLD` after any read of it.
    fn metered(&mut self) -> bool {
        let reads = self.meter.reads();
        if reads != self.meter_reads {
            self.meter_reads = reads;
            self.meter_left = self.meter_hold;
        }
        let metered = self.meter_left > 0;
        self.meter_left = self.meter_left.saturating_sub(1);
        metered
    }
}

impl<I: Source> Iterator for Chained<I> {
    type Item = f32;

    fn next(&mut self) -> Option<Self::Item> {
        let (sample, place) = self.speed.pull(&mut self.input)?;
        let Some(place) = place else {
            return Some(sample);
        };

        if place.changed {
            self.resync();
        }
        if place.channel == 0 {
            self.lift.follow(self.tap.lifted());
        }
        let lift = self.lift.value;
        self.probe.hear(place.channel, sample * lift);
        if place.channel == 0 {
            self.equalizer.begin();
            self.effects.begin();
            self.deck.begin();
            self.audition.rest_ears(self.deck.active());
            self.audition.begin(self.effects.active());
            self.limiter.set(
                self.equalizer.limiting()
                    || self.effects.active()
                    || self.deck.active()
                    || self.speed.active()
                    || self.audition.sounding(),
            );
            self.unscaled = self.tap.begin();
            self.metering = self.metered();
            let requested = self.volume.get().max(0.0);

            if requested.to_bits() != self.target.to_bits() {
                self.target = requested;
                self.frames_left = self.ramp_frames;
                self.step = (self.target - self.current) / self.ramp_frames as f32;
            }

            if self.frames_left > 0 {
                self.current += self.step;
                self.frames_left -= 1;

                if self.frames_left == 0 {
                    self.current = self.target;
                }
            }
        }

        let channel = usize::from(place.channel);
        let equalized = self.equalizer.process(channel, sample);
        let shaped = match self.effects.active() {
            true => self.effects.process(channel, equalized * lift) / lift,
            false => self.effects.process(channel, equalized),
        };
        let shaped = match self.deck.active() {
            true => self.deck.process(channel, shaped * lift) / lift,
            false => {
                self.deck.hear(channel, shaped * lift);
                shaped
            }
        };
        let shaped = self.audition.process(channel, sample, shaped);
        let output = self.limiter.process(channel, shaped * self.current);
        let heard = match self.unscaled {
            true => shaped,
            false => output,
        };
        self.tap.push(place.channel, heard);
        if self.metering {
            self.meter.record(output);
        }

        Some(match self.clamped {
            true => output.clamp(-1., FULL_SCALE),
            false if self.equalizer.cutting() => output.clamp(-1., 1.),
            false => output,
        })
    }
}

impl<I: Source> Source for Chained<I> {
    fn current_span_len(&self) -> Option<usize> {
        self.speed.span().or_else(|| self.input.current_span_len())
    }

    fn channels(&self) -> NonZero<u16> {
        match NonZero::new(self.speed.channels()) {
            Some(channels) if self.speed.active() => channels,
            _ => self.input.channels(),
        }
    }

    fn sample_rate(&self) -> NonZero<u32> {
        match self.idle_rate {
            Some(rate) if self.speed.rate() == 0 => rate,
            _ => self.input.sample_rate(),
        }
    }

    fn total_duration(&self) -> Option<Duration> {
        self.input.total_duration()
    }

    fn try_seek(&mut self, position: Duration) -> Result<(), SeekError> {
        self.input.try_seek(position)?;
        self.speed.reset();
        self.equalizer.reset();
        self.effects.reset();
        self.deck.reset();
        self.audition.reset();
        Ok(())
    }
}

pub struct Trimmed<I> {
    input: I,
    head: u64,
    body: Option<u64>,
    emitted: u64,
    primed: bool,
    rate: u64,
    channels: u64,
}

impl<I: Source> Trimmed<I> {
    pub fn new(input: I, skip: Duration, take: Option<Duration>) -> Self {
        let rate = input.sample_rate().get() as u64;
        let channels = input.channels().get() as u64;

        Self {
            head: whole_frames(skip, rate, channels),
            body: take.map(|take| whole_frames(take, rate, channels)),
            emitted: 0,
            primed: false,
            rate,
            channels,
            input,
        }
    }

    fn offset(&self) -> Duration {
        self.playing_time(self.head)
    }

    /// How long `samples` play for.
    fn playing_time(&self, samples: u64) -> Duration {
        Duration::from_secs_f64(samples as f64 / (self.rate * self.channels) as f64)
    }
}

impl<I: Source> Iterator for Trimmed<I> {
    type Item = f32;

    fn next(&mut self) -> Option<Self::Item> {
        if !self.primed {
            self.primed = true;
            for _ in 0..self.head {
                self.input.next()?;
            }
        }
        if self.body.is_some_and(|body| self.emitted >= body) {
            return None;
        }

        let sample = self.input.next()?;
        self.emitted += 1;
        Some(sample)
    }
}

impl<I: Source> Source for Trimmed<I> {
    fn current_span_len(&self) -> Option<usize> {
        self.input.current_span_len()
    }

    fn channels(&self) -> NonZero<u16> {
        self.input.channels()
    }

    fn sample_rate(&self) -> NonZero<u32> {
        self.input.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        match self.body {
            Some(body) => Some(self.playing_time(body)),
            None => self
                .input
                .total_duration()
                .map(|whole| whole.saturating_sub(self.offset())),
        }
    }

    fn try_seek(&mut self, position: Duration) -> Result<(), SeekError> {
        self.input.try_seek(position + self.offset())?;
        self.primed = true;
        self.emitted = whole_frames(position, self.rate, self.channels);
        Ok(())
    }
}

/// The samples `span` covers at `rate` frames a second, rounded to whole frames, so a cut never
/// lands between the channels of one frame and swaps them for the rest of the track.
fn whole_frames(span: Duration, rate: u64, channels: u64) -> u64 {
    ((span.as_secs_f64() * rate as f64).round() as u64).saturating_mul(channels)
}

#[cfg(test)]
mod tests {
    use rodio::buffer::SamplesBuffer;

    use super::*;
    use crate::audition::{AuditionWriter, Pick};
    use crate::effects::{Dose, Effect, EffectsWriter, SILENT};
    use crate::equalizer::{Curve, EqualizerWriter};

    fn played(effects: &EffectsWriter, samples: &[f32]) -> Vec<f32> {
        played_through(effects, samples, Spectrum::new())
    }

    fn played_through(effects: &EffectsWriter, samples: &[f32], spectrum: Spectrum) -> Vec<f32> {
        chained(effects.reader(), Default::default(), samples, spectrum).collect()
    }

    fn chained(
        effects: Effects,
        audition: Audition,
        samples: &[f32],
        spectrum: Spectrum,
    ) -> Chained<SamplesBuffer> {
        let off = EqualizerWriter::new(false, false, Curve::bands(&[]));
        equalized(off.reader(), 1., effects, audition, samples, spectrum)
    }

    fn equalized(
        equalizer: Equalizer,
        volume: f32,
        effects: Effects,
        audition: Audition,
        samples: &[f32],
        spectrum: Spectrum,
    ) -> Chained<SamplesBuffer> {
        let chain = Chain {
            volume: Volume::new(volume),
            analyzer: Analyzer::default(),
            speed: Speed::default(),
            equalizer,
            effects,
            audition,
            spectrum,
            meter: Meter::default(),
        };
        let (rate, channels) = (NonZero::new(48_000).unwrap(), NonZero::new(2).unwrap());
        let format = PublishedFormat::default();
        format.publish(rate, channels, false, 1);
        let source = SamplesBuffer::new(channels, rate, samples);
        chain.apply(source, format, 48_000, false)
    }

    #[test]
    fn effects_reach_the_output_with_the_equalizer_off_and_never_clip() {
        let loud: Vec<f32> = (0..96_000)
            .map(|at| match at / 2 % 400 < 200 {
                true => 1.,
                false => -1.,
            })
            .collect();
        assert_eq!(played(&EffectsWriter::new(SILENT), &loud), loud);
        let every = EffectsWriter::new(SILENT.map(|_| Dose::new(true, 1.)));
        let shaped = played(&every, &loud);
        assert_ne!(shaped, loud);
        assert!(shaped.iter().all(|sample| sample.abs() <= 1.));
    }

    #[test]
    fn effects_do_not_hear_how_far_the_music_was_turned_down() {
        const DOWN: f32 = 0.125;
        let usual: Vec<f32> = (0..192_000)
            .map(|at| {
                let time = (at / 2) as f32 / 48_000.;
                let kick = (time * 345.).sin() * (-(time % 0.5) * 14.).exp();
                0.2 * kick + 0.05 * (time * (4_000. + (at % 2) as f32 * 700.)).sin()
            })
            .collect();
        let quiet: Vec<f32> = usual.iter().map(|sample| sample * DOWN).collect();
        for effect in Effect::ALL {
            let mut writer = EffectsWriter::new(SILENT);
            writer.set(effect, Dose::new(true, 1.));
            let turned_down = Spectrum::new();
            turned_down.set_lift(1. / DOWN);
            let loud = played(&writer, &usual);
            let soft = played_through(&writer, &quiet, turned_down);
            for (loud, soft) in loud.iter().zip(&soft) {
                assert!(
                    (loud * DOWN - soft).abs() < 1e-5,
                    "{effect:?}: {loud}, {soft}"
                );
            }
        }
    }

    fn steady(level: f32, frames: usize) -> Vec<f32> {
        (0..frames * 2)
            .map(|at| {
                let time = (at / 2) as f32 / 48_000.;
                level * ((time * 1_400.).sin() + 0.4 * (time * 5_200.).sin())
            })
            .collect()
    }

    #[test]
    fn turning_the_music_down_adds_no_click_to_an_effect() {
        const TURNED: usize = 48_123;
        let music = steady(0.05, 72_000);
        for effect in [Effect::NextDoor, Effect::Circling] {
            let mut writer = EffectsWriter::new(SILENT);
            writer.set(effect, Dose::new(true, 1.));
            let steepest = |lift: f32| {
                let spectrum = Spectrum::new();
                let mut chain = chained(
                    writer.reader(),
                    Default::default(),
                    &music,
                    spectrum.clone(),
                );
                let mut heard: Vec<f32> = chain.by_ref().take(TURNED * 2).collect();
                spectrum.set_lift(lift);
                heard.extend(chain);
                let left: Vec<f32> = heard[TURNED * 2 - 2..].iter().step_by(2).copied().collect();
                left.windows(2)
                    .fold(0f32, |most, near| most.max((near[1] - near[0]).abs()))
            };
            let (still, turned) = (steepest(1.), steepest(8.));
            assert!(turned < still * 2., "{effect:?}: {turned} over {still}");
        }
    }

    #[test]
    fn the_lift_moves_to_its_target_and_stays_there() {
        let mut lift = Lift::new();
        lift.settle(2., 1_000);
        lift.follow(2.);
        assert_eq!(lift.value, 2.);
        let mut last = lift.value;
        for _ in 0..100 {
            lift.follow(50.);
            assert!(lift.value > last && lift.value < last * 1.04);
            last = lift.value;
        }
        assert_eq!(lift.value, 50.);
        lift.settle(1., 1_000);
        assert_eq!(lift.value, 1.);
    }

    fn scratched(samples: &[f32], spectrum: Spectrum) -> Vec<f32> {
        let mut writer = EffectsWriter::new(SILENT);
        let mut chain = chained(writer.reader(), Default::default(), samples, spectrum);
        (0..samples.len())
            .map(|at| {
                match at / 2 {
                    24_000 if at % 2 == 0 => writer.grab_deck(),
                    72_000 if at % 2 == 0 => writer.release_deck(),
                    frame if frame % 480 == 0 => {
                        writer.move_deck((frame as f32 / 48_000. * 9.).sin() * 0.3);
                    }
                    _ => {}
                }
                chain.next().unwrap()
            })
            .collect()
    }

    #[test]
    fn a_scratch_does_not_hear_how_far_the_music_was_turned_down() {
        const DOWN: f32 = 0.125;
        let usual = steady(0.2, 120_000);
        let quiet: Vec<f32> = usual.iter().map(|sample| sample * DOWN).collect();
        let turned_down = Spectrum::new();
        turned_down.set_lift(1. / DOWN);
        let loud = scratched(&usual, Spectrum::new());
        let soft = scratched(&quiet, turned_down);
        assert_ne!(loud, usual);
        assert_eq!(loud[..48_000], usual[..48_000]);
        assert_eq!(loud[192_000..], usual[192_000..]);
        for (loud, soft) in loud.iter().zip(&soft) {
            assert!((loud * DOWN - soft).abs() < 1e-5, "{loud}, {soft}");
        }
    }

    #[test]
    fn a_slow_drag_is_not_turned_down_for_bass_nobody_hears() {
        let melody_after = |bass: f32| {
            let music: Vec<f32> = (0..288_000)
                .map(|at| {
                    let time = (at / 2) as f32 / 48_000.;
                    let hertz = |hz: f32| (std::f32::consts::TAU * (hz * time).fract()).sin();
                    bass * hertz(45.) + 0.1 * hertz(1_200.)
                })
                .collect();
            let mut writer = EffectsWriter::new(SILENT);
            let mut chain = chained(writer.reader(), Default::default(), &music, Spectrum::new());
            let heard: Vec<f32> = (0..music.len())
                .map(|at| {
                    match at {
                        96_000 => writer.grab_deck(),
                        _ if at > 96_000 && at % 960 == 0 => {
                            writer.move_deck((96_000. - at as f32) / 96_000. * 0.3);
                        }
                        _ => {}
                    }
                    chain.next().unwrap()
                })
                .collect();
            let left: Vec<f32> = heard[144_000..].iter().step_by(2).copied().collect();
            let steps = left.windows(5).map(|near| {
                let [a, b, c, d, e] = near else { return 0. };
                (a - 4. * b + 6. * c - 4. * d + e).powi(2)
            });
            steps.sum::<f32>()
        };
        let lost = 10. * (melody_after(3.) / melody_after(0.)).log10();
        assert!(lost > -4., "the melody lost {lost} dB");
    }

    #[test]
    fn a_scratch_leaves_compare_as_loud_as_it_was() {
        let music = steady(0.2, 288_000);
        let mut writer = EffectsWriter::new(SILENT);
        let mut audition = AuditionWriter::new();
        audition.set_armed(true);
        let mut chain = chained(writer.reader(), audition.reader(), &music, Spectrum::new());
        let heard: Vec<f32> = (0..music.len())
            .map(|at| {
                match at {
                    96_000 => writer.grab_deck(),
                    384_000 => writer.release_deck(),
                    432_000 => audition.choose(Pick::Dry),
                    _ => {}
                }
                chain.next().unwrap()
            })
            .collect();
        let power = |samples: &[f32]| samples.iter().map(|sample| sample * sample).sum::<f32>();
        assert_eq!(power(&heard[200_000..384_000]), 0.);
        let change = 10. * (power(&heard[440_000..]) / power(&music[440_000..])).log10();
        assert!(change.abs() < 0.2, "{change} dB");
    }

    #[test]
    fn comparing_a_loud_song_is_fair_and_never_clips() {
        const TURN: usize = 240_000;
        let music = steady(0.7, TURN);
        let boosted = EqualizerWriter::new(true, true, Curve::bands(&[6.; 10]));
        let heard = |volume: f32| {
            let mut audition = AuditionWriter::new();
            audition.set_armed(true);
            let mut chain = equalized(
                boosted.reader(),
                volume,
                Effects::default(),
                audition.reader(),
                &music,
                Spectrum::new(),
            );
            let mut heard: Vec<f32> = chain.by_ref().take(TURN).collect();
            audition.choose(Pick::Dry);
            heard.extend(chain);
            heard
        };
        let power = |samples: &[f32]| samples.iter().map(|sample| sample * sample).sum::<f32>();
        let quiet = heard(0.3);
        let usual = power(&quiet[TURN / 2..TURN]);
        let change = 10. * (power(&quiet[TURN + TURN / 2..]) / usual).log10();
        assert!(change.abs() < 0.5, "{change} dB");
        assert!(
            heard(1.)[4_800..]
                .iter()
                .all(|sample| sample.abs() <= FULL_SCALE)
        );
    }
}
