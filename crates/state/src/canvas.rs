use gpui::{Context, Entity, Task};
use music::features::Canvases;
use music::{Canvas, TrackId};

use crate::{Io, Session, SessionEvent, Shelf};

pub struct TrackCanvas {
    session: Entity<Session>,
    io: Io,
    known: Option<(TrackId, Option<Canvas>)>,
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

    pub fn get(&self, track: &TrackId) -> Option<&Canvas> {
        let (known, canvas) = self.known.as_ref()?;
        canvas.as_ref().filter(|_| known == track)
    }

    pub fn want(&mut self, track: &TrackId, cx: &mut Context<Self>) {
        let known = self.known.as_ref().is_some_and(|(id, _)| id == track);
        let asked = self.asked.as_ref().is_some_and(|(id, _)| id == track);
        if known || asked {
            return;
        }
        let canvases = Shelf::of_track(track).and_then(|shelf| {
            self.session
                .read(cx)
                .features_of(shelf)
                .get::<dyn Canvases>()
        });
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
