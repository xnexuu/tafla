use std::sync::Arc;

use rodio::Source;

use super::Speed;
use super::motor::{Fed, Frame, Motor};
use super::shared::Garage;
use crate::audio::{Format, Frames, Place, PublishedFormat};
use crate::equalizer::MAX_CHANNELS;

pub(crate) struct SpeedStage {
    reader: Speed,
    line: PublishedFormat,
    frames: Frames,
    garage: Arc<Garage>,
    motor: Option<Box<Motor>>,
    active: bool,
    at: usize,
    told: Format,
    cuts: u32,
    dry: bool,
    width: usize,
}

impl SpeedStage {
    pub(crate) fn new(reader: Speed, line: PublishedFormat, rate: u32) -> Self {
        Self {
            garage: reader.garage(rate),
            reader,
            frames: Frames::new(line.clone()),
            cuts: line.cuts(),
            line,
            motor: None,
            active: false,
            at: 0,
            told: Format::default(),
            dry: true,
            width: 1,
        }
    }

    pub(crate) fn active(&self) -> bool {
        self.active
    }

    pub(crate) fn rate(&self) -> u32 {
        self.format().rate()
    }

    pub(crate) fn channels(&self) -> u16 {
        self.format().channels()
    }

    fn format(&self) -> Format {
        match &self.motor {
            Some(motor) if self.active => motor.format(),
            _ => self.frames.format(),
        }
    }

    pub(crate) fn span(&self) -> Option<usize> {
        match &self.motor {
            Some(motor) if self.active => Some(motor.out().len() - self.at),
            _ => None,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.active = false;
        self.line.hold_back(0);
    }

    #[inline]
    pub(crate) fn pull(&mut self, input: &mut impl Source) -> Option<(f32, Option<Place>)> {
        if self.active {
            return self.play(input);
        }
        if self.frames.between() && self.reader.engaged() {
            return self.engage(input);
        }
        let pulled = self.frames.pull(input)?;
        self.dry = pulled.1.is_none();
        Some(pulled)
    }

    fn play(&mut self, input: &mut impl Source) -> Option<(f32, Option<Place>)> {
        let motor = self.motor.as_ref()?;
        let format = motor.format();
        let sample = motor.out()[self.at];
        let place = Place {
            channel: (self.at % format.width()) as u16,
            changed: format != self.told,
        };
        self.told = format;
        self.at += 1;
        if self.at == motor.out().len() {
            self.prepare(input);
        }
        Some((sample, Some(place)))
    }

    fn prepare(&mut self, input: &mut impl Source) {
        self.at = 0;
        let Some(motor) = self.motor.as_mut() else {
            return;
        };
        let cuts = self.line.cuts();
        if cuts != self.cuts {
            self.cuts = cuts;
            self.dry = true;
            self.reset();
            return;
        }
        if self.line.paused() {
            motor.hush();
            return;
        }
        let (frames, width) = (&mut self.frames, &mut self.width);
        self.active = motor.turn(self.reader.ratios(), || next(frames, input, width));
        self.dry = !self.active && self.frames.format() == Format::default();
        self.line.hold_back(motor.held());
    }

    #[cold]
    fn engage(&mut self, input: &mut impl Source) -> Option<(f32, Option<Place>)> {
        let first = self.frames.pull(input)?;
        let (sample, Some(place)) = &first else {
            self.dry = true;
            return Some(first);
        };
        let format = self.frames.format();
        let width = format.width();
        let boundary = input
            .current_span_len()
            .is_none_or(|left| left < width.max(2));
        if self.motor.is_none() {
            self.motor = self.garage.take();
        }
        let ready = boundary || self.dry || place.changed;
        if format.live() || width > MAX_CHANNELS || !ready || self.motor.is_none() {
            self.dry = false;
            return Some(first);
        }
        let mut frame: Frame = [0.; MAX_CHANNELS];
        frame[0] = *sample;
        for slot in &mut frame[1..width] {
            *slot = self.frames.pull(input)?.0;
        }
        let wanted = self.reader.ratios();
        let ratios = match self.dry || place.changed {
            true => wanted,
            false => super::STILL,
        };
        self.told = match place.changed {
            true => Format::default(),
            false => format,
        };
        self.dry = false;
        self.cuts = self.line.cuts();
        if let Some(motor) = self.motor.as_mut() {
            motor.start(format, frame, ratios);
        }
        self.active = true;
        self.prepare(input);
        match self.active {
            true => self.play(input),
            false => Some((
                frame[0],
                Some(Place {
                    channel: 0,
                    changed: place.changed,
                }),
            )),
        }
    }
}

fn next(frames: &mut Frames, input: &mut impl Source, width: &mut usize) -> Fed {
    let mut frame: Frame = [0.; MAX_CHANNELS];
    *width = match frames.format().width() {
        0 => *width,
        width => width,
    };
    let Some((sample, Some(_))) = frames.pull(input) else {
        for _ in 1..*width {
            frames.pull(input);
        }
        return Fed::Dry;
    };
    frame[0] = sample;
    let format = frames.format();
    for slot in frame.iter_mut().take(format.width()).skip(1) {
        match frames.pull(input) {
            Some((sample, _)) => *slot = sample,
            None => return Fed::Dry,
        }
    }
    Fed::Frame(format, frame)
}
