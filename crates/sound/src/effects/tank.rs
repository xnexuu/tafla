use super::parts::{Frame, Line, Orbit, calm, frames, settling};

const LINES: usize = 8;
const DIFFUSERS: usize = 4;
const DIFFUSION: f32 = 0.65;
const OFFSET: f32 = 1.09;
const FEED: f32 = 0.5;
const HADAMARD: f32 = std::f32::consts::FRAC_1_SQRT_2 / 2.;
const WANDERS: [f64; LINES / 2] = [0.31, 0.47, 0.61, 0.83];

pub(super) struct Room {
    pub lines: [f32; LINES],
    pub diffusers: [f32; DIFFUSERS],
    pub ahead: f32,
    pub decay: f32,
    pub brightness: f32,
    pub wander: f32,
}

pub(super) struct Tank {
    room: &'static Room,
    ahead: [Line; 2],
    ahead_frames: usize,
    diffusers: [[Diffuser; DIFFUSERS]; 2],
    lines: [Line; LINES],
    lengths: [f32; LINES],
    kept: [f32; LINES],
    shaded: [f32; LINES],
    pull: f32,
    wanders: [Orbit; LINES / 2],
    wander: f32,
    level: f32,
}

struct Diffuser {
    line: Line,
    frames: usize,
}

impl Tank {
    pub(super) fn new(room: &'static Room) -> Self {
        Self {
            room,
            ahead: std::array::from_fn(|_| Line::new(room.ahead)),
            ahead_frames: 1,
            diffusers: std::array::from_fn(|_| {
                std::array::from_fn(|index| Diffuser {
                    line: Line::new(diffuser_reach(room, index)),
                    frames: 1,
                })
            }),
            lines: std::array::from_fn(|index| Line::new(line_reach(room, index))),
            lengths: [2.; LINES],
            kept: [0.; LINES],
            shaded: [0.; LINES],
            pull: 1.,
            wanders: std::array::from_fn(|_| Orbit::new()),
            wander: 0.,
            level: 0.,
        }
    }

    pub(super) fn set_rate(&mut self, rate: f32) {
        let room = self.room;
        self.ahead_frames = (frames(room.ahead, rate) as usize).max(1);
        for line in &mut self.ahead {
            line.fit(room.ahead, rate);
        }
        for (channel, diffusers) in self.diffusers.iter_mut().enumerate() {
            for (index, diffuser) in diffusers.iter_mut().enumerate() {
                let length = room.diffusers[index] * OFFSET.powi(channel as i32);
                diffuser.frames = prime_from(frames(length, rate) as usize);
                diffuser.line.fit(diffuser_reach(room, index), rate);
            }
        }
        let mut lost = 0.;
        for (index, line) in self.lines.iter_mut().enumerate() {
            let length = prime_from(frames(room.lines[index], rate) as usize) as f32;
            let kept = 10f32.powf(-3. * length / (room.decay * rate));
            self.lengths[index] = length;
            self.kept[index] = kept * HADAMARD;
            lost += (1. - kept * kept) / LINES as f32;
            line.fit(line_reach(room, index), rate);
        }
        self.level = lost.sqrt();
        self.pull = settling(1. / (std::f32::consts::TAU * room.brightness), rate);
        self.wander = frames(room.wander, rate);
        for (orbit, frequency) in self.wanders.iter_mut().zip(WANDERS) {
            orbit.tune(frequency, rate);
        }
    }

    #[inline]
    pub(super) fn process(&mut self, frame: Frame) -> Frame {
        let mut fed = [0.; 2];
        for (channel, sample) in frame.into_iter().enumerate() {
            let line = &mut self.ahead[channel];
            let mut sound = line.ago(self.ahead_frames);
            line.push(sample);
            for diffuser in &mut self.diffusers[channel] {
                sound = diffuser.process(sound);
            }
            fed[channel] = sound * FEED;
        }

        let mut heard = [0.; LINES];
        for (pair, orbit) in self.wanders.iter_mut().enumerate() {
            let (sin, cos) = orbit.turn();
            for (index, sway) in [(pair * 2, sin), (pair * 2 + 1, cos)] {
                let length = self.lengths[index] + sway * self.wander;
                let sound = self.lines[index].between(length);
                let shaded = self.shaded[index];
                self.shaded[index] = calm(shaded + (sound - shaded) * self.pull);
                heard[index] = self.shaded[index];
            }
        }

        let mixed = hadamard(heard);
        for (index, line) in self.lines.iter_mut().enumerate() {
            line.push(fed[index & 1] + mixed[index] * self.kept[index]);
        }
        [
            (heard[0] - heard[2] + heard[4] - heard[6]) * self.level,
            (heard[1] - heard[3] + heard[5] - heard[7]) * self.level,
        ]
    }

    pub(super) fn reset(&mut self) {
        let diffusers = self.diffusers.iter_mut().flatten();
        for line in self
            .ahead
            .iter_mut()
            .chain(&mut self.lines)
            .chain(diffusers.map(|diffuser| &mut diffuser.line))
        {
            line.clear();
        }
        self.shaded = [0.; LINES];
    }
}

impl Diffuser {
    #[inline]
    fn process(&mut self, sample: f32) -> f32 {
        let past = self.line.ago(self.frames);
        let kept = sample - past * DIFFUSION;
        self.line.push(kept);
        past + kept * DIFFUSION
    }
}

fn line_reach(room: &Room, index: usize) -> f32 {
    room.lines[index] * OFFSET + room.wander
}

fn diffuser_reach(room: &Room, index: usize) -> f32 {
    room.diffusers[index] * OFFSET * OFFSET
}

#[inline]
fn hadamard(mut x: [f32; LINES]) -> [f32; LINES] {
    let mut span = 1;
    while span < LINES {
        for index in 0..LINES {
            if index & span == 0 {
                let (a, b) = (x[index], x[index | span]);
                x[index] = a + b;
                x[index | span] = a - b;
            }
        }
        span *= 2;
    }
    x
}

fn prime_from(start: usize) -> usize {
    (start.max(3)..)
        .find(|&number| {
            (2..)
                .take_while(|divisor| divisor * divisor <= number)
                .all(|divisor| !number.is_multiple_of(divisor))
        })
        .unwrap_or(start)
}
