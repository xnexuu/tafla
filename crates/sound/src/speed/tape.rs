pub(super) struct Tape {
    samples: Vec<f32>,
    width: usize,
    from: i64,
}

impl Tape {
    pub(super) fn new(width: usize, room: usize) -> Self {
        Self {
            samples: Vec::with_capacity(width * room),
            width,
            from: 0,
        }
    }

    pub(super) fn restart(&mut self, width: usize, from: i64) {
        self.samples.clear();
        self.width = width;
        self.from = from;
    }

    pub(super) fn width(&self) -> usize {
        self.width
    }

    pub(super) fn start(&self) -> i64 {
        self.from
    }

    pub(super) fn end(&self) -> i64 {
        self.from + (self.samples.len() / self.width) as i64
    }

    pub(super) fn push(&mut self, sample: f32) {
        self.samples.push(sample);
    }

    pub(super) fn reach(&mut self, end: i64) {
        let frames = usize::try_from(end - self.from).unwrap_or_default();
        if frames * self.width > self.samples.len() {
            self.samples.resize(frames * self.width, 0.);
        }
    }

    pub(super) fn trim(&mut self, before: i64) {
        let gone = usize::try_from(before.min(self.end()) - self.from).unwrap_or_default();
        if gone * self.width * 2 > self.samples.len() {
            let left = self.samples.len() - gone * self.width;
            self.samples.copy_within(gone * self.width.., 0);
            self.samples.truncate(left);
            self.from += gone as i64;
        }
    }

    #[inline]
    pub(super) fn get(&self, frame: i64, channel: usize) -> f32 {
        usize::try_from(frame - self.from)
            .ok()
            .and_then(|frame| self.samples.get(frame * self.width + channel))
            .copied()
            .unwrap_or_default()
    }

    pub(super) fn add(&mut self, frame: i64, channel: usize, sample: f32) {
        if let Some(held) = usize::try_from(frame - self.from)
            .ok()
            .and_then(|frame| self.samples.get_mut(frame * self.width + channel))
        {
            *held += sample;
        }
    }

    pub(super) fn span(&self, first: i64, frames: usize) -> Option<&[f32]> {
        let first = usize::try_from(first - self.from).ok()? * self.width;
        self.samples.get(first..first + frames * self.width)
    }
}
