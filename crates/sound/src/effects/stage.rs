use std::time::Duration;

use super::knob::Knob;
use super::parts::{Frame, Glide, Sounding, blend, calm};
use super::shared::Effects;
use super::{COUNT, Effect};
use crate::equalizer::MAX_CHANNELS;

const RAMP: Duration = Duration::from_millis(40);
const ENTRY: Duration = Duration::from_millis(10);

pub(crate) struct EffectsStage {
    reader: Effects,
    seen: u32,
    width: usize,
    ramp: u32,
    entry: f32,
    voices: [Voice; COUNT],
    knob: Knob,
    active: bool,
    primed: bool,
    mix: f32,
    incoming: Frame,
    outgoing: Frame,
}

struct Voice {
    effect: Effect,
    sound: Box<dyn Sounding>,
    presence: Glide,
    strength: Glide,
    waiting: u32,
    used: bool,
}

impl EffectsStage {
    pub(crate) fn new(reader: Effects) -> Self {
        Self {
            seen: reader.version(),
            reader,
            width: 0,
            ramp: 1,
            entry: 1.,
            voices: Effect::IN_ORDER.map(Voice::new),
            knob: Knob::new(),
            active: false,
            primed: false,
            mix: 0.,
            incoming: [0.; 2],
            outgoing: [0.; 2],
        }
    }

    pub(crate) fn set_format(&mut self, rate: u32, channels: u16) {
        self.width = match usize::from(channels) {
            channels @ 1..=MAX_CHANNELS => channels.min(2),
            _ => 0,
        };
        let rate = rate.max(1) as f32;
        self.ramp = (RAMP.as_secs_f32() * rate).round().max(1.) as u32;
        self.entry = (1. / (ENTRY.as_secs_f32() * rate)).min(1.);
        self.seen = self.reader.version();
        self.active = false;
        for voice in &mut self.voices {
            voice.sound.pace(self.reader.turn());
            let amount = amount(&self.reader, voice.effect, self.width);
            voice.settle(rate, amount);
            self.active |= amount > 0.;
        }
        self.knob.settle(rate, place(&self.reader, self.width).0);
        self.active |= self.knob.turned();
        self.mix = f32::from(u8::from(self.active));
        self.primed = self.active;
        self.incoming = [0.; 2];
        self.outgoing = [0.; 2];
    }

    pub(crate) fn begin(&mut self) {
        let version = self.reader.version();
        if version != self.seen {
            self.seen = version;
            for voice in &mut self.voices {
                voice.sound.pace(self.reader.turn());
                let amount = amount(&self.reader, voice.effect, self.width);
                voice.aim(amount, self.ramp);
                self.active |= amount > 0.;
            }
            let (place, returning) = place(&self.reader, self.width);
            self.knob.aim(place, returning);
            self.active |= self.knob.turned();
        }
        if !self.active {
            return;
        }
        let sounding = self
            .voices
            .iter_mut()
            .fold(false, |sounding, voice| voice.advance() | sounding);
        let sounding = self.knob.advance() | sounding;
        self.mix = match (sounding, self.primed) {
            (true, true) => (self.mix + self.entry).min(1.),
            (true, false) => self.mix,
            (false, _) => (self.mix - self.entry).max(0.),
        };
        if !sounding && self.mix == 0. {
            self.active = false;
            self.primed = false;
            self.outgoing = [0.; 2];
        }
    }

    pub(crate) fn active(&self) -> bool {
        self.active
    }

    #[inline]
    pub(crate) fn process(&mut self, channel: usize, sample: f32) -> f32 {
        if !self.active || channel >= self.width {
            return sample;
        }
        self.incoming[channel] = sample;
        let output = match self.mix {
            1. => self.outgoing[channel],
            mix => blend(sample, self.outgoing[channel], mix),
        };
        if channel + 1 == self.width {
            self.outgoing = self.run();
            self.primed = true;
        }
        output
    }

    pub(crate) fn reset(&mut self) {
        for voice in &mut self.voices {
            voice.forget();
        }
        self.knob.forget();
        self.outgoing = [0.; 2];
    }

    fn run(&mut self) -> Frame {
        let mono = self.width == 1;
        let heard = match mono {
            true => [self.incoming[0]; 2],
            false => self.incoming,
        };
        let shaped = self
            .voices
            .iter_mut()
            .fold(heard, |frame, voice| voice.run(frame));
        let [left, right] = self.knob.run(shaped);
        match mono {
            true => [(left + right) / 2., 0.],
            false => [left, right],
        }
    }
}

fn amount(reader: &Effects, effect: Effect, width: usize) -> f32 {
    match width {
        0 => 0.,
        1 if effect.needs_stereo() => 0.,
        _ => reader.amount(effect),
    }
}

fn place(reader: &Effects, width: usize) -> (f32, bool) {
    match width {
        0 => (0., false),
        _ => reader.knob(),
    }
}

impl Voice {
    fn new(effect: Effect) -> Self {
        Self {
            effect,
            sound: effect.sound(),
            presence: Glide::at(0.),
            strength: Glide::at(0.),
            waiting: 0,
            used: false,
        }
    }

    fn settle(&mut self, rate: f32, amount: f32) {
        self.forget();
        self.sound.set_rate(rate);
        self.sound.tune(amount);
        self.waiting = 0;
        self.strength = Glide::at(amount);
        self.presence = Glide::at(f32::from(u8::from(amount > 0.)));
    }

    fn aim(&mut self, amount: f32, steps: u32) {
        if amount <= 0. {
            self.waiting = 0;
            self.presence.aim(0., steps);
            return;
        }
        match self.presence.rests_at(0.) {
            true => {
                self.strength = Glide::at(amount);
                self.sound.tune(amount);
                self.waiting = self.sound.lead();
            }
            false => self.strength.aim(amount, steps),
        }
        self.presence.aim(1., steps);
    }

    fn advance(&mut self) -> bool {
        match self.waiting {
            0 => _ = self.presence.advance(),
            _ => self.waiting -= 1,
        }
        if self.strength.advance() {
            self.sound.tune(self.strength.value());
        }
        let sounding = !self.presence.rests_at(0.);
        if !sounding {
            self.forget();
        }
        sounding
    }

    #[inline]
    fn run(&mut self, frame: Frame) -> Frame {
        let presence = self.presence.value();
        if presence == 0. && self.waiting == 0 {
            return frame;
        }
        self.used = true;
        let [left, right] = self.sound.process(frame.map(calm));
        match presence {
            1. => [left, right],
            _ => [
                blend(frame[0], left, presence),
                blend(frame[1], right, presence),
            ],
        }
    }

    fn forget(&mut self) {
        if self.used {
            self.used = false;
            self.sound.reset();
        }
    }
}
