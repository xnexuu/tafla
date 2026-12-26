use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::Result;
use async_trait::async_trait;
use cli::commands::{Item, PlaybackCommand, PlaylistCommand, QueueCommand, Request, Switch};
use cli::wire::{Failure, Reply, SongRefusal};
use gpui::{App, AppContext as _, Context, Entity, TestAppContext};
use logic::transfer::shop::Shop;
use music::{
    ArtistRef, ItemId, LyricsHit, LyricsProvider, LyricsQuery, MediaKind, PlaybackEvent,
    PlaybackFactory, Playlist, SideListing, Track, TrackId, UserProfile,
};
use scrobble::{Account, Link, Play, Secret, Service as Submits};
use storage::{Cache, Database};
use tokio::sync::oneshot;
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
    AiFilter, Comments, Control, Copies, Cover, Devices, DiscordBadge, DiscordName, Hit, Io, Links,
    Lyrics, Network, Origin, Playback, Portraits, QueuePlacement, QueuePosition, RadioStations,
    Repeat, Reposts, Scrobbling, Search, Shelf, SideSet, SideStatus, Statistics,
};
use drawer::{Drawer, Silent};
use main_service::{MAIN, Main, MainLyrics, Service};

pub(crate) mod drawer;
pub(crate) mod main_service;

const SLOT: &str = "soundcloud";
const TUBE: &str = "youtube";
const NATIVE: &str = "9081726354";
const TITLE: &str = "Sidewalk Nocturne";
const ARTIST: &str = "Quiet Aurelia";
const ALBUM: &str = "Paper Lanterns";
const COVER: &str = "https://i1.sndcdn.com/lantern.jpg";
const ISRC: &str = "QZSID2600001";
const LENGTH: Duration = Duration::from_secs(180);
const MIX: &str = "mix";
const LIST: &str = "5150515";

