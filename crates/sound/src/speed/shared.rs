use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use super::motor::Motor;
use super::{Ratios, STILL, Tempo};

const WIDTH: usize = 2;

pub struct SpeedWriter {
    shared: Arc<Shared>,
    tempo: Tempo,
    held: bool,
}

#[derive(Clone)]
pub struct Speed(Arc<Shared>);

struct Shared {
    ratios: AtomicU64,
    garages: Mutex<Vec<Weak<Garage>>>,
}

pub(super) struct Garage {
    rate: u32,
    motor: Mutex<Option<Box<Motor>>>,
}

impl Garage {
    fn stock(&self) {
        let mut motor = self.motor.lock().unwrap_or_else(PoisonError::into_inner);
        if motor.is_none() {
            *motor = Some(Box::new(Motor::new(self.rate, WIDTH)));
        }
    }

    pub(super) fn take(&self) -> Option<Box<Motor>> {
        self.motor.try_lock().ok()?.take()
    }
}

impl SpeedWriter {
    pub fn new(tempo: Tempo) -> Self {
        let writer = Self {
            shared: Arc::new(Shared {
                ratios: AtomicU64::new(STILL.word()),
                garages: Mutex::default(),
            }),
            tempo,
            held: false,
        };
        writer.publish();
        writer
    }

    pub fn reader(&self) -> Speed {
        Speed(self.shared.clone())
    }

    pub fn tempo(&self) -> Tempo {
        self.tempo
    }

    pub fn set(&mut self, tempo: Tempo) {
        self.tempo = tempo;
        self.publish();
    }

    pub fn held(&self) -> bool {
        self.held
    }

    pub fn hold(&mut self, held: bool) {
        self.held = held;
        self.publish();
    }

    fn publish(&self) {
        let ratios = match self.held {
            true => STILL,
            false => self.tempo.ratios(),
        };
        self.shared.publish(ratios);
    }
}

impl Shared {
    fn publish(&self, ratios: Ratios) {
        let mut garages = self.garages.lock().unwrap_or_else(PoisonError::into_inner);
        if ratios != STILL {
            for garage in garages.drain(..).filter_map(|garage| garage.upgrade()) {
                garage.stock();
            }
        }
        self.ratios.store(ratios.word(), Ordering::Relaxed);
    }
}

impl Speed {
    pub fn engaged(&self) -> bool {
        self.word() != STILL.word()
    }

    fn word(&self) -> u64 {
        self.0.ratios.load(Ordering::Relaxed)
    }

    pub(super) fn ratios(&self) -> Ratios {
        Ratios::read(self.word())
    }

    pub(super) fn garage(&self, rate: u32) -> Arc<Garage> {
        let garage = Arc::new(Garage {
            rate,
            motor: Mutex::default(),
        });
        let mut garages = self
            .0
            .garages
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        match self.engaged() {
            true => garage.stock(),
            false => {
                garages.retain(|garage| garage.strong_count() > 0);
                garages.push(Arc::downgrade(&garage));
            }
        }
        garage
    }
}

impl Default for Speed {
    fn default() -> Self {
        SpeedWriter::new(Tempo::USUAL).reader()
    }
}

impl std::fmt::Debug for Speed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Speed")
            .field("engaged", &self.engaged())
            .finish_non_exhaustive()
    }
}
