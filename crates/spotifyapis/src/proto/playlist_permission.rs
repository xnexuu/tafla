use std::collections::HashMap;

use anyhow::{Context as _, Result};
use bytes::Bytes;
use reqwest::{Method, header};

use super::component;
use crate::{Session, http};

const ENDPOINT: &str = "/playlist-permission/v1/playlist";
const INVITE_LASTS_MS: u64 = 7 * 24 * 60 * 60 * 1_000;

#[derive(prost::Message)]
pub struct GetMemberPermissionsResponse {
    #[prost(map = "string, message", tag = "1")]
    pub member_permissions: HashMap<String, Permission>,
}

#[derive(PartialEq, prost::Message)]
pub struct Permission {
    #[prost(enumeration = "PermissionLevel", optional, tag = "2")]
    pub permission_level: Option<i32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, prost::Enumeration)]
pub enum PermissionLevel {
    Unknown = 0,
    Blocked = 1,
    Viewer = 2,
    Contributor = 3,
    MadeFor = 4,
}

impl Session {
    pub async fn playlist_member_permissions(
        &self,
        id: &str,
    ) -> Result<GetMemberPermissionsResponse> {
        let path = format!("{ENDPOINT}/{}/permission/members", component(id));
        http::get(self, &path, http::proto_headers(http::PROTOBUF)).await
    }

    pub async fn cancel_playlist_membership(&self, id: &str) -> Result<()> {
        let path = member_path(id, self.username());
        http::send(self, Method::DELETE, &path, json(), Bytes::new())
            .await
            .map(drop)
    }

    pub async fn playlist_invite(&self, id: &str) -> Result<String> {
        let path = format!("{ENDPOINT}/{}/permission-grant", component(id));
        let body = serde_json::json!({
            "permission": { "permissionLevel": "CONTRIBUTOR" },
            "ttlMs": INVITE_LASTS_MS,
        });
        let answer = http::send(self, Method::POST, &path, json(), body.to_string().into()).await?;
        token(&answer)
    }
}

fn json() -> header::HeaderMap {
    let json = header::HeaderValue::from_static("application/json");
    header::HeaderMap::from_iter([(header::ACCEPT, json.clone()), (header::CONTENT_TYPE, json)])
}

fn token(answer: &[u8]) -> Result<String> {
    #[derive(serde::Deserialize)]
    struct Grant {
        token: String,
    }
    let grant: Grant =
        serde_json::from_slice(answer).context("Spotify sent an unreadable playlist invite")?;
    anyhow::ensure!(
        !grant.token.is_empty(),
        "Spotify sent an empty playlist invite"
    );
    Ok(grant.token)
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
    fn an_invite_is_read_from_the_answer() {
        assert_eq!(token(br#"{"token":"a1b2","extra":1}"#).unwrap(), "a1b2");
        assert!(token(br#"{"token":""}"#).is_err());
        assert!(token(b"").is_err());
    }

    #[test]
    fn a_username_cannot_change_the_route() {
        assert_eq!(
            member_path("37i9", "a/b ?ł"),
            "/playlist-permission/v1/playlist/37i9/permission/member/user/a%2Fb%20%3F%C5%82"
        );
    }
}
