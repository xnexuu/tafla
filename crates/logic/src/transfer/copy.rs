use std::collections::HashSet;

use futures::future::BoxFuture;
use serde::{Deserialize, Serialize};

use super::draft::Plan;
use super::place::Place;
use super::problem::{Halt, Problem};

const REFUSED_IN_A_ROW: usize = 3;
const LOOKS: usize = 2;

pub type Keep<'a> = &'a (dyn Fn(Ledger) -> BoxFuture<'static, ()> + Send + Sync);

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ledger {
    pub playlist: Option<String>,
    pub added: usize,
    pub refused: Vec<usize>,
    pub(super) before: Option<Vec<String>>,
    pub(super) hidden: bool,
    pub(super) exposed: bool,
    pub(super) held: usize,
    pub(super) sending: usize,
    pub(super) stuck: Option<(usize, usize)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    pub playlist: String,
    pub added: usize,
    pub refused: Vec<String>,
    pub short: usize,
    pub exposed: bool,
}

impl Summary {
    pub fn left_behind(&self) -> usize {
        self.refused.len() + self.short
    }
}

struct Writer<'a> {
    plan: &'a Plan,
    place: &'a Place,
    keep: Keep<'a>,
    ledger: Ledger,
    alone_until: usize,
    refused_in_a_row: usize,
    stalls: u32,
}

pub async fn copy(
    plan: &Plan,
    ledger: Ledger,
    place: &Place,
    keep: Keep<'_>,
) -> Result<Summary, Halt> {
    let mut writer = Writer {
        plan,
        place,
        keep,
        ledger,
        alone_until: 0,
        refused_in_a_row: 0,
        stalls: 0,
    };
    let playlist = writer.open().await?;
    writer.hide(&playlist).await?;
    writer.fill(&playlist).await?;
    let short = writer.missing(&playlist).await;
    let refused = &writer.ledger.refused;
    Ok(Summary {
        added: plan.songs.len() - refused.len(),
        refused: refused
            .iter()
            .filter_map(|at| plan.titles.get(*at).cloned())
            .collect(),
        short,
        exposed: writer.ledger.exposed,
        playlist,
    })
}

