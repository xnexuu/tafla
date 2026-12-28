//! The messages traded with the Sonora Session server, one JSON object per WebSocket text frame.
//! The server keeps the same types in its own repository, so a field added on either side has to
//! be optional until both know it.

use std::ops::Deref;
use std::sync::Arc;

use music::{Track, TrackId, picture, stations};
use serde::{Deserialize, Serialize};

/// The protocol this client speaks.
pub(crate) const VERSION: u32 = 1;

/// What a Session may ask of every app in it: a rule all of them have to follow for the session
/// to work at all, rather than something one app can simply go without. It is the app's own
/// doing, not the provider's, so it is nothing like [`music::features`]. The names are what
/// travels on the wire, and the server matches them without reading them, so a new one needs no
/// server of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Capability {
    /// The app finds a song shared from another service on the one signed in here, so the
    /// members of a session need not listen on the same service.
    CrossProvider,
}

impl Capability {
    /// Everything this app can do, as the server is told.
    pub(crate) fn supported() -> Vec<String> {
        [Self::CrossProvider]
            .iter()
            .map(|capability| capability.as_str().to_owned())
            .collect()
    }

    /// The name the wire goes by.
    fn as_str(self) -> &'static str {
        match self {
            Self::CrossProvider => "cross-provider",
        }
    }

    /// The capability `name` spells, or `None` for one this app knows nothing of. The server
    /// only admits an app that listed everything the session asks, so a session this app is in
    /// never asks for one.
    pub(crate) fn read(name: &str) -> Option<Self> {
        [Self::CrossProvider]
            .into_iter()
            .find(|capability| capability.as_str() == name)
    }
}

/// What the client asks of the server.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum Request {
    /// Opens a session on `provider` with this client as its host. `features` is what this app
    /// can do, which is what the session may come to ask of everyone in it.
    Create {
        version: u32,
        name: String,
        image: Option<String>,
        provider: String,
        features: Vec<String>,
    },
    /// Joins the session `code` names. This client keeps the provider it listens on where every
    /// member can find the others' songs, else it joins on the session's own, which has to be
    /// among `providers`.
    Join {
        version: u32,
        code: String,
        name: String,
        image: Option<String>,
        providers: Vec<String>,
        /// The provider this client listens on, which the others see beside its face.
        provider: Option<String>,
        features: Vec<String>,
    },
    /// What plays here now. `seq` counts this client's own states, which the server echoes.
    State { state: Box<Shared>, seq: u64 },
    /// This client listens on `provider` now, after a switch in a session that spans several.
    Provider { provider: String },
    /// Leaves the session, which ends it for everyone when the host leaves.
    Leave,
    /// Removes a member from the session this client hosts.
    Kick { member: String },
    /// Asks for the server's clock. `t` is this client's own, in milliseconds.
    Ping { t: u64 },
}

/// What the server tells the client.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum Reply {
    /// This client is in the session now. `needs` is what the session asks of every member. A
    /// server that knows nothing of it leaves it out, and every member then plays from
    /// `provider`.
    Joined {
        code: String,
        provider: String,
        #[serde(default)]
        needs: Vec<String>,
        you: String,
        members: Vec<Member>,
        state: Option<Shared>,
    },
    /// Who is in the session, and what it asks of them, since a member joining on another
    /// provider adds to it.
    Members {
        members: Vec<Member>,
        #[serde(default)]
        needs: Vec<String>,
    },
    /// What plays in the session now, as member `by` set it in their state `seq`.
    State {
        state: Shared,
        by: String,
        seq: u64,
    },
    Pong {
        t: u64,
        now: u64,
    },
    /// The host ended the session.
    Ended,
    /// The host removed this client from the session.
    Kicked,
    Error {
        reason: Reason,
        #[serde(default)]
        provider: Option<String>,
    },
}

impl Reply {
    pub fn read(text: &str) -> serde_json::Result<Self> {
        let mut reply: Self = serde_json::from_str(text)?;
        match &mut reply {
            Self::Joined { members, state, .. } => {
                members.iter_mut().for_each(Member::scrub);
                state.iter_mut().for_each(Shared::scrub);
            }
            Self::Members { members, .. } => members.iter_mut().for_each(Member::scrub),
            Self::State { state, .. } => state.scrub(),
            _ => {}
        }
        Ok(reply)
    }
}

/// Why the server turned a request down.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Reason {
    NotFound,
    Provider,
    Full,
    RateLimited,
    Busy,
    /// This address already started as many live sessions as one may.
    TooMany,
    Version,
    /// The session asks something of its members this app did not list among its features.
    Unsupported,
    Invalid,
    #[serde(other)]
    Unknown,
}

/// A person in a session, as the server lists them.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Member {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub image: Option<String>,
    pub host: bool,
    /// The slug of the provider they listen on, when their app and the server said.
    #[serde(default)]
    pub provider: Option<String>,
    /// What their app can do, which an older app or server leaves out. The names are read by
    /// [`Capability`], the one thing that knows what they mean.
    #[serde(default)]
    features: Vec<String>,
}

