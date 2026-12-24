use super::kernel::Kernel;
use super::stretch::Stretcher;
use super::tape::Tape;
use super::{Ratios, STILL};
use crate::audio::Format;
use crate::equalizer::MAX_CHANNELS;

const BLOCK: usize = 256;
const USUAL_RATE: f64 = 48_000.;
const GLIDE: f64 = 0.035;
const SETTLED: f64 = 1e-5;
const TOGETHER: f64 = 1e-4;
const ALIGNING: usize = 1_024;
const CROSSING: f64 = 0.03;
const PATIENCE: f64 = 0.1;
const DRY_LOOKS: usize = 16;
const LISTENS: usize = 4;
const ROOM: usize = 61_440;

pub(super) type Frame = [f32; MAX_CHANNELS];

pub(super) enum Fed {
    Frame(Format, Frame),
    Dry,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Voice {
    Plain,
    Warming,
    Entering(usize),
    Stretched,
    Leaving(usize),
    Priming,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Supply {
    Enough,
    Waiting,
    Renewed,
    Spent,
}

#[derive(Clone, Copy, Default)]
struct Gap {
    from: i64,
    frames: i64,
}

pub(super) struct Motor {
    scale: usize,
    kernel: Kernel,
    stretcher: Stretcher,
    tape: Tape,
    format: Format,
    ratios: Ratios,
    voice: Voice,
    place: f64,
    along: f64,
    likeness: f32,
    gap: Gap,
    dry: bool,
    started: bool,
    settled_in: bool,
    waited: usize,
    aligning: Option<(f64, usize)>,
    closing: bool,
    hasty: bool,
    pending: Option<(Format, Frame)>,
    out: Vec<f32>,
    beside: Vec<Frame>,
    paces: Vec<f64>,
    held: u32,
}

impl Motor {
    pub(super) fn new(rate: u32, width: usize) -> Self {
        let scale = ((f64::from(rate) / USUAL_RATE).round() as usize).clamp(1, 4);
        Self {
            scale,
            kernel: Kernel::new(scale),
            stretcher: Stretcher::new(scale, width),
            tape: Tape::new(width, ROOM * scale),
            format: Format::default(),
            ratios: STILL,
            voice: Voice::Plain,
            place: 0.,
            along: 0.,
            likeness: 1.,
            gap: Gap::default(),
            dry: false,
            started: false,
            settled_in: false,
            waited: 0,
            aligning: None,
            closing: false,
            hasty: false,
            pending: None,
            out: Vec::with_capacity(BLOCK * scale * width),
            beside: Vec::with_capacity(BLOCK * scale),
            paces: Vec::with_capacity(BLOCK * scale),
            held: 0,
        }
    }

    pub(super) fn format(&self) -> Format {
        self.format
    }

    pub(super) fn out(&self) -> &[f32] {
        &self.out
    }

    pub(super) fn held(&self) -> u32 {
        self.held
    }

    pub(super) fn start(&mut self, format: Format, frame: Frame, ratios: Ratios) {
        self.pending = None;
        self.renew(format, frame, ratios);
    }

    pub(super) fn hurry(&mut self) {
        self.hasty = true;
    }

    fn renew(&mut self, format: Format, frame: Frame, ratios: Ratios) {
        let width = format.width();
        if width > self.stretcher.room() {
            self.stretcher = Stretcher::new(self.scale, width);
        }
        self.format = format;
        self.tape.restart(width, 0);
        self.ratios = ratios;
        self.place = 0.;
        self.along = 0.;
        self.gap = Gap::default();
        self.dry = false;
        self.started = false;
        self.settled_in = false;
        self.waited = 0;
        self.aligning = None;
        self.closing = false;
        self.hasty = false;
        self.voice = match ratios.tied() {
            true => Voice::Plain,
            false => {
                self.stretcher.attend(width, 0, ratios.pace(), 0);
                Voice::Priming
            }
        };
        self.put(&frame);
    }

    fn put(&mut self, frame: &Frame) {
        for sample in &frame[..self.format.width()] {
            self.tape.push(match sample.is_finite() {
                true => *sample,
                false => 0.,
            });
        }
    }

    pub(super) fn hush(&mut self) {
        self.out.clear();
        self.out
            .resize(BLOCK * self.scale * self.format.width(), 0.);
    }

    pub(super) fn turn(&mut self, wanted: Ratios, mut feed: impl FnMut() -> Fed) -> bool {
        loop {
            let target = match self.format.live() {
                true => STILL,
                false => wanted,
            };
            if self.place >= self.sounding_end() as f64 && (self.dry || self.closing) {
                match self.pending.take() {
                    Some((format, frame)) => {
                        self.renew(format, frame, self.ratios);
                        self.hasty = true;
                        continue;
                    }
                    None => {
                        self.held = 0;
                        return false;
                    }
                }
            }
            if self.pending.is_some() && self.place >= self.tape.end() as f64 {
                self.closing = true;
                continue;
            }
            match self.block(target, &mut feed) {
                Supply::Enough => return true,
                Supply::Spent => {}
                Supply::Waiting => {
                    self.waited += BLOCK * self.scale;
                    self.held = self.unheard();
                    self.hush();
                    return true;
                }
                Supply::Renewed => {
                    let Some((format, frame)) = self.pending.take() else {
                        return false;
                    };
                    let target = match format.live() {
                        true => STILL,
                        false => wanted,
                    };
                    self.renew(format, frame, target);
                }
            }
        }
    }

    fn sounding_end(&self) -> i64 {
        match self.gap.from + self.gap.frames == self.tape.end() && self.gap.frames > 0 {
            true => self.gap.from,
            false => self.tape.end(),
        }
    }

    fn unheard(&self) -> u32 {
        let end = self.tape.end();
        let from = self.place.ceil() as i64;
        let filled = (self.gap.from + self.gap.frames - self.gap.from.max(from)).max(0);
        let frames = (end - from - filled).max(0) as u32;
        frames * self.format.width() as u32
    }

    fn block(&mut self, target: Ratios, feed: &mut impl FnMut() -> Fed) -> Supply {
        let frames = BLOCK * self.scale;
        if self.voice == Voice::Priming {
            self.ratios = target;
            match self.prime(feed) {
                Supply::Enough => {}
                other => return other,
            }
        }
        let before = self.ratios;
        let after = self.steer(target);
        let frames = self.pace(before, after, target, frames);
        if frames == 0 {
            return Supply::Spent;
        }
        let travel: f64 = self.paces.iter().sum();
        let widest = before.pitch.max(after.pitch);
        let plain = !matches!(self.voice, Voice::Stretched);
        if plain && !self.closing {
            let until = (self.place + travel) as i64 + self.kernel.reach(widest) + 1;
            match self.fill(until, feed) {
                Supply::Enough => {}
                other => return other,
            }
        }
        if self.voice == Voice::Warming {
            match self.warm(feed) {
                Supply::Enough => {}
                other => return other,
            }
        }
        if matches!(
            self.voice,
            Voice::Entering(_) | Voice::Stretched | Voice::Leaving(_)
        ) {
            let until = (self.along + travel) as i64 + self.kernel.reach(widest) + 1;
            match self.stretch(until, after.pace(), feed) {
                Supply::Enough => {}
                other => return other,
            }
        }
        self.started = true;
        self.settled_in = true;
        self.held = self.unheard();
        self.ratios = after;
        self.render();
        self.tape
            .trim(self.place as i64 - self.stretcher.history() - 1);
        Supply::Enough
    }

    fn steer(&mut self, target: Ratios) -> Ratios {
        let now = self.ratios;
        if !self.settled_in {
            return now;
        }
        let share = 1. - (-(BLOCK as f64) / (GLIDE * USUAL_RATE)).exp();
        let toward = |from: f64, to: f64| match ((to - from) / to).abs() < SETTLED {
            true => to,
            false => from + (to - from) * share,
        };
        match self.voice {
            Voice::Plain if target.tied() => {
                let speed = toward(now.speed, target.speed);
                Ratios {
                    speed,
                    pitch: speed,
                }
            }
            Voice::Plain => {
                self.stretcher.attend(
                    self.format.width(),
                    self.place as i64,
                    1.,
                    self.tape.start(),
                );
                self.voice = Voice::Warming;
                now
            }
            Voice::Warming if target.tied() => {
                self.voice = Voice::Plain;
                now
            }
            Voice::Stretched => {
                let next = Ratios {
                    speed: toward(now.speed, target.speed),
                    pitch: toward(now.pitch, target.pitch),
                };
                if target.tied() && (next.pace() - 1.).abs() < TOGETHER {
                    self.voice = Voice::Leaving(0);
                    return Ratios {
                        speed: next.pitch,
                        ..next
                    };
                }
                next
            }
            Voice::Warming | Voice::Entering(_) | Voice::Leaving(_) | Voice::Priming => now,
        }
    }

    fn pace(&mut self, before: Ratios, after: Ratios, target: Ratios, frames: usize) -> usize {
        self.paces.clear();
        let resting =
            self.voice == Voice::Plain && target == STILL && before == STILL && after == STILL;
        if !resting {
            self.aligning = None;
            self.closing = false;
            let rise = (after.pitch - before.pitch) / frames as f64;
            let paces = (0..frames).map(|at| before.pitch + rise * (at + 1) as f64);
            self.paces.extend(paces);
            return frames;
        }
        let off = self.place.ceil() - self.place;
        if off > 0. && self.aligning.is_none() {
            self.aligning = Some((off / (ALIGNING * self.scale) as f64, ALIGNING * self.scale));
        }
        if let Some((nudge, left)) = &mut self.aligning {
            let count = frames.min(*left);
            self.paces.extend(std::iter::repeat_n(1. + *nudge, count));
            *left -= count;
            return count;
        }
        self.closing = true;
        let left = (self.tape.end() - self.place as i64).max(0) as usize;
        let count = frames.min(left);
        self.paces.extend(std::iter::repeat_n(1., count));
        count
    }

    fn fill(&mut self, until: i64, feed: &mut impl FnMut() -> Fed) -> Supply {
        let mut looks = 0;
        while self.tape.end() < until && self.pending.is_none() {
            match feed() {
                Fed::Frame(format, frame) if format == self.format => {
                    self.dry = false;
                    self.put(&frame);
                }
                Fed::Frame(format, frame) => {
                    self.pending = Some((format, frame));
                    if !format.continues(self.format) {
                        return Supply::Renewed;
                    }
                }
                Fed::Dry => {
                    let patient =
                        self.waited as f64 <= PATIENCE * f64::from(self.format.rate().max(1));
                    if !self.started && patient {
                        looks += 1;
                        match looks > DRY_LOOKS {
                            true => return Supply::Waiting,
                            false => continue,
                        }
                    }
                    self.dry = true;
                    self.pad();
                }
            }
        }
        Supply::Enough
    }

    fn pad(&mut self) {
        let end = self.tape.end();
        match self.gap.frames > 0 && self.gap.from + self.gap.frames == end {
            true => self.gap.frames += 1,
            false => {
                self.gap = Gap {
                    from: end,
                    frames: 1,
                }
            }
        }
        self.put(&[0.; MAX_CHANNELS]);
    }

    fn listen(
        &mut self,
        most: usize,
        place: i64,
        feed: &mut impl FnMut() -> Fed,
    ) -> Result<bool, Supply> {
        for _ in 0..most {
            if self.stretcher.attends(place) {
                return Ok(true);
            }
            match self.fill(self.stretcher.needs(), feed) {
                Supply::Enough => self.stretcher.listen(&self.tape),
                other => return Err(other),
            }
        }
        Ok(self.stretcher.attends(place))
    }

    fn prime(&mut self, feed: &mut impl FnMut() -> Fed) -> Supply {
        let most = match self.hasty {
            true => usize::MAX,
            false => LISTENS,
        };
        match self.listen(most, 0, feed) {
            Ok(true) => {}
            Ok(false) => return Supply::Waiting,
            Err(other) => return other,
        }
        self.stretcher
            .begin(self.format.width(), 0, self.ratios.pace());
        self.along = 0.;
        self.voice = Voice::Stretched;
        Supply::Enough
    }

    fn warm(&mut self, feed: &mut impl FnMut() -> Fed) -> Supply {
        let place = self.place.floor();
        match self.listen(LISTENS, place as i64, feed) {
            Ok(true) => {}
            Ok(false) => return Supply::Enough,
            Err(other) => return other,
        }
        self.stretcher.begin(self.format.width(), place as i64, 1.);
        self.along = self.place - place;
        self.voice = Voice::Entering(0);
        Supply::Enough
    }

    fn stretch(&mut self, until: i64, pace: f64, feed: &mut impl FnMut() -> Fed) -> Supply {
        while self.stretcher.ready() < until {
            while self.stretcher.waits(pace) {
                match self.fill(self.stretcher.needs(), feed) {
                    Supply::Enough => self.stretcher.listen(&self.tape),
                    other => return other,
                }
            }
            let heard = self.along as i64 - self.kernel.reach(2.);
            self.stretcher.step(&self.tape, pace, heard);
        }
        if self.stretcher.waits(pace) {
            match self.fill(self.stretcher.needs(), feed) {
                Supply::Enough => self.stretcher.listen(&self.tape),
                other => return other,
            }
        }
        Supply::Enough
    }

    fn render(&mut self) {
        let width = self.format.width();
        self.out.clear();
        match self.voice {
            Voice::Plain | Voice::Warming | Voice::Priming => {
                for pace in &self.paces {
                    let heard = self.kernel.read(&self.tape, self.place, *pace);
                    self.out.extend_from_slice(&heard[..width]);
                    self.place += pace;
                }
                if self.aligning.is_some_and(|(_, left)| left == 0) {
                    self.aligning = None;
                    self.place = self.place.round();
                }
            }
            Voice::Stretched => {
                for pace in &self.paces {
                    let heard = self.kernel.read(self.stretcher.out(), self.along, *pace);
                    self.out.extend_from_slice(&heard[..width]);
                    self.along += pace;
                }
                self.place = self.stretcher.position(self.along);
            }
            Voice::Entering(done) => {
                self.cross(done, true);
                let done = done + self.paces.len();
                self.voice = match done >= self.crossing() {
                    true => Voice::Stretched,
                    false => Voice::Entering(done),
                };
            }
            Voice::Leaving(done) => {
                self.cross(done, false);
                let done = done + self.paces.len();
                self.voice = match done >= self.crossing() {
                    true => Voice::Plain,
                    false => Voice::Leaving(done),
                };
            }
        }
    }

    fn crossing(&self) -> usize {
        (CROSSING * f64::from(self.format.rate())) as usize
    }

    fn cross(&mut self, done: usize, entering: bool) {
        let width = self.format.width();
        self.beside.clear();
        let (mut both, mut ours, mut theirs) = (0f32, 0f32, 0f32);
        for pace in &self.paces {
            let plain = self.kernel.read(&self.tape, self.place, *pace);
            let stretched = self.kernel.read(self.stretcher.out(), self.along, *pace);
            for (a, b) in plain[..width].iter().zip(&stretched[..width]) {
                both += a * b;
                ours += a * a;
                theirs += b * b;
            }
            self.out.extend_from_slice(&plain[..width]);
            self.beside.push(stretched);
            self.place += pace;
            self.along += pace;
        }
        if done == 0 {
            self.likeness = match ours * theirs > 0. {
                true => (both / (ours * theirs).sqrt()).clamp(0., 1.),
                false => 1.,
            };
        }
        let whole = self.crossing() as f32;
        for (at, (plain, stretched)) in self
            .out
            .chunks_exact_mut(width)
            .zip(&self.beside)
            .enumerate()
        {
            let along = ((done + at + 1) as f32 / whole).min(1.);
            let eased = along * along * (3. - 2. * along);
            let share = match entering {
                true => eased,
                false => 1. - eased,
            };
            let rest = 1. - share;
            let level =
                1. / (share * share + rest * rest + 2. * share * rest * self.likeness).sqrt();
            for (plain, stretched) in plain.iter_mut().zip(stretched) {
                *plain = (*plain * rest + stretched * share) * level;
            }
        }
    }
}
