use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::Result;
use async_trait::async_trait;
use gpui::{App, AppContext as _, Context, Entity, TestAppContext};
use music::{
    ArtistRef, ItemId, LyricsHit, LyricsProvider, LyricsQuery, PlaybackEvent, PlaybackFactory,
    Track, TrackId, UserProfile,
};
use scrobble::{Account, Link, Play, Secret, Service as Submits};
use storage::{Cache, Database};
use ui::{Pin, PinKind};

use crate::canvas::TrackCanvas;
use crate::discord::Discord;
use crate::history::History;
use crate::library::{Addition, Leaving, Library};
use crate::listening::Listening;
use crate::pins::{PinSort, Pins};
use crate::playback::tests::{Deck, Maker, Voice};
use crate::sheets::Sheets;
use crate::sponsorblock::SponsorBlock;
use crate::statistics::{Look, Period};
use crate::{
    AiFilter, Comments, Cover, Devices, DiscordBadge, Io, Lyrics, Network, Portraits, Reposts,
    Scrobbling, Shelf, SideStatus, Statistics,
};
use main_service::{MAIN, Main, MainLyrics, Service};

mod main_service;

const SLOT: &str = "soundcloud";
const NATIVE: &str = "9081726354";
const TITLE: &str = "Sidewalk Nocturne";
const ARTIST: &str = "Quiet Aurelia";
const ALBUM: &str = "Paper Lanterns";
const COVER: &str = "https://i1.sndcdn.com/lantern.jpg";
const ISRC: &str = "QZSID2600001";
const LENGTH: Duration = Duration::from_secs(180);
const MIX: &str = "mix";

