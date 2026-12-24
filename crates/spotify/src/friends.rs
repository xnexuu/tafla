use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result};
use async_trait::async_trait;
use music::features::FriendFeed;
use music::link::Linked;
use music::{
    ArtistRef, Contributor, FriendActivity, FriendContext, ItemId, MediaKind, Track, TrackId,
};
use spotifyapis::proto::extended_metadata::ExtensionKind;
use spotifyapis::proto::listening_activity::{Entity, Feed};
use spotifyapis::proto::playlist_v2::ListAttributes;
use spotifyapis::proto::presence_view::{Buddy, BuddyTrack, Named};

use crate::auth::sign_in_error;
use crate::session::Session;
use crate::{collection, links, profiles, wire};

const PLAYLISTS: usize = 50;
const FOLLOWED: Duration = Duration::from_secs(24 * 60 * 60);
const REFUSED: Duration = Duration::from_secs(10 * 60);

struct Following {
    connection: Arc<str>,
    who: Vec<String>,
    until: Instant,
}

impl Following {
    fn covers(&self, connection: &str, who: &[String], now: Instant) -> bool {
        *self.connection == *connection && self.who == who && now < self.until
    }
}

pub struct Friends {
    session: Session,
    songs: Mutex<HashMap<String, Track>>,
    faces: Mutex<HashMap<String, Contributor>>,
    lists: Mutex<HashMap<String, String>>,
    following: Mutex<Option<Following>>,
    seen: AtomicU64,
}

impl Friends {
    pub fn new(session: Session) -> Self {
        Self {
            session,
            songs: Mutex::default(),
            faces: Mutex::default(),
            lists: Mutex::default(),
            following: Mutex::default(),
            seen: AtomicU64::new(0),
        }
    }

    fn songs(&self) -> MutexGuard<'_, HashMap<String, Track>> {
        open(&self.songs)
    }

    async fn follow(&self, mut who: Vec<String>) {
        let connection = self.session.connection_id();
        if connection.is_empty() || who.is_empty() {
            return;
        }
        for name in &mut who {
            *name = decoded(name);
        }
        who.sort_unstable();
        who.dedup();
        let now = Instant::now();
        let covered = open(&self.following)
            .as_ref()
            .is_some_and(|following| following.covers(&connection, &who, now));
        if covered {
            return;
        }
        let api = self.session.api();
        let lasts = match api.follow_listening(&connection, &who).await {
            Ok(()) => {
                log::debug!("spotify: following {} friends live", who.len());
                FOLLOWED
            }
            Err(error) => {
                log::warn!("spotify: cannot follow friends live: {error:#}");
                REFUSED
            }
        };
        *open(&self.following) = Some(Following {
            connection,
            who,
            until: now + lasts,
        });
    }

    async fn name(&self, friends: &mut [FriendActivity]) {
        let strangers: HashSet<String> = {
            let faces = open(&self.faces);
            friends
                .iter()
                .map(|friend| &friend.who.id)
                .filter(|id| !faces.contains_key(*id))
                .cloned()
                .collect()
        };
        let playlists: Vec<String> = {
            let lists = open(&self.lists);
            friends
                .iter()
                .filter_map(|friend| playlist(friend.context.as_ref()?))
                .filter(|uri| !lists.contains_key(uri))
                .collect()
        };
        let met = async {
            match strangers.is_empty() {
                true => HashMap::new(),
                false => profiles::contributors(&self.session, strangers).await,
            }
        };
        let titled = async {
            match playlists.is_empty() {
                true => HashMap::new(),
                false => collection::project(
                    &self.session,
                    &playlists,
                    ExtensionKind::ListMetadataV2,
                    PLAYLISTS,
                    |_, list: ListAttributes| list.name.filter(|name| !name.is_empty()),
                )
                .await
                .unwrap_or_default(),
            }
        };
        let (met, titled) = tokio::join!(met, titled);
        let mut faces = open(&self.faces);
        faces.extend(met);
        let mut lists = open(&self.lists);
        lists.extend(titled);
        for friend in friends {
            if let Some(face) = faces.get(&friend.who.id) {
                friend.who = face.clone();
            }
            if let Some(context) = &mut friend.context
                && let Some(name) = playlist(context).and_then(|uri| lists.get(&uri))
            {
                context.name.clone_from(name);
            }
        }
    }

    async fn hydrate(&self, friends: &mut [FriendActivity]) {
        let missing: Vec<String> = {
            let songs = self.songs();
            friends
                .iter()
                .filter_map(|friend| friend.track.provider_id())
                .filter(|id| !songs.contains_key(*id))
                .map(str::to_owned)
                .collect()
        };
        let found = match missing.is_empty() {
            true => HashMap::new(),
            false => collection::available_tracks(&self.session, &missing)
                .await
                .unwrap_or_default(),
        };
        let mut songs = self.songs();
        songs.extend(found);
        songs.retain(|id, _| {
            friends
                .iter()
                .any(|friend| friend.track.provider_id() == Some(id.as_str()))
        });
        for friend in friends {
            let song = friend.track.provider_id().and_then(|id| songs.get(id));
            if let Some(song) = song.cloned() {
                friend.track = song;
            }
        }
    }
}

