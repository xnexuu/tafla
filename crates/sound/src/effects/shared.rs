use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use super::{COUNT, Dose, Doses, Effect, TURN, TURNS};

pub struct EffectsWriter {
    shared: Arc<Shared>,
    doses: Doses,
    turn: f32,
    place: f32,
    standing_by: bool,
}

#[derive(Clone)]
pub struct Effects(Arc<Shared>);

struct Shared {
    version: AtomicU32,
    engaged: AtomicBool,
    amounts: [AtomicU32; COUNT],
    turn: AtomicU32,
    place: AtomicU32,
    returning: AtomicBool,
}

impl EffectsWriter {
    pub fn new(doses: Doses) -> Self {
        let writer = Self {
            shared: Arc::new(Shared {
                version: AtomicU32::new(0),
                engaged: AtomicBool::new(false),
                amounts: std::array::from_fn(|_| AtomicU32::new(0)),
                turn: AtomicU32::new(TURN.to_bits()),
                place: AtomicU32::new(0),
                returning: AtomicBool::new(false),
            }),
            doses,
            turn: TURN,
            place: 0.,
            standing_by: false,
        };
        writer.publish();
        writer
    }

    pub fn reader(&self) -> Effects {
        Effects(self.shared.clone())
    }

    pub fn dose(&self, effect: Effect) -> Dose {
        self.doses[effect as usize]
    }

    pub fn doses(&self) -> &Doses {
        &self.doses
    }

    pub fn set(&mut self, effect: Effect, dose: Dose) {
        self.doses[effect as usize] = dose;
        self.publish();
    }

    pub fn set_all(&mut self, doses: Doses) {
        self.doses = doses;
        self.publish();
    }

    pub fn turn(&self) -> f32 {
        self.turn
    }

    pub fn set_turn(&mut self, turn: f32) {
        self.turn = match turn.is_finite() {
            true => turn.clamp(*TURNS.start(), *TURNS.end()),
            false => TURN,
        };
        self.publish();
    }

    pub fn knob(&self) -> f32 {
        self.place
    }

    pub fn turn_knob(&mut self, place: f32) {
        self.move_knob(place, false);
    }

    pub fn return_knob(&mut self) {
        self.move_knob(0., true);
    }

    fn move_knob(&mut self, place: f32, returning: bool) {
        self.place = match place.is_finite() {
            true => place.clamp(-1., 1.),
            false => 0.,
        };
        self.shared
            .place
            .store(self.place.to_bits(), Ordering::Relaxed);
        self.shared.returning.store(returning, Ordering::Relaxed);
        self.publish();
    }

    pub fn standing_by(&self) -> bool {
        self.standing_by
    }

    pub fn stand_by(&mut self, on: bool) {
        self.standing_by = on;
        self.publish();
    }

    pub fn engaged(&self) -> bool {
        self.standing_by || self.place != 0. || self.doses.iter().any(|dose| dose.on())
    }

    fn publish(&self) {
        self.shared
            .turn
            .store(self.turn.to_bits(), Ordering::Relaxed);
        for (amount, dose) in self.shared.amounts.iter().zip(&self.doses) {
            amount.store(dose.amount().to_bits(), Ordering::Relaxed);
        }
        self.shared.engaged.store(self.engaged(), Ordering::Relaxed);
        self.shared.version.fetch_add(1, Ordering::Release);
    }
}

impl Effects {
    pub fn engaged(&self) -> bool {
        self.0.engaged.load(Ordering::Relaxed)
    }

    pub(super) fn version(&self) -> u32 {
        self.0.version.load(Ordering::Acquire)
    }

    pub(super) fn turn(&self) -> f32 {
        f32::from_bits(self.0.turn.load(Ordering::Relaxed))
    }

    pub(super) fn amount(&self, effect: Effect) -> f32 {
        f32::from_bits(self.0.amounts[effect as usize].load(Ordering::Relaxed))
    }

    pub(super) fn knob(&self) -> (f32, bool) {
        (
            f32::from_bits(self.0.place.load(Ordering::Relaxed)),
            self.0.returning.load(Ordering::Relaxed),
        )
    }
}

impl Default for Effects {
    fn default() -> Self {
        EffectsWriter::new(super::SILENT).reader()
    }
}

impl std::fmt::Debug for Effects {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Effects")
            .field("engaged", &self.engaged())
            .finish_non_exhaustive()
    }
}