type Action = (&'static str, &'static [&'static str], fn(&mut Stage, Track));

const ACTIONS: &[Action] = &[
    (
        "playing it through",
        &[
            "report_play",
            "report",
            "played",
            "streamed",
            "publish",
            "lyrics",
            "share_url",
            "artist_images",
            "skip_segments",
            "comments",
            "engagement",
        ],
        |stage, song| {
            stage.starts(vec![song]);
            stage.plays();
            stage.hears_out();
            stage.act(|stage, cx| {
                stage
                    .playback
                    .update(cx, |it, cx| it.seek(Duration::from_secs(9), cx))
            });
            stage.says(|id| PlaybackEvent::Seeked {
                id,
                at: Duration::from_secs(9),
            });
            stage.act(|stage, cx| stage.playback.update(cx, |it, cx| it.pause(cx)));
            stage.says(|id| PlaybackEvent::Paused {
                id,
                at: Duration::from_secs(9),
            });
            stage.act(|stage, cx| stage.playback.update(cx, |it, cx| it.resume(cx)));
            stage.plays();
            stage.says(|id| PlaybackEvent::Ended { id });
        },
    ),
    ("library.toggle", &["set_track_saved"], |stage, song| {
        stage.library(|it, cx| it.toggle(song, cx))
    }),
    ("library.save_track", &["set_track_saved"], |stage, song| {
        stage.library(|it, cx| drop(it.save_track(song, true, cx)))
    }),
    (
        "library.save_tracks",
        &["set_track_saved"],
        |stage, song| stage.library(|it, cx| it.save_tracks(vec![song], true, cx)),
    ),
    (
        "library.set_track_in_library",
        &["set_in_library"],
        |stage, song| stage.library(|it, cx| it.set_track_in_library(song, true, cx)),
    ),
    (
        "library.set_track_in_library, out",
        &["set_in_library"],
        |stage, song| stage.library(|it, cx| it.set_track_in_library(song, false, cx)),
    ),
    (
        "library.create_playlist",
        &["create_playlist", "add_tracks_to_playlist"],
        |stage, song| {
            let songs = Addition::Tracks(vec![id(&song)]);
            stage.library(|it, cx| {
                it.create_playlist("Road".to_owned(), songs, Shelf::Streaming, cx)
            })
        },
    ),
    (
        "library.add_to_playlist",
        &["add_tracks_to_playlist"],
        |stage, song| stage.library(|it, cx| it.add_to_playlist(mix(), id(&song), cx)),
    ),
    (
        "library.add_tracks_to_playlist",
        &["add_tracks_to_playlist"],
        |stage, song| {
            let songs = Addition::Tracks(vec![id(&song), id(&song)]);
            stage.library(|it, cx| it.add_tracks_to_playlist(mix(), songs, cx))
        },
    ),
    (
        "library.move_to_playlist",
        &["add_tracks_to_playlist", "remove_track_from_playlist"],
        |stage, song| {
            let from = Leaving::Playlist(ItemId::provider("left"));
            stage.library(|it, cx| it.move_to_playlist(mix(), id(&song), from, cx))
        },
    ),
    (
        "library.move_to_playlist, from the likes",
        &["add_tracks_to_playlist"],
        |stage, song| {
            stage.library(|it, cx| it.move_to_playlist(mix(), id(&song), Leaving::Liked, cx))
        },
    ),
    (
        "library.remove_from_playlist",
        &["remove_tracks_from_playlist"],
        |stage, song| stage.library(|it, cx| it.remove_from_playlist(mix(), id(&song), cx)),
    ),
    (
        "library.remove_tracks_from_playlist",
        &["remove_tracks_from_playlist"],
        |stage, song| {
            let rows = vec![id(&song), id(&song)];
            stage.library(|it, cx| {
                it.remove_tracks_from_playlist(mix(), rows, cx);
            })
        },
    ),
    (
        "library.reorder_playlist",
        &["reorder_playlist"],
        |stage, song| {
            let seen = vec![id(&song), TrackId::from("x")];
            let wanted = vec![TrackId::from("x"), id(&song)];
            stage.library(|it, cx| it.reorder_playlist(mix(), seen, wanted, cx))
        },
    ),
    ("library.liked_elsewhere", &[], |stage, song| {
        stage.library(|it, cx| it.liked_elsewhere(&id(&song), Some(song.clone()), cx))
    }),
    ("library.hide_local_tracks", &[], |stage, song| {
        stage.library(|it, cx| it.hide_local_tracks(&[id(&song)], cx))
    }),
    ("pins.toggle", &[], |stage, song| {
        stage.pins(|it, cx| it.toggle(pin(&song), cx))
    }),
    ("pins.place", &[], |stage, song| {
        stage.pins(|it, cx| it.place(pin(&song), Some(0), cx))
    }),
    ("pins.shelve", &[], |stage, song| {
        stage.pins(|it, cx| it.shelve(pin(&song), 0, cx))
    }),
    ("pins.unpin", &[], |stage, song| {
        stage.pins(|it, cx| it.unpin(pin(&song), cx))
    }),
    ("pins.choose", &[], |stage, song| {
        stage.pins(|it, cx| {
            it.toggle(pin(&song), cx);
            it.choose(PinSort::Alphabetical, cx)
        })
    }),
    ("pins.restation", &[], |stage, song| {
        stage.pins(|it, cx| it.restation(&id(&song).to_string(), Some(&song), cx))
    }),
    ("history.refresh", &["recently_played_page"], |stage, _| {
        stage.history(|it, cx| it.refresh(cx))
    }),
    ("history.reload", &["recently_played_page"], |stage, _| {
        stage.history(|it, cx| it.reload(cx))
    }),
    ("history.more", &[], |stage, _| {
        stage.history(|it, cx| it.more(cx))
    }),
    ("history.remove", &[], |stage, song| {
        stage.history(|it, cx| {
            let played = it.tracks().iter().find(|held| held.id == song.id).cloned();
            it.remove(&played.expect("the song is in the history"), cx)
        })
    }),
    ("history.clear", &[], |stage, _| {
        stage.history(|it, cx| it.clear(cx))
    }),
    ("statistics.load", &[], |stage, _| {
        stage.statistics(|it, cx| it.load(cx))
    }),
    ("statistics.show", &[], |stage, _| {
        stage.statistics(|it, cx| it.show(Look::new(Period::Month), cx))
    }),
    ("statistics.count_plays", &[], |stage, _| {
        stage.statistics(|it, cx| it.count_plays(cx))
    }),
    ("lyrics.choose", &[], |stage, _| {
        stage.act(|stage, cx| stage.lyrics.update(cx, |it, cx| it.choose(1, cx)))
    }),
    ("lyrics.for_song", &["lyrics"], |stage, song| {
        stage.act(|stage, cx| {
            let found = stage.lyrics.read(cx).for_song(&id(&song), &song, cx);
            found.detach()
        })
    }),
    ("scrobbling.set_enabled", &[], |stage, _| {
        for on in [false, true] {
            stage.scrobbling(|it, cx| it.set_enabled("friends", on, cx));
        }
    }),
    ("scrobbling.cancel", &[], |stage, _| {
        stage.scrobbling(|it, cx| it.cancel(cx))
    }),
    ("listening.show_code", &[], |stage, _| {
        stage.listening(|it, cx| it.show_code(true, cx))
    }),
    ("listening.show_join", &[], |stage, _| {
        stage.listening(|it, cx| it.show_join(false, cx))
    }),
    ("listening.leave", &[], |stage, _| {
        stage.listening(|it, cx| it.leave(cx))
    }),
    ("reposts.toggle", &["set_reposted"], |stage, song| {
        stage.act(|stage, cx| stage.reposts.update(cx, |it, cx| it.toggle(&id(&song), cx)))
    }),
    ("canvas.want", &["canvas"], |stage, song| {
        stage.act(|stage, cx| stage.canvas.update(cx, |it, cx| it.want(&id(&song), cx)))
    }),
];

const WATCHED: &[(&str, &str)] = &[
    ("library", include_str!("../library.rs")),
    ("pins", include_str!("../pins.rs")),
    ("history", include_str!("../history.rs")),
    ("lyrics", include_str!("../lyrics.rs")),
    ("statistics", include_str!("../statistics/mod.rs")),
    ("scrobbling", include_str!("../scrobble/mod.rs")),
    ("listening", include_str!("../listening/mod.rs")),
    ("reposts", include_str!("../reposts.rs")),
    ("canvas", include_str!("../canvas.rs")),
];

const TAKES_NO_SONG: &[&str] = &[
    "library.set_pinned",
    "library.create_folder",
    "library.rename_folder",
    "library.delete_folder",
    "library.move_to_folder",
    "library.add_local_folder",
    "library.add_local_folders",
    "library.remove_local_folder",
    "library.rescan_local",
    "library.set_album_in_library",
    "library.toggle_album",
    "library.heart_album",
    "library.toggle_artist",
    "library.heart_artist",
    "library.open_smart_playlist",
    "library.close_smart_playlist",
    "library.create_smart_playlist",
    "library.save_smart_playlist",
    "library.import_playlist",
    "library.export_playlist",
    "library.rename_playlist",
    "library.set_playlist_public",
    "library.edit_playlist",
    "library.delete_playlist",
    "library.add_playlist_to_library",
    "library.remove_playlist_from_library",
    "library.remove_playlists_from_library",
    "library.read_playlists",
    "library.refresh",
    "library.reload",
    "scrobbling.connect",
    "scrobbling.disconnect",
    "listening.start",
    "listening.join",
    "listening.save_server",
];

#[derive(Default)]
struct Outside {
    told: Mutex<Vec<(&'static str, Play)>>,
    asked: Mutex<Vec<LyricsQuery>>,
}

struct Friends(Arc<Outside>);

#[async_trait]
impl Submits for Friends {
    fn id(&self) -> &'static str {
        "friends"
    }

    fn link(&self) -> Link {
        Link::Browser
    }

    async fn connect(&self, _: Secret) -> Result<Account> {
        anyhow::bail!("nothing to link")
    }

    async fn now_playing(&self, _: &Account, play: &Play, _: Duration) -> Result<()> {
        self.0.told.lock().unwrap().push(("now", play.clone()));
        Ok(())
    }

    async fn scrobble(&self, _: &Account, plays: &[Play]) -> Result<()> {
        let plays = plays.iter().map(|play| ("listen", play.clone()));
        self.0.told.lock().unwrap().extend(plays);
        Ok(())
    }
}

struct Public(Arc<Outside>);

#[async_trait]
impl LyricsProvider for Public {
    fn name(&self) -> &'static str {
        "LrcLib"
    }

    async fn search(&self, query: &LyricsQuery) -> Result<Vec<LyricsHit>> {
        self.0.asked.lock().unwrap().push(query.clone());
        Ok(Vec::new())
    }
}

struct Stage<'a> {
    deck: Deck<'a>,
    voice: Voice,
    main: Arc<Main>,
    outside: Arc<Outside>,
    database: Database,
    session_told: Box<dyn FnMut() -> Vec<String>>,
    shared: Vec<String>,
    library: Entity<Library>,
    pins: Entity<Pins>,
    history: Entity<History>,
    statistics: Entity<Statistics>,
    scrobbling: Entity<Scrobbling>,
    lyrics: Entity<Lyrics>,
    listening: Entity<Listening>,
    discord: Entity<Discord>,
    reposts: Entity<Reposts>,
    canvas: Entity<TrackCanvas>,
    playback: Entity<crate::Playback>,
    _others: (
        Entity<Comments>,
        Entity<SponsorBlock>,
        Entity<AiFilter>,
        Entity<Devices>,
    ),
    _root: tempfile::TempDir,
}

