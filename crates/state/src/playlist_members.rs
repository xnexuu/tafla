use std::collections::HashMap;
use std::sync::Arc;

use gpui::{App, Context, Entity, EventEmitter, Task};
use music::features::{PlaylistInvites, PlaylistLeaving, PlaylistMembers as Reading};
use music::{Departure, ItemId, Participants};

use crate::{Io, Library, Session, SessionEvent, Shelf};

pub struct LeaveSettled {
    pub playlist: ItemId,
    pub outcome: Result<Departure, String>,
}

pub struct PlaylistMembers {
    session: Entity<Session>,
    library: Entity<Library>,
    io: Io,
    playlist: Option<ItemId>,
    found: Option<Participants>,
    error: Option<String>,
    read: Option<Task<()>>,
    leaving: Option<(ItemId, Task<()>)>,
    inviting: Option<Task<()>>,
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
                this.inviting = None;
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
            inviting: None,
        }
    }

    pub fn available(&self, playlist: &ItemId, cx: &App) -> bool {
        self.session
            .read(cx)
            .features_of(Shelf::of(playlist))
            .has::<dyn Reading>()
    }

    pub fn open(&mut self, playlist: &ItemId, cx: &mut Context<Self>) {
        if self.playlist.as_ref() == Some(playlist) && self.error.is_none() {
            return;
        }
        self.playlist = Some(playlist.clone());
        self.found = None;
        self.reload(cx);
    }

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

    pub fn close(&mut self, cx: &mut Context<Self>) {
        self.playlist = None;
        self.found = None;
        self.error = None;
        self.read = None;
        cx.notify();
    }

    pub fn playlist(&self) -> Option<&ItemId> {
        self.playlist.as_ref()
    }

    pub fn participants(&self) -> Option<&Participants> {
        self.found.as_ref()
    }

    pub fn is_loading(&self) -> bool {
        self.read.is_some()
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn can_leave(&self, playlist: &ItemId, cx: &App) -> bool {
        self.playlist.as_ref() == Some(playlist)
            && self.found.as_ref().is_some_and(|found| found.can_leave)
            && self.leaver(playlist, cx).is_some()
    }

    pub fn can_invite(&self, playlist: &ItemId, cx: &App) -> bool {
        self.inviter(playlist, cx).is_some()
    }

    pub fn inviting(&self) -> bool {
        self.inviting.is_some()
    }

    pub fn invite(
        &mut self,
        playlist: &ItemId,
        done: impl FnOnce(Result<String, String>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        if self.inviting.is_some() {
            return;
        }
        let Some(inviter) = self.inviter(playlist, cx) else {
            log::warn!("members: cannot invite to this playlist");
            return;
        };
        let asked = playlist.clone();
        self.inviting = Some(self.io.load(
            async move { inviter.playlist_invite(asked.as_str()).await },
            move |this: &mut Self, link, cx| {
                this.inviting = None;
                let link = crate::settled(link, cx);
                if let Err(reason) = &link {
                    log::warn!("members: cannot make an invite: {reason}");
                }
                cx.notify();
                done(link, cx);
            },
            cx,
        ));
        cx.notify();
    }

    fn inviter(&self, playlist: &ItemId, cx: &App) -> Option<Arc<dyn PlaylistInvites>> {
        self.library
            .read(cx)
            .playlist(playlist)
            .filter(|known| known.owned)?;
        self.session
            .read(cx)
            .features_of(Shelf::of(playlist))
            .get::<dyn PlaylistInvites>()
    }

    pub fn leaving(&self) -> Option<&ItemId> {
        self.leaving.as_ref().map(|(playlist, _)| playlist)
    }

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
