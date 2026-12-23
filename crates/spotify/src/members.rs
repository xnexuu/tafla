use std::cmp::Reverse;
use std::collections::HashMap;

use anyhow::{Context as _, Result};
use async_trait::async_trait;
use music::features::{PlaylistInvites, PlaylistLeaving, PlaylistMembers};
use music::{Contributor, Departure, MemberRole, Participants, PlaylistMember};
use spotifyapis::proto::list_read_service::{
    AttributeKind, Attributes, ListEntity, ListProjection, ListQuery,
};
use spotifyapis::proto::playlist_permission::{Permission, PermissionLevel};

use crate::auth::sign_in_error;
use crate::session::Session;
use crate::{playlists, profiles};

const STANDING: &[AttributeKind] = &[AttributeKind::OwnerUsername, AttributeKind::Capabilities];

pub struct Members {
    session: Session,
}

impl Members {
    pub fn new(session: Session) -> Self {
        Self { session }
    }

    async fn standing(&self, playlist_id: &str) -> Result<Attributes> {
        let projection = ListProjection {
            list: STANDING,
            ..Default::default()
        };
        let (entity, _) = self
            .session
            .api()
            .get_list(&ListQuery::playlist(playlist_id, Some(0)), projection)
            .await
            .map_err(sign_in_error)
            .context("cannot read the playlist")?;
        entity
            .attributes
            .context("Spotify omitted the playlist summary")
    }
}

#[async_trait]
impl PlaylistMembers for Members {
    async fn playlist_members(&self, playlist_id: &str) -> Result<Participants> {
        let (content, listed) = tokio::join!(
            playlists::snapshot(&self.session, playlist_id, STANDING),
            self.session.api().playlist_member_permissions(playlist_id),
        );
        let (content, _) = content?;
        let listed = match listed {
            Ok(listed) => Some(listed.member_permissions),
            Err(error) => {
                log::warn!("members: cannot read who a playlist is shared with: {error:#}");
                None
            }
        };
        let mut found = participants(&content, listed.as_ref(), self.session.username())?;
        let ids = found
            .people
            .iter()
            .map(|member| member.person.id.clone())
            .collect();
        let mut known = profiles::contributors(&self.session, ids).await;
        for member in &mut found.people {
            if let Some(person) = known.remove(&member.person.id) {
                member.person = person;
            }
        }
        Ok(found)
    }
}

#[async_trait]
impl PlaylistInvites for Members {
    async fn playlist_invite(&self, playlist_id: &str) -> Result<String> {
        let token = self
            .session
            .api()
            .playlist_invite(playlist_id)
            .await
            .map_err(sign_in_error)
            .context("Spotify did not make an invite")?;
        invite_link(playlist_id, &token)
    }
}

fn invite_link(playlist_id: &str, token: &str) -> Result<String> {
    let mut link = reqwest::Url::parse("https://open.spotify.com/playlist")?;
    link.path_segments_mut()
        .map_err(|()| anyhow::anyhow!("a playlist link takes no path"))?
        .push(playlist_id);
    link.query_pairs_mut().append_pair("pt", token);
    Ok(link.into())
}

#[async_trait]
impl PlaylistLeaving for Members {
    async fn leave_playlist(&self, playlist_id: &str) -> Result<Departure> {
        let before = self.standing(playlist_id).await?;
        if let Some(refusal) = refusal(&before, self.session.username()) {
            return Ok(refusal);
        }
        let sent = self
            .session
            .api()
            .cancel_playlist_membership(playlist_id)
            .await;
        let accepted = match sent {
            Ok(()) => true,
            Err(error) if answer_lost(&error) => {
                log::warn!("members: no answer about leaving a playlist: {error:#}");
                false
            }
            Err(error) => {
                return Err(sign_in_error(error)).context("Spotify did not let you leave");
            }
        };
        let still = match self.standing(playlist_id).await {
            Ok(after) => after
                .capabilities
                .map(|capabilities| capabilities.can_cancel_membership()),
            Err(error) => {
                log::debug!("members: cannot read a playlist after leaving it: {error:#}");
                None
            }
        };
        Ok(departure(accepted, still))
    }
}

