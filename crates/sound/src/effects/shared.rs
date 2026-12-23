use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use super::{COUNT, Dose, Doses, Effect};

pub struct EffectsWriter {
    shared: Arc<Shared>,
    doses: Doses,
}

#[derive(Clone)]
pub struct Effects(Arc<Shared>);

struct Shared {
    version: AtomicU32,
    engaged: AtomicBool,
    amounts: [AtomicU32; COUNT],
}

impl EffectsWriter {
    pub fn new(doses: Doses) -> Self {
        let writer = Self {
            shared: Arc::new(Shared {
                version: AtomicU32::new(0),
                engaged: AtomicBool::new(false),
                amounts: std::array::from_fn(|_| AtomicU32::new(0)),
            }),
            doses,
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

    fn publish(&self) {
        for (amount, dose) in self.shared.amounts.iter().zip(&self.doses) {
            amount.store(dose.amount().to_bits(), Ordering::Relaxed);
        }
        let engaged = self.doses.iter().any(|dose| dose.on());
        self.shared.engaged.store(engaged, Ordering::Relaxed);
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

    pub(super) fn amount(&self, effect: Effect) -> f32 {
        f32::from_bits(self.0.amounts[effect as usize].load(Ordering::Relaxed))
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
