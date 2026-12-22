//! What the people the listener follows are playing, as Spotify's Friend Activity shows it.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use anyhow::{Context as _, Result};
use async_trait::async_trait;
use music::features::FriendFeed;
use music::link::Linked;
use music::{
    ArtistRef, Contributor, FriendActivity, FriendContext, ItemId, MediaKind, Track, TrackId,
};
use spotifyapis::proto::presence_view::{Buddy, BuddyTrack, Named};

use crate::auth::sign_in_error;
use crate::session::Session;
use crate::{collection, links, profiles, wire};

/// Spotify's Friend Activity. The songs friends are on are kept between reads, so a read that
/// finds everyone on the same song asks for no metadata.
pub struct Friends {
    session: Session,
    songs: Mutex<HashMap<String, Track>>,
}

impl Friends {
    pub fn new(session: Session) -> Self {
        Self {
            session,
            songs: Mutex::new(HashMap::new()),
        }
    }

    fn songs(&self) -> MutexGuard<'_, HashMap<String, Track>> {
        self.songs.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Replaces each friend's song with its catalogue entry, which knows its length and whether
    /// it plays here. A song that cannot be read stays as Friend Activity named it.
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
        let list = self
            .session
            .api()
            .buddy_list()
            .await
            .map_err(sign_in_error)
            .context("cannot read the friend activity")?;
        let mut friends: Vec<_> = list.friends.into_iter().filter_map(activity).collect();
        friends.sort_by_key(|friend| Reverse(friend.at));
        self.hydrate(&mut friends).await;
        Ok(friends)
    }
}

/// Reads one friend, or `None` for an entry that names nobody or nothing played.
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
    })
}

/// The song as Friend Activity names it. It is not playable until its catalogue entry says so,
/// and a podcast episode, which Sonora does not play, has no id.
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

/// Where a friend plays from, or `None` when Spotify names nothing.
fn context(named: &Named) -> Option<FriendContext> {
    (!named.name.is_empty()).then(|| FriendContext {
        name: named.name.clone(),
        page: page(&named.uri),
    })
}

/// The page of Sonora's a Spotify uri opens, where it has one.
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