fn participants(
    content: &ListEntity,
    listed: Option<&HashMap<String, Permission>>,
    me: &str,
) -> Result<Participants> {
    let attributes = content
        .attributes
        .as_ref()
        .context("Spotify omitted the playlist summary")?;
    let owner = attributes.owner_username.as_str();
    let capabilities = attributes.capabilities.as_ref();
    let can_edit = capabilities.is_some_and(|may| may.can_edit_items());
    let owned = owner == me;
    let member = refusal(attributes, me).is_none();

    let mut added: HashMap<&str, usize> = HashMap::new();
    if !owner.is_empty() {
        added.insert(owner, 0);
    }
    if member {
        added.insert(me, 0);
    }
    for item in content
        .items
        .iter()
        .filter_map(|item| item.attributes.as_ref())
    {
        let adder = profiles::username(item.added_by_username.as_deref().unwrap_or_default());
        if !adder.is_empty() {
            *added.entry(adder).or_default() += 1;
        }
    }
    let level = |id: &str| {
        listed
            .and_then(|listed| listed.get(id))
            .map(Permission::permission_level)
    };
    for id in listed.into_iter().flat_map(HashMap::keys) {
        if level(id) != Some(PermissionLevel::Blocked) {
            added.entry(id).or_default();
        }
    }

    let mut people: Vec<PlaylistMember> = added
        .into_iter()
        .map(|(id, added)| PlaylistMember {
            person: Contributor::unnamed(id),
            role: match level(id) {
                _ if id == owner => MemberRole::Owner,
                Some(PermissionLevel::Contributor) => MemberRole::Contributor,
                Some(PermissionLevel::Viewer) => MemberRole::Viewer,
                None if id == me && can_edit => MemberRole::Contributor,
                None if id == me && member => MemberRole::Viewer,
                _ => MemberRole::Unknown,
            },
            added,
            me: id == me,
        })
        .collect();
    people.sort_by(|a, b| {
        let rank = |member: &PlaylistMember| {
            (
                member.role != MemberRole::Owner,
                Reverse(member.added),
                member.person.id.clone(),
            )
        };
        rank(a).cmp(&rank(b))
    });
    Ok(Participants {
        people,
        complete: owned && listed.is_some(),
        can_leave: member,
    })
}

fn refusal(playlist: &Attributes, me: &str) -> Option<Departure> {
    if playlist.owner_username == me {
        return Some(Departure::Owned);
    }
    let allowed = !playlist.owner_username.is_empty()
        && playlist
            .capabilities
            .as_ref()
            .is_some_and(|capabilities| capabilities.can_cancel_membership());
    (!allowed).then_some(Departure::NotAllowed)
}

fn answer_lost(error: &anyhow::Error) -> bool {
    match error.downcast_ref::<reqwest::Error>() {
        Some(error) => match error.status() {
            Some(status) => may_have_acted(status),
            None => !error.is_connect() && !error.is_builder(),
        },
        None => false,
    }
}

fn may_have_acted(status: reqwest::StatusCode) -> bool {
    status.is_server_error() || status == reqwest::StatusCode::REQUEST_TIMEOUT
}

