use std::collections::{HashMap, HashSet};

use crate::session::Session;
use anyhow::{Context as _, Result};

use crate::{auth::sign_in_error, collection, wire};
use music::{Contributor, Follow, ItemId, Playlist, UserDetail, UserProfile};
use spotifyapis::proto::extended_metadata::{ExtensionKind, IdentityProfile};
use spotifyapis::proto::user_profile_view::{self, PublicPlaylist};

const USER_PREFIX: &str = "spotify:user:";
const PLAYLIST_PREFIX: &str = "spotify:playlist:";
const PLAYLISTS: u32 = 50;
const GLANCE: u32 = 1;
const PROFILE_BATCH: usize = 100;

pub(super) fn username(uri: &str) -> &str {
    uri.strip_prefix(USER_PREFIX).unwrap_or(uri)
}

pub(super) fn decoded(name: &str) -> String {
    percent_encoding::percent_decode_str(name)
        .decode_utf8_lossy()
        .into_owned()
}

async fn view(
    session: &Session,
    id: &str,
    playlists: u32,
) -> Result<(user_profile_view::Profile, Follow)> {
    let found = session
        .api()
        .profile(id, playlists)
        .await
        .map_err(sign_in_error)
        .context("cannot read a profile")?;
    let own = decoded(session.username()) == id;
    let follow = follow(&found, own);
    Ok((found, follow))
}

fn follow(found: &user_profile_view::Profile, own: bool) -> Follow {
    match own || found.is_current_user || found.follow_disabled {
        true => Follow::Unavailable,
        false => Follow::of(found.is_following),
    }
}

pub(super) async fn follow_of(session: &Session, user_id: &str) -> Result<Follow> {
    let id = decoded(username(user_id));
    let (_, follow) = view(session, &id, GLANCE).await?;
    Ok(follow)
}

pub async fn profile(session: &Session, user_id: &str) -> Result<UserDetail> {
    let id = decoded(username(user_id));
    let (found, follow) = view(session, &id, PLAYLISTS).await?;
    let playlists = found
        .public_playlists
        .into_iter()
        .filter_map(listed)
        .collect();

    Ok(UserDetail {
        name: if found.name.is_empty() {
            id.clone()
        } else {
            found.name
        },
        avatar: (!found.image_url.is_empty()).then_some(found.image_url),
        followers: found.followers_count,
        following: found.following_count,
        follow,
        playlists,
        id,
    })
}

/// Uses the username when the signed-in profile is unavailable.
pub async fn own(session: &Session) -> UserProfile {
    let id = session.username();
    let found = contributors(session, HashSet::from([id.to_owned()]))
        .await
        .remove(id);
    if let Some(profile) = &found {
        session.remember_display_name(&profile.name);
    }
    let (display_name, avatar) = found
        .map(|profile| (profile.name, profile.avatar))
        .unwrap_or_else(|| (id.to_owned(), None));
    UserProfile {
        display_name,
        avatar,
        id: id.to_owned(),
    }
}

/// Loads compact names and avatars in metadata batches.
pub async fn contributors(session: &Session, ids: HashSet<String>) -> HashMap<String, Contributor> {
    let uris: Vec<_> = ids
        .into_iter()
        .filter(|id| !id.is_empty())
        .map(|id| format!("{USER_PREFIX}{id}"))
        .collect();
    let kind = ExtensionKind::UserProfile;
    collection::project_batch(session, &uris, &[kind], PROFILE_BATCH, true, |data, uri| {
        Some(contributor(uri, collection::take(data, kind, uri)?))
    })
    .await
    .unwrap_or_default()
    .into_values()
    .map(|profile| (profile.id.clone(), profile))
    .collect()
}

/// Projects the compact profile shared by playlist owners and contributors.
pub(super) fn contributor(uri: &str, profile: IdentityProfile) -> Contributor {
    let id = username(uri);
    let name = profile
        .name
        .as_ref()
        .map(|name| name.value.as_str())
        .filter(|name| !name.is_empty())
        .unwrap_or(id)
        .to_owned();
    let avatar = profile
        .images
        .iter()
        .filter_map(|image| Some((image.width, wire::playlist_image(&image.url)?)))
        .max_by_key(|(width, _)| *width)
        .map(|(_, url)| url);
    Contributor {
        id: id.to_owned(),
        name,
        avatar,
    }
}

/// Resolves the displayed owner from the same profiles used for contributor credits.
pub(super) async fn playlist_owners<'a>(
    session: &Session,
    playlists: impl IntoIterator<Item = &'a mut Playlist>,
) {
    let playlists: Vec<_> = playlists.into_iter().collect();
    let own_name = session.display_name();
    let ids = playlists
        .iter()
        .filter(|playlist| own_name.is_none() || playlist.owner_id != session.username())
        .map(|playlist| playlist.owner_id.clone())
        .collect();
    let known = contributors(session, ids).await;
    for playlist in playlists {
        if let Some(name) = own_name.filter(|_| playlist.owner_id == session.username()) {
            name.clone_into(&mut playlist.owner);
        } else if let Some(owner) = known.get(&playlist.owner_id) {
            playlist.owner.clone_from(&owner.name);
        } else if playlist.owner.is_empty() {
            playlist.owner.clone_from(&playlist.owner_id);
        }
    }
}

fn listed(found: PublicPlaylist) -> Option<Playlist> {
    let id = found
        .uri
        .strip_prefix(PLAYLIST_PREFIX)
        .filter(|id| !id.is_empty() && !found.name.is_empty())?;
    let owner_id = username(&found.owner_uri);

    Some(Playlist {
        revision: None,
        id: ItemId::provider(id),
        name: found.name,
        owner: if found.owner_name.is_empty() {
            owner_id.to_owned()
        } else {
            found.owner_name
        },
        owner_id: owner_id.to_owned(),
        owned: false,
        collaborative: false,
        blend: false,
        public: true,
        cover: wire::playlist_image(&found.image_url),
        cover_origin: music::CoverOrigin::Unknown,
        track_count: 0,
        modified_at: None,
        read_only: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use user_profile_view::Profile;

    #[test]
    fn a_public_playlist_keeps_a_cover_named_by_its_spotify_id() {
        let image = "ab67706c0000da84".to_owned() + &"0".repeat(24);
        for (sent, shown) in [
            (format!("spotify:image:{image}"), true),
            (format!("https://i.scdn.co/image/{image}"), true),
            (String::new(), false),
        ] {
            let playlist = listed(PublicPlaylist {
                uri: "spotify:playlist:mix".to_owned(),
                name: "Mix".to_owned(),
                image_url: sent,
                ..PublicPlaylist::default()
            });
            let cover = playlist.and_then(|playlist| playlist.cover);
            assert_eq!(cover.is_some_and(|cover| cover.ends_with(&image)), shown);
        }
    }

    #[test]
    fn following_is_offered_only_where_spotify_allows_it() {
        let stranger = Profile::default();
        let followed = Profile {
            is_following: true,
            ..Profile::default()
        };
        assert_eq!(follow(&stranger, false), Follow::No);
        assert_eq!(follow(&followed, false), Follow::Yes);
        assert_eq!(follow(&stranger, true), Follow::Unavailable);

        let me = Profile {
            is_current_user: true,
            ..Profile::default()
        };
        let closed = Profile {
            follow_disabled: true,
            ..Profile::default()
        };
        assert_eq!(follow(&me, false), Follow::Unavailable);
        assert_eq!(follow(&closed, false), Follow::Unavailable);
    }
}