impl<'a> Stage<'a> {
    fn new(cx: &'a mut TestAppContext) -> Self {
        cx.executor().allow_parking();
        let mut deck = Deck::new(false, &["first"], cx);
        let root = tempfile::tempdir().unwrap();
        let (session, settings) = deck.owners();
        let (playback, queue) = (deck.playback.clone(), deck.queue());
        let main = Main::new();
        let features = main.features();
        session.update(deck.cx, |session, _| {
            session.use_provider(Service::main());
            session.serve(MAIN, main.clone(), features.clone());
            let me = UserProfile {
                id: "me".to_owned(),
                display_name: "Me".to_owned(),
                avatar: None,
            };
            session.sign_in_as(Some(me), features);
        });
        settings.update(deck.cx, |settings, cx| {
            settings.set_all_services(true, cx);
            settings.set_discord_presence(true, cx);
            settings.set_discord_provider_button(true, cx);
            settings.set_discord_badge(DiscordBadge::Artist, cx);
            settings.set_discord_hide_on_connect(false, cx);
            settings.set_sponsorblock(true, cx);
            settings.set_skip_ai_music(true, cx);
        });
        let voice = Voice::default();
        let maker = Arc::new(Maker {
            named: "side ",
            voice: Some(voice.clone()),
            joins: deck.joins.clone(),
            gains: Default::default(),
            calls: deck.log.clone(),
            gathers: false,
            jam: Default::default(),
        });
        session.update(deck.cx, |session, cx| {
            let cloud = Arc::new(Service {
                name: "SoundCloud",
                slug: SLOT,
            });
            let maker: Arc<dyn PlaybackFactory> = maker;
            session.seat_side(cloud, SideStatus::Live, Some(maker), cx)
        });

        let cx = &mut *deck.cx;
        let io = cx.update(|cx| Io::global(cx));
        let database = Database::at(root.path().join("plays.sqlite"));
        let cache = Cache::at(root.path().join("cache.sqlite"));
        let outside = Arc::<Outside>::default();
        let library = cx.new(|cx| Library::new(session.clone(), io.clone(), cache.clone(), cx));
        let pins = cx.new(|cx| Pins::new(settings.clone(), library.clone(), session.clone(), cx));
        let history = cx.new(|cx| {
            History::new(
                session.clone(),
                playback.clone(),
                database.clone(),
                io.clone(),
                cx,
            )
        });
        let statistics = cx.new(|cx| {
            Statistics::new(
                session.clone(),
                playback.clone(),
                &history,
                database.clone(),
                io.clone(),
                cx,
            )
        });
        let scrobbling = cx.new(|cx| {
            let account = Account {
                session: "open".to_owned(),
                ..Account::default()
            };
            Scrobbling::over(
                playback.clone(),
                session.clone(),
                settings.clone(),
                vec![(Arc::new(Friends(outside.clone())), account)],
                database.clone(),
                io.clone(),
                cx,
            )
        });
        let lyrics = cx.new(|cx| {
            Lyrics::over(
                (playback.clone(), queue.clone()),
                session.clone(),
                settings.clone(),
                vec![
                    Arc::new(MainLyrics(main.clone())),
                    Arc::new(Public(outside.clone())),
                ],
                Sheets::new(cache),
                io.clone(),
                cx,
            )
        });
        let listening = cx.new(|cx| {
            Listening::new(
                playback.clone(),
                queue.clone(),
                session.clone(),
                settings.clone(),
                io.clone(),
                cx,
            )
        });
        let devices = cx.new(|cx| {
            Devices::new(
                playback.clone(),
                queue.clone(),
                library.clone(),
                settings.clone(),
                session.clone(),
                io.clone(),
                cx,
            )
        });
        let cover = cx.new(|cx| Cover::new(session.clone(), playback.clone(), io.clone(), cx));
        let portraits = cx.new(|cx| Portraits::new(session.clone(), io.clone(), cx));
        let discord = cx.new(|cx| {
            Discord::new(
                playback.clone(),
                settings.clone(),
                session.clone(),
                cover,
                portraits,
                devices.clone(),
                cx,
            )
        });
        let reposts = cx.new(|cx| Reposts::new(session.clone(), io.clone(), cx));
        let canvas = cx.new(|cx| TrackCanvas::new(session.clone(), io.clone(), cx));
        let comments = cx.new(|cx| {
            let mut comments = Comments::new(
                playback.clone(),
                session.clone(),
                reposts.clone(),
                io.clone(),
                cx,
            );
            comments.want(true, cx);
            comments
        });
        let network = cx.new(|cx| Network::new(session.clone(), settings.clone(), io.clone(), cx));
        let sponsorblock = cx.new(|cx| {
            SponsorBlock::new(
                playback.clone(),
                session.clone(),
                settings.clone(),
                &network,
                cx,
            )
        });
        let ai_filter =
            cx.new(|cx| AiFilter::new(playback.clone(), queue, session, settings, &network, cx));
        let session_told = listening.update(cx, |listening, cx| listening.seat(MAIN, cx));

        let mut stage = Self {
            deck,
            voice,
            main,
            outside,
            database,
            session_told: Box::new(session_told),
            shared: Vec::new(),
            library,
            pins,
            history,
            statistics,
            scrobbling,
            lyrics,
            listening,
            discord,
            reposts,
            canvas,
            playback,
            _others: (comments, sponsorblock, ai_filter, devices),
            _root: root,
        };
        stage.settle();
        stage.forget();
        stage
    }

