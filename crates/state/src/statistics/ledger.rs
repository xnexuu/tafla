use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;
use std::time::Duration;

use jiff::ZonedDateTime;
use jiff::civil::Date;
use music::{ArtistRef, ItemId, Track, TrackId};

use super::meter::counts;
use super::period::local;
use super::summary::RankedAlbum;

#[derive(Clone, Debug)]
pub(super) struct Listen {
    pub(super) song: Arc<Track>,
    pub(super) started_at: i64,
    pub(super) heard: Duration,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Row {
    pub(super) at: i64,
    pub(super) heard: Duration,
    pub(super) day: Date,
    pub(super) song: u32,
    pub(super) hour: u8,
    pub(super) played: bool,
}

#[derive(Debug)]
pub(super) struct Song {
    pub(super) track: Arc<Track>,
    pub(super) artists: Vec<u32>,
    pub(super) album: Option<u32>,
}

#[derive(Debug)]
pub(super) struct Ledger {
    pub(super) rows: Vec<Row>,
    pub(super) songs: Vec<Song>,
    pub(super) artists: Vec<Arc<ArtistRef>>,
    pub(super) albums: Vec<Arc<RankedAlbum>>,
    pub(super) debuts: Vec<Option<i64>>,
    pub(super) now: ZonedDateTime,
}

#[derive(PartialEq, Eq, Hash)]
enum Credit<'a> {
    Id(&'a ItemId),
    Name(&'a str),
}

#[derive(PartialEq, Eq, Hash)]
enum Release<'a> {
    Id(&'a ItemId),
    Name(&'a str, &'a str),
}

#[derive(Default)]
struct Names<'a> {
    pointers: HashMap<*const Track, u32>,
    songs: HashMap<&'a TrackId, u32>,
    artists: HashMap<Credit<'a>, u32>,
    albums: HashMap<Release<'a>, u32>,
}

impl Ledger {
    pub(super) fn new(listens: &[Listen], now: &ZonedDateTime) -> Self {
        let zone = now.time_zone();
        let mut ledger = Self {
            rows: Vec::with_capacity(listens.len()),
            songs: Vec::new(),
            artists: Vec::new(),
            albums: Vec::new(),
            debuts: Vec::new(),
            now: now.clone(),
        };
        let mut names = Names::default();
        for listen in listens {
            let Some(song) = ledger.song(&listen.song, &mut names) else {
                continue;
            };
            let at = local(listen.started_at, zone);
            ledger.rows.push(Row {
                at: listen.started_at,
                heard: listen.heard,
                day: at.date(),
                song,
                hour: at.hour().unsigned_abs(),
                played: counts(listen.heard, listen.song.duration),
            });
        }
        ledger.rows.reverse();
        ledger.rows.sort_by_key(|row| row.at);

        ledger.debuts = vec![None; ledger.artists.len()];
        for row in ledger.rows.iter().filter(|row| row.played) {
            for &artist in &ledger.songs[row.song as usize].artists {
                ledger.debuts[artist as usize].get_or_insert(row.at);
            }
        }
        ledger
    }

    pub(super) fn within(&self, span: &Range<i64>) -> &[Row] {
        let from = self.rows.partition_point(|row| row.at < span.start);
        let to = self.rows.partition_point(|row| row.at < span.end);
        &self.rows[from..to.max(from)]
    }

    fn song<'a>(&mut self, track: &'a Arc<Track>, names: &mut Names<'a>) -> Option<u32> {
        let pointer = Arc::as_ptr(track);
        if let Some(&known) = names.pointers.get(&pointer) {
            return Some(known);
        }
        let id = track.id.as_ref()?;
        let place = match names.songs.get(id) {
            Some(&known) => known,
            None => {
                let song = Song {
                    track: track.clone(),
                    artists: self.credits(track, names),
                    album: self.album(track, names),
                };
                let place = next(&self.songs);
                self.songs.push(song);
                names.songs.insert(id, place);
                place
            }
        };
        names.pointers.insert(pointer, place);
        Some(place)
    }

    fn credits<'a>(&mut self, track: &'a Track, names: &mut Names<'a>) -> Vec<u32> {
        let mut seen = HashSet::new();
        let mut credits = Vec::new();
        let mut credit = |key: Credit<'a>, artist: &dyn Fn() -> ArtistRef| {
            let place = *names.artists.entry(key).or_insert_with(|| {
                self.artists.push(Arc::new(artist()));
                next(&self.artists) - 1
            });
            if seen.insert(place) {
                credits.push(place);
            }
        };
        let mut named = track
            .artist_refs
            .iter()
            .filter(|artist| !artist.name.is_empty())
            .peekable();
        if named.peek().is_none() && !track.artists.is_empty() {
            credit(Credit::Name(&track.artists), &|| ArtistRef {
                name: track.artists.to_string(),
                ..Default::default()
            });
        }
        for artist in named {
            let key = match &artist.id {
                Some(id) => Credit::Id(id),
                None => Credit::Name(&artist.name),
            };
            credit(key, &|| artist.clone());
        }
        credits
    }

    fn album<'a>(&mut self, track: &'a Track, names: &mut Names<'a>) -> Option<u32> {
        if track.album.is_empty() {
            return None;
        }
        let key = match &track.album_id {
            Some(id) => Release::Id(id),
            None => Release::Name(&track.album, &track.artists),
        };
        Some(*names.albums.entry(key).or_insert_with(|| {
            self.albums.push(Arc::new(RankedAlbum {
                id: track.album_id.clone(),
                name: track.album.clone(),
                artists: track.artists.clone(),
                artist_refs: track.artist_refs.clone(),
                cover: track.cover.clone(),
            }));
            next(&self.albums) - 1
        }))
    }
}

fn next<T>(table: &[T]) -> u32 {
    u32::try_from(table.len()).unwrap_or(u32::MAX)
}