#[async_trait]
impl FriendFeed for Friends {
    async fn friend_activity(&self) -> Result<Vec<FriendActivity>> {
        let moves = *self.session.follow_friends().borrow();
        self.seen.store(moves, Ordering::Relaxed);
        let api = self.session.api();
        let (live, listed) = tokio::join!(api.listening_activity(), api.buddy_list());
        let live = match live {
            Ok(feed) => heard(feed),
            Err(error) => {
                log::warn!("spotify: cannot read the live friend feed: {error:#}");
                Vec::new()
            }
        };
        let listed: Vec<_> = match listed {
            Ok(list) => list.friends.into_iter().filter_map(activity).collect(),
            Err(error) if live.is_empty() => {
                return Err(sign_in_error(error)).context("cannot read the friend activity");
            }
            Err(error) => {
                log::warn!("spotify: cannot read the friend list: {error:#}");
                Vec::new()
            }
        };
        let counts = (live.len(), listed.len());
        let who = live.iter().map(|friend| friend.who.id.clone()).collect();
        let mut friends = together(live, listed);
        mark_own(&mut friends, self.session.username());
        let dress = async {
            self.hydrate(&mut friends).await;
            self.name(&mut friends).await;
        };
        tokio::join!(dress, self.follow(who));
        for friend in &mut friends {
            finish(friend);
        }
        friends.retain(|friend| !friend.track.name.is_empty());
        friends.sort_by_key(|friend| Reverse((friend.playing == Some(true), friend.at)));
        log::debug!(
            "spotify: friend activity shows {}, from {} live and {} listed",
            friends.len(),
            counts.0,
            counts.1
        );
        Ok(friends)
    }

    async fn friends_moved(&self) {
        let seen = self.seen.load(Ordering::Relaxed);
        let mut moves = self.session.follow_friends();
        if moves.wait_for(|moves| *moves != seen).await.is_err() {
            std::future::pending::<()>().await;
        }
    }
}

fn open<T>(kept: &Mutex<T>) -> MutexGuard<'_, T> {
    kept.lock().unwrap_or_else(PoisonError::into_inner)
}

fn decoded(name: &str) -> String {
    percent_encoding::percent_decode_str(name)
        .decode_utf8_lossy()
        .into_owned()
}

fn mark_own(friends: &mut [FriendActivity], username: &str) {
    let username = decoded(username);
    for friend in friends {
        friend.own = decoded(&friend.who.id) == username;
    }
}

fn heard(feed: Feed) -> Vec<FriendActivity> {
    feed.entities.into_iter().filter_map(listening).collect()
}

fn listening(entity: Entity) -> Option<FriendActivity> {
    let listener = entity.follow_entity?;
    let activity = listener.activity?;
    let id = profiles::username(&listener.uri);
    let song = spotifyapis::id::track_id(&activity.entity_uri)?;
    if id.is_empty() {
        return None;
    }
    let at = activity.timestamp.parse::<jiff::Timestamp>().ok()?;
    Some(FriendActivity {
        who: Contributor::unnamed(id),
        track: Track {
            id: Some(TrackId::Provider(song.to_owned())),
            ..Track::default()
        },
        context: page(&activity.context_uri).map(|page| FriendContext {
            name: String::new(),
            page: Some(page),
        }),
        at: at.as_second(),
        playing: Some(activity.is_playing),
        own: false,
    })
}

fn together(live: Vec<FriendActivity>, listed: Vec<FriendActivity>) -> Vec<FriendActivity> {
    let mut friends = live;
    for old in listed {
        match friends
            .iter_mut()
            .find(|friend| friend.who.id == old.who.id)
        {
            None => friends.push(old),
            Some(friend) => {
                friend.who = old.who;
                if friend.track.id == old.track.id {
                    friend.track = old.track;
                    if old.context.is_some() {
                        friend.context = old.context;
                    }
                }
            }
        }
    }
    friends
}

fn finish(friend: &mut FriendActivity) {
    let Some(context) = &mut friend.context else {
        return;
    };
    if context.name.is_empty() {
        let track = &friend.track;
        let known = match &context.page {
            Some((MediaKind::Album, id)) if track.album_id.as_ref() == Some(id) => {
                Some(track.album.to_string())
            }
            Some((MediaKind::Artist, id)) => track
                .artist_refs
                .iter()
                .find(|artist| artist.id.as_ref() == Some(id))
                .map(|artist| artist.name.clone()),
            _ => None,
        };
        match known {
            Some(name) => context.name = name,
            None => friend.context = None,
        }
    }
}

