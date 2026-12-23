use std::cmp::Reverse;
use std::sync::Arc;
use std::time::Duration;

use jiff::ZonedDateTime;
use jiff::civil::Date;
use music::{ArtistRef, ItemId, Track};

use super::ledger::{Ledger, Listen, Row};
use super::period::{Bounds, Grain, Period, local};
use super::ranking::{Order, Ranked, Ranking, Tally};
use super::streak::Streak;

const BEST: usize = 10;
const ENOUGH: usize = 3;
const HOURS: usize = 24;

#[derive(Clone, Debug, PartialEq)]
pub struct RankedAlbum {
    pub id: Option<ItemId>,
    pub name: Arc<str>,
    pub artists: Arc<str>,
    pub artist_refs: Arc<[ArtistRef]>,
    pub cover: Option<Arc<str>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sum {
    pub listened: Duration,
    pub plays: usize,
}

impl Sum {
    fn add(&mut self, row: &Row) {
        self.listened += row.heard;
        self.plays += usize::from(row.played);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bar {
    pub from: Date,
    pub sum: Sum,
    pub ahead: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Look {
    pub period: Period,
    pub turned: usize,
    pub picked: Option<Date>,
    pub hour: Option<usize>,
}

impl Look {
    pub fn new(period: Period) -> Self {
        Self {
            period,
            turned: 0,
            picked: None,
            hour: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Summary {
    pub look: Look,
    pub whole: Sum,
    pub sum: Sum,
    pub songs: usize,
    pub before: Option<Duration>,
    pub bars: Vec<Bar>,
    pub hours: [Sum; HOURS],
    pub best: Vec<Ranked<Arc<Track>>>,
    pub top_songs: Ranking<Track>,
    pub top_artists: Ranking<ArtistRef>,
    pub top_albums: Ranking<RankedAlbum>,
    pub busiest: Option<(Date, Duration)>,
    pub newcomers: Vec<Arc<ArtistRef>>,
}

impl Summary {
    pub fn grain(&self) -> Grain {
        self.look.period.grain()
    }

    pub fn silent(&self) -> bool {
        self.sum.plays == 0
    }

    pub fn peak(&self) -> Option<usize> {
        let most = self.hours.iter().map(|hour| hour.listened).max()?;
        self.hours
            .iter()
            .position(|hour| hour.listened == most && !most.is_zero())
    }
}

#[derive(Clone, Debug)]
pub struct Report {
    ledger: Arc<Ledger>,
    plays: usize,
    pub since: Option<Date>,
    pub estimated: Option<Date>,
    pub streak: Streak,
    pub today: Date,
}

impl Report {
    pub(super) fn new(listens: &[Listen], estimated: Option<i64>, now: &ZonedDateTime) -> Self {
        let zone = now.time_zone();
        let ledger = Ledger::new(listens, now);
        let played = || ledger.rows.iter().filter(|row| row.played);
        Self {
            plays: played().count(),
            since: listens
                .last()
                .map(|first| local(first.started_at, zone).date()),
            estimated: estimated.map(|at| local(at, zone).date()),
            streak: Streak::of(played().map(|row| row.day), now.date()),
            today: now.date(),
            ledger: Arc::new(ledger),
        }
    }

    pub fn scant(&self) -> bool {
        self.plays < ENOUGH
    }

    pub fn reach(&self, period: Period) -> usize {
        self.since.map_or(0, |since| self.back_to(period, since))
    }

    pub fn back_to(&self, period: Period, day: Date) -> usize {
        period.back_to(day, self.today)
    }

    pub(super) fn summary(&self, look: Look) -> Summary {
        summarise(&self.ledger, look, self.since.unwrap_or(self.today))
    }
}

fn summarise(ledger: &Ledger, mut look: Look, since: Date) -> Summary {
    let (now, today) = (&ledger.now, ledger.now.date());
    let bounds = Bounds::of(look.period, look.turned, now, since);
    look.picked = look.picked.filter(|day| bounds.bars.contains(day));
    look.hour = look.hour.filter(|&hour| hour < HOURS);
    let place = look.picked.and_then(|day| bounds.bar(day));

    let mut whole = Sum::default();
    let mut sum = Sum::default();
    let mut bars: Vec<Bar> = bounds
        .bars
        .iter()
        .map(|&from| Bar {
            from,
            sum: Sum::default(),
            ahead: from > today,
        })
        .collect();
    let mut hours = [Sum::default(); HOURS];
    let mut songs = Tally::new(ledger.songs.len());
    let mut narrowed = Tally::new(ledger.songs.len());
    let mut artists = Tally::new(ledger.artists.len());
    let mut albums = Tally::new(ledger.albums.len());
    let mut debuts = Vec::new();
    let mut days: Vec<(Date, Duration)> = Vec::new();

    for row in ledger.within(&bounds.current).iter().rev() {
        let bar = bounds.bar(row.day);
        whole.add(row);
        if let Some(bar) = bar {
            bars[bar].sum.add(row);
        }
        if place.is_some() && place != bar {
            continue;
        }
        sum.add(row);
        hours[usize::from(row.hour)].add(row);
        match days.last_mut() {
            Some((day, heard)) if *day == row.day => *heard += row.heard,
            _ => days.push((row.day, row.heard)),
        }
        songs.add(row.song, row.heard, row.played);
        let song = &ledger.songs[row.song as usize];
        for &artist in &song.artists {
            if row.played && ledger.debuts[artist as usize] == Some(row.at) {
                debuts.push(artist);
            }
        }
        if look.hour.is_some_and(|hour| hour != usize::from(row.hour)) {
            continue;
        }
        if look.hour.is_some() {
            narrowed.add(row.song, row.heard, row.played);
        }
        for &artist in &song.artists {
            artists.add(artist, row.heard, row.played);
        }
        if let Some(album) = song.album {
            albums.add(album, row.heard, row.played);
        }
    }

    let song = |place: u32| ledger.songs[place as usize].track.clone();
    let ranked = songs.rank(song);
    let known = bounds
        .known_from(look.picked, now.time_zone())
        .is_some_and(|from| ledger.rows.first().is_some_and(|first| first.at < from));
    let picked_day = look.picked.is_some() && look.period.grain() == Grain::Day;

    Summary {
        look,
        whole,
        sum,
        songs: songs.played(),
        before: bounds
            .previous
            .as_ref()
            .filter(|_| known)
            .map(|previous| ledger.within(previous).iter().map(|row| row.heard).sum()),
        bars,
        hours,
        best: ranked.iter(Order::Plays).take(BEST).cloned().collect(),
        top_songs: match look.hour {
            Some(_) => narrowed.rank(song),
            None => ranked,
        },
        top_artists: artists.rank(|place| ledger.artists[place as usize].clone()),
        top_albums: albums.rank(|place| ledger.albums[place as usize].clone()),
        busiest: match picked_day || days.len() < 2 {
            true => None,
            false => days.into_iter().rev().max_by_key(|&(_, heard)| heard),
        },
        newcomers: match known {
            true => newcomers(debuts, ledger, &songs),
            false => Vec::new(),
        },
    }
}

fn newcomers(mut debuts: Vec<u32>, ledger: &Ledger, songs: &Tally) -> Vec<Arc<ArtistRef>> {
    debuts.sort_unstable();
    debuts.dedup();
    let mut plays: Vec<(u32, u32)> = debuts.into_iter().map(|artist| (artist, 0)).collect();
    if plays.is_empty() {
        return Vec::new();
    }
    for (place, song) in ledger.songs.iter().enumerate() {
        let played = songs.plays(place as u32);
        if played == 0 {
            continue;
        }
        for artist in &song.artists {
            if let Ok(found) = plays.binary_search_by_key(artist, |&(artist, _)| artist) {
                plays[found].1 += played;
            }
        }
    }
    plays.sort_by_key(|&(_, played)| Reverse(played));
    plays
        .into_iter()
        .map(|(artist, _)| ledger.artists[artist as usize].clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;
    use jiff::tz::TimeZone;
    use music::TrackId;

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

    fn of(report: &Report, period: Period) -> Summary {
        report.summary(Look::new(period))
    }

    fn song_names(summary: &Summary, order: Order) -> Vec<String> {
        summary
            .top_songs
            .iter(order)
            .map(|song| song.item.name.clone())
            .collect()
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
        let week = of(&report, Period::Week);

        assert_eq!(song_names(&week, Order::Plays), ["often", "long", "short"]);
        assert_eq!(song_names(&week, Order::Time), ["long", "short", "often"]);
        assert_eq!(week.best.len(), 3);
        let artists: Vec<_> = week
            .top_artists
            .iter(Order::Plays)
            .map(|artist| (artist.item.name.as_str(), artist.plays))
            .collect();
        assert_eq!(artists, [("x", 3), ("y", 2), ("z", 1)]);
        let albums: Vec<_> = week
            .top_albums
            .iter(Order::Plays)
            .map(|album| album.plays)
            .collect();
        assert_eq!(albums, [3, 1]);
        assert_eq!((week.sum.plays, week.songs), (4, 3));
        assert_eq!(week.sum.listened, Duration::from_secs(385));
        assert_eq!(week.whole, week.sum);
        assert_eq!(week.peak(), Some(11));
        assert!(!report.scant());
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
        let plays = Period::ALL.map(|period| of(&report, period).sum.plays);
        assert_eq!(plays, [1, 2, 3, 4]);
        assert_eq!(report.since, Some(date(2025, 12, 31)));

        let week = of(&report, Period::Week).bars;
        assert_eq!(week[0].sum.listened, Duration::from_secs(60));
        assert!(week[1..].iter().all(|bar| bar.sum.listened.is_zero()));
        let year = of(&report, Period::Year).bars;
        assert_eq!(year[11].sum.listened, Duration::from_secs(120));
        assert_eq!(year[10].sum.listened, Duration::from_secs(60));
    }

    #[test]
    fn a_change_needs_the_whole_period_before() {
        let song = song("a", &["x"], "one");
        let monday = date(2026, 12, 14);
        let late = listen(&song, date(2026, 12, 18), 12, 60);
        let young = report(vec![listen(&song, monday, 12, 60), late.clone()]);
        assert_eq!(of(&young, Period::Week).before, None);

        let known = report(vec![
            listen(&song, date(2026, 12, 1), 12, 60),
            listen(&song, monday, 12, 60),
            late,
        ]);
        assert_eq!(
            of(&known, Period::Week).before,
            Some(Duration::from_secs(60))
        );
        assert_eq!(of(&known, Period::All).before, None);
    }

    #[test]
    fn nothing_heard_is_a_report_too() {
        let report = report(Vec::new());
        for period in Period::ALL {
            let summary = of(&report, period);
            assert!(summary.silent());
            assert_eq!(summary.peak(), None);
            assert!(!summary.bars.is_empty());
            assert_eq!(report.reach(period), 0);
        }
        assert!(report.scant());
        assert_eq!(report.since, None);
    }

    #[test]
    fn a_picked_day_narrows_all_but_the_chart() {
        let (morning, evening) = (song("a", &["x"], "one"), song("b", &["y"], "two"));
        let (monday, tuesday) = (date(2026, 12, 21), date(2026, 12, 22));
        let report = report(vec![
            listen(&morning, monday, 8, 60),
            listen(&evening, monday, 20, 90),
            listen(&evening, tuesday, 20, 100),
        ]);
        let look = Look {
            picked: Some(monday),
            ..Look::new(Period::Week)
        };
        let day = report.summary(look);
        assert_eq!(day.look, look);
        assert_eq!((day.whole.plays, day.sum.plays, day.songs), (3, 2, 2));
        assert_eq!(day.sum.listened, Duration::from_secs(150));
        assert_eq!(day.bars[1].sum.plays, 1);
        assert_eq!(day.busiest, None);

        let hour = report.summary(Look {
            hour: Some(8),
            ..look
        });
        assert_eq!(hour.sum, day.sum);
        assert_eq!(hour.hours, day.hours);
        assert_eq!(hour.best.len(), 2);
        assert_eq!(song_names(&hour, Order::Plays), ["a"]);
        assert_eq!(hour.top_artists.len(), 1);

        let quiet = report.summary(Look {
            picked: Some(date(2026, 12, 23)),
            ..look
        });
        assert!(quiet.silent() && quiet.top_songs.is_empty());
        assert_eq!(quiet.whole.plays, 3);

        let astray = report.summary(Look {
            picked: Some(date(2026, 12, 13)),
            ..look
        });
        assert_eq!(astray.look.picked, None);
        assert_eq!(astray.sum.plays, 3);
    }

    #[test]
    fn an_earlier_week_is_compared_with_the_whole_week_before_it() {
        let song = song("a", &["x"], "one");
        let report = report(vec![
            listen(&song, date(2026, 11, 30), 12, 60),
            listen(&song, date(2026, 12, 13), 23, 70),
            listen(&song, date(2026, 12, 20), 23, 80),
        ]);
        let week = report.summary(Look {
            turned: 1,
            ..Look::new(Period::Week)
        });
        assert_eq!(week.sum.listened, Duration::from_secs(80));
        assert_eq!(week.before, Some(Duration::from_secs(70)));
        assert_eq!(week.bars[6].from, date(2026, 12, 20));
        assert!(week.bars.iter().all(|bar| !bar.ahead));
        assert_eq!(report.reach(Period::Week), 3);
        assert_eq!(report.reach(Period::Month), 1);
        assert_eq!(report.reach(Period::Year), 0);

        let bars = of(&report, Period::Week).bars;
        assert_eq!(bars.iter().filter(|bar| bar.ahead).count(), 4);
    }

    #[test]
    fn an_artist_is_new_only_once_enough_came_before() {
        let (known, fresh, skipped) = (
            song("a", &["x"], "one"),
            song("b", &["x", "y"], "two"),
            song("c", &["z"], "three"),
        );
        let week = date(2026, 12, 21);
        let heard = vec![
            listen(&fresh, week, 9, 60),
            listen(&fresh, week, 10, 60),
            listen(&skipped, week, 11, 3),
        ];
        let young = report(heard.clone());
        assert!(of(&young, Period::Week).newcomers.is_empty());

        let old = report([heard, vec![listen(&known, date(2026, 10, 1), 9, 60)]].concat());
        let names = |period| {
            let summary = of(&old, period);
            let names = summary.newcomers.iter().map(|artist| artist.name.clone());
            names.collect::<Vec<_>>()
        };
        assert_eq!(names(Period::Week), ["y"]);
        assert_eq!(names(Period::Month), ["y"]);
        assert!(names(Period::All).is_empty());
    }

    #[test]
    fn the_busiest_day_needs_another_to_beat() {
        let song = song("a", &["x"], "one");
        let (first, second) = (date(2026, 12, 1), date(2026, 12, 8));
        let alone = report(vec![listen(&song, first, 9, 600)]);
        assert_eq!(of(&alone, Period::Year).busiest, None);
        let report = report(vec![
            listen(&song, first, 9, 100),
            listen(&song, first, 10, 100),
            listen(&song, second, 9, 150),
        ]);
        let busiest = Some((first, Duration::from_secs(200)));
        assert_eq!(of(&report, Period::Year).busiest, busiest);
        assert_eq!(report.back_to(Period::Month, first), 0);
    }

    #[test]
    #[ignore = "prints how long 100,000 listens take"]
    fn a_hundred_thousand_listens_add_up_quickly() {
        const LISTENS: usize = 100_000;
        const SONGS: usize = 8_000;
        let songs: Vec<_> = (0..SONGS)
            .map(|place| {
                let artist = format!("artist {}", place % 1_500);
                song(
                    &format!("song {place}"),
                    &[&artist],
                    &format!("{}", place / 6),
                )
            })
            .collect();
        let now = at(date(2026, 12, 23), 15);
        let step = 4 * 365 * 86_400_000 / LISTENS as i64;
        let listens: Vec<_> = (0..LISTENS)
            .map(|place| Listen {
                song: songs[(place * place + place * 7) % SONGS].clone(),
                started_at: now.timestamp().as_millisecond() - place as i64 * step,
                heard: Duration::from_secs(20 + (place % 200) as u64),
            })
            .collect();

        let started = std::time::Instant::now();
        let report = Report::new(&listens, None, &now);
        println!("report: {:?}", started.elapsed());
        for period in Period::ALL {
            let started = std::time::Instant::now();
            let summary = of(&report, period);
            println!(
                "{period:?}: {:?}, {} plays",
                started.elapsed(),
                summary.sum.plays
            );
        }
        assert_eq!(of(&report, Period::All).whole.listened, {
            listens.iter().map(|listen| listen.heard).sum()
        });
    }
}
