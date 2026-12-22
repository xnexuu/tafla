//! What a stretch of listening adds up to.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::sync::Arc;
use std::time::Duration;

use jiff::ZonedDateTime;
use jiff::civil::Date;
use music::{ArtistRef, ItemId, Track, TrackId};

use super::meter::counts;
use super::period::{Bounds, Grain, Period, local};

/// How many songs, artists and albums a ranking lists.
const TOP: usize = 10;
/// The fewest plays worth ranking.
const ENOUGH: usize = 3;
const HOURS: usize = 24;

/// One song heard once.
#[derive(Clone, Debug)]
pub(super) struct Listen {
    pub(super) song: Arc<Track>,
    /// In milliseconds since the Unix epoch.
    pub(super) started_at: i64,
    pub(super) heard: Duration,
}

/// Something in a ranking, with how much it was listened to.
#[derive(Clone, Debug, PartialEq)]
pub struct Ranked<T> {
    pub item: T,
    /// How many times it was played for long enough to count.
    pub plays: usize,
    pub listened: Duration,
}

/// An album in a ranking, as its songs name it.
#[derive(Clone, Debug, PartialEq)]
pub struct RankedAlbum {
    pub id: Option<ItemId>,
    pub name: Arc<str>,
    /// Who the most recently heard song of it is by.
    pub artists: Arc<str>,
    pub artist_refs: Arc<[ArtistRef]>,
    pub cover: Option<Arc<str>>,
}

/// How long the listener listened on one day or in one month.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bar {
    /// The day, or the first one of the month.
    pub from: Date,
    pub listened: Duration,
}

/// What one period adds up to.
#[derive(Clone, Debug)]
pub struct Summary {
    pub period: Period,
    /// All the time music sounded, songs skipped before they counted as played included.
    pub listened: Duration,
    pub plays: usize,
    pub songs: usize,
    /// The time listened in the same part of the period before, when the log covers all of it.
    pub before: Option<Duration>,
    pub top_songs: Vec<Ranked<Arc<Track>>>,
    pub top_artists: Vec<Ranked<ArtistRef>>,
    pub top_albums: Vec<Ranked<RankedAlbum>>,
    pub bars: Vec<Bar>,
    /// How long the listener listened in songs started within each hour of the day.
    pub hours: [Duration; HOURS],
}

impl Summary {
    pub fn grain(&self) -> Grain {
        self.period.grain()
    }

    /// Whether too little was played to rank anything.
    pub fn scant(&self) -> bool {
        self.plays < ENOUGH
    }

    /// The hour of the day with the most listening, the earlier of two alike.
    pub fn peak(&self) -> Option<usize> {
        let most = self.hours.iter().max().filter(|most| !most.is_zero())?;
        self.hours.iter().position(|hour| hour == most)
    }
}

/// Every period's summary, all as of one moment.
#[derive(Clone, Debug)]
pub struct Report {
    summaries: [Summary; Period::ALL.len()],
    /// The day of the first listen.
    pub since: Option<Date>,
    /// The day up to which the time listened is a guess made from the play history.
    pub estimated: Option<Date>,
    /// The day it was made, which decides where every period starts.
    pub(super) today: Date,
}

impl Report {
    /// Adds up `listens`, given newest first, as of `now`. `estimated` is when the last one of a
    /// guessed length started.
    pub(super) fn new(listens: &[Listen], estimated: Option<i64>, now: &ZonedDateTime) -> Self {
        let zone = now.time_zone();
        let since = listens
            .last()
            .map(|first| local(first.started_at, zone).date());
        let start = since.unwrap_or_else(|| now.date());
        Self {
            summaries: Period::ALL.map(|period| {
                let bounds = Bounds::of(period, now, start);
                summarise(period, listens, &bounds, now)
            }),
            since,
            estimated: estimated.map(|at| local(at, zone).date()),
            today: now.date(),
        }
    }

    pub fn of(&self, period: Period) -> &Summary {
        &self.summaries[period as usize]
    }
}

/// A ranking in the making. Whatever is added first stands for its key, so listens go in
/// newest first.
struct Ranking<K, T> {
    places: HashMap<K, usize>,
    ranked: Vec<Ranked<T>>,
}

impl<K: Hash + Eq, T> Ranking<K, T> {
    fn new() -> Self {
        Self {
            places: HashMap::new(),
            ranked: Vec::new(),
        }
    }

    fn add(&mut self, key: K, heard: Duration, played: bool, item: impl FnOnce() -> T) {
        let place = *self.places.entry(key).or_insert_with(|| {
            self.ranked.push(Ranked {
                item: item(),
                plays: 0,
                listened: Duration::ZERO,
            });
            self.ranked.len() - 1
        });
        let ranked = &mut self.ranked[place];
        ranked.plays += usize::from(played);
        ranked.listened += heard;
    }