impl Writer<'_> {
    async fn save(&self) {
        (self.keep)(self.ledger.clone()).await;
    }

    async fn open(&mut self) -> Result<String, Halt> {
        loop {
            if let Some(playlist) = &self.ledger.playlist {
                return Ok(playlist.clone());
            }
            if let Some(before) = &self.ledger.before {
                self.place.pace.settle().await;
                let listed = self
                    .place
                    .pace
                    .read_list(|| self.place.api.playlists())
                    .await?;
                let made = listed.into_iter().find(|playlist| {
                    playlist.name == self.plan.name
                        && !before.iter().any(|known| known == playlist.id.as_str())
                });
                if let Some(made) = made {
                    self.ledger.playlist = Some(made.id.as_str().to_owned());
                    self.save().await;
                    continue;
                }
            } else {
                let listed = self
                    .place
                    .pace
                    .read_list(|| self.place.api.playlists())
                    .await?;
                self.ledger.before = Some(
                    listed
                        .iter()
                        .map(|playlist| playlist.id.as_str().to_owned())
                        .collect(),
                );
                self.save().await;
            }
            self.place.pace.turn().await;
            let made = self
                .place
                .pace
                .once(self.place.api.create_playlist(&self.plan.name))
                .await;
            match made {
                Ok(playlist) => {
                    self.stalls = 0;
                    self.ledger.playlist = Some(playlist);
                    self.save().await;
                }
                Err(halt) if self.waits(halt.problem) => {
                    log::debug!("transfer: checking whether the playlist was made: {halt}");
                }
                Err(halt) => return Err(halt),
            }
        }
    }

    async fn hide(&mut self, playlist: &str) -> Result<(), Halt> {
        let Some(visibility) = self
            .place
            .visibility
            .as_ref()
            .filter(|_| !self.ledger.hidden)
        else {
            return Ok(());
        };
        let set = self
            .place
            .pace
            .read(|| visibility.set_playlist_public(playlist, false))
            .await;
        match set {
            Ok(()) => {}
            Err(halt) if halt.problem == Problem::Refused => {
                log::warn!("transfer: cannot make the new playlist private: {halt}");
                self.ledger.exposed = true;
            }
            Err(halt) => return Err(halt),
        }
        self.ledger.hidden = true;
        self.save().await;
        Ok(())
    }

    async fn fill(&mut self, playlist: &str) -> Result<(), Halt> {
        if self.ledger.sending > 0 {
            self.reconcile(playlist, LOOKS).await?;
        }
        while self.ledger.added < self.plan.songs.len() {
            let start = self.ledger.added;
            let size = match start < self.alone_until {
                true => 1,
                false => self.place.batch,
            };
            let end = (start + size).min(self.plan.songs.len());
            self.place.pace.turn().await;
            self.ledger.sending = end - start;
            self.save().await;
            let songs = &self.plan.songs[start..end];
            let sent = self
                .place
                .pace
                .once(self.place.api.add_tracks_to_playlist(playlist, songs))
                .await;
            let Err(halt) = sent else {
                self.ledger.held += self.fresh(start, end).len();
                self.landed();
                self.save().await;
                continue;
            };
            log::warn!("transfer: a write failed, reading the playlist back: {halt}");
            let held_back = halt.problem == Problem::Busy && self.waits(Problem::Busy);
            let looks = match held_back {
                true => {
                    self.place.pace.turn().await;
                    1
                }
                false => LOOKS,
            };
            if self.reconcile(playlist, looks).await? || held_back {
                continue;
            }
            match halt.problem {
                Problem::Refused if end - start > 1 => self.alone_until = end,
                Problem::Refused => self.pass_over(halt).await?,
                problem if self.waits(problem) => {}
                _ => return Err(halt),
            }
        }
        Ok(())
    }

    fn waits(&mut self, problem: Problem) -> bool {
        if self.stalls >= self.place.pace.tries(problem) {
            return false;
        }
        self.place.pace.hold(self.stalls);
        self.stalls += 1;
        true
    }

    fn landed(&mut self) {
        self.stalls = 0;
        self.ledger.added += self.ledger.sending;
        self.ledger.sending = 0;
        self.refused_in_a_row = 0;
    }

    async fn pass_over(&mut self, halt: Halt) -> Result<(), Halt> {
        self.ledger.refused.push(self.ledger.added);
        self.ledger.added += 1;
        self.refused_in_a_row += 1;
        let kept = self.ledger.refused.len() - self.refused_in_a_row;
        let first = self.ledger.refused[kept];
        let stops = self
            .ledger
            .stuck
            .filter(|(at, _)| *at == first)
            .map_or(0, |(_, stops)| stops);
        let given_up = self.refused_in_a_row >= REFUSED_IN_A_ROW * (stops + 1);
        if given_up {
            self.ledger.added = first;
            self.ledger.refused.truncate(kept);
            self.ledger.stuck = Some((first, stops + 1));
            self.refused_in_a_row = 0;
        }
        self.save().await;
        match given_up {
            true => Err(halt),
            false => Ok(()),
        }
    }

    async fn reconcile(&mut self, playlist: &str, looks: usize) -> Result<bool, Halt> {
        let start = self.ledger.added;
        let end = (start + self.ledger.sending).min(self.plan.songs.len());
        for _ in 0..looks {
            self.place.pace.settle().await;
            let held = self.held(playlist).await?;
            if self.arrived(start, end, &held) {
                self.ledger.held = held.len();
                self.landed();
                self.save().await;
                return Ok(true);
            }
            if self.place.pace.rhythm.settle.is_zero() {
                break;
            }
        }
        self.ledger.sending = 0;
        self.save().await;
        Ok(false)
    }

    async fn held(&self, playlist: &str) -> Result<Vec<String>, Halt> {
        let tracks = self
            .place
            .pace
            .read_list(|| self.place.api.playlist_tracks(playlist))
            .await?;
        Ok(tracks
            .into_iter()
            .map(|track| track.id.map(|id| id.to_string()).unwrap_or_default())
            .collect())
    }

    fn arrived(&self, start: usize, end: usize, held: &[String]) -> bool {
        let fresh = self.fresh(start, end);
        if fresh.is_empty() {
            return true;
        }
        let songs = &self.plan.songs;
        let copies = |id: &str| held.iter().filter(|held| *held == id).count();
        let earlier = |at: usize| {
            (0..start)
                .chain(start..at)
                .filter(|before| {
                    songs[*before] == songs[at] && !self.ledger.refused.contains(before)
                })
                .count()
        };
        let named = fresh.iter().any(|at| copies(&songs[*at]) > earlier(*at));
        named || (end - start == 1 && held.len() > self.ledger.held)
    }

    fn fresh(&self, start: usize, end: usize) -> Vec<usize> {
        let songs = &self.plan.songs;
        if !self.place.single_copies {
            return (start..end).collect();
        }
        let mut seen: HashSet<&str> = (0..start)
            .filter(|at| !self.ledger.refused.contains(at))
            .map(|at| songs[at].as_str())
            .collect();
        (start..end)
            .filter(|at| seen.insert(songs[*at].as_str()))
            .collect()
    }

    async fn missing(&self, playlist: &str) -> usize {
        let refused = &self.ledger.refused;
        let sent = (0..self.plan.songs.len()).filter(|at| !refused.contains(at));
        let expected = match self.place.single_copies {
            true => sent
                .map(|at| self.plan.songs[at].as_str())
                .collect::<HashSet<_>>()
                .len(),
            false => sent.count(),
        };
        let mut short = 0;
        for _ in 0..LOOKS {
            self.place.pace.settle().await;
            match self.held(playlist).await {
                Ok(held) => short = expected.saturating_sub(held.len()),
                Err(halt) => {
                    log::warn!("transfer: cannot read the finished playlist back: {halt}");
                    return 0;
                }
            }
            if short == 0 {
                break;
            }
        }
        short
    }
}