type Action = (&'static str, &'static [&'static str], fn(&mut Stage, Track));

fn listing(slot: &str) -> SideListing {
    let list = Playlist {
        id: ItemId::provider(LIST),
        name: "Lantern list".to_owned(),
        ..Playlist::default()
    };
    SideListing::playlist(&slot.into(), list).unwrap()
}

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
    ("history.refresh_if_old", &[], |stage, _| {
        stage.history(|it, cx| it.refresh_if_old(cx))
    }),
    ("history.reload", &["recently_played_page"], |stage, _| {
        stage.history(|it, cx| it.reload(cx))
    }),
    ("history.more", &[], |stage, _| {
        stage.history(|it, cx| it.more(cx))
    }),
    ("history.remove", &[], |stage, song| {
        stage.until(|stage| {
            let history = stage.history.clone();
            let held = |it: &History, _: &App| it.tracks().iter().any(|held| held.id == song.id);
            stage.deck.cx.read_entity(&history, held)
        });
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
    ("copies.look", &[], |stage, song| {
        stage.act(|stage, cx| {
            let gone = Track {
                playable: false,
                ..song.clone()
            };
            stage.copies.update(cx, |it, cx| it.look(&gone, cx))
        });
    }),
    ("playback.play_here", &[], |stage, song| {
        stage.playback(|it, cx| it.play_here(song.clone(), cx))
    }),
    ("playback.play", &[], |stage, song| {
        stage.playback(|it, cx| it.play(&song, cx))
    }),
    ("playback.preload", &[], |stage, song| {
        stage.playing(&song);
        stage.playback(|it, cx| it.preload(&song, cx))
    }),
    ("playback.start", &["report"], |stage, song| {
        stage.playing(&song);
        stage.playback(|it, cx| it.start(vec![song.clone(), song], 1, Some(listed()), cx));
        stage.settle();
        stage.plays();
    }),
    ("playback.start_from", &[], |stage, song| {
        stage.playback(|it, cx| it.start_from(song, Duration::from_secs(9), cx))
    }),
    ("playback.start_set", &[], |stage, song| {
        let set = SideSet {
            id: LIST.to_owned(),
            slot: SLOT.into(),
            service: "SoundCloud".to_owned(),
            name: "Lantern list".to_owned(),
            cover: None,
            tracks: vec![song],
            cut: false,
        };
        stage.playback(|it, cx| it.start_set(&set, cx))
    }),
    ("playback.start_any", &[], |stage, song| {
        stage.playback(|it, cx| it.start_any(vec![song], Some(listed()), cx))
    }),
    ("playback.shuffle_any", &[], |stage, song| {
        stage.playback(|it, cx| it.shuffle_any(vec![song.clone(), song], Some(listed()), cx))
    }),
    ("playback.play_radio", &["track_radio"], |stage, song| {
        stage.playback(|it, cx| it.play_radio(&song, cx))
    }),
    ("playback.enqueue", &[], |stage, song| {
        stage.playing(&song);
        stage.playback(|it, cx| it.enqueue(song, cx))
    }),
    ("playback.play_next", &[], |stage, song| {
        stage.playing(&song);
        stage.playback(|it, cx| it.play_next(song, cx))
    }),
    ("playback.play_last", &[], |stage, song| {
        stage.playing(&song);
        stage.playback(|it, cx| it.play_last(song, cx))
    }),
    ("playback.enqueue_tracks", &[], |stage, song| {
        stage.playing(&song);
        stage.playback(|it, cx| {
            it.enqueue_tracks(
                vec![song.clone(), song],
                Some(listed()),
                QueuePlacement::End,
                cx,
            )
        })
    }),
    ("playback.insert_all", &[], |stage, song| {
        stage.playing(&song);
        stage.playback(|it, cx| it.insert_all(vec![song], 0, Some(listed()), cx))
    }),
    ("playback.enqueue_pins", &["track"], |stage, song| {
        stage.playing(&song);
        stage.playback(|it, cx| it.enqueue_pins(&[pin(&song)], None, cx))
    }),
    ("playback.enqueue_dropped", &["track"], |stage, song| {
        stage.playing(&song);
        stage.playback(|it, cx| it.enqueue_dropped(&[pin(&song)], &[song], Some(0), cx))
    }),
    (
        "playback.enqueue_collection",
        &["track_radio"],
        |stage, song| {
            stage.playing(&song);
            stage.playback(|it, cx| {
                it.enqueue_collection(Origin::radio(&id(&song)), QueuePlacement::End, cx)
            })
        },
    ),
    ("playback.warm_origin", &["track_radio"], |stage, song| {
        stage.playing(&song);
        stage.playback(|it, cx| it.warm_origin(&Origin::radio(&id(&song)), cx))
    }),
    ("playback.play_origin", &["track_radio"], |stage, song| {
        stage.playing(&song);
        stage.playback(|it, cx| it.play_origin(Origin::radio(&id(&song)), cx))
    }),
    (
        "playback.shuffle_origin",
        &["track_radio"],
        |stage, song| {
            stage.playing(&song);
            stage.playback(|it, cx| it.shuffle_origin(Origin::radio(&id(&song)), cx))
        },
    ),
    ("playback.toggle_origin", &["track_radio"], |stage, song| {
        stage.playing(&song);
        stage.playback(|it, cx| it.toggle_origin(&Origin::radio(&id(&song)), cx))
    }),
    ("playback.remove_queued", &[], |stage, song| {
        stage.playing(&song);
        stage.playback(|it, cx| {
            let uid = it.queue_uid(QueuePosition::Upcoming(0), cx).unwrap();
            it.remove_queued(&uid, cx);
        })
    }),
    ("playback.move_queued", &[], |stage, song| {
        stage.playing(&song);
        stage.playback(|it, cx| {
            let uid = it.queue_uid(QueuePosition::Upcoming(0), cx).unwrap();
            it.move_queued(&uid, 2, cx);
        })
    }),
    ("playback.play_queue", &[], |stage, song| {
        stage.playing(&song);
        stage.playback(|it, cx| {
            let uid = it.queue_uid(QueuePosition::Upcoming(0), cx).unwrap();
            it.play_queue(&uid, cx)
        })
    }),
    ("playback.remove_from_queue", &[], |stage, song| {
        stage.playing(&song);
        stage.playback(|it, cx| it.remove_from_queue(&[id(&song)], cx))
    }),
    ("playback.clear_queued", &[], |stage, song| {
        stage.playing(&song);
        stage.playback(|it, cx| it.clear_queued(cx))
    }),
    ("playback.next", &[], |stage, song| {
        stage.playing(&song);
        stage.playback(|it, cx| it.next(cx))
    }),
    ("playback.previous", &[], |stage, song| {
        stage.playing(&song);
        stage.playback(|it, cx| it.previous(cx))
    }),
    ("playback.toggle_radio", &["track_radio"], |stage, song| {
        stage.playing(&song);
        stage.playback(|it, cx| {
            it.toggle_radio(cx);
            it.toggle_radio(cx)
        })
    }),
    ("playback.set_repeat", &[], |stage, song| {
        stage.playing(&song);
        stage.playback(|it, cx| it.set_repeat(Repeat::All, cx))
    }),
    ("playback.cycle_repeat", &[], |stage, song| {
        stage.playing(&song);
        stage.playback(|it, cx| it.cycle_repeat(cx))
    }),
    ("playback.toggle_repeat", &[], |stage, song| {
        stage.playing(&song);
        stage.playback(|it, cx| {
            it.toggle_repeat(cx);
            it.set_repeat(Repeat::Off, cx)
        })
    }),
    ("playback.set_shuffle", &[], |stage, song| {
        stage.playing(&song);
        stage.playback(|it, cx| it.set_shuffle(true, cx))
    }),
    ("playback.toggle_shuffle", &[], |stage, song| {
        stage.playing(&song);
        stage.playback(|it, cx| it.toggle_shuffle(cx))
    }),
    ("playback.cycle_shuffle", &[], |stage, song| {
        stage.playing(&song);
        stage.playback(|it, cx| {
            it.cycle_shuffle(cx);
            it.cycle_shuffle(cx);
            it.cycle_shuffle(cx)
        })
    }),
    ("playback.pause", &[], |stage, song| {
        stage.playing(&song);
        stage.playback(|it, cx| it.pause(cx))
    }),
    ("playback.resume", &[], |stage, song| {
        stage.playing(&song);
        stage.playback(|it, cx| {
            it.pause(cx);
            it.resume(cx)
        })
    }),
    ("playback.toggle_play", &[], |stage, song| {
        stage.playing(&song);
        stage.playback(|it, cx| it.toggle_play(cx))
    }),
    ("playback.seek", &[], |stage, song| {
        stage.playing(&song);
        stage.playback(|it, cx| it.seek(Duration::from_secs(9), cx))
    }),
    ("playback.seek_fraction", &[], |stage, song| {
        stage.playing(&song);
        stage.playback(|it, cx| it.seek_fraction(0.5, cx))
    }),
    ("playback.skip", &[], |stage, song| {
        stage.playing(&song);
        stage.playback(|it, cx| it.skip(true, cx))
    }),
    ("playback.set_sleep", &[], |stage, song| {
        stage.playing(&song);
        stage.playback(|it, cx| {
            it.set_sleep(Some(crate::Sleep::EndOfTrack), cx);
            it.set_sleep(None, cx)
        })
    }),
    ("playback.set_transition", &[], |stage, song| {
        stage.playing(&song);
        stage.playback(|it, cx| it.set_transition(crate::TransitionKind::Crossfade, cx))
    }),
    ("playback.apply_transition", &[], |stage, song| {
        stage.playing(&song);
        stage.playback(|it, cx| it.apply_transition(cx))
    }),
    ("playback.play_listing", &[], |stage, song| {
        stage.playing(&song);
        let listing = listing(stage.slot);
        stage.playback(|it, cx| it.play_listing(&listing, cx));
        stage.settle();
    }),
    ("playback.toggle_listing", &[], |stage, song| {
        stage.playing(&song);
        let listing = listing(stage.slot);
        stage.playback(|it, cx| it.toggle_listing(&listing, cx));
        stage.settle();
    }),
    ("playback.enqueue_listing", &[], |stage, song| {
        stage.playing(&song);
        let listing = listing(stage.slot);
        stage.playback(|it, cx| it.enqueue_listing(&listing, QueuePlacement::End, cx));
        stage.settle();
    }),
    ("playback.enqueue_side_likes", &[], |stage, song| {
        stage.playing(&song);
        let slot = stage.slot;
        stage.playback(|it, cx| it.enqueue_side_likes(slot, cx))
    }),
    (
        "control.answer, like",
        &["set_track_saved"],
        |stage, song| {
            stage.library(|it, cx| it.reload(Shelf::Streaming, cx));
            stage.settle();
            stage.playing(&song);
            stage.asks(Request::Like(Some(Switch::Toggle)));
        },
    ),
    (
        "control.answer, create a playlist",
        &["create_playlist"],
        |stage, song| {
            stage.asks(Request::Playlists(PlaylistCommand::Create {
                name: "Road".to_owned(),
                tracks: vec![id(&song).to_string()],
                local: false,
            }));
        },
    ),
    (
        "control.answer, add to a playlist",
        &["add_tracks_to_playlist"],
        |stage, song| {
            stage.asks(Request::Playlists(PlaylistCommand::AddTracks {
                id: MIX.to_owned(),
                tracks: vec![id(&song).to_string()],
            }));
        },
    ),
    (
        "control.answer, remove from a playlist",
        &["playlist_tracks"],
        |stage, song| {
            stage.asks(Request::Playlists(PlaylistCommand::RemoveTracks {
                id: MIX.to_owned(),
                tracks: vec![id(&song).to_string()],
            }));
        },
    ),
    ("control.answer, steer", &[], |stage, song| {
        stage.playing(&song);
        for command in [
            PlaybackCommand::Pause,
            PlaybackCommand::Play,
            PlaybackCommand::Seek(50),
            PlaybackCommand::Shuffle(Some(Switch::Toggle)),
            PlaybackCommand::Next,
            PlaybackCommand::Previous,
        ] {
            stage.asks(Request::Playback(command));
        }
        stage.asks(Request::Queue(QueueCommand::Snapshot));
        stage.asks(Request::Queue(QueueCommand::ClearUpcoming));
    }),
    ("links.share", &["server_share"], |stage, song| {
        let id = id(&song).to_string();
        stage.act(|stage, cx| {
            stage
                .links
                .update(cx, |it, cx| it.share(MediaKind::Track, id, cx))
        })
    }),
    (
        "library.add_tracks_to_playlist, kept here",
        &[],
        |stage, song| {
            stage.opens_the_drawer();
            let songs = Addition::Songs(vec![song.clone(), song]);
            stage.library(|it, cx| it.add_tracks_to_playlist(here(), songs, cx))
        },
    ),
    ("library.add_to_playlist, kept here", &[], |stage, song| {
        stage.opens_the_drawer();
        stage.library(|it, cx| it.add_to_playlist(here(), id(&song), cx))
    }),
    ("library.create_playlist, kept here", &[], |stage, song| {
        stage.opens_the_drawer();
        let songs = Addition::Songs(vec![song]);
        stage.library(|it, cx| it.create_playlist("Road".to_owned(), songs, Shelf::Local, cx))
    }),
    ("library.move_to_playlist, kept here", &[], |stage, song| {
        stage.opens_the_drawer();
        let from = Leaving::Playlist(ItemId::provider("left"));
        stage.library(|it, cx| it.move_to_playlist(here(), id(&song), from, cx))
    }),
];

const WATCHED: &[(&str, &str)] = &[
    ("library", include_str!("../library.rs")),
    ("library", include_str!("../library/filling.rs")),
    ("library", include_str!("../library/beside.rs")),
    ("pins", include_str!("../pins.rs")),
    ("history", include_str!("../history.rs")),
    ("lyrics", include_str!("../lyrics.rs")),
    ("statistics", include_str!("../statistics/mod.rs")),
    ("scrobbling", include_str!("../scrobble/mod.rs")),
    ("listening", include_str!("../listening/mod.rs")),
    ("reposts", include_str!("../reposts.rs")),
    ("canvas", include_str!("../canvas.rs")),
    ("copies", include_str!("../copies.rs")),
    ("playback", include_str!("../playback.rs")),
    ("playback", include_str!("../playback/sides.rs")),
    ("control", include_str!("../control.rs")),
    ("search", include_str!("../search.rs")),
    ("search", include_str!("../search/beside.rs")),
    ("links", include_str!("../links.rs")),
    ("phone", include_str!("../phone/mod.rs")),
    ("phone", include_str!("../phone/library.rs")),
];

const TAKES_NO_SONG: &[&str] = &[
    "library.follow",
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
    "playback.open_paths",
    "playback.enqueue_paths",
    "playback.set_lead_in",
    "playback.claim_start",
    "playback.toggle_muted",
    "playback.set_muted",
    "playback.set_volume",
    "playback.slide_volume",
    "playback.end_volume_slide",
    "playback.nudge_volume",
    "playback.measure_storage",
    "playback.clear_cache",
    "playback.set_cache_gb",
    "playback.set_keep_tracks",
    "playback.set_gapless",
    "playback.set_crossfade_seconds",
    "playback.pick_transition",
    "playback.set_transcode",
    "playback.set_quality",
    "playback.set_normalisation",
    "control.watch",
    "search.ask",
    "search.ask_after",
    "search.ask_side_again",
    "search.retry",
    "search.admits",
    "links.open",
    "links.supersede_copy",
    "links.prefetch_universal",
    "links.share_universal",
    "links.decline_theme",
    "links.install_theme",
    "phone.show_code",
    "phone.set_on",
    "phone.use_network",
    "phone.disconnect_all",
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
    slot: &'static str,
    near: Arc<Main>,
    deck: Deck<'a>,
    voice: Voice,
    other_voice: Voice,
    main: Arc<Main>,
    drawer: Arc<Drawer>,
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
    copies: Entity<Copies>,
    playback: Entity<crate::Playback>,
    control: Entity<Control>,
    links: Entity<Links>,
    devices: Entity<Devices>,
    _others: (Entity<Comments>, Entity<SponsorBlock>, Entity<AiFilter>),
    _root: tempfile::TempDir,
}

impl<'a> Stage<'a> {
    fn new(cx: &'a mut TestAppContext) -> Self {
        Self::beside(SLOT, cx)
    }

    fn beside(slot: &'static str, cx: &'a mut TestAppContext) -> Self {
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
        let (voice, other_voice) = (Voice::default(), Voice::default());
        let near = Main::new();
        for (name, slug) in [("YouTube Music", TUBE), ("SoundCloud", SLOT)] {
            let ours = slug == slot;
            let maker: Arc<dyn PlaybackFactory> = Arc::new(Maker {
                named: if ours { "side " } else { "near " },
                voice: Some(if ours {
                    voice.clone()
                } else {
                    other_voice.clone()
                }),
                joins: deck.joins.clone(),
                gains: Default::default(),
                calls: deck.log.clone(),
                gathers: false,
                jam: Default::default(),
            });
            session.update(deck.cx, |session, cx| {
                let service = Arc::new(Service { name, slug });
                session.seat_side(service, SideStatus::Live, Some(maker), cx);
                if !ours {
                    session.serve_side_with(slug, near.clone(), near.features());
                }
            });
        }

        let cx = &mut *deck.cx;
        let io = cx.update(|cx| Io::global(cx));
        let database = Database::at(root.path().join("plays.sqlite"));
        let cache = Cache::at(root.path().join("cache.sqlite"));
        let outside = Arc::<Outside>::default();
        let library = cx.new(|cx| {
            let mut library = Library::new(session.clone(), io.clone(), cache.clone(), cx);
            library.follow(&playback, cx);
            library
        });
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
        let control = {
            let (session, playback) = (session.clone(), playback.clone());
            let library = library.clone();
            cx.new(|cx| Control::new(session, playback, library, cx))
        };
        let links = {
            let (session, devices) = (session.clone(), devices.clone());
            let settings = settings.clone();
            cx.new(|cx| Links::new(session, devices, settings, cx))
        };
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
        let copies = cx.new(|cx| Copies::new(session.clone(), &playback, cx));
        let canvas = cx.new(|cx| TrackCanvas::new(session.clone(), io.clone(), cx));
        let network = cx.new(|cx| Network::new(session.clone(), settings.clone(), io.clone(), cx));
        let comments = cx.new(|cx| {
            let mut comments = Comments::new(
                playback.clone(),
                session.clone(),
                reposts.clone(),
                &network,
                io.clone(),
                cx,
            );
            comments.want(true, cx);
            comments
        });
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
            slot,
            near,
            deck,
            voice,
            other_voice,
            main,
            drawer: Arc::default(),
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
            copies,
            playback,
            control,
            links,
            devices,
            _others: (comments, sponsorblock, ai_filter),
            _root: root,
        };
        stage.settle();
        stage.forget();
        stage
    }

    fn opens_the_drawer(&mut self) {
        let (session, _) = self.deck.owners();
        let open = self
            .deck
            .cx
            .read_entity(&session, |session, _| session.local_client().is_some());
        if open {
            return;
        }
        let files = self.drawer.session(Arc::new(Silent));
        session.update(self.deck.cx, |session, cx| session.serve_files(files, cx));
        self.settle();
    }

    fn act(&mut self, act: impl FnOnce(&Self, &mut App)) {
        let cx = self.deck.cx.clone();
        cx.update(|cx| act(self, cx));
        cx.run_until_parked();
    }

    fn playback(&mut self, act: impl FnOnce(&mut Playback, &mut Context<Playback>)) {
        self.act(|stage, cx| stage.playback.update(cx, act));
    }

    fn playing(&mut self, song: &Track) {
        self.starts(vec![song.clone(), song.clone(), song.clone()]);
        self.plays();
    }

    fn asks(&mut self, request: Request) -> Reply {
        let (reply, mut answer) = oneshot::channel();
        self.act(|stage, cx| {
            stage
                .control
                .update(cx, |it, cx| it.answer(request, reply, cx))
        });
        let mut said = None;
        self.until(|_| {
            said = said.take().or_else(|| answer.try_recv().ok());
            said.is_some()
        });
        said.expect("the command line is answered")
    }

    fn leaves(&mut self) {
        self.listening(|it, cx| it.leave(cx));
        self.settle();
    }

    fn joins(&mut self) {
        let listening = self.listening.clone();
        let told = listening.update(self.deck.cx, |it, cx| it.seat(MAIN, cx));
        self.session_told = Box::new(told);
        self.settle();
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
                let ours = *side.slot == *self.slot;
                let voice = if ours { &self.voice } else { &self.other_voice };
                let voice = voice.lock().unwrap();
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
        self.near.forget();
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

    fn told_the_other_side(&self) -> Vec<String> {
        let calls = self.near.calls();
        let calls = calls.iter().filter(|call| call.says_something());
        calls
            .map(|call| format!("{}: {}", call.name, call.about))
            .collect()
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
        let song = [song(NATIVE).into_side(self.slot), song("maintrack")].map(|song| id(&song));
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

fn listed() -> Origin {
    Origin::playlist(ItemId::provider(LIST)).named("Lantern list")
}

fn mix() -> ItemId {
    ItemId::provider(MIX)
}

fn here() -> ItemId {
    ItemId::local("local-playlist:road")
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
    audits(SLOT, cx);
}

#[gpui::test]
fn nothing_about_a_song_of_the_second_side_reaches_another_account(cx: &mut TestAppContext) {
    audits(TUBE, cx);
}

fn audits(slot: &'static str, cx: &mut TestAppContext) {
    let mut stage = Stage::beside(slot, cx);
    stage.leaves();
    for (name, _, act) in ACTIONS {
        stage.forget();
        act(&mut stage, song(NATIVE).into_side(slot));
        stage.idles();
        let near = stage.told_the_other_side();
        assert!(near.is_empty(), "{name} told the other side {near:#?}");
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
    let near = stage.told_the_other_side();
    assert!(near.is_empty(), "the other side was told late {near:#?}");
}

#[gpui::test]
fn hidden_details_say_nothing_of_a_side_song_either(cx: &mut TestAppContext) {
    let mut stage = Stage::new(cx);
    stage.listening(|it, cx| it.leave(cx));
    let (_, settings) = stage.deck.owners();
    for name in DiscordName::ALL {
        settings.update(stage.deck.cx, |settings, cx| {
            settings.set_discord_without_details(true, cx);
            settings.set_discord_name(name, cx);
        });
        stage.starts(vec![side()]);
        stage.plays();
        let shown = stage.shows();
        assert!(shown.starts_with("On("), "{shown}");
        assert!(!names_the_side_song(&shown), "{}: {shown}", name.id());
    }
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
        stage.leaves();
        stage.starts(songs);
        stage.plays();
        stage.shared.clear();
        stage.joins();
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
fn a_playlist_kept_here_takes_every_song_in_one_write(cx: &mut TestAppContext) {
    let mut stage = Stage::new(cx);
    stage.leaves();
    stage.opens_the_drawer();
    stage.forget();
    let songs = || Addition::Songs(vec![side(), other("a"), other("local:/b.mp3")]);
    let rows = [
        format!("side:{SLOT}:{NATIVE}"),
        format!("side:{MAIN}:a"),
        "local:/b.mp3".to_owned(),
    ];
    stage.library(|it, cx| it.add_tracks_to_playlist(here(), songs(), cx));
    stage.idles();
    assert_eq!(stage.drawer.rows(), std::slice::from_ref(&rows));
    stage.library(|it, cx| it.create_playlist("Road".to_owned(), songs(), Shelf::Local, cx));
    stage.idles();
    assert_eq!(stage.drawer.rows(), [rows.clone(), rows]);
    let told = stage.told_the_main_account().concat();
    assert!(!told.contains("local-playlist:"), "{told}");
    assert!(!names_the_side_song(&told), "{told}");

    stage.library(|it, cx| it.add_tracks_to_playlist(mix(), songs(), cx));
    let left = toast(&mut stage, "kept-refused-other-service").unwrap();
    assert_eq!(left.count, Some(2));
    stage.idles();
    let told = stage.told_as("add_tracks_to_playlist");
    assert_eq!(told.len(), 1, "{told:#?}");
    assert!(told[0].ends_with(r#"["a"]"#), "{told:#?}");
}

#[gpui::test]
fn a_playlist_kept_here_plays_what_it_can_and_says_what_it_cannot(cx: &mut TestAppContext) {
    let mut stage = Stage::new(cx);
    stage.leaves();
    let (session, settings) = stage.deck.owners();
    settings.update(stage.deck.cx, |settings, cx| {
        settings.set_all_services(false, cx)
    });
    let away = Track {
        playable: false,
        ..side()
    };
    let shop = Shop {
        listed: vec![away, other("a"), other("b")],
        ..Shop::default()
    };
    let road = here();
    shop.shelves.lock().unwrap().playlists =
        vec![(road.to_string(), "Road".to_owned(), Vec::new())];
    let mut files = stage.drawer.session(Arc::new(Silent));
    files.api = Arc::new(shop);
    session.update(stage.deck.cx, |session, cx| session.serve_files(files, cx));
    stage.settle();

    stage.playback(|it, cx| it.play_origin(Origin::playlist(road), cx));
    for _ in 0..500 {
        if stage.queued() == ["a", "b"] {
            break;
        }
        stage.deck.wait(Duration::from_millis(5));
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(stage.queued(), ["a", "b"]);
    let told = toast(&mut stage, "kept-away-switch-off").unwrap();
    assert_eq!((told.count, told.name), (Some(1), None));
    presses(&mut stage, "kept-away-switch-off");
    stage.settle();
    let on = stage
        .deck
        .cx
        .read_entity(&settings, |settings, _| settings.all_services());
    assert!(on);
}

#[gpui::test]
fn a_song_is_kept_under_the_account_it_was_picked_from(cx: &mut TestAppContext) {
    let mut stage = Stage::new(cx);
    stage.leaves();
    stage.opens_the_drawer();
    let (session, _) = stage.deck.owners();
    let picked = stage.deck.cx.read_entity(&session, |session, _| {
        Addition::songs(vec![other("a")], session)
    });
    let main = Main::new();
    let api = main.clone();
    session.update(stage.deck.cx, |session, cx| {
        session.serve(SLOT, api, music::Features::default());
        cx.notify();
    });
    stage.settle();
    assert_eq!(stage.drawer.main().as_deref(), Some(SLOT));
    let songs = picked.clone();
    stage.library(|it, cx| it.create_playlist("Road".to_owned(), songs, Shelf::Local, cx));
    stage.idles();
    let now = Addition::Songs(vec![other("a")]);
    stage.library(|it, cx| it.add_tracks_to_playlist(here(), now, cx));
    stage.idles();
    let rows = [[format!("side:{MAIN}:a")], [format!("side:{SLOT}:a")]];
    assert_eq!(stage.drawer.rows(), rows);

    main.forget();
    stage.library(|it, cx| it.add_tracks_to_playlist(mix(), picked, cx));
    assert!(toast(&mut stage, "kept-refused-other-service").is_some());
    stage.idles();
    let calls = main.calls();
    assert!(!calls.iter().any(|call| call.name.starts_with("add_track")));
}

#[gpui::test]
fn with_the_switch_off_no_song_of_a_service_is_kept_here(cx: &mut TestAppContext) {
    let mut stage = Stage::new(cx);
    stage.opens_the_drawer();
    let (_, settings) = stage.deck.owners();
    settings.update(stage.deck.cx, |settings, cx| {
        settings.set_all_services(false, cx)
    });
    stage.settle();
    let songs = Addition::Songs(vec![side(), other("a")]);
    stage.library(|it, cx| it.add_tracks_to_playlist(here(), songs, cx));
    let left = toast(&mut stage, "kept-refused-switch-off").unwrap();
    assert_eq!(left.count, Some(2));
    stage.idles();
    assert!(stage.drawer.rows().is_empty());
}

#[gpui::test]
fn the_plays_of_a_muted_service_stay_out_of_the_linked_ones(cx: &mut TestAppContext) {
    for (muted, heard) in [(MAIN, true), (SLOT, false)] {
        let mut stage = Stage::new(cx);
        let (_, settings) = stage.deck.owners();
        settings.update(stage.deck.cx, |settings, cx| {
            settings.set_scrobbles(muted, false, cx)
        });
        stage.leaves();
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
        let near = stage.told_the_other_side();
        if *name == "copies.look" {
            assert_eq!(near.len(), 1, "{near:#?}");
            assert!(near[0].starts_with("plain_search: "), "{near:#?}");
            continue;
        }
        assert!(near.is_empty(), "{name} told a side {near:#?}");
    }
}

#[gpui::test]
fn a_main_song_never_carries_the_list_a_side_song_came_from(cx: &mut TestAppContext) {
    type Fill = fn(&mut Playback, &mut Context<Playback>);
    let fills: [(&str, Fill); 5] = [
        ("a mixed list", |it, cx| {
            it.start(vec![side(), other("after")], 0, Some(listed()), cx)
        }),
        ("a side list and a song after it", |it, cx| {
            it.start(vec![side()], 0, Some(listed()), cx);
            it.enqueue(other("after"), cx);
        }),
        ("a side list and a main song last", |it, cx| {
            it.start(vec![side()], 0, Some(listed()), cx);
            it.play_last(other("after"), cx);
        }),
        ("a mixed list queued", |it, cx| {
            it.start(vec![side()], 0, None, cx);
            let songs = vec![side(), other("after")];
            it.enqueue_tracks(songs, Some(listed()), QueuePlacement::End, cx);
            let uid = it.queue_uid(QueuePosition::Upcoming(0), cx).unwrap();
            it.remove_queued(&uid, cx);
        }),
        ("a mixed list dropped in", |it, cx| {
            it.start(vec![side()], 0, None, cx);
            let songs = vec![other("after"), side()];
            it.insert_all(songs, 0, Some(listed()), cx);
        }),
    ];
    let mut stage = Stage::new(cx);
    stage.leaves();
    for (name, fill) in fills {
        stage.playback(fill);
        stage.settle();
        stage.forget();
        stage.plays();
        stage.hears_out();
        stage.says(|id| PlaybackEvent::Ended { id });
        stage.plays();
        stage.hears_out();
        stage.playback(|it, cx| it.pause(cx));
        stage.says(|id| PlaybackEvent::Paused {
            id,
            at: Duration::from_secs(9),
        });
        stage.playback(|it, cx| it.resume(cx));
        stage.plays();
        let queue = stage.deck.queue();
        let mut left = (None, None);
        stage.act(|_, cx| {
            let queue = queue.read(cx);
            let playing = queue.current().and_then(|track| track.id.clone());
            left = (playing, queue.context_origin().cloned());
        });
        stage.says(|id| PlaybackEvent::Ended { id });
        let missed = stage.unheard(&["report_play", "streamed", "publish"]);
        assert!(missed.is_empty(), "{name}: {missed:?}");
        let told = stage.told_the_main_account().concat();
        assert!(!told.contains(LIST), "{name}: {told}");
        assert!(!names_the_side_song(&told), "{name}: {told}");
        assert_eq!(left, (Some("after".into()), None), "{name}");
    }
}

#[gpui::test]
fn a_main_song_from_a_playlist_kept_here_names_no_playlist_to_the_main_account(
    cx: &mut TestAppContext,
) {
    let kept = Origin::playlist(ItemId::local("local-playlist:road")).named("Road");
    let mut stage = Stage::new(cx);
    let queue = stage.deck.queue();
    stage.leaves();
    for songs in [
        vec![other("before"), side(), other("after")],
        vec![other("before"), other("after"), other("last")],
    ] {
        stage.forget();
        let from = kept.clone();
        stage.playback(|it, cx| it.start(songs, 0, Some(from), cx));
        stage.settle();
        for _ in 0..3 {
            stage.plays();
            stage.act(|stage, cx| {
                assert_eq!(stage.playback.read(cx).origin(cx), Some(&kept));
                assert_eq!(queue.read(cx).context_origin(), Some(&kept));
            });
            stage.hears_out();
            stage.says(|id| PlaybackEvent::Ended { id });
        }
        let missed = stage.unheard(&["report_play", "streamed", "publish"]);
        assert!(missed.is_empty(), "{missed:?}");
        for name in ["report_play", "streamed"] {
            stage.until(|stage| stage.told_as(name).len() >= 2);
        }
        let told = stage.told_the_main_account().concat();
        assert!(told.contains("before") && told.contains("after"), "{told}");
        assert!(!told.contains("local-playlist:"), "{told}");
        assert!(!told.contains("Road"), "{told}");
        assert!(!names_the_side_song(&told), "{told}");
    }
}

#[gpui::test]
fn a_side_list_whose_songs_are_turned_away_leaves_no_origin(cx: &mut TestAppContext) {
    let mut stage = Stage::new(cx);
    let queue = stage.deck.queue();
    stage.playback(|it, cx| it.start(vec![side(), other("after")], 1, Some(listed()), cx));
    stage.settle();
    assert_eq!(stage.queued(), ["after"]);
    stage.act(|_, cx| assert_eq!(queue.read(cx).context_origin(), None));
    let told = stage.told_the_main_account().concat();
    assert!(told.contains("after") && !told.contains(LIST), "{told}");
}

#[gpui::test]
fn the_command_line_likes_a_side_song_on_its_own_service(cx: &mut TestAppContext) {
    let mut stage = Stage::new(cx);
    stage.leaves();
    let cloud = Main::new();
    let (session, _) = stage.deck.owners();
    session.update(stage.deck.cx, |session, _| {
        session.serve_side_with(SLOT, cloud.clone(), cloud.features())
    });
    stage.playing(&side());
    stage.forget();
    let liked = |on| Reply::Value(cli::wire::Value::Liked(on));
    for (switch, answer) in [
        (None, liked(false)),
        (Some(Switch::On), Reply::Done),
        (None, liked(true)),
        (Some(Switch::On), Reply::Done),
        (Some(Switch::Off), Reply::Done),
        (None, liked(false)),
        (Some(Switch::Toggle), Reply::Done),
        (None, liked(true)),
    ] {
        let asked = format!("{switch:?}");
        assert_eq!(stage.asks(Request::Like(switch)), answer, "{asked}");
    }
    let calls = cloud.calls();
    let told: Vec<_> = calls
        .iter()
        .filter(|call| call.name == "set_liked")
        .collect();
    let told: Vec<_> = told.iter().map(|call| call.about.as_str()).collect();
    let [on, off] = [true, false].map(|liked| format!("\"{NATIVE}\" | {liked}"));
    assert_eq!(told, [&on, &off, &on]);
    assert!(calls.iter().all(|call| call.name != "set_track_saved"));
    assert_eq!(stage.told_the_main_account(), Vec::<String>::new());
    assert_eq!(stage.told_the_other_side(), Vec::<String>::new());
}

#[gpui::test]
fn the_command_line_says_no_to_a_side_song(cx: &mut TestAppContext) {
    let mut stage = Stage::new(cx);
    stage.leaves();
    stage.playing(&side());
    let refused = Reply::Failed(Failure::Unsupported);
    let tracks = || vec!["a".to_owned(), id(&side()).to_string()];
    for command in [
        PlaylistCommand::Create {
            name: "Road".to_owned(),
            tracks: tracks(),
            local: false,
        },
        PlaylistCommand::AddTracks {
            id: MIX.to_owned(),
            tracks: tracks(),
        },
        PlaylistCommand::RemoveTracks {
            id: MIX.to_owned(),
            tracks: tracks(),
        },
    ] {
        assert_eq!(stage.asks(Request::Playlists(command)), refused);
    }
    let (session, _) = stage.deck.owners();
    stage.act(|_, cx| {
        let session = session.read(cx);
        let named = |id: Option<&TrackId>| crate::control::provider_of(session, id);
        assert_eq!(named(Some(&id(&side()))).as_deref(), Some(SLOT));
        assert_eq!(named(Some(&"a".into())).as_deref(), Some(MAIN));
        assert_eq!(named(None).as_deref(), Some(MAIN));
        assert_eq!(
            named(Some(&"local:/a.mp3".into())).as_deref(),
            Some("local")
        );
    });
}

#[gpui::test]
fn a_search_hands_no_id_from_one_service_to_another(cx: &mut TestAppContext) {
    searches(SLOT, cx);
}

#[gpui::test]
fn a_search_hands_no_id_of_the_second_side_to_another_service(cx: &mut TestAppContext) {
    searches(TUBE, cx);
}

fn serves(stage: &mut Stage, songs: Vec<Track>) -> Arc<Shop> {
    let shop = Shop::new(songs);
    let (session, _) = stage.deck.owners();
    let (slot, api) = (stage.slot, shop.clone());
    session.update(stage.deck.cx, |session, _| session.serve_side(slot, api));
    shop
}

fn search_page(stage: &mut Stage) -> Entity<Search> {
    let (session, _) = stage.deck.owners();
    let (library, database) = (stage.library.clone(), stage.database.clone());
    let cx = &mut *stage.deck.cx;
    let io = cx.update(|cx| Io::global(cx));
    let stations = cx.new(|cx| RadioStations::new(session.clone(), database, io.clone(), cx));
    let search =
        cx.new(|cx| Search::new(session.clone(), library, stations, io, cx).with_column_previews());
    stage.settle();
    stage.forget();
    search
}

fn finds(stage: &mut Stage, search: &Entity<Search>, query: &str) -> Vec<Hit> {
    let query = query.to_owned();
    stage.act(|_, cx| search.update(cx, |search, cx| search.ask(&query, cx)));
    stage.until(|stage| {
        let cx = &mut *stage.deck.cx;
        cx.read_entity(search, |search, _| {
            !search.is_loading() && !search.side_pending()
        })
    });
    let mut found = Vec::new();
    stage.act(|_, cx| found = search.read(cx).hits().to_vec());
    found
}

fn searches(slot: &'static str, cx: &mut TestAppContext) {
    let mut stage = Stage::beside(slot, cx);
    stage.leaves();
    let night = Track {
        name: "Night".to_owned(),
        ..song(NATIVE)
    };
    let shop = serves(&mut stage, vec![night]);
    let search = search_page(&mut stage);
    let found = finds(&mut stage, &search, "night");
    let [Hit::Song(found)] = found.as_slice() else {
        panic!("{found:?}");
    };
    assert_eq!(id(found), id(&song(NATIVE).into_side(slot)));
    for name in [
        "search",
        "search_albums",
        "search_playlists",
        "search_artists",
    ] {
        let told = stage.told_as(name);
        assert_eq!(told, [format!("{name}: \"night\"")]);
    }
    let told = stage.told_the_main_account();
    assert_eq!(told.len(), 4, "{told:#?}");
    assert_eq!(shop.shelves.lock().unwrap().calls, ["search night"]);
    assert_eq!(stage.told_the_other_side(), [r#"mixed_search: "night""#]);

    let found = found.as_ref().clone();
    for (name, _, act) in ACTIONS {
        stage.forget();
        act(&mut stage, found.clone());
        stage.idles();
        let told = stage.told_the_main_account();
        assert!(told.is_empty(), "{name} told the main account {told:#?}");
        let near = stage.told_the_other_side();
        assert!(near.is_empty(), "{name} told the other side {near:#?}");
    }
}

#[gpui::test]
fn a_link_is_read_by_the_service_it_belongs_to_alone(cx: &mut TestAppContext) {
    for slot in [SLOT, TUBE] {
        let mut stage = Stage::beside(slot, cx);
        stage.leaves();
        let shop = serves(&mut stage, vec![song(NATIVE)]);
        let search = search_page(&mut stage);
        stage.starts(vec![other("before")]);
        stage.forget();
        let link = format!("{slot}:track:{NATIVE}");
        let tagged = id(&song(NATIVE).into_side(slot));

        let query = link.clone();
        stage.act(|_, cx| search.update(cx, |search, cx| search.ask(&query, cx)));
        stage.until(|stage| {
            let cx = &mut *stage.deck.cx;
            cx.read_entity(&search, |search, _| !search.hits().is_empty())
        });
        let mut found = Vec::new();
        stage.act(|_, cx| found = search.read(cx).hits().to_vec());
        let [Hit::Song(found)] = found.as_slice() else {
            panic!("{slot}: {found:?}");
        };
        assert_eq!(id(found), tagged);
        let items = vec![Item::Link(link)];
        let said = stage.asks(Request::Queue(QueueCommand::Add(items)));
        assert_eq!(said, Reply::Done, "{slot}");
        assert_eq!(stage.queued(), ["before", &tagged.to_string()]);

        let asked = format!("track {NATIVE}");
        let calls = shop.shelves.lock().unwrap().calls.clone();
        assert_eq!(calls, [asked.clone(), asked], "{slot}");
        let told = stage.told_the_main_account();
        assert!(!names_the_side_song(&told.concat()), "{slot}: {told:#?}");
        let near = stage.told_the_other_side();
        assert!(near.is_empty(), "{slot} told the other side {near:#?}");
    }
}

#[gpui::test]
fn a_queue_of_three_services_tells_each_only_of_its_own_songs(cx: &mut TestAppContext) {
    const THEIRS: &str = "5550001112";
    let mut stage = Stage::new(cx);
    stage.leaves();
    let theirs = Track {
        id: Some(TrackId::from(THEIRS)),
        ..other(THEIRS)
    };
    let queue = vec![
        other("before"),
        side(),
        theirs.into_side(TUBE),
        other("after"),
    ];
    stage.starts(queue);
    let mut loads = Vec::new();
    for _ in 0..4 {
        stage.plays();
        stage.hears_out();
        stage.says(|id| PlaybackEvent::Ended { id });
        stage.deck.wait(Duration::from_secs(1));
        let calls = stage.deck.log.lock().unwrap().clone();
        loads.extend(calls.into_iter().filter(|call| call.contains("load ")));
    }
    for (engine, song) in [("side ", NATIVE), ("near ", THEIRS)] {
        let heard = |call: &&String| call.contains(song);
        assert!(loads.iter().any(|call| heard(&call)), "{loads:#?}");
        let own = loads.iter().filter(heard);
        assert!(own.into_iter().all(|call| call.starts_with(engine)));
    }
    let missed = stage.unheard(&["publish", "streamed", "report_play"]);
    assert!(missed.is_empty(), "{missed:?}");
    let told = stage.told_the_main_account().concat();
    assert!(told.contains("before") && told.contains("after"), "{told}");
    assert!(!told.contains(THEIRS), "{told}");
    assert!(!names_the_side_song(&told), "{told}");
    let near = stage.told_the_other_side().concat();
    assert!(!names_the_side_song(&near), "{near}");
    assert!(!near.contains("before") && !near.contains("after"));
}

#[gpui::test]
fn a_playlist_of_the_main_account_takes_songs_of_neither_side(cx: &mut TestAppContext) {
    let mut stage = Stage::new(cx);
    stage.leaves();
    let sides = [SLOT, TUBE].map(|slot| id(&song(NATIVE).into_side(slot)));
    let [one, two] = sides;
    let songs = || Addition::Tracks(vec![one.clone(), "a".into(), two.clone(), "b".into()]);
    stage.library(|it, cx| it.create_playlist("Road".to_owned(), songs(), Shelf::Streaming, cx));
    stage.idles();
    stage.library(|it, cx| it.add_tracks_to_playlist(mix(), songs(), cx));
    stage.idles();
    let told = stage.told_as("add_tracks_to_playlist");
    assert_eq!(told.len(), 2, "{told:#?}");
    assert!(told.iter().all(|call| call.ends_with(r#"["a", "b"]"#)));
    let near = stage.told_the_other_side();
    assert!(near.is_empty(), "{near:#?}");
}

#[gpui::test]
fn the_command_line_keeps_a_song_of_any_service_here(cx: &mut TestAppContext) {
    let mut stage = Stage::new(cx);
    stage.leaves();
    stage.opens_the_drawer();
    let (session, settings) = stage.deck.owners();
    let shop = Shop::new(vec![song(NATIVE)]);
    session.update(stage.deck.cx, |session, _| session.serve_side(SLOT, shop));
    let theirs = format!("side:{SLOT}:{NATIVE}");
    let create = |tracks: &[&str]| {
        Request::Playlists(PlaylistCommand::Create {
            name: "Road".to_owned(),
            tracks: tracks.iter().map(|id| (*id).to_owned()).collect(),
            local: true,
        })
    };
    let add = |tracks: &[&str]| {
        Request::Playlists(PlaylistCommand::AddTracks {
            id: here().to_string(),
            tracks: tracks.iter().map(|id| (*id).to_owned()).collect(),
        })
    };
    let refused = |song: &str, why| {
        Reply::Failed(Failure::SongRefused {
            song: song.to_owned(),
            why,
        })
    };
    let file = "local:/b.mp3";
    assert_eq!(stage.asks(create(&[&theirs, file])), Reply::Done);
    stage.idles();
    assert_eq!(stage.asks(add(&[&theirs])), Reply::Done);
    stage.idles();
    let kept = [vec![theirs.clone(), file.to_owned()], vec![theirs]];
    assert_eq!(stage.drawer.rows(), kept);
    assert!(stage.told_as("track").is_empty());
    let nowhere = "side:nowhere:7";
    assert_eq!(
        stage.asks(add(&["a", nowhere])),
        refused(nowhere, SongRefusal::UnknownService)
    );

    settings.update(stage.deck.cx, |settings, cx| {
        settings.set_all_services(false, cx)
    });
    stage.settle();
    assert_eq!(
        stage.asks(add(&["a"])),
        refused("a", SongRefusal::SwitchOff)
    );
    assert_eq!(stage.drawer.rows(), kept);
    let told = stage.told_the_main_account().concat();
    assert!(!names_the_side_song(&told), "{told}");
}

#[gpui::test]
fn a_side_result_is_not_kept_in_the_search_history(cx: &mut TestAppContext) {
    let mut stage = Stage::new(cx);
    let (session, _) = stage.deck.owners();
    let set = SideSet {
        id: LIST.to_owned(),
        slot: SLOT.into(),
        service: "SoundCloud".to_owned(),
        name: "Lantern list".to_owned(),
        cover: None,
        tracks: vec![side()],
        cut: false,
    };
    stage.act(|_, cx| {
        let session = session.read(cx);
        assert_eq!(Hit::Song(Box::new(side())).kept_under(session), None);
        assert_eq!(Hit::Set(Arc::new(set)).kept_under(session), None);
        let main = Hit::Song(Box::new(song("a")));
        assert_eq!(main.kept_under(session), Some(MAIN));
    });
}

fn toast(stage: &mut Stage, key: &str) -> Option<crate::Toast> {
    let toasts = stage.deck.cx.update(crate::Toasts::entity);
    stage.deck.cx.read_entity(&toasts, |toasts, _| {
        let shown = toasts.shown().iter();
        shown.rev().find(|toast| toast.key == key).cloned()
    })
}

fn presses(stage: &mut Stage, key: &str) {
    let action = toast(stage, key).unwrap().action.unwrap();
    stage.act(|_, cx| action.run(cx));
}

#[gpui::test]
fn a_song_started_from_the_phone_gives_the_mixed_queue_back(cx: &mut TestAppContext) {
    let mut stage = Stage::new(cx);
    stage.leaves();
    stage.starts(vec![other("before"), side(), other("after")]);
    stage.plays();
    stage.says(|id| PlaybackEvent::Ended { id });
    stage.plays();
    stage.deck.wait(Duration::from_secs(6));
    stage.says(|id| PlaybackEvent::Seeked {
        id,
        at: Duration::from_secs(70),
    });
    stage.forget();
    let state = music::connect::Snapshot {
        track: Some(music::connect::QueuedTrack::new("before".into(), false)),
        playing: true,
        ..Default::default()
    };
    let start = music::connect::Command::Start(music::connect::Start {
        state: Arc::new(state),
        restart: true,
        ..Default::default()
    });
    let commanded = |stage: &mut Stage, start: &music::connect::Command| {
        let start = start.clone();
        stage.act(|stage, cx| stage.devices.update(cx, |it, cx| it.run(start, cx)));
        stage.until(|stage| stage.queued() == ["before"]);
        assert_eq!(stage.queued(), ["before"]);
        stage.plays();
    };
    commanded(&mut stage, &start);
    presses(&mut stage, "side-queue-replaced");
    let song = id(&side()).to_string();
    assert_eq!(stage.queued(), ["before", &song, "after"]);
    stage.settle();
    let loads = stage.deck.calls();
    let load = format!("side load {NATIVE} 70");
    assert!(loads.contains(&load), "{loads:?}");

    let (_, settings) = stage.deck.owners();
    commanded(&mut stage, &start);
    settings.update(stage.deck.cx, |settings, cx| {
        settings.set_all_services(false, cx)
    });
    stage.settle();
    presses(&mut stage, "side-queue-replaced");
    assert_eq!(stage.queued(), ["before", "after"]);
    assert!(toast(&mut stage, "side-refused-closed").is_some());
}

#[gpui::test]
fn moving_a_side_song_to_a_device_moves_the_next_main_one(cx: &mut TestAppContext) {
    let mut stage = Stage::new(cx);
    stage.leaves();
    let moves = |stage: &mut Stage| {
        stage.act(|stage, cx| {
            stage.devices.update(cx, |it, cx| {
                it.observe();
                it.transfer("speaker", cx);
            })
        });
    };
    let connecting = |stage: &mut Stage| {
        let devices = stage.devices.clone();
        stage.deck.cx.read_entity(&devices, |devices, _| {
            devices.connecting().map(str::to_owned)
        })
    };
    let at = Duration::from_secs(160);
    for songs in [vec![side()], vec![side(), side()]] {
        stage.starts(songs);
        stage.plays();
        stage.forget();
        moves(&mut stage);
        assert!(toast(&mut stage, "side-stays-here").is_some());
        assert_eq!(connecting(&mut stage), None);
        assert_eq!(stage.told_as("control"), [""; 0]);
        assert_eq!(stage.deck.state().0, crate::PlaybackState::Playing);
        stage.deck.cx.update(crate::Toasts::clear);
    }

    stage.starts(vec![side(), other("next"), side(), other("later")]);
    stage.plays();
    stage.says(|id| PlaybackEvent::Seeked { id, at });
    stage.forget();
    moves(&mut stage);
    let told = stage.told_as("control");
    assert_eq!(told.len(), 1, "{told:?}");
    let sent = &told[0];
    assert!(sent.starts_with("control: speaker | Start("), "{sent}");
    assert_eq!(sent.matches(r#"id: "next""#).count(), 1, "{sent}");
    let (track, upcoming) = sent.split_once("upcoming: [").unwrap();
    assert!(track.contains(r#"id: "next""#), "{sent}");
    assert!(upcoming.contains(r#"id: "later""#), "{sent}");
    assert!(sent.contains(" position: 0ns"), "{sent}");
    assert_eq!(connecting(&mut stage).as_deref(), Some("speaker"));

    let file = "local:/tune.mp3";
    stage.starts(vec![other("a"), song(file), other("b")]);
    let queue = stage.deck.queue();
    queue.update(stage.deck.cx, |queue, cx| {
        queue.select(QueuePosition::Upcoming(0), cx)
    });
    stage.forget();
    moves(&mut stage);
    let told = stage.told_as("control");
    assert!(told.concat().contains("track: None"), "{told:?}");
}

#[gpui::test]
fn a_link_from_outside_asks_before_it_empties_the_queue(cx: &mut TestAppContext) {
    let mut stage = Stage::new(cx);
    stage.leaves();
    let (session, _) = stage.deck.owners();
    let main = |stage: &mut Stage| {
        let session = session.clone();
        stage
            .deck
            .cx
            .read_entity(&session, |session, _| session.provider_slug())
    };
    let opens = |stage: &mut Stage, link: &str| {
        let link = link.to_owned();
        stage.act(|stage, cx| {
            stage
                .links
                .update(cx, |links, cx| assert!(links.open(&link, cx)))
        });
    };
    stage.starts(vec![other("before"), side()]);
    let queued = stage.queued();
    opens(&mut stage, "soundcloud:artist:5");
    assert!(toast(&mut stage, "side-link-switches").is_some());
    opens(&mut stage, "soundcloud:track:5");
    assert!(toast(&mut stage, "side-link-switches").is_none());
    assert_eq!(
        toast(&mut stage, "side-link-beside").unwrap().name.unwrap(),
        "SoundCloud"
    );
    assert_eq!((main(&mut stage), stage.queued()), (Some(MAIN), queued));

    presses(&mut stage, "side-link-beside");
    assert_eq!(main(&mut stage), Some(SLOT));
    assert!(stage.queued().is_empty());

    let mut stage = Stage::new(stage.deck.cx);
    stage.leaves();
    let (off, _) = stage.deck.owners();
    let (_, settings) = stage.deck.owners();
    settings.update(stage.deck.cx, |settings, cx| {
        settings.set_all_services(false, cx)
    });
    stage.starts(vec![other("before")]);
    opens(&mut stage, "soundcloud:track:5");
    let slug = stage
        .deck
        .cx
        .read_entity(&off, |session, _| session.provider_slug());
    assert_eq!(
        slug,
        Some(SLOT),
        "with the switch off a link opens as it did"
    );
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