impl Member {
    /// Whether their app can do `capability`.
    pub(crate) fn can(&self, capability: Capability) -> bool {
        self.features
            .iter()
            .any(|listed| Capability::read(listed) == Some(capability))
    }

    fn scrub(&mut self) {
        vet(&mut self.image);
    }
}

/// Playback as one member shares it.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct Shared {
    /// The track playing, or `None` while the member plays nothing that can be shared, such as a
    /// local file.
    pub track: Option<Carried>,
    #[serde(default)]
    pub upcoming: Vec<Carried>,
    /// Which of `upcoming` were queued by hand, by index. A member or server that knows nothing
    /// of it leaves it out, and every upcoming track is then taken to be the collection's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub queued: Vec<usize>,
    pub playing: bool,
    /// Where the track was, in milliseconds, at `at`.
    pub position: u64,
    /// The server's clock in milliseconds when the state reached it.
    #[serde(default)]
    pub at: u64,
}

/// A track as the session carries it: the sharer's own model, and the slug of the provider it
/// is from. A member that names none plays from the session's provider, as every member did
/// before sessions let several providers in.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct Carried {
    #[serde(flatten)]
    pub track: Track,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
}

impl Carried {
    pub fn new(track: Track, provider: &str) -> Self {
        Self {
            track,
            provider: Some(provider.to_owned()),
        }
    }

    fn scrub(&mut self) {
        let track = &mut self.track;
        if let Some(TrackId::Station(address)) = &track.id {
            stations::note_shared(address);
        }
        vet(&mut track.cover);
        track.meta.edit(|meta| {
            if let Some(adder) = &mut meta.added_by {
                let adder = Arc::make_mut(adder);
                vet(&mut adder.avatar);
            }
        });
    }

    /// The slug of the provider the track is from, `session` when the sharer named none.
    pub fn from<'a>(&'a self, session: &'a str) -> &'a str {
        self.provider.as_deref().unwrap_or(session)
    }
}

impl Deref for Carried {
    type Target = Track;

    fn deref(&self) -> &Track {
        &self.track
    }
}

impl Shared {
    /// The shareable upcoming tracks, each with whether it was queued by hand. A file on another
    /// member's disk means nothing here.
    pub fn upcoming_marked(&self) -> Vec<(Track, bool)> {
        self.upcoming
            .iter()
            .enumerate()
            .filter(|(_, carried)| carried.id.as_ref().is_some_and(travels))
            .map(|(index, carried)| (carried.track.clone(), self.queued.contains(&index)))
            .collect()
    }

    pub fn without_sides(mut self) -> Self {
        let side = |carried: &Carried| carried.id.as_ref().is_some_and(|id| id.side().is_some());
        self.track = self.track.filter(|carried| !side(carried));
        if self.upcoming.iter().any(side) {
            let kept: Vec<_> = std::mem::take(&mut self.upcoming)
                .into_iter()
                .enumerate()
                .filter(|(_, carried)| !side(carried))
                .collect();
            self.queued = (0..kept.len())
                .filter(|&place| self.queued.contains(&kept[place].0))
                .collect();
            self.upcoming = kept.into_iter().map(|(_, carried)| carried).collect();
        }
        self
    }

    fn scrub(&mut self) {
        let private = |carried: &Carried| carried.id.as_ref().is_some_and(TrackId::is_private);
        self.track.take_if(|carried| private(carried));
        let marks = std::mem::take(&mut self.queued);
        let (upcoming, queued): (Vec<_>, Vec<_>) = std::mem::take(&mut self.upcoming)
            .into_iter()
            .enumerate()
            .filter(|(_, carried)| !private(carried))
            .map(|(index, carried)| (carried, marks.contains(&index)))
            .unzip();
        self.upcoming = upcoming;
        self.queued = super::marked(queued);
        self.track
            .iter_mut()
            .chain(&mut self.upcoming)
            .for_each(Carried::scrub);
    }
}

fn vet<T: AsRef<str>>(address: &mut Option<T>) {
    address.take_if(|address| !picture::accepts((*address).as_ref()));
    if let Some(address) = address {
        picture::distrust((*address).as_ref());
    }
}

