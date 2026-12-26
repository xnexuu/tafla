use std::collections::HashMap;
use std::time::{Duration, Instant};

use futures::future::{BoxFuture, join, join_all};
use gpui::{App, Context, Entity, EventEmitter, Task};

use crate::library::Shelf;
use crate::session::Session;
use crate::{AppSettings, Io, Sonora};

/// How long to wait before each check of whether the network is back. The last one repeats
/// for as long as the network stays gone.
const PROBE: [Duration; 4] = [
    Duration::from_secs(3),
    Duration::from_secs(5),
    Duration::from_secs(10),
    Duration::from_secs(30),
];
const HELD: [Duration; 3] = [
    Duration::from_secs(60),
    Duration::from_secs(120),
    Duration::from_secs(300),
];
const RELAPSE: Duration = Duration::from_secs(120);
/// How long a check may take before it counts as a failure.
const PATIENCE: Duration = Duration::from_secs(4);

/// Raised when the network came back, so a screen that gave up can load again.
pub struct Reconnected;

pub struct Sounded {
    pub slot: &'static str,
    pub reached: bool,
}

/// Whether the app can reach the network at all, as one answer for the whole app rather than
/// one per screen. It goes offline on the first failure that reads as a lost connection and
/// comes back either when something reaches the network or when its own check does. Offline
/// mode reads as a network that is gone for as long as the listener keeps it on.
pub struct Network {
    session: Entity<Session>,
    settings: Entity<AppSettings>,
    io: Io,
    lost: bool,
    /// Whether the listener turned offline mode on.
    offline: bool,
    relapses: usize,
    found_at: Option<Instant>,
    probe: Option<Task<()>>,
    beside: HashMap<&'static str, bool>,
    sought: Vec<&'static str>,
    look: Option<Task<()>>,
}

impl EventEmitter<Reconnected> for Network {}
impl EventEmitter<Sounded> for Network {}

impl Network {
    pub fn new(session: Entity<Session>, settings: Entity<AppSettings>, io: Io, cx: &App) -> Self {
        let offline = settings.read(cx).offline_mode();
        Self {
            session,
            settings,
            io,
            lost: false,
            offline,
            relapses: 0,
            found_at: None,
            probe: None,
            beside: HashMap::new(),
            sought: Vec::new(),
            look: None,
        }
    }

    pub fn global(cx: &App) -> Entity<Self> {
        Sonora::global(cx).network.clone()
    }

    /// Whether the network is gone, or offline mode is on. Every screen that needs one asks this
    /// rather than waiting for its own load to fail.
    pub fn lost(cx: &App) -> bool {
        match cx.try_global::<Sonora>() {
            Some(sonora) => sonora.network.read(cx).gone(),
            None => false,
        }
    }

    /// Whether the listener turned offline mode on, which a screen tells apart from a lost
    /// connection by offering to go online rather than to try again.
    pub fn offline(cx: &App) -> bool {
        cx.try_global::<Sonora>()
            .is_some_and(|sonora| sonora.network.read(cx).switched_off())
    }

    /// Whether offline mode keeps the lists of `shelf` to what was downloaded. Local files need
    /// no network, so their shelf keeps everything.
    pub fn downloads_only(shelf: Shelf, cx: &App) -> bool {
        !shelf.local() && Self::offline(cx)
    }

    /// Turns offline mode on or off and remembers it for the next launch. Going offline lets go of
    /// the live account. Going online with the network there raises [`Reconnected`], so every
    /// screen and the account load again.
    pub fn set_offline(&mut self, offline: bool, cx: &mut Context<Self>) {
        if self.offline == offline {
            return;
        }
        log::info!(
            "network: offline mode is {}",
            match offline {
                true => "on",
                false => "off",
            }
        );
        self.offline = offline;
        self.forget_beside();
        self.settings
            .update(cx, |settings, cx| settings.set_offline_mode(offline, cx));
        cx.notify();
        cx.refresh_windows();
        match offline {
            true => self
                .session
                .update(cx, |session, cx| session.go_offline(cx)),
            false if !self.lost => cx.emit(Reconnected),
            false => {
                self.relapses = 0;
                self.watch(cx);
            }
        }
    }

