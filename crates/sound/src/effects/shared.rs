use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use super::{COUNT, Dose, Doses, Effect, TURN, TURNS};

pub struct EffectsWriter {
    shared: Arc<Shared>,
    doses: Doses,
    turn: f32,
    place: f32,
    standing_by: bool,
    touch: Touch,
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
    deck: AtomicU64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Touch {
    pub count: u32,
    pub grip: Grip,
    pub seconds: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Grip {
    Free,
    Held,
    Dropped,
    Renewed,
}

impl Touch {
    const FREE: Self = Self {
        count: 0,
        grip: Grip::Free,
        seconds: 0.,
    };
    const SECONDS: u32 = 32;
    const GRIP: u32 = 2;
    pub(super) const COUNTS: u32 = u32::MAX >> Self::GRIP;

    pub(super) fn word(self) -> u64 {
        let head = self.count << Self::GRIP | self.grip as u32;
        u64::from(head) << Self::SECONDS | u64::from(self.seconds.to_bits())
    }

    pub(super) fn read(word: u64) -> Self {
        let head = (word >> Self::SECONDS) as u32;
        Self {
            count: head >> Self::GRIP,
            grip: match head & 0b11 {
                1 => Grip::Held,
                2 => Grip::Dropped,
                3 => Grip::Renewed,
                _ => Grip::Free,
            },
            seconds: f32::from_bits(word as u32),
        }
    }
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
                deck: AtomicU64::new(Touch::FREE.word()),
            }),
            doses,
            turn: TURN,
            place: 0.,
            standing_by: false,
            touch: Touch::FREE,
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

    pub fn holds_deck(&self) -> bool {
        self.touch.grip == Grip::Held
    }

    pub fn grab_deck(&mut self) {
        self.touch_deck(Grip::Held);
    }

    pub fn move_deck(&mut self, seconds: f32) {
        if self.holds_deck() && seconds.is_finite() {
            self.touch.seconds = seconds;
            self.shared.deck.store(self.touch.word(), Ordering::Release);
        }
    }

    pub fn release_deck(&mut self) {
        if self.holds_deck() {
            self.touch_deck(Grip::Free);
        }
    }

    pub fn drop_deck(&mut self) {
        if self.holds_deck() {
            self.touch_deck(Grip::Dropped);
        }
    }

    pub fn renew_deck(&mut self) {
        self.touch_deck(Grip::Renewed);
    }

    fn touch_deck(&mut self, grip: Grip) {
        self.touch = Touch {
            count: self.touch.count.wrapping_add(1) & Touch::COUNTS,
            grip,
            seconds: 0.,
        };
        self.shared.deck.store(self.touch.word(), Ordering::Release);
        self.shared.engaged.store(self.engaged(), Ordering::Relaxed);
    }

    pub fn standing_by(&self) -> bool {
        self.standing_by
    }

    pub fn stand_by(&mut self, on: bool) {
        self.standing_by = on;
        self.publish();
    }

    pub fn engaged(&self) -> bool {
        self.standing_by
            || self.place != 0.
            || self.holds_deck()
            || self.doses.iter().any(|dose| dose.on())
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

    pub(super) fn deck(&self) -> u64 {
        self.0.deck.load(Ordering::Acquire)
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
