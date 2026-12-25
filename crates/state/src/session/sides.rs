#![allow(dead_code)]

use std::sync::Arc;

use gpui::Context;
use music::{MusicProvider, PlaybackFactory, TrackId};

use super::Session;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SideStatus {
    Asleep,
    Waking,
    Live,
    Failed,
}

pub(crate) struct Side {
    provider: Arc<dyn MusicProvider>,
    status: SideStatus,
    playback: Option<Arc<dyn PlaybackFactory>>,
    wakes: usize,
}

pub(crate) struct Owner<'a> {
    pub(crate) provider: &'a dyn MusicProvider,
    pub(crate) id: String,
}

impl Session {
    fn seat(&self, slot: &str) -> Option<&Side> {
        self.sides.iter().find(|side| side.provider.slug() == slot)
    }

    pub(crate) fn wake_side(&mut self, slot: &str, cx: &mut Context<Self>) -> SideStatus {
        let Some(side) = self
            .sides
            .iter_mut()
            .find(|side| side.provider.slug() == slot)
        else {
            return SideStatus::Failed;
        };
        if side.status == SideStatus::Asleep {
            side.status = SideStatus::Waking;
            side.wakes += 1;
            cx.notify();
        }
        side.status
    }

    pub(crate) fn side_status(&self, slot: &str) -> SideStatus {
        self.seat(slot)
            .map_or(SideStatus::Asleep, |side| side.status)
    }

    pub(crate) fn side_playback(&self, slot: &str) -> Option<Arc<dyn PlaybackFactory>> {
        self.seat(slot)
            .filter(|side| side.status == SideStatus::Live)?
            .playback
            .clone()
    }

    pub(crate) fn side_eligible(&self, slot: &str) -> bool {
        self.seat(slot).is_some()
    }

    pub(crate) fn owner_of(&self, id: &TrackId) -> Option<Owner<'_>> {
        match id.side() {
            Some(side) => Some(Owner {
                provider: self.seat(&side.slot)?.provider.as_ref(),
                id: side.id.clone(),
            }),
            None => Some(Owner {
                provider: self.provider_for(id)?,
                id: id.to_string(),
            }),
        }
    }

    #[cfg(test)]
    pub(crate) fn seat_side(
        &mut self,
        provider: Arc<dyn MusicProvider>,
        status: SideStatus,
        playback: Option<Arc<dyn PlaybackFactory>>,
        cx: &mut Context<Self>,
    ) {
        let wakes = self.side_wakes(provider.slug());
        self.unseat_side(provider.slug(), cx);
        self.sides.push(Side {
            provider,
            status,
            playback,
            wakes,
        });
    }

    #[cfg(test)]
    pub(crate) fn unseat_side(&mut self, slot: &str, cx: &mut Context<Self>) {
        self.sides.retain(|side| side.provider.slug() != slot);
        cx.notify();
    }

    #[cfg(test)]
    pub(crate) fn side_wakes(&self, slot: &str) -> usize {
        self.seat(slot).map_or(0, |side| side.wakes)
    }
}