    fn act(&mut self, act: impl FnOnce(&Self, &mut App)) {
        let cx = self.deck.cx.clone();
        cx.update(|cx| act(self, cx));
        cx.run_until_parked();
    }

    fn library(&mut self, act: impl FnOnce(&mut Library, &mut Context<Library>)) {
        self.act(|stage, cx| stage.library.update(cx, act));
    }

    fn pins(&mut self, act: impl FnOnce(&mut Pins, &mut Context<Pins>)) {
        self.act(|stage, cx| stage.pins.update(cx, act));
    }

    fn history(&mut self, act: impl FnOnce(&mut History, &mut Context<History>)) {
        self.act(|stage, cx| stage.history.update(cx, act));
    }

    fn statistics(&mut self, act: impl FnOnce(&mut Statistics, &mut Context<Statistics>)) {
        self.act(|stage, cx| stage.statistics.update(cx, act));
    }

    fn scrobbling(&mut self, act: impl FnOnce(&mut Scrobbling, &mut Context<Scrobbling>)) {
        self.act(|stage, cx| stage.scrobbling.update(cx, act));
    }

    fn listening(&mut self, act: impl FnOnce(&mut Listening, &mut Context<Listening>)) {
        self.act(|stage, cx| stage.listening.update(cx, act));
    }