    /// The most played, then the longest heard, then the most recent, leaving out what was only
    /// ever skipped.
    fn top(self) -> Vec<Ranked<T>> {
        let mut ranked = self.ranked;
        ranked.retain(|ranked| ranked.plays > 0);
        ranked.sort_by_key(|ranked| std::cmp::Reverse((ranked.plays, ranked.listened)));
        ranked.truncate(TOP);
        ranked
    }
}

/// What tells one artist from another: the id, or the name of one the provider gave none.
#[derive(PartialEq, Eq, Hash)]
enum Credit<'a> {
    Id(&'a ItemId),
    Name(&'a str),
}

/// What tells one album from another. Without an id its artists tell apart two of one name.
#[derive(PartialEq, Eq, Hash)]
enum Release<'a> {
    Id(&'a ItemId),
    Name(&'a str, &'a str),
}

fn summarise(period: Period, listens: &[Listen], bounds: &Bounds, now: &ZonedDateTime) -> Summary {
    let zone = now.time_zone();
    let mut listened = Duration::ZERO;
    let mut plays = 0;
    let mut songs: HashSet<&TrackId> = HashSet::new();
    let mut top_songs = Ranking::new();
    let mut top_artists = Ranking::new();
    let mut top_albums = Ranking::new();
    let mut bars: Vec<Bar> = bounds
        .bars
        .iter()
        .map(|&from| Bar {
            from,
            listened: Duration::ZERO,
        })
        .collect();
    let mut hours = [Duration::ZERO; HOURS];

    let current = listens
        .iter()
        .filter(|listen| bounds.current.contains(&listen.started_at));
    for Listen {
        song,
        started_at,
        heard,
    } in current
    {
        let heard = *heard;
        let Some(id) = song.id.as_ref() else {
            continue;
        };
        let played = counts(heard, song.duration);
        listened += heard;
        if played {
            plays += 1;
            songs.insert(id);
        }

        let at = local(*started_at, zone);
        if let Some(bar) = bounds.bar(at.date()) {
            bars[bar].listened += heard;
        }
        hours[usize::from(at.hour().unsigned_abs())] += heard;

        top_songs.add(id, heard, played, || song.clone());
        credit(song, |credit, artist| {
            top_artists.add(credit, heard, played, || artist)
        });
        if !song.album.is_empty() {
            let release = match &song.album_id {
                Some(id) => Release::Id(id),
                None => Release::Name(&song.album, &song.artists),
            };
            top_albums.add(release, heard, played, || RankedAlbum {
                id: song.album_id.clone(),
                name: song.album.clone(),
                artists: song.artists.clone(),
                artist_refs: song.artist_refs.clone(),
                cover: song.cover.clone(),
            });
        }
    }

    Summary {
        period,
        listened,
        plays,
        songs: songs.len(),
        before: before(listens, bounds),
        top_songs: top_songs.top(),
        top_artists: top_artists.top(),
        top_albums: top_albums.top(),
        bars,
        hours,
    }
}

/// Hands `add` every artist of `song` once. A song that names its artists only as one line
/// counts for that line.
fn credit<'a>(song: &'a Track, mut add: impl FnMut(Credit<'a>, ArtistRef)) {
    let named: Vec<&ArtistRef> = song
        .artist_refs
        .iter()
        .filter(|artist| !artist.name.is_empty())
        .collect();
    if named.is_empty() && !song.artists.is_empty() {
        let artist = ArtistRef {
            name: song.artists.to_string(),
            ..Default::default()
        };
        return add(Credit::Name(&song.artists), artist);
    }
    let mut seen = HashSet::new();
    for artist in named {
        let key = || match &artist.id {
            Some(id) => Credit::Id(id),
            None => Credit::Name(&artist.name),
        };
        if seen.insert(key()) {
            add(key(), artist.clone());
        }
    }
}

/// The time listened in the same part of the period before, or `None` when the log began within
/// it, since what is missing would read as listening less.
fn before(listens: &[Listen], bounds: &Bounds) -> Option<Duration> {
    let previous = bounds.previous.as_ref()?;
    let first = listens.last()?;
    if first.started_at >= previous.start {
        return None;
    }
    Some(
        listens
            .iter()
            .filter(|listen| previous.contains(&listen.started_at))
            .map(|listen| listen.heard)
            .sum(),
    )
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;
    use jiff::tz::TimeZone;

    use super::*;

    fn at(day: Date, hour: i8) -> ZonedDateTime {
        day.at(hour, 0, 0, 0)
            .to_zoned_datetime(TimeZone::get("Europe/Warsaw").unwrap())
            .unwrap()
    }

    fn song(id: &str, artists: &[&str], album: &str) -> Arc<Track> {
        let refs: Vec<ArtistRef> = artists
            .iter()
            .map(|name| ArtistRef {
                name: (*name).to_owned(),
                id: Some(ItemId::provider(*name)),
                ..Default::default()
            })
            .collect();
        Arc::new(Track {
            id: Some(TrackId::Provider(id.to_owned())),
            name: id.to_owned(),
            artists: artists.join(", ").into(),
            artist_refs: refs.into(),
            album: album.into(),
            album_id: Some(ItemId::provider(album)),
            duration: Duration::from_secs(200),
            ..Default::default()
        })
    }

    fn listen(song: &Arc<Track>, day: Date, hour: i8, seconds: u64) -> Listen {
        Listen {
            song: song.clone(),
            started_at: at(day, hour).timestamp().as_millisecond(),
            heard: Duration::from_secs(seconds),
        }
    }

    fn report(mut listens: Vec<Listen>) -> Report {
        listens.sort_by_key(|listen| std::cmp::Reverse(listen.started_at));
        Report::new(&listens, None, &at(date(2026, 12, 23), 15))
    }

    #[test]
    fn rankings_go_by_plays_then_time_and_leave_out_skips() {
        let day = date(2026, 12, 22);
        let (often, long, short, skipped) = (
            song("often", &["x", "y"], "one"),
            song("long", &["x"], "one"),
            song("short", &["z"], "two"),
            song("skipped", &["w"], "three"),
        );
        let report = report(vec![
            listen(&often, day, 8, 40),
            listen(&often, day, 9, 40),
            listen(&short, day, 10, 100),
            listen(&long, day, 11, 200),
            listen(&skipped, day, 12, 5),
        ]);
        let week = report.of(Period::Week);

        let names: Vec<_> = week.top_songs.iter().map(|song| &*song.item.name).collect();
        assert_eq!(names, ["often", "long", "short"]);
        let artists: Vec<_> = week
            .top_artists
            .iter()
            .map(|artist| (artist.item.name.as_str(), artist.plays))
            .collect();
        assert_eq!(artists, [("x", 3), ("y", 2), ("z", 1)]);
        let albums: Vec<_> = week.top_albums.iter().map(|album| album.plays).collect();
        assert_eq!(albums, [3, 1]);
        assert_eq!((week.plays, week.songs), (4, 3));
        // the skipped song counts for no play, but it did sound
        assert_eq!(week.listened, Duration::from_secs(385));
        assert_eq!(week.peak(), Some(11));
        assert!(!week.scant());
    }

    #[test]
    fn each_period_takes_its_own_listens() {
        let song = song("a", &["x"], "one");
        let report = report(vec![
            listen(&song, date(2026, 12, 21), 0, 60),
            listen(&song, date(2026, 12, 20), 23, 60),
            listen(&song, date(2026, 11, 30), 23, 60),
            listen(&song, date(2025, 12, 31), 23, 60),
        ]);
        let plays = Period::ALL.map(|period| report.of(period).plays);
        assert_eq!(plays, [1, 2, 3, 4]);
        assert_eq!(report.since, Some(date(2025, 12, 31)));

        let week = &report.of(Period::Week).bars;
        assert_eq!(week[0].listened, Duration::from_secs(60));
        assert!(week[1..].iter().all(|bar| bar.listened.is_zero()));
        let year = &report.of(Period::Year).bars;
        assert_eq!(year[11].listened, Duration::from_secs(120));
        assert_eq!(year[10].listened, Duration::from_secs(60));
    }

    #[test]
    fn a_change_needs_the_whole_period_before() {
        let song = song("a", &["x"], "one");
        let monday = date(2026, 12, 14);
        let late = listen(&song, date(2026, 12, 18), 12, 60);
        let young = report(vec![listen(&song, monday, 12, 60), late.clone()]);
        assert_eq!(young.of(Period::Week).before, None);

        let known = report(vec![
            listen(&song, date(2026, 12, 1), 12, 60),
            listen(&song, monday, 12, 60),
            late,
        ]);
        // what was heard last Friday lies past the point this week has reached
        assert_eq!(known.of(Period::Week).before, Some(Duration::from_secs(60)));
        assert_eq!(known.of(Period::All).before, None);
    }

    #[test]
    fn nothing_heard_is_a_report_too() {
        let report = report(Vec::new());
        for period in Period::ALL {
            assert!(report.of(period).scant());
            assert_eq!(report.of(period).peak(), None);
            assert!(!report.of(period).bars.is_empty());
        }
        assert_eq!(report.since, None);
    }
}