fn playlist(context: &FriendContext) -> Option<String> {
    match &context.page {
        Some((MediaKind::Playlist, id)) if context.name.is_empty() => {
            Some(format!("spotify:playlist:{}", id.as_str()))
        }
        _ => None,
    }
}

fn activity(buddy: Buddy) -> Option<FriendActivity> {
    let id = profiles::username(&buddy.user.uri);
    if id.is_empty() || buddy.track.name.is_empty() {
        return None;
    }
    let name = match buddy.user.name.is_empty() {
        true => id.to_owned(),
        false => buddy.user.name.clone(),
    };
    Some(FriendActivity {
        who: Contributor {
            id: id.to_owned(),
            name,
            avatar: wire::playlist_image(&buddy.user.image_url),
        },
        context: context(&buddy.track.context),
        track: track(buddy.track),
        at: buddy.timestamp / 1000,
        playing: None,
        own: false,
    })
}

fn track(track: BuddyTrack) -> Track {
    let page = |named: &Named, wanted: MediaKind| {
        page(&named.uri)
            .filter(|(kind, _)| *kind == wanted)
            .map(|(_, id)| id)
    };
    Track {
        id: spotifyapis::id::track_id(&track.uri).map(|id| TrackId::Provider(id.to_owned())),
        artist_refs: vec![ArtistRef {
            name: track.artist.name.clone(),
            id: page(&track.artist, MediaKind::Artist),
            channel: false,
        }]
        .into(),
        artists: track.artist.name.into(),
        album_id: page(&track.album, MediaKind::Album),
        album: track.album.name.into(),
        cover: wire::playlist_image(&track.image_url).map(Into::into),
        name: track.name,
        ..Track::default()
    }
}

fn context(named: &Named) -> Option<FriendContext> {
    (!named.name.is_empty()).then(|| FriendContext {
        name: named.name.clone(),
        page: page(&named.uri),
    })
}

