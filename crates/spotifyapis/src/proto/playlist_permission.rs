//! Who may see and change a playlist, member by member.
//!
//! The messages follow `playlist_permission.proto` as librespot extracted it from Spotify's
//! desktop client. The routes are the ones Spotify's own clients call.

use std::collections::HashMap;

use anyhow::Result;
use bytes::Bytes;
use reqwest::{Method, header};

use super::component;
use crate::{Session, http};

const ENDPOINT: &str = "/playlist-permission/v1/playlist";

/// The members of a playlist by username. Its owner is not among them.
#[derive(prost::Message)]
pub struct GetMemberPermissionsResponse {
    #[prost(map = "string, message", tag = "1")]
    pub member_permissions: HashMap<String, Permission>,
}

#[derive(PartialEq, prost::Message)]
pub struct Permission {
    // #[prost(bytes = "bytes", optional, tag = "1")]
    // pub revision: Option<Bytes>,
    #[prost(enumeration = "PermissionLevel", optional, tag = "2")]
    pub permission_level: Option<i32>,
}

/// What a member may do with a playlist. A level this build does not know reads as `Unknown`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, prost::Enumeration)]
pub enum PermissionLevel {
    Unknown = 0,
    Blocked = 1,
    Viewer = 2,
    Contributor = 3,
    MadeFor = 4,
}

impl Session {
    /// Reads the members of a playlist. Spotify answers with an empty body when it lists none,
    /// which it also does for somebody else's playlist the account is no member of.
    pub async fn playlist_member_permissions(
        &self,
        id: &str,
    ) -> Result<GetMemberPermissionsResponse> {
        let path = format!("{ENDPOINT}/{}/permission/members", component(id));
        http::get(self, &path, http::proto_headers(http::PROTOBUF)).await
    }

    /// Takes the signed-in account out of a playlist it is a member of. It is sent once, to one
    /// host, and never again on a failure. Spotify also answers with success for an account that
    /// was no member, so the caller checks the playlist's capabilities before and after.
    pub async fn cancel_playlist_membership(&self, id: &str) -> Result<()> {
        let headers = header::HeaderMap::from_iter([
            (
                header::ACCEPT,
                header::HeaderValue::from_static("application/json"),
            ),
            (
                header::CONTENT_TYPE,
                header::HeaderValue::from_static("application/json"),
            ),
        ]);
        let path = member_path(id, self.username());
        http::send(self, Method::DELETE, &path, headers, Bytes::new())
            .await
            .map(drop)
    }
}

fn member_path(id: &str, username: &str) -> String {
    format!(
        "{ENDPOINT}/{}/permission/member/user/{}",
        component(id),
        component(username)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use prost::Message as _;

    #[test]
    fn members_decode_from_the_wire() {
        // two map entries, each a username and a permission with a revision and a level
        let body: &[u8] = &[
            0x0a, 0x0d, 0x0a, 0x03, b'a', b'n', b'n', 0x12, 0x06, 0x0a, 0x02, 0x34, 0xc5, 0x10,
            0x03, // ann, CONTRIBUTOR
            0x0a, 0x09, 0x0a, 0x03, b'b', b'o', b'b', 0x12, 0x02, 0x10, 0x09, // bob, level 9
        ];
        let read = GetMemberPermissionsResponse::decode(body).unwrap();
        let level = |name: &str| read.member_permissions[name].permission_level();
        assert_eq!(read.member_permissions.len(), 2);
        assert_eq!(level("ann"), PermissionLevel::Contributor);
        assert_eq!(level("bob"), PermissionLevel::Unknown);

        let none = GetMemberPermissionsResponse::decode(&[][..]).unwrap();
        assert!(none.member_permissions.is_empty());
    }

    #[test]
    fn a_username_cannot_change_the_route() {
        assert_eq!(
            member_path("37i9", "a/b ?ł"),
            "/playlist-permission/v1/playlist/37i9/permission/member/user/a%2Fb%20%3F%C5%82"
        );
    }
}
