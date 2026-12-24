use std::f64::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ending {
    Cut,
    FadeOut(f64),
    Silence(f64),
}

#[derive(Clone, Copy, Debug)]
pub struct Song {
    pub bpm: f64,
    pub seconds: f64,
    pub rate: u32,
    pub root: f64,
    pub chords: [i32; 4],
    pub pickup: f64,
    pub swing: f64,
    pub wander: f64,
    pub drums: f64,
    pub tune: f64,
    pub drumless_bars: usize,
    pub ending: Ending,
    pub seed: u64,
}

impl Default for Song {
    fn default() -> Self {
        Self {
            bpm: 120.,
            seconds: 60.,
            rate: 44_100,
            root: 220.,
            chords: [0, -4, 3, -2],
            pickup: 0.,
            swing: 0.,
            wander: 0.,
            drums: 1.,
            tune: 1.,
            drumless_bars: 0,
            ending: Ending::Cut,
            seed: 7,
        }
    }
}

pub struct Noise(u64);

impl Noise {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }

    pub fn sample(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 52) as f64 - 1.
    }
}

impl Song {
    pub fn beats(&self) -> Vec<f64> {
        let mut noise = Noise::new(self.seed ^ 0xbea7);
        let mut at = self.pickup;
        let mut period = 60. / self.bpm;
        let mut beats = Vec::new();
        while at < self.seconds {
            beats.push(at);
            period = (period * (1. + noise.sample() * self.wander)).clamp(0.2, 2.);
            at += period;
        }
        beats
    }

    pub fn play(&self) -> Vec<f32> {
        let rate = f64::from(self.rate);
        let frames = (self.seconds * rate) as usize;
        let mut stereo = vec![0f64; frames * 2];
        let mut noise = Noise::new(self.seed);
        let beats = self.beats();
        for (index, &at) in beats.iter().enumerate() {
            let next = beats.get(index + 1).copied();
            let length = next.unwrap_or(at + 60. / self.bpm) - at;
            let bar = index / 4;
            let beat = index % 4;
            let shift = self.chords[bar % 4];
            let note = |semitones: i32| self.root * 2f64.powf(f64::from(semitones + shift) / 12.);
            if self.drums > 0. && bar >= self.drumless_bars {
                self.kick(&mut stereo, at);
                if beat % 2 == 1 {
                    self.burst(&mut stereo, at, 0.16, 0.24, 0.35, &mut noise);
                }
                self.burst(&mut stereo, at, 0.03, 0.09, 0.95, &mut noise);
                let off = at + length * (0.5 + self.swing);
                self.burst(&mut stereo, off, 0.05, 0.13, 0.95, &mut noise);
            }
            for half in 0..2 {
                let start = at + length * 0.5 * f64::from(half);
                self.tone(&mut stereo, start, length * 0.45, note(0) / 4., 0.2, 0.);
            }
            if beat == 0 {
                let ring = length * 4.;
                for (semitones, pan) in [(0, -0.4), (4, 0.4), (7, 0.)] {
                    self.tone(&mut stereo, at, ring, note(semitones), 0.09, pan);
                }
            }
            let melody = [12, 16, 19, 16, 14, 12, 7, 11][(index * 5 + bar) % 8];
            self.tone(&mut stereo, at, length * 0.8, note(melody), 0.07, 0.2);
        }
        self.finish(&mut stereo);
        stereo.into_iter().map(|sample| sample as f32).collect()
    }

    fn finish(&self, stereo: &mut [f64]) {
        let rate = f64::from(self.rate);
        for (frame, pair) in stereo.chunks_mut(2).enumerate() {
            let left = self.seconds - frame as f64 / rate;
            let level = match self.ending {
                Ending::Cut => 1.,
                Ending::FadeOut(length) => (left / length).clamp(0., 1.).powi(2),
                Ending::Silence(length) => f64::from(u8::from(left > length)),
            };
            pair.iter_mut()
                .for_each(|sample| *sample = (*sample * level).clamp(-1., 1.));
        }
    }

    fn lay(
        &self,
        stereo: &mut [f64],
        at: f64,
        length: f64,
        mut sound: impl FnMut(f64) -> [f64; 2],
    ) {
        let rate = f64::from(self.rate);
        let first = (at * rate).ceil().max(0.) as usize;
        let count = (length * rate) as usize;
        for (index, pair) in stereo.chunks_mut(2).skip(first).take(count).enumerate() {
            let [left, right] = sound((first + index) as f64 / rate - at);
            pair[0] += left;
            pair[1] += right;
        }
    }

    fn kick(&self, stereo: &mut [f64], at: f64) {
        let level = 0.5 * self.drums;
        self.lay(stereo, at, 0.22, |time| {
            let phase = TAU * (48. * time + 9. * (1. - (-time * 40.).exp()));
            [phase.sin() * level * (-time * 18.).exp(); 2]
        });
    }

    fn burst(
        &self,
        stereo: &mut [f64],
        at: f64,
        length: f64,
        level: f64,
        bright: f64,
        noise: &mut Noise,
    ) {
        let mut before = 0.;
        let level = level * self.drums;
        self.lay(stereo, at, length, |time| {
            let sample = noise.sample();
            let shaped = sample - before * bright;
            before = sample;
            [shaped * level * (-time * 5. / length).exp(); 2]
        });
    }

    fn tone(&self, stereo: &mut [f64], at: f64, length: f64, pitch: f64, level: f64, pan: f64) {
        let level = level * self.tune;
        self.lay(stereo, at, length, |time| {
            let shape = (time / 0.01).min((length - time) / 0.02).clamp(0., 1.);
            let wave = (TAU * pitch * time).sin()
                + 0.4 * (TAU * pitch * 2. * time).sin()
                + 0.2 * (TAU * pitch * 3. * time).sin();
            let sample = wave * level * shape * (0.5 + 0.5 * (-time * 2.).exp());
            [sample * (1. - pan), sample * (1. + pan)]
        });
    }
}
