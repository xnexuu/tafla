use std::sync::Arc;

use super::{Curve, Filter, Preamp, Tone};

pub const MAX_CORRECTION: usize = 10;

#[derive(Clone, Debug, PartialEq)]
pub struct Correction {
    filters: Arc<[Filter]>,
    room: f64,
}

impl Correction {
    pub fn new(filters: Vec<Filter>) -> Option<Self> {
        if filters.len() > MAX_CORRECTION {
            return None;
        }
        let curve = Curve {
            preamp: Preamp::Auto,
            filters,
        };
        Some(Self {
            room: curve.boost(),
            filters: curve.filters.into(),
        })
    }

    pub fn filters(&self) -> &[Filter] {
        &self.filters
    }

    pub fn room(&self) -> f64 {
        self.room
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Layers {
    pub(super) curve: Curve,
    pub(super) tone: Tone,
    pub(super) correction: Option<Correction>,
    pub(super) shaped: Curve,
    pub(super) played: Curve,
}

impl Layers {
    pub(super) fn new(curve: Curve) -> Self {
        let shaped = curve.toned(Tone::default());
        Self {
            curve,
            tone: Tone::default(),
            correction: None,
            played: shaped.clone(),
            shaped,
        }
    }

    pub(super) fn settle(&mut self) {
        self.shaped = self.curve.toned(self.tone);
        self.played = match &self.correction {
            Some(correction) => over(&self.shaped, correction),
            None => self.shaped.clone(),
        };
    }

    pub(super) fn preamp_db(&self, limiter: bool) -> f64 {
        match (limiter, self.played.preamp) {
            (true, Preamp::Auto) => {
                let room = self.correction.as_ref().map_or(0., Correction::room);
                match room > 0. {
                    true => 0. - room.min(self.played.boost()),
                    false => 0.,
                }
            }
            _ => self.played.preamp_db(),
        }
    }
}

fn over(shaped: &Curve, correction: &Correction) -> Curve {
    Curve {
        preamp: match shaped.preamp {
            Preamp::Auto => Preamp::Auto,
            Preamp::Manual(db) => Preamp::Manual(db - correction.room),
        },
        filters: correction
            .filters
            .iter()
            .chain(&shaped.filters)
            .copied()
            .collect(),
    }
}