fn page(uri: &str) -> Option<(MediaKind, ItemId)> {
    let (kind, id) = match links::read(uri)? {
        Linked::Album(id) => (MediaKind::Album, id),
        Linked::Artist(id) => (MediaKind::Artist, id),
        Linked::Playlist(id) => (MediaKind::Playlist, id),
        _ => return None,
    };
    Some((kind, ItemId::provider(id)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use spotifyapis::proto::presence_view::BuddyList;

    fn read(json: &str) -> Vec<FriendActivity> {
        let list: BuddyList = serde_json::from_str(json).unwrap();
        list.friends.into_iter().filter_map(activity).collect()
    }

    #[test]
    fn a_friend_reads_with_their_song_and_where_it_plays_from() {
        let friends = read(
            r#"{"friends": [{
                "timestamp": 1700000000123,
                "user": {
                    "uri": "spotify:user:ada", "name": "Ada",
                    "imageUrl": "https://images.example/ada"
                },
                "track": {
                    "uri": "spotify:track:t1", "name": "Song",
                    "imageUrl": "https://images.example/song",
                    "album": {"uri": "spotify:album:al1", "name": "Album"},
                    "artist": {"uri": "spotify:artist:ar1", "name": "Artist"},
                    "context": {"uri": "spotify:playlist:p1", "name": "Mix", "index": 0}
                },
                "somethingNew": true
            }]}"#,
        );
        let [friend] = &friends[..] else {
            panic!("one friend expected, found {}", friends.len());
        };
        assert_eq!(friend.who.id, "ada");
        assert_eq!(friend.who.name, "Ada");
        assert_eq!(
            friend.who.avatar.as_deref(),
            Some("https://images.example/ada")
        );
        assert_eq!(friend.at, 1_700_000_000);
        assert_eq!(friend.track.provider_id(), Some("t1"));
        assert_eq!(friend.track.name, "Song");
        assert_eq!(&*friend.track.artists, "Artist");
        assert_eq!(friend.track.album_id, Some(ItemId::provider("al1")));
        assert_eq!(
            friend.track.artist_refs[0].id,
            Some(ItemId::provider("ar1"))
        );
        assert!(!friend.track.playable);
        let context = friend.context.as_ref().unwrap();
        assert_eq!(context.name, "Mix");
        assert_eq!(
            context.page,
            Some((MediaKind::Playlist, ItemId::provider("p1")))
        );
    }

    fn hear(json: &str) -> Vec<FriendActivity> {
        heard(serde_json::from_str(json).unwrap())
    }

    const LIVE: &str = r#"{"entities": [
        {"followEntity": {"uri": "spotify:user:ada", "activity": {
            "entityUri": "spotify:track:t1", "contextUri": "spotify:playlist:p1",
            "timestamp": "2023-11-14T22:13:20.123Z", "isPlaying": true}}},
        {"userEntity": {"uri": "spotify:user:bo", "activity": {
            "entityUri": "spotify:track:t2", "timestamp": "2023-11-14T22:00:00Z"}}},
        {"followEntity": {"uri": "spotify:user:cy", "activity": null}},
        {"followEntity": {"uri": "spotify:user:di", "activity": {
            "entityUri": "spotify:episode:e1", "timestamp": "2023-11-14T22:00:00Z"}}},
        {"somethingNew": {}}
    ]}"#;

    #[test]
    fn the_live_feed_reads_every_listener_with_a_song() {
        let friends = hear(LIVE);
        let [ada, bo] = &friends[..] else {
            panic!("two friends expected, found {}", friends.len());
        };
        assert_eq!((ada.who.id.as_str(), ada.at), ("ada", 1_700_000_000));
        assert_eq!(ada.track.provider_id(), Some("t1"));
        assert_eq!(
            playlist(ada.context.as_ref().unwrap()).as_deref(),
            Some("spotify:playlist:p1")
        );
        assert_eq!((ada.playing, bo.playing), (Some(true), Some(false)));
        assert!(bo.context.is_none());
        assert!(hear(r#"{"entities": []}"#).is_empty());
        assert!(serde_json::from_str::<Feed>("{}").is_err());
    }

    #[test]
    fn the_live_feed_leads_and_the_older_list_fills_in() {
        let listed = read(
            r#"{"friends": [
                {"timestamp": 1000, "user": {"uri": "spotify:user:ada", "name": "Ada"},
                 "track": {"uri": "spotify:track:old", "name": "Old"}},
                {"timestamp": 2000, "user": {"uri": "spotify:user:eve", "name": "Eve"},
                 "track": {"uri": "spotify:track:t9", "name": "Hers"}}
            ]}"#,
        );
        let friends = together(hear(LIVE), listed);
        let who: Vec<_> = friends
            .iter()
            .map(|friend| friend.who.id.as_str())
            .collect();
        assert_eq!(who, ["ada", "bo", "eve"]);
        assert_eq!(friends[0].who.name, "Ada");
        assert_eq!(friends[0].track.provider_id(), Some("t1"));
        assert_eq!(friends[2].track.name, "Hers");
    }

    #[test]
    fn the_listener_is_told_apart_from_the_friends() {
        let mut friends = hear(LIVE);
        friends[1].who.id = "b%C3%B3".to_owned();
        mark_own(&mut friends, "b\u{f3}");
        let own: Vec<_> = friends.iter().map(|friend| friend.own).collect();
        assert_eq!(own, [false, true]);
    }

    #[test]
    fn friends_are_followed_again_only_when_something_changed() {
        let now = Instant::now();
        let who = ["ada".to_owned()];
        let following = Following {
            connection: "c1".into(),
            who: who.to_vec(),
            until: now + FOLLOWED,
        };
        assert!(following.covers("c1", &who, now));
        assert!(!following.covers("c2", &who, now));
        assert!(!following.covers("c1", &["bo".to_owned()], now));
        assert!(!following.covers("c1", &who, now + FOLLOWED));
    }

    #[test]
    fn a_context_nobody_can_name_is_left_out() {
        let mut friends = hear(LIVE);
        finish(&mut friends[0]);
        assert!(friends[0].context.is_none());
    }

    #[test]
    fn missing_fields_leave_out_only_what_they_name() {
        let friends = read(
            r#"{"friends": [
                {"user": {"uri": "spotify:user:bo"}, "track": {
                    "uri": "spotify:episode:e1", "name": "Episode", "album": null,
                    "context": {"uri": "spotify:show:s1", "name": "Show"}
                }},
                {"user": {"uri": "spotify:user:cy", "name": "Cy"}, "track": null},
                {"user": null, "track": {"uri": "spotify:track:t2", "name": "Nobody's"}}
            ]}"#,
        );
        let [friend] = &friends[..] else {
            panic!("one friend expected, found {}", friends.len());
        };
        assert_eq!(friend.who, Contributor::unnamed("bo"));
        assert_eq!(friend.track.id, None);
        assert_eq!(friend.track.name, "Episode");
        assert_eq!(friend.track.cover, None);
        assert_eq!(friend.context.as_ref().unwrap().page, None);
        assert!(read(r#"{"friends": null}"#).is_empty());
        assert!(read("{}").is_empty());
    }
}
