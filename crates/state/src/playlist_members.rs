//! Who takes part in the playlist a window asks about, and leaving a playlist of someone else's.

use std::collections::HashMap;
use std::sync::Arc;

use gpui::{App, Context, Entity, EventEmitter, Task};
use music::features::{PlaylistLeaving, PlaylistMembers as Reading};
use music::{Departure, ItemId, Participants};

use crate::{Io, Library, Session, SessionEvent, Shelf};

/// How an attempt to leave `playlist` ended. An error means that nothing changed. Every attempt
/// [`PlaylistMembers::leave`] starts is reported once, unless the account signs out first.
pub struct LeaveSettled {
    pub playlist: ItemId,
    pub outcome: Result<Departure, String>,
}

/// The people of one playlist at a time, read when a window opens on it and forgotten when the
/// account signs out.
pub struct PlaylistMembers {
    session: Entity<Session>,
    library: Entity<Library>,
    io: Io,
    playlist: Option<ItemId>,
    found: Option<Participants>,
    error: Option<String>,
    read: Option<Task<()>>,
    /// The playlist being left. One is left at a time.
    leaving: Option<(ItemId, Task<()>)>,
}

impl EventEmitter<LeaveSettled> for PlaylistMembers {}

impl PlaylistMembers {
    pub fn new(
        session: Entity<Session>,
        library: Entity<Library>,
        io: Io,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.subscribe(&session, |this, _, event, cx| {
            if let SessionEvent::SignedOut = event {
                this.leaving = None;
                this.close(cx);
            }
        })
        .detach();
        Self {
            session,
            library,
            io,
            playlist: None,
            found: None,
            error: None,
            read: None,
            leaving: None,
        }
    }

    /// Whether the provider of `playlist` tells who takes part in it.
    pub fn available(&self, playlist: &ItemId, cx: &App) -> bool {
        self.session
            .read(cx)
            .features_of(Shelf::of(playlist))
            .has::<dyn Reading>()
    }

    /// Reads who takes part in `playlist`. Opening the one already shown keeps what is there,
    /// unless its read failed.
    pub fn open(&mut self, playlist: &ItemId, cx: &mut Context<Self>) {
        if self.playlist.as_ref() == Some(playlist) && self.error.is_none() {
            return;
        }
        self.playlist = Some(playlist.clone());
        self.found = None;
        self.reload(cx);
    }

    /// Reads the people of the open playlist again, keeping the ones shown until it lands.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.error = None;
        self.read = None;
        cx.notify();
        let Some(playlist) = self.playlist.clone() else {
            return;
        };
        let Some(reading) = self
            .session
            .read(cx)
            .features_of(Shelf::of(&playlist))
            .get::<dyn Reading>()
        else {
            self.playlist = None;
            self.found = None;
            return;
        };
        self.read = Some(self.io.load(
            async move { reading.playlist_members(playlist.as_str()).await },
            |this: &mut Self, found, cx| {
                this.read = None;
                match crate::settled(found, cx) {
                    Ok(found) => this.found = Some(found),
                    Err(reason) => {
                        log::warn!("members: cannot read who takes part: {reason}");
                        this.error = Some(reason);
                    }
                }
                cx.notify();
            },
            cx,
        ));
    }

    /// Forgets the open playlist. Leaving one goes on.
    pub fn close(&mut self, cx: &mut Context<Self>) {
        self.playlist = None;
        self.found = None;
        self.error = None;
        self.read = None;
        cx.notify();
    }

    /// The playlist whose people are shown or on their way.
    pub fn playlist(&self) -> Option<&ItemId> {
        self.playlist.as_ref()
    }

    pub fn participants(&self) -> Option<&Participants> {
        self.found.as_ref()
    }

    pub fn is_loading(&self) -> bool {
        self.read.is_some()
    }

    /// Why the last read failed. The people from before it may still be shown.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Whether to offer leaving `playlist`, known once its people are read.
    pub fn can_leave(&self, playlist: &ItemId, cx: &App) -> bool {
        self.playlist.as_ref() == Some(playlist)
            && self.found.as_ref().is_some_and(|found| found.can_leave)
            && self.leaver(playlist, cx).is_some()
    }

    /// The playlist being left, until its [`LeaveSettled`].
    pub fn leaving(&self) -> Option<&ItemId> {
        self.leaving.as_ref().map(|(playlist, _)| playlist)
    }

    /// Leaves `playlist` and answers whether the attempt started. The listener cannot undo it
    /// alone, so call it only after they confirmed leaving this very playlist. It never starts
    /// for a playlist they own or while another is being left, and nothing repeats it.
    ///
    /// A private playlist may stay in the library as a row that no longer opens, which
    /// [`Library::remove_playlist_from_library`] takes away.
    pub fn leave(&mut self, playlist: &ItemId, cx: &mut Context<Self>) -> bool {
        if self.leaving.is_some() {
            log::warn!("members: cannot leave a playlist while leaving another");
            return false;
        }
        let Some(leaver) = self.leaver(playlist, cx) else {
            log::warn!("members: cannot leave this playlist");
            return false;
        };
        let id = playlist.clone();
        let asked = playlist.clone();
        let task = self.io.load(
            async move { leaver.leave_playlist(asked.as_str()).await },
            move |this: &mut Self, outcome, cx| {
                this.leaving = None;
                let outcome = crate::settled(outcome, cx);
                if let Err(reason) = &outcome {
                    log::warn!("members: cannot leave a playlist: {reason}");
                }
                this.settle(id, outcome, cx);
            },
            cx,
        );
        self.leaving = Some((playlist.clone(), task));
        cx.notify();
        true
    }

    /// The feature that leaves `playlist`, or `None` for one the listener owns.
    fn leaver(&self, playlist: &ItemId, cx: &App) -> Option<Arc<dyn PlaylistLeaving>> {
        if self
            .library
            .read(cx)
            .playlist(playlist)
            .is_some_and(|known| known.owned)
        {
            return None;
        }
        self.session
            .read(cx)
            .features_of(Shelf::of(playlist))
            .get::<dyn PlaylistLeaving>()
    }

    /// Reads whatever leaving may have changed again: the library with its pins, the playlist's
    /// page and its people.
    fn settle(
        &mut self,
        playlist: ItemId,
        outcome: Result<Departure, String>,
        cx: &mut Context<Self>,
    ) {
        if let Ok(Departure::Left | Departure::Unconfirmed) = outcome {
            self.library.update(cx, |library, cx| {
                library.changed_elsewhere(
                    HashMap::from([(playlist.clone(), None)]),
                    true,
                    false,
                    cx,
                )
            });
        }
        if self.playlist.as_ref() == Some(&playlist) {
            match outcome {
                Ok(Departure::Left) => self.close(cx),
                _ => self.reload(cx),
            }
        }
        cx.emit(LeaveSettled { playlist, outcome });
        cx.notify();
    }
}