    fn starts(&mut self, songs: Vec<Track>) {
        self.act(|stage, cx| {
            stage
                .playback
                .update(cx, |it, cx| it.start(songs, 0, None, cx))
        });
        self.settle();
    }

    fn says(&mut self, event: impl FnOnce(Option<TrackId>) -> PlaybackEvent) {
        let now = self.deck.cx.read_entity(&self.playback, |playback, _| {
            playback.track().and_then(|track| track.id.clone())
        });
        match now.as_ref().and_then(TrackId::side) {
            Some(side) => {
                let event = event(Some(TrackId::Provider(side.id.clone())));
                let voice = self.voice.lock().unwrap();
                let voice = voice.as_ref().expect("the side engine is up");
                voice.unbounded_send(event).unwrap();
            }
            None => self.deck.hear(event),
        }
        self.settle();
    }

    fn plays(&mut self) {
        self.says(|id| PlaybackEvent::Playing {
            id,
            at: Duration::ZERO,
        });
        let (state, _) = self.deck.state();
        assert_eq!(state, crate::PlaybackState::Playing);
    }

    fn hears_out(&mut self) {
        self.scrobbling(|it, cx| it.hears_out(LENGTH, cx));
        self.settle();
    }

    fn settle(&mut self) {
        for _ in 0..12 {
            self.deck.wait(Duration::from_millis(600));
            std::thread::sleep(Duration::from_millis(3));
        }
        self.deck.wait(Duration::ZERO);
        self.shared.extend((self.session_told)());
    }

    fn forget(&mut self) {
        self.main.forget();
        self.deck.calls();
        self.shared.clear();
    }

