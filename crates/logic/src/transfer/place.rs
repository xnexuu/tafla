use std::sync::Arc;

use music::features::{
    IsrcLookup, PlaylistBatch, PlaylistLimit, PlaylistVisibility, PublicService, SingleCopies,
};
use music::{Features, MusicApi};

use super::pace::Pace;

pub struct Place {
    pub(super) api: Arc<dyn MusicApi>,
    pub(super) isrc: Option<Arc<dyn IsrcLookup>>,
    pub(super) visibility: Option<Arc<dyn PlaylistVisibility>>,
    pub(super) batch: usize,
    pub(super) limit: Option<usize>,
    pub(super) single_copies: bool,
    pub(super) marks_explicit: bool,
    pub(super) pace: Pace,
}

impl Place {
    pub fn new(api: Arc<dyn MusicApi>, features: &Features, pace: Pace) -> Self {
        Self {
            api,
            isrc: features.get::<dyn IsrcLookup>(),
            visibility: features.get::<dyn PlaylistVisibility>(),
            batch: features
                .get::<PlaylistBatch>()
                .map_or(1, |batch| batch.0.max(1)),
            limit: features.get::<PlaylistLimit>().map(|limit| limit.0),
            single_copies: features.has::<SingleCopies>(),
            marks_explicit: features.has::<PublicService>(),
            pace,
        }
    }

    pub fn hides_playlists(&self) -> bool {
        self.visibility.is_some()
    }

    pub fn playlist_limit(&self) -> Option<usize> {
        self.limit
    }

    pub fn keeps_single_copies(&self) -> bool {
        self.single_copies
    }

    pub fn rested(&self) {
        self.pace.rested();
    }
}
