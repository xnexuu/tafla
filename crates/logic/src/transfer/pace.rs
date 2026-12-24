use std::future::Future;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use anyhow::Result;
use tokio::time::Instant;

use super::problem::{Halt, Problem};

const LIST_PATIENCE: u32 = 6;

type Notice = Box<dyn Fn(Duration) + Send + Sync>;

#[derive(Clone, Copy, Debug)]
pub struct Rhythm {
    pub lanes: usize,
    pub gap: Duration,
    pub first_wait: Duration,
    pub longest_wait: Duration,
    pub busy_tries: u32,
    pub offline_tries: u32,
    pub settle: Duration,
    pub patience: Duration,
}

impl Rhythm {
    pub const GENTLE: Self = Self {
        lanes: 2,
        gap: Duration::from_millis(350),
        first_wait: Duration::from_secs(5),
        longest_wait: Duration::from_secs(60),
        busy_tries: 5,
        offline_tries: 2,
        settle: Duration::from_secs(4),
        patience: Duration::from_secs(30),
    };

    pub const AT_HOME: Self = Self {
        lanes: 1,
        gap: Duration::ZERO,
        settle: Duration::ZERO,
        ..Self::GENTLE
    };
}

struct Clock {
    next: Instant,
    held: Instant,
    refusals: u32,
}

pub struct Pace {
    pub(super) rhythm: Rhythm,
    clock: Mutex<Clock>,
    notice: Option<Notice>,
}

impl Pace {
    pub fn new(rhythm: Rhythm) -> Self {
        let now = Instant::now();
        Self {
            rhythm,
            clock: Mutex::new(Clock {
                next: now,
                held: now,
                refusals: 0,
            }),
            notice: None,
        }
    }

    pub fn on_wait(mut self, notice: impl Fn(Duration) + Send + Sync + 'static) -> Self {
        self.notice = Some(Box::new(notice));
        self
    }

    pub(super) async fn turn(&self) {
        let mut slot = {
            let mut clock = self.clock();
            let slot = clock.next.max(clock.held).max(Instant::now());
            clock.next = slot + self.rhythm.gap;
            slot
        };
        loop {
            if slot > Instant::now() {
                tokio::time::sleep_until(slot).await;
            }
            let held = self.clock().held;
            if held <= Instant::now() {
                return;
            }
            slot = held;
        }
    }

    pub(super) async fn settle(&self) {
        tokio::time::sleep(self.rhythm.settle).await;
    }

    pub(super) fn eased(&self) {
        self.clock().refusals = 0;
    }

    pub(super) fn tries(&self, problem: Problem) -> u32 {
        match problem {
            Problem::Busy => self.rhythm.busy_tries,
            Problem::Offline => self.rhythm.offline_tries,
            Problem::SignedOut | Problem::Refused => 0,
        }
    }

    pub(super) fn hold(&self, before: u32) {
        let wait = self
            .rhythm
            .first_wait
            .saturating_mul(2u32.saturating_pow(before))
            .min(self.rhythm.longest_wait);
        self.clock().held = Instant::now() + wait;
        if let Some(notice) = &self.notice {
            notice(wait);
        }
    }

    fn refused(&self, problem: Problem) -> bool {
        let tries = self.tries(problem);
        let before = {
            let mut clock = self.clock();
            if clock.held > Instant::now() {
                return tries > 0;
            }
            if clock.refusals >= tries {
                return false;
            }
            clock.refusals += 1;
            clock.refusals - 1
        };
        self.hold(before);
        true
    }

    pub(super) fn rested(&self) {
        let mut clock = self.clock();
        clock.refusals = 0;
        clock.held = Instant::now();
    }

    pub(super) async fn once<T>(&self, work: impl Future<Output = Result<T>>) -> Result<T, Halt> {
        self.within(self.rhythm.patience, work).await
    }

    async fn within<T>(
        &self,
        patience: Duration,
        work: impl Future<Output = Result<T>>,
    ) -> Result<T, Halt> {
        match tokio::time::timeout(patience, work).await {
            Ok(Ok(answer)) => {
                self.eased();
                Ok(answer)
            }
            Ok(Err(error)) => Err(Halt::of(&error)),
            Err(_) => Err(Halt::late()),
        }
    }

    pub(super) async fn read<T, F>(&self, work: impl Fn() -> F) -> Result<T, Halt>
    where
        F: Future<Output = Result<T>>,
    {
        self.asked(self.rhythm.patience, work).await
    }

    pub(super) async fn read_list<T, F>(&self, work: impl Fn() -> F) -> Result<T, Halt>
    where
        F: Future<Output = Result<T>>,
    {
        self.asked(self.rhythm.patience * LIST_PATIENCE, work).await
    }

    async fn asked<T, F>(&self, patience: Duration, work: impl Fn() -> F) -> Result<T, Halt>
    where
        F: Future<Output = Result<T>>,
    {
        loop {
            self.turn().await;
            match self.within(patience, work()).await {
                Ok(answer) => return Ok(answer),
                Err(halt) if self.refused(halt.problem) => {
                    log::debug!("transfer: asking again after a pause: {halt}");
                }
                Err(halt) => return Err(halt),
            }
        }
    }

    fn clock(&self) -> MutexGuard<'_, Clock> {
        self.clock.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