    fn shows(&mut self) -> String {
        self.deck
            .cx
            .read_entity(&self.discord, |discord, _| discord.shows())
    }

    fn told_the_main_account(&mut self) -> Vec<String> {
        let calls = self.main.calls();
        let calls = calls
            .iter()
            .filter(|call| call.says_something())
            .map(|call| format!("{}: {}", call.name, call.about));
        let engine = self.deck.calls();
        let engine = engine
            .iter()
            .filter(|call| call.contains(NATIVE) && !call.starts_with("side "))
            .map(|call| format!("engine: {call}"));
        calls.chain(engine).collect()
    }

    fn queued(&mut self) -> Vec<String> {
        let queue = self.deck.queue();
        self.deck.cx.read_entity(&queue, |queue, _| {
            let songs = queue.tracks().filter_map(|track| track.id.as_ref());
            songs.map(ToString::to_string).collect()
        })
    }

    fn stored(&self) -> Vec<(&'static str, i64)> {
        let kept = self.database.open().unwrap();
        ["plays", "listens"]
            .into_iter()
            .map(|table| {
                let count =
                    format!("SELECT count(*) FROM {table} WHERE provider = ?1 AND track_id = ?2");
                let tagged = id(&side()).to_string();
                let rows = kept.query_row(&count, [SLOT, &tagged], |row| row.get(0));
                (table, rows.unwrap())
            })
            .collect()
    }

    fn until(&mut self, mut met: impl FnMut(&mut Self) -> bool) {
        let start = std::time::Instant::now();
        while !met(self) && start.elapsed() < Duration::from_secs(10) {
            self.settle();
        }
    }

    fn idles(&mut self) {
        let song = [side(), song("maintrack")].map(|song| id(&song));
        let busy = |stage: &mut Self| {
            let cx = &mut *stage.deck.cx;
            let writing = cx.read_entity(&stage.library, |library, _| {
                library.playlist_busy()
                    || song
                        .iter()
                        .any(|id| library.pending(id) || library.pending_track_library(id))
            });
            writing || cx.read_entity(&stage.history, |history, _| history.loading())
        };
        self.settle();
        self.until(|stage| !busy(stage));
        assert!(!busy(self), "the last action never ended");
    }

    fn told_as(&mut self, name: &str) -> Vec<String> {
        let mut told = self.told_the_main_account();
        told.retain(|call| call.starts_with(&format!("{name}: ")));
        told
    }

    fn unheard<'w>(&mut self, wanted: &[&'w str]) -> Vec<&'w str> {
        let missed = |stage: &Self| -> Vec<&'w str> {
            let calls = stage.main.calls();
            let heard = |name: &str| calls.iter().any(|call| call.name == name);
            wanted.iter().copied().filter(|name| !heard(name)).collect()
        };
        self.until(|stage| missed(stage).is_empty());
        missed(self)
    }

    fn listens(&self) -> Vec<Play> {
        let told = self.outside.told.lock().unwrap();
        let listens = told.iter().filter(|(kind, _)| *kind == "listen");
        listens.map(|(_, play)| play.clone()).collect()
    }
}

fn song(id: &str) -> Track {
    let mut track = Track {
        id: Some(TrackId::from(id)),
        name: TITLE.to_owned(),
        artists: ARTIST.into(),
        artist_refs: vec![ArtistRef {
            id: Some(ItemId::provider("artist")),
            name: ARTIST.to_owned(),
            ..ArtistRef::default()
        }]
        .into(),
        album: ALBUM.into(),
        album_id: Some(ItemId::provider("album")),
        cover: Some(COVER.into()),
        duration: LENGTH,
        playable: true,
        ..Track::default()
    };
    track.meta.edit(|meta| meta.isrc = Some(ISRC.to_owned()));
    track
}

fn other(id: &str) -> Track {
    Track {
        id: Some(TrackId::from(id)),
        name: id.to_owned(),
        artists: "Someone".into(),
        duration: LENGTH,
        playable: true,
        ..Track::default()
    }
}

fn side() -> Track {
    song(NATIVE).into_side(SLOT)
}

fn id(track: &Track) -> TrackId {
    track.id.clone().unwrap()
}

fn mix() -> ItemId {
    ItemId::provider(MIX)
}

fn pin(track: &Track) -> Pin {
    Pin::new(PinKind::Song, id(track).to_string(), track.name.clone())
}