    /// Notes a failed call. Only a reason that reads as a lost connection puts the app offline;
    /// anything the provider refused leaves it alone.
    pub fn failed(reason: &str, cx: &mut App) {
        if !music::trouble::offline(reason) {
            return;
        }
        let Some(network) = cx
            .try_global::<Sonora>()
            .map(|sonora| sonora.network.clone())
        else {
            return;
        };
        network.update(cx, |this, cx| this.lose(reason, cx));
    }

    pub(crate) fn lose(&mut self, reason: &str, cx: &mut Context<Self>) {
        if self.lost {
            return;
        }
        log::warn!("network: the connection is gone: {reason}");
        self.lost = true;
        self.relapses = match self.found_at.take() {
            Some(at) if at.elapsed() < RELAPSE => self.relapses + 1,
            _ => 0,
        };
        self.watch(cx);
        self.look_beside(cx);
        cx.notify();
        cx.refresh_windows();
    }

    pub(crate) fn gone(&self) -> bool {
        self.lost || self.offline
    }

    pub(crate) fn switched_off(&self) -> bool {
        self.offline
    }

    pub(crate) fn gone_to(&self, slot: &str) -> bool {
        self.offline || self.beside.get(slot).map_or(self.lost, |reached| !reached)
    }

    pub(crate) fn doubt(&mut self, slot: &str, wait: Duration, cx: &mut Context<Self>) {
        let sides = self.session.read(cx).eligible_sides();
        let Some(slot) = sides.into_iter().find(|side| *side == slot) else {
            return;
        };
        self.beside.remove(slot);
        if !self.sought.contains(&slot) {
            self.sought.push(slot);
        }
        self.look(wait, cx);
    }

    pub(crate) fn heard(&mut self, slot: &str, cx: &mut Context<Self>) {
        if self.offline || !self.gone_to(slot) {
            return;
        }
        let sides = self.session.read(cx).eligible_sides();
        if let Some(slot) = sides.into_iter().find(|side| *side == slot) {
            self.beside.insert(slot, true);
            self.sought.retain(|sought| *sought != slot);
            cx.notify();
            cx.refresh_windows();
        }
    }

    fn look_beside(&mut self, cx: &mut Context<Self>) {
        self.forget_beside();
        let network = cx.weak_entity();
        cx.defer(move |cx| {
            network.update(cx, |this, cx| this.seek_beside(cx)).ok();
        });
    }

    fn seek_beside(&mut self, cx: &mut Context<Self>) {
        if self.offline || !self.lost {
            return;
        }
        let mut sides = self.session.read(cx).eligible_sides();
        sides.retain(|slot| self.beside.get(slot) != Some(&true));
        self.sought = sides;
        if !self.sought.is_empty() {
            self.look(PROBE[0], cx);
        }
    }

    fn forget_beside(&mut self) {
        self.beside.clear();
        self.sought.clear();
        self.look = None;
    }

    fn look(&mut self, first: Duration, cx: &mut Context<Self>) {
        let io = self.io.clone();
        self.look = Some(cx.spawn(async move |this, cx| {
            let waits = std::iter::once(first).chain(PROBE[1..].iter().copied());
            for wait in waits.chain(std::iter::repeat(PROBE[PROBE.len() - 1])) {
                cx.background_executor().timer(wait).await;
                let Ok((main, sides, lost)) = this.update(cx, |this, cx| {
                    let session = this.session.read(cx);
                    let main = session.network_probe();
                    let probe = |slot: &&'static str| Some((*slot, session.side_probe(slot)?));
                    let sides: Vec<_> = this.sought.iter().filter_map(probe).collect();
                    let eligible = session.eligible_sides();
                    this.beside.retain(|slot, _| eligible.contains(slot));
                    this.sought.retain(|slot| eligible.contains(slot));
                    (main, sides, this.lost)
                }) else {
                    return;
                };
                if sides.is_empty() {
                    return;
                }
                let sides = sides
                    .into_iter()
                    .map(|(slot, probe)| async move { (slot, answers(probe).await) });
                let main = async move {
                    match main {
                        Some(probe) => answers(probe).await,
                        None => !lost,
                    }
                };
                let Ok((main, sides)) = io.spawn(join(main, join_all(sides))).await else {
                    continue;
                };
                let settled = this.update(cx, |this, cx| this.sounded(main, sides, cx));
                if settled.unwrap_or(true) {
                    return;
                }
            }
        }));
    }