pub(crate) fn travels(id: &TrackId) -> bool {
    !id.is_private() && id.side().is_none()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use music::{TrackId, TrackMeta};

    use super::*;

    /// The server reads a track's id at the top of its object to keep local files out, and an
    /// older member reads the object as a plain track, so the provider sits beside the fields.
    #[test]
    fn a_carried_track_stays_a_flat_track_object() {
        let track = Track {
            id: Some(TrackId::Provider("4uLU6hMCjMI75M1A2tKUQC".into())),
            name: "Blue Monday".into(),
            duration: Duration::from_millis(447_500),
            meta: TrackMeta {
                isrc: Some("GBAAP0300011".into()),
                ..TrackMeta::default()
            }
            .into(),
            ..Track::default()
        };
        let text = serde_json::to_value(Carried::new(track.clone(), "spotify")).unwrap();
        assert_eq!(text["id"], "4uLU6hMCjMI75M1A2tKUQC");
        assert_eq!(text["provider"], "spotify");
        assert_eq!(text["isrc"], "GBAAP0300011");
        assert_eq!(
            serde_json::from_value::<Track>(text.clone()).unwrap(),
            track
        );
        let read: Carried = serde_json::from_value(text).unwrap();
        assert_eq!(read.from("deezer"), "spotify");
        assert_eq!(read.track, track);
    }

    #[test]
    fn a_reply_never_leads_to_a_file_or_a_network_share() {
        let share = r"file://\\host\share\x.png";
        let file = r"local:\\host\share\x.mp3";
        let joined = serde_json::json!({
            "type": "joined",
            "code": "123456",
            "provider": "spotify",
            "you": "a",
            "members": [
                {"id": "a", "name": "A", "image": share, "host": true},
                {"id": "b", "name": "B", "image": "https://i.scdn.co/b", "host": false}
            ],
            "state": {
                "track": {
                    "id": "1",
                    "cover": share,
                    "added_by": {"id": "a", "name": "A", "avatar": share}
                },
                "upcoming": [
                    {"id": file},
                    {"id": "2", "cover": "https://i.scdn.co/2"},
                    {"id": "station:https://stream.example"}
                ],
                "queued": [0, 2],
                "playing": true,
                "position": 0
            }
        });
        let Ok(Reply::Joined {
            members,
            state: Some(state),
            ..
        }) = Reply::read(&joined.to_string())
        else {
            panic!("the reply says this client is in the session");
        };
        assert_eq!(members[0].image, None);
        assert_eq!(members[1].image.as_deref(), Some("https://i.scdn.co/b"));
        let track = state.track.unwrap();
        assert_eq!(track.cover, None);
        assert_eq!(track.meta.added_by.as_ref().unwrap().avatar, None);
        assert_eq!(state.upcoming.len(), 2);
        assert_eq!(
            state.upcoming[0].cover.as_deref(),
            Some("https://i.scdn.co/2")
        );
        assert_eq!(state.queued, [1]);

        let playing = serde_json::json!({
            "type": "state",
            "by": "a",
            "seq": 1,
            "state": {"track": {"id": file, "playable": true}, "playing": true, "position": 0}
        });
        let Ok(Reply::State { state, .. }) = Reply::read(&playing.to_string()) else {
            panic!("the reply says what plays");
        };
        assert!(state.track.is_none());
    }

    #[test]
    fn a_reply_never_leads_into_the_listeners_network() {
        let read = |cover: &str, station: &str| {
            let track = |id: &str| {
                serde_json::json!({
                    "id": id,
                    "cover": cover,
                    "added_by": {"id": "a", "name": "A", "avatar": cover}
                })
            };
            let joined = serde_json::json!({
                "type": "joined",
                "code": "123456",
                "provider": "spotify",
                "you": "b",
                "members": [{"id": "a", "name": "A", "image": cover, "host": true}],
                "state": {
                    "track": track(station),
                    "upcoming": [track(station), track("1")],
                    "queued": [1],
                    "playing": true,
                    "position": 0
                }
            });
            match Reply::read(&joined.to_string()) {
                Ok(Reply::Joined {
                    members,
                    state: Some(state),
                    ..
                }) => (members[0].image.clone(), state),
                _ => panic!("the reply says this client is in the session"),
            }
        };
        let live = "station:https://stream.stranger.example/live";
        for shut in [
            "http://192.168.1.1/reboot",
            "https://192.168.1.1/reboot",
            "https://[fd00::1]/a",
            "https://nas/a",
            "http://i.scdn.co/a",
        ] {
            let (image, state) = read(shut, live);
            assert_eq!(image, None, "{shut}");
            let track = state.track.unwrap();
            assert_eq!(track.cover, None, "{shut}");
            assert_eq!(track.meta.added_by.as_ref().unwrap().avatar, None);
            assert_eq!(state.upcoming.len(), 2);
        }
        assert!(stations::is_shared("https://stream.stranger.example/live"));

        let cover = "https://pictures.stranger.example/a";
        for shut in [
            "station:http://192.168.1.1/",
            "station:http://nas:8000/live",
        ] {
            let (image, state) = read(cover, shut);
            assert_eq!(image.as_deref(), Some(cover));
            assert!(state.track.is_none(), "{shut}");
            assert_eq!(state.upcoming.len(), 1);
            assert_eq!(state.upcoming[0].cover.as_deref(), Some(cover));
            assert_eq!(state.queued, [0]);
            assert!(!travels(&TrackId::from(shut)));
        }
        assert!(picture::is_distrusted(cover));
        assert!(travels(&TrackId::from(live)));
    }
}
