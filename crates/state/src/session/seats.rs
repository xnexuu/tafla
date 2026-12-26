use std::sync::Arc;

use futures::future::BoxFuture;
use gpui::{App, Context};
use music::features::MixedPlaylists;
use music::kept::{Away, Entry, KeptSong, Seat, Seats};
use music::{MusicApi, ScanDepth, SideId, Track, TrackId};

use super::{Live, Opening, Owner, Session, SessionEvent, SessionState};
use crate::catalog::CatalogSource;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unkept {
    SwitchOff,
    SignedOut(&'static str),
    MainOnly(&'static str),
    Offline,
    OtherServer,
    Gone,
    Unknown,
    NotASong,
    Unread,
    OtherService(&'static str),
}

pub(crate) struct Claim {
    pub slot: Arc<str>,
    pub id: String,
    pub home: Option<String>,
}

pub(crate) enum Reader {
    Open(Arc<dyn MusicApi>),
    Waking(BoxFuture<'static, anyhow::Result<Option<Arc<Live>>>>),
}

impl Unkept {
    pub fn key(self) -> &'static str {
        match self {
            Self::SwitchOff => "kept-refused-switch-off",
            Self::SignedOut(_) => "kept-refused-signed-out",
            Self::MainOnly(_) => "kept-refused-main-only",
            Self::Offline => "kept-refused-offline",
            Self::OtherServer => "kept-refused-other-server",
            Self::Gone => "kept-refused-gone",
            Self::Unknown => "kept-refused-unknown",
            Self::NotASong => "kept-refused-not-a-song",
            Self::Unread => "kept-refused-unread",
            Self::OtherService(_) => "kept-refused-other-service",
        }
    }

    pub fn name(self) -> Option<&'static str> {
        match self {
            Self::SignedOut(name) | Self::MainOnly(name) | Self::OtherService(name) => Some(name),
            _ => None,
        }
    }
}

impl Claim {
    pub fn keep(self, facts: Track) -> Entry {
        Entry::Song(Box::new(KeptSong {
            slot: self.slot,
            id: self.id,
            home: self.home,
            facts,
        }))
    }
}

impl Reader {
    pub async fn open(self) -> anyhow::Result<Arc<dyn MusicApi>> {
        match self {
            Self::Open(api) => Ok(api),
            Self::Waking(waking) => match waking.await? {
                Some(live) if live.authenticated => Ok(live.api.clone()),
                _ => anyhow::bail!("the service did not take the stored sign-in"),
            },
        }
    }
}

impl Session {
    pub fn seats(&self) -> &Seats {
        &self.seats
    }

    pub fn mixes(&self) -> bool {
        self.mixed_playlists().is_some_and(|kept| kept.mixed())
    }

    pub fn away(&self, id: &TrackId) -> Option<Away> {
        self.mixed_playlists()?.away(id.side()?)
    }

    pub fn unkept(&self, id: &TrackId) -> Option<Unkept> {
        match id.is_local() {
            true => None,
            false => self.claim(id).err(),
        }
    }

    pub(crate) fn mixed_playlists(&self) -> Option<Arc<dyn MixedPlaylists>> {
        self.local_features.get::<dyn MixedPlaylists>()
    }

    pub(crate) fn bare_files(&self) -> bool {
        self.bare_files
    }

    pub(crate) fn kept_id(&self, id: TrackId) -> TrackId {
        match (id, &self.seats.main) {
            (TrackId::Provider(id), Some(main)) => TrackId::from(SideId {
                slot: main.slot.clone(),
                id,
            }),
            (id, _) => id,
        }
    }

    pub(crate) fn seated_id(&self, id: TrackId) -> TrackId {
        let main = self.seats.main.as_ref();
        match id.side() {
            Some(side) if main.is_some_and(|main| main.slot == side.slot) => {
                TrackId::Provider(side.id.clone())
            }
            _ => id,
        }
    }

    pub(crate) fn claim(&self, id: &TrackId) -> Result<Claim, Unkept> {
        if id.is_local() || id.is_station() {
            return Err(Unkept::NotASong);
        }
        if !self.seats.mixing {
            return Err(Unkept::SwitchOff);
        }
        let Owner {
            provider,
            id: native,
        } = self.owner_of(id).ok_or(Unkept::Unknown)?;
        let name = provider.name();
        let song = SideId {
            slot: provider.slug().into(),
            id: native,
        };
        match self.mixed_playlists().and_then(|kept| kept.away(&song)) {
            _ if song.id.is_empty() => return Err(Unkept::NotASong),
            Some(Away::Unreadable) => return Err(Unkept::NotASong),
            Some(Away::OtherServer) => return Err(Unkept::OtherServer),
            Some(Away::Unknown) => return Err(Unkept::Unknown),
            Some(Away::Gone) => return Err(Unkept::Gone),
            Some(Away::SignedOut) => return Err(Unkept::SignedOut(name)),
            Some(Away::SwitchOff | Away::MainOnly | Away::Offline) | None => {}
        }
        let main = self.seats.main.iter();
        let known = self.seats.known.iter().filter(|_| !id.of_main());
        let seat = main.chain(known).find(|seat| seat.slot == song.slot);
        let home = seat.ok_or(Unkept::SignedOut(name))?.home.clone();
        Ok(Claim {
            slot: song.slot,
            id: song.id,
            home,
        })
    }

    pub(crate) fn claim_of_main(&self, id: &str) -> Result<Claim, Unkept> {
        if !self.seats.mixing {
            return Err(Unkept::SwitchOff);
        }
        let main = self.seats.main.as_ref().ok_or(Unkept::Unknown)?;
        Ok(Claim {
            slot: main.slot.clone(),
            id: id.to_owned(),
            home: main.home.clone(),
        })
    }

    fn leads(&self, slot: &str) -> bool {
        let main = self.seats.main.as_ref();
        main.is_some_and(|main| *main.slot == *slot)
    }

    pub(crate) fn readable(&self, slot: &str) -> Result<&'static str, Unkept> {
        let name = self.service_name(slot).ok_or(Unkept::Unknown)?;
        let reached = match self.leads(slot) {
            true => self.client.is_some(),
            false => !self.seats.offline,
        };
        if !reached {
            return Err(Unkept::Offline);
        }
        match self.leads(slot) || self.side_eligible(slot) {
            true => Ok(name),
            false => Err(Unkept::MainOnly(name)),
        }
    }

    pub(crate) fn reader(&self, slot: &str) -> Result<Reader, Unkept> {
        if self.leads(slot) {
            let client = self.client.clone();
            return client.map(Reader::Open).ok_or(Unkept::Offline);
        }
        let name = self.readable(slot)?;
        match self.opening(slot) {
            Some(Opening::Live(api, ..)) => Ok(Reader::Open(api)),
            Some(Opening::Shared(waking)) => Ok(Reader::Waking(waking)),
            Some(Opening::Stored(_)) | None => Err(Unkept::MainOnly(name)),
        }
    }

    pub(super) fn stored_accounts(&self) -> Vec<Seat> {
        self.providers
            .iter()
            .filter(|provider| provider.stored() && !provider.stored_guest())
            .map(|provider| Seat {
                slot: provider.slug().into(),
                home: provider.location(),
            })
            .collect()
    }

    pub(super) fn tell_seats(&mut self, cx: &mut Context<Self>) {
        let seats = self.seats_now(cx);
        if seats == self.seats {
            return;
        }
        self.seats = seats;
        let Some(kept) = self.mixed_playlists() else {
            return;
        };
        kept.seat(self.seats.clone());
        if !kept.mixed() {
            return;
        }
        if let Some(api) = self.local_client.clone() {
            let catalog = CatalogSource::new(api, &self.local_features);
            self.local_catalog = Some(Arc::new(catalog));
        }
        cx.emit(SessionEvent::LocalChanged);
    }

    pub(super) fn seat_files(&mut self, cx: &App) {
        self.seats = self.seats_now(cx);
        if let Some(kept) = self.mixed_playlists() {
            kept.seat(self.seats.clone());
        }
    }

    pub(super) fn keeps_files(&self, cx: &App) -> bool {
        self.mixes()
            || self
                .local_provider
                .kept_songs()
                .is_some_and(|kept| kept || self.settings.read(cx).all_services())
    }

    pub fn opening_files(&self) -> bool {
        self.files_opening
    }

    pub(super) fn follow_files(&mut self, cx: &mut Context<Self>) {
        let on = self.settings.read(cx).all_services();
        if !self.local_folders.is_empty() || on == self.bare_files {
            return;
        }
        if self.keeps_files(cx) != self.bare_files {
            self.rescan_local(ScanDepth::Quick, cx);
        }
    }

    fn seats_now(&self, cx: &App) -> Seats {
        let settings = self.settings.read(cx);
        let main = self.main_seat();
        let beside = self.all_services && main.is_some();
        let sides = self
            .accounts
            .iter()
            .filter(|seat| beside && self.side_stored(&seat.slot) && Some(*seat) != main.as_ref())
            .cloned()
            .collect();
        let mut services: Vec<Arc<str>> = Vec::new();
        for provider in &self.providers {
            if !services.iter().any(|kind| **kind == *provider.kind()) {
                services.push(provider.kind().into());
            }
        }
        Seats {
            main,
            sides,
            known: self.accounts.clone(),
            services,
            mixing: settings.all_services(),
            offline: settings.offline_mode() || matches!(self.state, SessionState::Offline(_)),
        }
    }

    fn main_seat(&self) -> Option<Seat> {
        let led = match &self.state {
            SessionState::SignedIn(_) | SessionState::Offline(_) | SessionState::Restoring => true,
            SessionState::Authorizing(_) => self.resume.is_some(),
            SessionState::SignedOut | SessionState::Failed(_) => false,
        };
        let index = self.active.filter(|_| led && !self.local_only)?;
        let provider = &self.providers[index];
        let stored = self
            .accounts
            .iter()
            .find(|seat| *seat.slot == *provider.slug());
        Some(stored.cloned().unwrap_or_else(|| Seat {
            slot: provider.slug().into(),
            home: provider.location(),
        }))
    }
}

#[cfg(test)]
impl Session {
    pub(crate) fn serve_files(&mut self, files: music::ProviderSession, cx: &mut Context<Self>) {
        let catalog = CatalogSource::new(files.api.clone(), &files.features);
        self.local_catalog = Some(Arc::new(catalog));
        self.local_client = Some(files.api);
        self.local_features = files.features;
        self.seat_files(cx);
        cx.notify();
        cx.emit(SessionEvent::LocalChanged);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant};

    use gpui::{AppContext as _, Entity, TestAppContext};
    use music::{Features, UserProfile};

    use super::*;
    use crate::side_audit::drawer::{Drawer, Files, Silent};
    use crate::side_audit::main_service::{MAIN, Main, Service};
    use crate::{AppSettings, Io, Shelf};

    const SIDE: &str = "soundcloud";

    struct Bench {
        session: Entity<Session>,
        settings: Entity<AppSettings>,
        drawer: Arc<Drawer>,
        _root: tempfile::TempDir,
    }

    impl Bench {
        fn new(kept_songs: Option<bool>, on: bool, cx: &mut TestAppContext) -> Self {
            rustls::crypto::ring::default_provider()
                .install_default()
                .ok();
            cx.executor().allow_parking();
            let root = tempfile::tempdir().unwrap();
            let io = Io::new().unwrap();
            cx.update(|cx| cx.set_global(io.clone()));
            let settings = cx.new(|_| AppSettings::scratch(root.path()));
            settings.update(cx, |settings, cx| settings.set_all_services(on, cx));
            let drawer = Arc::<Drawer>::default();
            let files = Arc::new(Files {
                drawer: drawer.clone(),
                kept_songs,
            });
            let cloud = Arc::new(Service {
                name: "SoundCloud",
                slug: SIDE,
            });
            let session = cx.new(|cx| {
                let services: Vec<Arc<dyn music::MusicProvider>> = vec![Service::main(), cloud];
                Session::new(services, files, settings.clone(), io, cx)
            });
            let bench = Self {
                session,
                settings,
                drawer,
                _root: root,
            };
            bench.led_by(MAIN, cx);
            bench
        }

        fn led_by(&self, slug: &str, cx: &mut TestAppContext) {
            self.session.update(cx, |session, cx| {
                session.serve(slug, Main::new(), Features::default());
                let me = UserProfile {
                    id: "me".to_owned(),
                    display_name: "Me".to_owned(),
                    avatar: None,
                };
                session.sign_in_as(Some(me), Features::default());
                cx.notify();
            });
            cx.run_until_parked();
        }

        fn serves_files(&self, cx: &mut TestAppContext) {
            let files = self.drawer.session(Arc::new(Silent));
            self.session
                .update(cx, |session, cx| session.serve_files(files, cx));
            cx.run_until_parked();
        }

        fn set(&self, on: bool, cx: &mut TestAppContext) {
            self.settings
                .update(cx, |settings, cx| settings.set_all_services(on, cx));
            cx.run_until_parked();
        }

        fn has_files(&self, wanted: bool, cx: &mut TestAppContext) -> bool {
            let start = Instant::now();
            let wait = match wanted {
                true => Duration::from_secs(30),
                false => Duration::from_millis(60),
            };
            loop {
                cx.run_until_parked();
                let has = self
                    .session
                    .read_with(cx, |session, _| session.local_client().is_some());
                if (has && wanted) || start.elapsed() > wait {
                    return has;
                }
                std::thread::sleep(Duration::from_millis(2));
            }
        }

        fn claimed(&self, id: &str, cx: &mut TestAppContext) -> Result<String, Unkept> {
            self.session.read_with(cx, |session, _| {
                let claim = session.claim(&TrackId::from(id))?;
                Ok(format!("side:{}:{}", claim.slot, claim.id))
            })
        }
    }

    #[gpui::test]
    fn the_files_know_who_is_main_before_anyone_hears_of_it(cx: &mut TestAppContext) {
        let bench = Bench::new(None, true, cx);
        let heard = Rc::<RefCell<Vec<Option<String>>>>::default();
        let (told, drawer) = (heard.clone(), bench.drawer.clone());
        let _watch = cx.update(|cx| {
            cx.subscribe(&bench.session, move |_, event: &SessionEvent, _| {
                if let SessionEvent::LocalChanged = event {
                    told.borrow_mut().push(drawer.main());
                }
            })
        });
        let named = |slug: &str| Some(slug.to_owned());
        bench.serves_files(cx);
        assert_eq!(heard.take(), [named(MAIN)]);

        bench.led_by(SIDE, cx);
        assert_eq!(bench.drawer.main(), named(SIDE));
        assert!(heard.take().is_empty(), "nothing kept here needs a reload");

        bench.drawer.mixed.store(true, Ordering::SeqCst);
        let catalog = |cx: &mut TestAppContext| {
            bench
                .session
                .read_with(cx, |session, _| session.catalog(Shelf::Local).unwrap())
        };
        let former = catalog(cx);
        bench.led_by(MAIN, cx);
        assert_eq!(heard.take(), [named(MAIN)]);
        assert!(!Arc::ptr_eq(&former, &catalog(cx)));

        bench.session.update(cx, |session, cx| {
            session.switch(SIDE, cx);
            assert_eq!(session.provider_slug(), Some(SIDE));
        });
        cx.run_until_parked();
        assert_eq!(heard.take(), [named(SIDE)]);

        bench.set(false, cx);
        assert_eq!(heard.take(), [named(SIDE)]);
    }

    #[gpui::test]
    fn files_open_without_a_folder_only_when_something_may_be_kept(cx: &mut TestAppContext) {
        for (kept, on, opens) in [
            (None, true, false),
            (None, false, false),
            (Some(false), false, false),
            (Some(false), true, true),
            (Some(true), false, true),
        ] {
            let bench = Bench::new(kept, on, cx);
            assert_eq!(bench.has_files(opens, cx), opens, "{kept:?} {on}");
            bench.session.read_with(cx, |session, _| {
                assert!(!session.scanning());
                assert!(session.local_paths().is_empty());
            });
        }

        let bench = Bench::new(Some(false), false, cx);
        bench.set(true, cx);
        assert!(bench.has_files(true, cx));
        bench.drawer.mixed.store(true, Ordering::SeqCst);
        bench.set(false, cx);
        assert!(bench.has_files(true, cx));
        bench.set(true, cx);
        bench.drawer.mixed.store(false, Ordering::SeqCst);
        bench.set(false, cx);
        assert!(!bench.has_files(false, cx));
    }

    #[gpui::test]
    fn a_song_is_claimed_for_the_account_it_plays_from(cx: &mut TestAppContext) {
        let bench = Bench::new(None, true, cx);
        bench.serves_files(cx);
        let kept = |row: &str| Ok::<_, Unkept>(row.to_owned());
        assert_eq!(bench.claimed("7", cx), kept("side:spotify:7"));
        assert_eq!(
            bench.claimed("side:soundcloud:7", cx),
            kept("side:soundcloud:7")
        );
        assert_eq!(bench.claimed("local:/a.mp3", cx), Err(Unkept::NotASong));
        assert_eq!(bench.claimed("", cx), Err(Unkept::NotASong));
        assert_eq!(bench.claimed("side:nowhere:7", cx), Err(Unkept::Unknown));

        let picked = bench
            .session
            .read_with(cx, |session, _| session.kept_id("7".into()));
        bench.led_by(SIDE, cx);
        assert_eq!(bench.claimed("7", cx), kept("side:soundcloud:7"));
        assert_eq!(
            bench.claimed(&picked.to_string(), cx),
            kept("side:spotify:7")
        );

        bench.set(false, cx);
        for id in ["7", "side:spotify:7"] {
            assert_eq!(bench.claimed(id, cx), Err(Unkept::SwitchOff));
        }
    }

    #[gpui::test]
    fn songs_that_cannot_play_are_counted_under_what_would_help(cx: &mut TestAppContext) {
        let bench = Bench::new(None, true, cx);
        bench.serves_files(cx);
        let absences = |ids: &[&str], cx: &mut TestAppContext| {
            let tracks: Vec<Track> = ids
                .iter()
                .map(|id| Track {
                    id: Some(TrackId::from(*id)),
                    ..Track::default()
                })
                .collect();
            bench.session.read_with(cx, |session, _| {
                let found = session.absences(&tracks).into_iter();
                found
                    .map(|absent| (absent.away, absent.name, absent.count))
                    .collect::<Vec<_>>()
            })
        };
        let both = [
            "7",
            "side:soundcloud:7",
            "local:/a.mp3",
            "side:soundcloud:8",
        ];
        assert_eq!(absences(&both, cx), []);
        bench.set(false, cx);
        assert_eq!(absences(&both, cx), [(Away::SwitchOff, None, 2)]);

        bench.led_by(SIDE, cx);
        let led_by_side = ["side:spotify:7", "7", "side:nowhere:7", "side:spotify:8"];
        let main_only = [
            (Away::MainOnly, Some("Spotify"), 2),
            (Away::Unknown, None, 1),
        ];
        assert_eq!(absences(&led_by_side, cx), main_only);
        bench.set(true, cx);
        assert_eq!(absences(&led_by_side, cx), main_only);
    }

    #[gpui::test]
    fn a_song_nobody_named_is_called_by_its_service(cx: &mut TestAppContext) {
        let bench = Bench::new(None, true, cx);
        bench.serves_files(cx);
        let called = |id: &str, name: &str| {
            let track = Track {
                id: Some(TrackId::from(id)),
                name: name.to_owned(),
                ..Track::default()
            };
            bench
                .session
                .read_with(cx, |session, _| session.unnamed(&track))
                .map(String::from)
        };
        let named = |name: &str| Some(name.to_owned());
        assert_eq!(called("7", ""), named("Song from Spotify"));
        assert_eq!(
            called("side:soundcloud:7", ""),
            named("Song from SoundCloud")
        );
        assert_eq!(
            called("side:nowhere:7", ""),
            named("Song from another service")
        );
        assert_eq!(called("side:soundcloud:7", "Nocturne"), None);
        assert_eq!(called("local:/a.mp3", ""), None);
    }
}