fn departure(accepted: bool, still: Option<bool>) -> Departure {
    match (accepted, still) {
        (_, Some(true)) | (false, None) => Departure::Unconfirmed,
        (true, None) | (_, Some(false)) => Departure::Left,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reqwest::StatusCode;
    use spotifyapis::proto::list_read_service::ListItem;
    use spotifyapis::proto::playlist_v2::Capabilities;

    #[test]
    fn an_invite_link_carries_its_token() {
        assert_eq!(
            invite_link("37i9", "a1&b").unwrap(),
            "https://open.spotify.com/playlist/37i9?pt=a1%26b"
        );
    }

    fn playlist(owner: &str, can_edit: bool, can_leave: Option<bool>) -> Attributes {
        Attributes {
            owner_username: owner.to_owned(),
            capabilities: Some(Capabilities {
                can_edit_items: Some(can_edit),
                can_cancel_membership: can_leave,
            }),
            ..Default::default()
        }
    }

    fn content(attributes: Attributes, adders: &[&str]) -> ListEntity {
        ListEntity {
            attributes: Some(attributes),
            items: adders
                .iter()
                .map(|adder| ListItem {
                    attributes: Some(Attributes {
                        uri: "spotify:track:invented".to_owned(),
                        added_by_username: Some((*adder).to_owned()),
                        ..Default::default()
                    }),
                })
                .collect(),
            ..Default::default()
        }
    }

    fn listed(members: &[(&str, PermissionLevel)]) -> HashMap<String, Permission> {
        members
            .iter()
            .map(|(id, level)| {
                let permission = Permission {
                    permission_level: Some(*level as i32),
                };
                ((*id).to_owned(), permission)
            })
            .collect()
    }

    fn rows(found: &Participants) -> Vec<(&str, MemberRole, usize, bool)> {
        found
            .people
            .iter()
            .map(|member| {
                (
                    member.person.id.as_str(),
                    member.role,
                    member.added,
                    member.me,
                )
            })
            .collect()
    }

    #[test]
    fn an_owner_sees_every_member() {
        let content = content(
            playlist("ann", true, Some(false)),
            &["bob", "bob", "ann", "gone", ""],
        );
        let listed = listed(&[
            ("bob", PermissionLevel::Contributor),
            ("cat", PermissionLevel::Viewer),
            ("dan", PermissionLevel::Blocked),
        ]);
        let found = participants(&content, Some(&listed), "ann").unwrap();
        assert_eq!(
            rows(&found),
            [
                ("ann", MemberRole::Owner, 1, true),
                ("bob", MemberRole::Contributor, 2, false),
                ("gone", MemberRole::Unknown, 1, false),
                ("cat", MemberRole::Viewer, 0, false),
            ]
        );
        assert!(found.complete);
        assert!(!found.can_leave);
    }

    #[test]
    fn a_member_told_nothing_still_sees_the_certain_people() {
        let content = content(playlist("ann", true, Some(true)), &["bob"]);
        for listed in [None, Some(HashMap::new())] {
            let found = participants(&content, listed.as_ref(), "me").unwrap();
            assert_eq!(
                rows(&found),
                [
                    ("ann", MemberRole::Owner, 0, false),
                    ("bob", MemberRole::Unknown, 1, false),
                    ("me", MemberRole::Contributor, 0, true),
                ]
            );
            assert!(!found.complete);
            assert!(found.can_leave);
        }
    }

    #[test]
    fn leaving_needs_spotifys_own_word() {
        let check = |owner, can_leave| refusal(&playlist(owner, true, can_leave), "me");
        assert_eq!(check("me", Some(true)), Some(Departure::Owned));
        assert_eq!(check("ann", Some(false)), Some(Departure::NotAllowed));
        assert_eq!(check("ann", None), Some(Departure::NotAllowed));
        assert_eq!(check("", Some(true)), Some(Departure::NotAllowed));
        assert_eq!(
            refusal(&Attributes::default(), "me"),
            Some(Departure::NotAllowed)
        );
        assert_eq!(check("ann", Some(true)), None);
    }

    #[test]
    fn leaving_is_claimed_only_when_confirmed() {
        assert_eq!(departure(true, Some(false)), Departure::Left);
        assert_eq!(departure(true, None), Departure::Left);
        assert_eq!(departure(true, Some(true)), Departure::Unconfirmed);
        assert_eq!(departure(false, Some(false)), Departure::Left);
        assert_eq!(departure(false, Some(true)), Departure::Unconfirmed);
        assert_eq!(departure(false, None), Departure::Unconfirmed);

        assert!(!may_have_acted(StatusCode::FORBIDDEN));
        assert!(!may_have_acted(StatusCode::TOO_MANY_REQUESTS));
        assert!(may_have_acted(StatusCode::BAD_GATEWAY));
    }
}