    pub(crate) fn sounded(
        &mut self,
        main: bool,
        sides: Vec<(&'static str, bool)>,
        cx: &mut Context<Self>,
    ) -> bool {
        match (main, self.lost) {
            (true, true) => {
                self.found_at = Some(Instant::now());
                self.found(cx);
                return true;
            }
            (false, false) => self.lose("the main service does not answer either", cx),
            _ => {}
        }
        for (slot, reached) in sides {
            self.beside.insert(slot, reached);
            if reached {
                self.sought.retain(|sought| *sought != slot);
            }
            cx.emit(Sounded { slot, reached });
        }
        cx.notify();
        cx.refresh_windows();
        self.sought.is_empty()
    }

    /// Notes that something reached the network, which is the quickest way back online.
    pub fn reached(cx: &mut App) {
        let Some(network) = cx
            .try_global::<Sonora>()
            .map(|sonora| sonora.network.clone())
        else {
            return;
        };
        network.update(cx, |this, cx| this.confirmed(cx));
    }

    pub(crate) fn confirmed(&mut self, cx: &mut Context<Self>) {
        self.relapses = 0;
        self.found_at = None;
        self.found(cx);
    }

    pub(crate) fn found(&mut self, cx: &mut Context<Self>) {
        if !self.lost {
            return;
        }
        log::info!("network: the connection is back");
        self.lost = false;
        self.probe = None;
        self.forget_beside();
        cx.notify();
        cx.refresh_windows();
        // In offline mode nothing is let back on the network until the listener goes online.
        if !self.offline {
            cx.emit(Reconnected);
        }
    }

    /// Runs the active provider's reachability check until it succeeds.
    fn watch(&mut self, cx: &mut Context<Self>) {
        let io = self.io.clone();

        self.probe = Some(cx.spawn(async move |this, cx| {
            for tried in 0.. {
                let Ok(wait) = this.update(cx, |this, cx| {
                    let live = this.session.read(cx).client().is_some();
                    pause(tried, this.relapses, live)
                }) else {
                    return;
                };
                cx.background_executor().timer(wait).await;

                let Ok(probe) = this.update(cx, |this, cx| this.session.read(cx).network_probe())
                else {
                    return;
                };
                let Some(probe) = probe else {
                    continue;
                };
                let reached = io.spawn(answers(probe)).await;
                if matches!(reached, Ok(true)) {
                    this.update(cx, |this, cx| {
                        this.found_at = Some(Instant::now());
                        this.found(cx);
                    })
                    .ok();
                    return;
                }
            }
        }));
    }
}

#[cfg(test)]
impl Network {
    pub(crate) fn switch_off(&mut self) {
        self.offline = true;
        self.forget_beside();
    }
}

async fn answers(probe: BoxFuture<'static, bool>) -> bool {
    matches!(tokio::time::timeout(PATIENCE, probe).await, Ok(true))
}

fn pause(tried: usize, relapses: usize, live: bool) -> Duration {
    match relapses.checked_sub(PROBE.len()) {
        Some(step) if tried == 0 && !live => HELD[step.min(HELD.len() - 1)],
        _ if live => PROBE[tried.max(relapses.min(2)).min(PROBE.len() - 1)],
        _ => PROBE[tried.max(relapses).min(PROBE.len() - 1)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_account_that_keeps_failing_is_tried_less_and_less_often() {
        let waits = |live| (0..9).map(move |relapses| pause(0, relapses, live).as_secs());
        assert!(waits(false).eq([3_u64, 5, 10, 30, 60, 120, 300, 300, 300]));
        assert!(waits(true).eq([3_u64, 5, 10, 10, 10, 10, 10, 10, 10]));
    }

    #[test]
    fn a_network_that_stays_gone_is_looked_for_every_half_minute() {
        for relapses in [0, 9] {
            assert!((3..9).all(|tried| pause(tried, relapses, false).as_secs() == 30));
        }
    }
}