fn names_the_side_song(text: &str) -> bool {
    [NATIVE, TITLE, ARTIST, ALBUM, COVER, ISRC, "side:"]
        .iter()
        .any(|mark| text.contains(mark))
}

#[gpui::test]
fn nothing_about_a_side_song_reaches_the_main_account(cx: &mut TestAppContext) {
    let mut stage = Stage::new(cx);
    for (name, _, act) in ACTIONS {
        stage.forget();
        act(&mut stage, side());
        stage.idles();
        let told = stage.told_the_main_account();
        assert!(told.is_empty(), "{name} told the main account {told:#?}");
        let shared = std::mem::take(&mut stage.shared);
        assert!(
            !names_the_side_song(&shared.concat()),
            "{name}: {shared:#?}"
        );
    }
    std::thread::sleep(Duration::from_millis(200));
    stage.settle();
    let told = stage.told_the_main_account();
    assert!(told.is_empty(), "the main account was told late {told:#?}");
}

#[gpui::test]
fn a_side_song_between_two_main_songs_is_heard_of_only_outside(cx: &mut TestAppContext) {
    let mut stage = Stage::new(cx);
    stage.listening(|it, cx| it.leave(cx));
    stage.starts(vec![other("before"), side(), other("after")]);
    let mut shown = Vec::new();
    for _ in 0..3 {
        stage.plays();
        stage.hears_out();
        shown.push(stage.shows());
        stage.says(|id| PlaybackEvent::Ended { id });
    }
    let missed = stage.unheard(&["publish", "made_by_ai"]);
    assert!(missed.is_empty(), "{missed:?}");
    for name in ["streamed", "report_play", "played"] {
        stage.until(|stage| stage.told_as(name).len() == 2);
        let told = stage.told_as(name);
        assert_eq!(told.len(), 2, "{told:#?}");
        for song in ["before", "after"] {
            assert!(told.iter().any(|call| call.contains(song)), "{told:#?}");
        }
    }
    let told = stage.told_the_main_account().concat();
    assert!(!names_the_side_song(&told), "{told}");

    assert!(shown[0].contains("Listen on Spotify") && shown[0].contains("open.example/before"));
    assert!(shown[1].contains(TITLE) && shown[1].contains(ARTIST) && shown[1].contains(COVER));
    assert!(shown[1].contains("SoundCloud") && !shown[1].contains("Spotify"));
    assert!(!shown[1].contains("open.example"), "{}", shown[1]);

    stage.until(|stage| stage.listens().len() == 3);
    let listens = stage.listens();
    assert_eq!(listens.len(), 3);
    let play = listens.iter().find(|play| play.title == TITLE).unwrap();
    assert_eq!((&*play.artist, play.duration), (ARTIST, LENGTH));
    assert!(play.source.is_none());
    let told = stage.outside.told.lock().unwrap().clone();
    assert!(
        told.iter()
            .any(|(kind, play)| *kind == "now" && play.title == TITLE)
    );

    let asked = stage.outside.asked.lock().unwrap().clone();
    let query = asked.iter().find(|query| query.title == TITLE).unwrap();
    let key = query.track.as_ref().unwrap();
    assert_eq!((key.provider, key.kind, &*key.id), (SLOT, SLOT, NATIVE));

    let lyrics = stage.lyrics.clone();
    stage.act(|_, cx| {
        let kept = lyrics.read(cx).kept_as(&id(&side()), &side(), cx);
        assert_eq!(kept, format!("{SLOT}:{NATIVE}:lyrics"));
    });

    let kept = [("plays", 1), ("listens", 1)];
    stage.until(|stage| stage.stored() == kept);
    assert_eq!(stage.stored(), kept);
}

#[gpui::test]
fn a_session_is_never_told_of_a_side_song(cx: &mut TestAppContext) {
    let mut stage = Stage::new(cx);
    for songs in [
        vec![other("before"), side(), other("after")],
        vec![side(), other("after")],
    ] {
        stage.shared.clear();
        stage.starts(songs);
        stage.plays();
        let shared = stage.shared.concat();
        assert!(shared.contains("after"), "{shared}");
        assert!(!names_the_side_song(&shared), "{shared}");
    }
}

