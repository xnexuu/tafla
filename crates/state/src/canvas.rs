//! The canvas of the track on screen, the short looping clip or picture its provider shows
//! behind it.

use gpui::{Context, Entity, Task};
use music::features::Canvases;
use music::{Canvas, TrackId};

use crate::{Io, Session, SessionEvent, Shelf};

/// Holds the canvas of the one track last asked for. The provider remembers the answers of the
/// tracks before it, so going back to one asks nobody. A track without a canvas and one whose
/// canvas cannot be read look the same, and signing out forgets both.
pub struct TrackCanvas {
    session: Entity<Session>,
    io: Io,
    /// The track last asked for and its canvas, once the answer is in.
    known: Option<(TrackId, Option<Canvas>)>,
    /// The lookup still running and the track it is for.
    asked: Option<(TrackId, Task<()>)>,
}

impl TrackCanvas {
    pub fn new(session: Entity<Session>, io: Io, cx: &mut Context<Self>) -> Self {
        cx.subscribe(&session, |this, _, event, cx| {
            if let SessionEvent::SignedOut = event {
                this.known = None;
                this.asked = None;
                cx.notify();
            }
        })
        .detach();
        Self {
            session,
            io,
            known: None,
            asked: None,
        }
    }

    /// The canvas of `track`, or `None` while it is unknown and when the track has none.
    pub fn get(&self, track: &TrackId) -> Option<&Canvas> {
        let (known, canvas) = self.known.as_ref()?;
        canvas.as_ref().filter(|_| known == track)
    }

    /// Asks the provider for the canvas of `track` unless it is known or already asked for, and
    /// notifies once the answer is in. A lookup for another track is dropped.
    pub fn want(&mut self, track: &TrackId, cx: &mut Context<Self>) {
        let known = self.known.as_ref().is_some_and(|(id, _)| id == track);
        let asked = self.asked.as_ref().is_some_and(|(id, _)| id == track);
        if known || asked {
            return;
        }
        let canvases = self
            .session
            .read(cx)
            .features_of(Shelf::of_track(track))
            .get::<dyn Canvases>();
        let (Some(canvases), Some(id)) = (canvases, track.provider().map(str::to_owned)) else {
            return;
        };
        let wanted = track.clone();
        let load = self.io.load(
            async move { canvases.canvas(&id).await },
            move |this: &mut Self, found, cx| {
                let canvas = found.unwrap_or_else(|error| {
                    log::warn!("canvas: cannot load {wanted}: {error:#}");
                    crate::noted(&error, cx);
                    None
                });
                this.known = Some((wanted, canvas));
                this.asked = None;
                cx.notify();
            },
            cx,
        );
        self.asked = Some((track.clone(), load));
    }
}
