use music::{SongRef, Track};
use serde::{Deserialize, Serialize};

use crate::matching::{Candidate, Verdict};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    Waiting,
    Found,
    Unsure,
    Missing,
    LeftOut,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Choice {
    Open,
    Picked(usize),
    LeftOut,
}

pub struct Row {
    pub track: Track,
    song: Option<SongRef>,
    picks: Vec<Candidate>,
    choice: Choice,
    looked: bool,
    unchecked: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub waiting: usize,
    pub found: usize,
    pub unsure: usize,
    pub missing: usize,
    pub left_out: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    pub(super) name: String,
    pub(super) songs: Vec<String>,
    pub(super) titles: Vec<String>,
}

#[derive(Default)]
pub struct Draft {
    rows: Vec<Row>,
}

impl Row {
    fn new(track: Track) -> Self {
        let song = SongRef::of(&track);
        Self {
            looked: song.is_none(),
            song,
            track,
            picks: Vec::new(),
            choice: Choice::Open,
            unchecked: false,
        }
    }

    pub fn standing(&self) -> Standing {
        match self.choice {
            _ if !self.looked => Standing::Waiting,
            Choice::LeftOut => Standing::LeftOut,
            Choice::Picked(_) => Standing::Found,
            Choice::Open if self.suggestion().is_some() => Standing::Unsure,
            Choice::Open => Standing::Missing,
        }
    }

    pub fn song(&self) -> Option<&SongRef> {
        self.song.as_ref()
    }

    pub fn picks(&self) -> &[Candidate] {
        &self.picks
    }

    pub fn picked(&self) -> Option<&Candidate> {
        match self.choice {
            Choice::Picked(at) => self.picks.get(at),
            Choice::Open | Choice::LeftOut => None,
        }
    }

    pub fn suggestion(&self) -> Option<&Candidate> {
        self.picks
            .first()
            .filter(|candidate| candidate.verdict != Verdict::Unlike)
    }

    pub fn unchecked(&self) -> bool {
        self.unchecked
    }

    fn settle(&mut self, picks: Option<Vec<Candidate>>) {
        self.looked = true;
        self.unchecked = picks.is_none();
        self.picks = picks.unwrap_or_default();
        self.choice = self.first_choice();
    }

    fn first_choice(&self) -> Choice {
        match self.picks.first() {
            Some(candidate) if candidate.verdict == Verdict::Sure => Choice::Picked(0),
            _ => Choice::Open,
        }
    }
}

impl Draft {
    pub fn new(tracks: Vec<Track>) -> Self {
        Self {
            rows: tracks.into_iter().map(Row::new).collect(),
        }
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    pub fn waiting(&self) -> Vec<(usize, SongRef)> {
        let mut asked: Vec<&SongRef> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let mut waiting = Vec::new();
        for (at, row) in self.rows.iter().enumerate() {
            let Some(song) = row.song.as_ref().filter(|_| !row.looked) else {
                continue;
            };
            let fresh = match &row.track.id {
                Some(id) => seen.insert(id),
                None => !asked.contains(&song),
            };
            if fresh {
                asked.push(song);
                waiting.push((at, song.clone()));
            }
        }
        waiting
    }

    pub fn settle(&mut self, row: usize, picks: Option<Vec<Candidate>>) {
        let Some((id, song)) = self
            .rows
            .get(row)
            .map(|row| (row.track.id.clone(), row.song.clone()))
        else {
            return;
        };
        for (at, twin) in self.rows.iter_mut().enumerate() {
            let same = match &id {
                Some(id) => twin.track.id.as_ref() == Some(id),
                None => twin.track.id.is_none() && twin.song == song,
            };
            if at == row || (same && !twin.looked) {
                twin.settle(picks.clone());
            }
        }
    }

    pub fn looked(&self) -> usize {
        self.rows.iter().filter(|row| row.looked).count()
    }

    pub fn complete(&self) -> bool {
        self.rows.iter().all(|row| row.looked)
    }

    pub fn tally(&self) -> Tally {
        let mut tally = Tally::default();
        for row in &self.rows {
            match row.standing() {
                Standing::Waiting => tally.waiting += 1,
                Standing::Found => tally.found += 1,
                Standing::Unsure => tally.unsure += 1,
                Standing::Missing => tally.missing += 1,
                Standing::LeftOut => tally.left_out += 1,
            }
        }
        tally
    }

    pub fn choose(&mut self, row: usize, pick: usize) {
        if let Some(row) = self.rows.get_mut(row)
            && row.looked
            && pick < row.picks.len()
        {
            row.choice = Choice::Picked(pick);
        }
    }

    pub fn leave_out(&mut self, row: usize) {
        if let Some(row) = self.rows.get_mut(row)
            && row.looked
        {
            row.choice = Choice::LeftOut;
        }
    }

    pub fn take_back(&mut self, row: usize) {
        if let Some(row) = self.rows.get_mut(row) {
            row.choice = row.first_choice();
        }
    }

    pub fn accept_unsure(&mut self) {
        for row in &mut self.rows {
            if row.standing() == Standing::Unsure {
                row.choice = Choice::Picked(0);
            }
        }
    }

    pub fn offer(&mut self, row: usize, found: Vec<Candidate>) {
        let Some(row) = self.rows.get_mut(row).filter(|row| row.looked) else {
            return;
        };
        let picked = row.picked().cloned();
        row.picks = found;
        if let Some(picked) = picked {
            let at = row
                .picks
                .iter()
                .position(|candidate| candidate.track.id == picked.track.id);
            row.choice = Choice::Picked(at.unwrap_or_else(|| {
                row.picks.push(picked);
                row.picks.len() - 1
            }));
        }
    }

    pub fn confirm(&self, name: &str) -> Option<Plan> {
        let name = name.trim();
        if name.is_empty() || !self.complete() {
            return None;
        }
        let (songs, titles): (Vec<String>, Vec<String>) = self
            .rows
            .iter()
            .filter_map(|row| {
                let track = &row.picked()?.track;
                Some((track.id.as_ref()?.to_string(), track.name.clone()))
            })
            .unzip();
        (!songs.is_empty()).then(|| Plan {
            name: name.to_owned(),
            songs,
            titles,
        })
    }
}

impl Plan {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn len(&self) -> usize {
        self.songs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.songs.is_empty()
    }

    pub fn within(mut self, limit: usize) -> Self {
        self.songs.truncate(limit);
        self.titles.truncate(limit);
        self
    }
}