#[gpui::test]
fn a_session_plays_no_side_song_another_member_sends(cx: &mut TestAppContext) {
    let mut stage = Stage::new(cx);
    let caught_up = serde_json::json!({
        "type": "state",
        "by": "me",
        "seq": 99,
        "state": { "track": null, "playing": false, "position": 0 },
    });
    stage.listening(|it, cx| it.hear(caught_up, cx));
    let foreign = |track: Track| {
        let mut carried = serde_json::to_value(track).unwrap();
        carried["provider"] = MAIN.into();
        carried
    };
    let state = |track: Track, upcoming: Vec<Track>| {
        serde_json::json!({
            "type": "state",
            "by": "other",
            "seq": 1,
            "state": {
                "track": foreign(track),
                "upcoming": upcoming.into_iter().map(foreign).collect::<Vec<_>>(),
                "queued": [1, 2],
                "playing": false,
                "position": 0,
                "at": 0,
            },
        })
    };
    let sent = state(side(), Vec::new());
    stage.listening(|it, cx| it.hear(sent, cx));
    stage.settle();
    assert_eq!(stage.queued(), ["first"]);

    let sent = state(other("a"), vec![side(), other("b"), side(), other("c")]);
    stage.listening(|it, cx| it.hear(sent, cx));
    stage.settle();
    assert_eq!(stage.queued(), ["a", "b", "c"]);
}

#[gpui::test]
fn a_queue_kept_as_a_playlist_leaves_its_side_songs_out(cx: &mut TestAppContext) {
    let mut stage = Stage::new(cx);
    let songs = || Addition::Tracks(vec!["a".into(), id(&side()), "b".into()]);
    stage.library(|it, cx| it.create_playlist("Road".to_owned(), songs(), Shelf::Streaming, cx));
    stage.idles();
    stage.library(|it, cx| it.add_tracks_to_playlist(mix(), songs(), cx));
    stage.idles();
    let told = stage.told_the_main_account();
    let added: Vec<_> = told
        .iter()
        .filter(|call| call.starts_with("add_tracks"))
        .collect();
    assert_eq!(added.len(), 2, "{told:#?}");
    assert!(added.iter().all(|call| call.ends_with(r#"["a", "b"]"#)));
}

#[gpui::test]
fn the_plays_of_a_muted_service_stay_out_of_the_linked_ones(cx: &mut TestAppContext) {
    for (muted, heard) in [(MAIN, true), (SLOT, false)] {
        let mut stage = Stage::new(cx);
        let (_, settings) = stage.deck.owners();
        settings.update(stage.deck.cx, |settings, cx| {
            settings.set_scrobbles(muted, false, cx)
        });
        stage.starts(vec![side()]);
        stage.plays();
        stage.hears_out();
        match heard {
            true => stage.until(|stage| !stage.listens().is_empty()),
            false => stage.settle(),
        }
        let told = stage.outside.told.lock().unwrap().len();
        assert_eq!(told > 0, heard, "with {muted} muted");
    }
}

#[gpui::test]
fn a_side_song_is_never_pinned(cx: &mut TestAppContext) {
    let mut stage = Stage::new(cx);
    let (_, settings) = stage.deck.owners();
    for (song, kept) in [(side(), 0), (song("a"), 1)] {
        stage.pins(|it, cx| it.toggle(pin(&song), cx));
        stage.act(|_, cx| assert_eq!(settings.read(cx).pinned(&[MAIN, SLOT]).len(), kept));
    }
}

#[gpui::test]
fn the_same_actions_are_heard_for_a_song_of_the_main_account(cx: &mut TestAppContext) {
    let mut stage = Stage::new(cx);
    for (name, wanted, act) in ACTIONS {
        stage.forget();
        act(&mut stage, song("maintrack"));
        stage.idles();
        let missed = stage.unheard(wanted);
        stage.idles();
        assert!(missed.is_empty(), "{name} was not heard as {missed:?}");
    }
}

#[test]
fn every_action_that_takes_a_song_is_tried() {
    let tried = |name: &str| {
        TAKES_NO_SONG.contains(&name)
            || ACTIONS
                .iter()
                .any(|(tried, ..)| tried.split(',').next() == Some(name))
    };
    let mut missed = Vec::new();
    for (entity, source) in WATCHED {
        let signatures = source.split("\n    pub fn ").skip(1);
        for signature in signatures {
            let (name, rest) = signature.split_once('(').unwrap();
            let name = name.split('<').next().unwrap();
            let action = format!("{entity}.{name}");
            if rest.trim_start().starts_with("&mut self") && !tried(&action) {
                missed.push(action);
            }
        }
    }
    assert!(missed.is_empty(), "no side song was tried on {missed:?}");
}
