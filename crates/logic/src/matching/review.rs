use std::collections::BTreeSet;
use std::time::Duration;

use music::{Isrc, SongRef, Track};
use serde::{Deserialize, Serialize};

use super::title::{Reading, album_versions, foreign, joined, scripted, split_people, words};
use super::{Proof, alike, drift, fold};

const SAME_CUT: Duration = Duration::from_secs(3);
const NEAR_CUT: Duration = Duration::from_secs(10);
const NO_ONE: &[&str] = &[
    "unknownartist",
    "variousartists",
    "various",
    "unknown",
    "va",
];
const IMITATIONS: &[&str] = &["karaoke", "cover", "instrumental"];
const CHANNEL_ENDINGS: &[&str] = &["vevo", "official", "topic"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Verdict {
    Sure,
    Unsure,
    Unlike,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Doubt {
    Title,
    Artist,
    Guest,
    Version,
    Length,
    Explicit,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Marks {
    pub source: bool,
    pub target: bool,
}

#[derive(Clone, Debug)]
pub struct Candidate {
    pub track: Track,
    pub verdict: Verdict,
    pub doubts: Vec<Doubt>,
    score: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Agreement {
    Same,
    Partly,
    None,
}

struct Spelling {
    bare: Reading,
    whole: Reading,
    aside: bool,
}

struct Names {
    lead: String,
    first: String,
    turned: String,
    listed: Vec<String>,
    parts: BTreeSet<String>,
    script: String,
    loose: bool,
}

pub fn queries(song: &SongRef) -> Vec<String> {
    let title = Reading::of(&song.title);
    let artist = song.artist().trim();
    let artist = match NO_ONE.contains(&fold(artist).as_str()) {
        true => "",
        false => artist,
    };
    let aside = title.asides.first().map_or("", String::as_str);
    let own = !aside.is_empty() && plain_name(&title.head) == plain_name(artist);
    let version = title.version_text.join(" ");
    let parts = match (aside.is_empty(), own) {
        (true, _) => vec![
            [artist, &title.head, &version],
            [artist, &title.head, ""],
            ["", &title.head, ""],
        ],
        (false, true) => vec![
            [artist, aside, &version],
            [artist, aside, ""],
            ["", aside, ""],
        ],
        (false, false) => vec![
            [&title.head, aside, &version],
            [artist, &title.head, ""],
            ["", &title.head, aside],
            ["", &title.head, ""],
            ["", aside, ""],
        ],
    };
    let mut asked = Vec::new();
    for parts in parts {
        let query = parts
            .iter()
            .filter(|part| !part.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(" ");
        if !query.is_empty() && !asked.contains(&query) {
            asked.push(query);
        }
    }
    asked
}

pub fn weigh(song: &SongRef, found: Vec<Track>, looked_up: bool, marks: Marks) -> Vec<Candidate> {
    let title = Reading::of(&song.title);
    let names = Names::of(&song.artists);
    let mut weighed: Vec<Candidate> = found
        .into_iter()
        .filter(|track| track.playable && track.id.is_some())
        .enumerate()
        .map(|(rank, track)| judge(song, &title, &names, track, rank, looked_up, marks))
        .collect();
    weighed.sort_by_key(order);
    weighed
}

pub fn same(left: &Track, right: &Track) -> Option<Proof> {
    let (mine, theirs) = (SongRef::of(left)?, SongRef::of(right)?);
    let coded = mine.isrc.is_some() && mine.isrc == theirs.isrc;
    let apart = drift(mine.duration, theirs.duration);
    if !coded && apart.is_none_or(|apart| apart > SAME_CUT) {
        return None;
    }
    let sure = |song: &SongRef, track: &Track| {
        let (title, names) = (Reading::of(&song.title), Names::of(&song.artists));
        let marks = Marks::default();
        judge(song, &title, &names, track.clone(), 0, false, marks).verdict == Verdict::Sure
    };
    (sure(&mine, right) && sure(&theirs, left)).then_some(match coded {
        true => Proof::Isrc,
        false => Proof::Name,
    })
}

pub fn merge(mut known: Vec<Candidate>, more: Vec<Candidate>) -> Vec<Candidate> {
    for candidate in more {
        if !known.iter().any(|kept| kept.track.id == candidate.track.id) {
            known.push(candidate);
        }
    }
    known.sort_by_key(order);
    known
}

fn order(candidate: &Candidate) -> (Verdict, usize, std::cmp::Reverse<u32>) {
    (
        candidate.verdict,
        candidate.doubts.len(),
        std::cmp::Reverse(candidate.score),
    )
}

fn judge(
    song: &SongRef,
    title: &Reading,
    names: &Names,
    track: Track,
    rank: usize,
    looked_up: bool,
    marks: Marks,
) -> Candidate {
    let theirs = Reading::of(&track.name);
    let artists: Vec<String> = match track.artist_refs.is_empty() {
        true => vec![track.artists.to_string()],
        false => track
            .artist_refs
            .iter()
            .map(|artist| artist.name.clone())
            .collect(),
    };
    let their_names = Names::of(&artists);
    let apart = drift(song.duration, track.duration);
    let same_code = song
        .isrc
        .as_ref()
        .zip(track.meta.isrc.as_deref().and_then(Isrc::read))
        .is_some_and(|(wanted, found)| *wanted == found);

    let named = naming(title, names, &theirs, &their_names);
    let credited = match !title.asides.is_empty() && their_names.holds(&plain_name(&title.head)) {
        true => Agreement::Same,
        false => names.agrees(&their_names),
    };
    let versioned = same_versions(song, title, &track, &theirs);

    let mut doubts = Vec::new();
    let verdict = match same_code || looked_up {
        true => {
            if apart.is_some_and(|apart| apart > NEAR_CUT) {
                doubts.push(Doubt::Length);
            }
            if !versioned && apart.is_none_or(|apart| apart > SAME_CUT) {
                doubts.push(Doubt::Version);
            }
            settled(&doubts)
        }
        false => {
            match named {
                Agreement::Same => {}
                _ => doubts.push(Doubt::Title),
            }
            match credited {
                Agreement::Same => {}
                _ => doubts.push(Doubt::Artist),
            }
            if !guests_known(title, names, &theirs, &their_names) {
                doubts.push(Doubt::Guest);
            }
            if !versioned {
                doubts.push(Doubt::Version);
            }
            if apart.is_none_or(|apart| apart > SAME_CUT) {
                doubts.push(Doubt::Length);
            }
            if cuts_differ(song.explicit, title, track.explicit, &theirs, marks) {
                doubts.push(Doubt::Explicit);
            }
            let imitated = theirs
                .versions
                .iter()
                .any(|kind| IMITATIONS.contains(kind) && !title.versions.contains(kind));
            let vouched = names.appear_in(&track.name) && !imitated;
            let far = named == Agreement::None
                || title.numbers != theirs.numbers
                || apart.is_some_and(|apart| apart > NEAR_CUT)
                || (credited == Agreement::None
                    && !(vouched || crossed(names, &their_names, apart)));
            match far {
                true => Verdict::Unlike,
                false => settled(&doubts),
            }
        }
    };

    let same_album = !song.album.is_empty() && alike(&fold(&track.album), &fold(&song.album));
    let mut score = 20u32.saturating_sub(2 * u32::try_from(rank).unwrap_or(u32::MAX));
    score += u32::from(same_code) * 100;
    score += u32::from(named == Agreement::Same) * 40;
    score += u32::from(credited == Agreement::Same) * 30;
    score += u32::from(versioned) * 30;
    score += u32::from(same_album) * 25;
    score += u32::from(title.remaster == theirs.remaster) * 10;
    score += u32::from(song.explicit == track.explicit) * 10;
    score += u32::from(title.guests.is_empty() == theirs.guests.is_empty()) * 8;
    score += match apart {
        Some(apart) if apart <= Duration::from_secs(1) => 30,
        Some(apart) if apart <= SAME_CUT => 20,
        Some(apart) if apart <= NEAR_CUT => 8,
        _ => 0,
    };
    Candidate {
        track,
        verdict,
        doubts,
        score,
    }
}

fn settled(doubts: &[Doubt]) -> Verdict {
    match doubts.is_empty() {
        true => Verdict::Sure,
        false => Verdict::Unsure,
    }
}

fn naming(title: &Reading, names: &Names, theirs: &Reading, their_names: &Names) -> Agreement {
    let mine = spellings(title, names, their_names);
    let other = spellings(theirs, their_names, names);
    let pairs = || {
        mine.iter()
            .flat_map(|mine| other.iter().map(move |other| (mine, other)))
    };
    let same = pairs().any(|(mine, other)| {
        !(mine.aside && other.aside)
            && mine.whole.names_exactly(&other.whole)
            && mine.whole.same_script(&other.whole)
    });
    if same {
        return Agreement::Same;
    }
    let near = pairs().any(|(mine, other)| {
        let whole = mine.whole.names_exactly(&other.whole);
        let (mine, other) = (&mine.bare, &other.bare);
        whole
            || mine.names_exactly(other)
            || mine.censors(other)
            || mine.stem == other.stem && !mine.stem.is_empty()
            || mine.base == other.base && !mine.base.is_empty()
            || alike(&mine.full, &other.full)
    });
    match near {
        true => Agreement::Partly,
        false => Agreement::None,
    }
}

fn spellings(title: &Reading, names: &Names, others: &Names) -> Vec<Spelling> {
    let held = |text: &str| {
        let name = plain_name(text);
        !name.is_empty() && (names.holds(&name) || others.holds(&name))
    };
    let named = |text: &str| held(text) || split_people(text).iter().all(|part| held(part));
    let told = |spelled: Option<usize>| {
        title
            .asides
            .iter()
            .enumerate()
            .filter(|(at, aside)| Some(*at) != spelled && !named(aside))
            .map(|(_, aside)| joined(&words(aside)))
            .collect::<Vec<_>>()
    };
    let leads = named(&title.head) && !title.asides.is_empty();
    let head = (!leads).then(|| Spelling {
        bare: title.clone(),
        whole: title.with(told(None)),
        aside: false,
    });
    let asides = title.asides.iter().enumerate().map(|(at, aside)| {
        let bare = Reading::of(aside);
        let brackets = title.extras.iter().cloned();
        Spelling {
            whole: bare.with(brackets.chain(told(Some(at)))),
            bare,
            aside: !leads,
        }
    });
    head.into_iter().chain(asides).collect()
}

fn same_versions(song: &SongRef, title: &Reading, track: &Track, theirs: &Reading) -> bool {
    let (said, theirs_said) = (title.told_against(theirs), theirs.told_against(title));
    let mine: BTreeSet<_> = said.union(&album_versions(&song.album)).copied().collect();
    let other: BTreeSet<_> = theirs_said
        .union(&album_versions(&track.album))
        .copied()
        .collect();
    mine == other && (said != theirs_said || title.details == theirs.details)
}

fn guests_known(title: &Reading, names: &Names, theirs: &Reading, their_names: &Names) -> bool {
    let known = |guests: &[String], names: &Names, other: &Reading| {
        guests.iter().all(|guest| {
            other.guests.iter().any(|known| alike(known, guest))
                || names.parts.iter().any(|name| alike(name, guest))
        })
    };
    known(&theirs.guests, names, title) && known(&title.guests, their_names, theirs)
}

fn cuts_differ(
    explicit: bool,
    title: &Reading,
    their_explicit: bool,
    theirs: &Reading,
    marks: Marks,
) -> bool {
    let told = |spoken: Option<bool>, flagged: bool, trusted: bool| {
        spoken.or_else(|| (flagged || trusted).then_some(flagged))
    };
    let mine = told(title.explicit, explicit, marks.source);
    let other = told(theirs.explicit, their_explicit, marks.target);
    mine.zip(other).is_some_and(|(mine, other)| mine != other)
}

fn crossed(names: &Names, theirs: &Names, apart: Option<Duration>) -> bool {
    foreign(&names.script) != foreign(&theirs.script)
        && apart.is_some_and(|apart| apart <= SAME_CUT)
}

impl Names {
    fn of(artists: &[String]) -> Self {
        let listed: Vec<String> = artists
            .iter()
            .map(|artist| plain_name(artist))
            .filter(|name| !name.is_empty())
            .collect();
        let parts: BTreeSet<String> = artists
            .iter()
            .flat_map(|artist| {
                split_people(artist)
                    .into_iter()
                    .map(|name| plain_name(&name))
            })
            .filter(|name| !name.is_empty())
            .collect();
        let spoken = artists.first().map_or("", String::as_str);
        let first = spoken.split([',', ';']).next().unwrap_or_default();
        let mut turned = words(spoken);
        turned.sort();
        let lead = listed.first().cloned().unwrap_or_default();
        Self {
            loose: lead.is_empty() || NO_ONE.contains(&lead.as_str()),
            lead,
            first: plain_name(first),
            turned: joined(&turned),
            listed,
            parts,
            script: scripted(spoken),
        }
    }

    fn holds(&self, name: &str) -> bool {
        self.listed.iter().any(|listed| listed == name) || self.parts.contains(name)
    }

    fn agrees(&self, other: &Self) -> Agreement {
        if self.loose || other.loose {
            return Agreement::Partly;
        }
        if self.parts.len() > 1 && self.parts == other.parts {
            return Agreement::Same;
        }
        let same = self.lead == other.lead
            || self.first == other.lead
            || self.lead == other.first
            || self.turned == other.turned;
        let homophones =
            foreign(&self.script) && foreign(&other.script) && self.script != other.script;
        let shared = self.parts.intersection(&other.parts).next().is_some();
        match (same, homophones) {
            (true, false) => Agreement::Same,
            (true, true) => Agreement::Partly,
            (false, _) if shared || alike(&self.lead, &other.lead) => Agreement::Partly,
            (false, _) => Agreement::None,
        }
    }

    fn appear_in(&self, title: &str) -> bool {
        self.lead.len() > 2 && fold(title).contains(&self.lead)
    }
}

fn plain_name(name: &str) -> String {
    let mut words = words(name);
    if words.len() > 1 && words[0] == "the" {
        words.remove(0);
    }
    if words.len() > 1
        && words
            .last()
            .is_some_and(|word| CHANNEL_ENDINGS.contains(&word.as_str()))
    {
        words.pop();
    }
    let name = joined(&words);
    match name.strip_suffix("vevo") {
        Some(short) if !short.is_empty() => short.to_owned(),
        _ => name,
    }
}

#[cfg(test)]
mod tests {
    use music::{ArtistRef, TrackId, TrackMeta};

    use super::*;

    const EVERYONE: Marks = Marks {
        source: true,
        target: true,
    };

    fn song(title: &str, artist: &str, secs: u64) -> SongRef {
        SongRef {
            title: title.into(),
            artists: artist.split(" / ").map(str::to_owned).collect(),
            album: String::new(),
            duration: Duration::from_secs(secs),
            isrc: None,
            explicit: false,
        }
    }

    fn track(title: &str, artist: &str, secs: u64) -> Track {
        Track {
            id: Some(TrackId::Provider(format!("{title}/{artist}/{secs}"))),
            name: title.into(),
            artist_refs: artist
                .split(" / ")
                .map(|name| ArtistRef {
                    name: name.into(),
                    ..ArtistRef::default()
                })
                .collect(),
            duration: Duration::from_secs(secs),
            playable: true,
            ..Track::default()
        }
    }

    fn coded(mut track: Track, isrc: &str) -> Track {
        track.meta = TrackMeta {
            isrc: Some(isrc.into()),
            ..TrackMeta::default()
        }
        .into();
        track
    }

    fn on(mut track: Track, album: &str) -> Track {
        track.album = album.into();
        track
    }

    #[test]
    fn two_rows_are_one_only_when_they_are_surely_the_same_recording() {
        const CODE: &str = "GBAAP8300011";
        let studio = || track("Blue Monday", "New Order", 447);
        let duo = |title: &str| track(title, "Daft Punk / Pharrell Williams", 369);
        let joined = [
            (
                studio(),
                track("Blue Monday", "New Order", 450),
                Proof::Name,
            ),
            (
                studio(),
                track("Blue Monday - 2015 Remaster", "New Order", 446),
                Proof::Name,
            ),
            (
                duo("Get Lucky (feat. Pharrell Williams)"),
                duo("Get Lucky"),
                Proof::Name,
            ),
            (
                coded(studio(), CODE),
                coded(track("Blue Monday '88", "New Order", 449), CODE),
                Proof::Isrc,
            ),
        ];
        for (left, right, proof) in &joined {
            assert_eq!(same(left, right), Some(*proof), "{}", right.name);
            assert_eq!(same(right, left), Some(*proof), "{}", right.name);
        }
        let greyed = Track {
            playable: false,
            ..studio()
        };
        assert_eq!(same(&greyed, &studio()), Some(Proof::Name));

        let apart = [
            track("Blue Monday (Live)", "New Order", 447),
            track("Blue Monday - Hardfloor Remix", "New Order", 447),
            track("Blue Monday (Sped Up)", "New Order", 447),
            track("Blue Monday - Radio Edit", "New Order", 447),
            track("Blue Monday (Cover)", "New Order", 447),
            track("Blue Monday", "Orgy", 447),
            track("Blue Monday", "Orgy / New Order", 447),
            track("Blue Mondays", "New Order", 447),
            track("Blue Monday", "New Order", 451),
            track("Blue Monday", "New Order", 0),
            track("New Order - Blue Monday [FREE DL]", "mixtapes4u", 447),
            on(studio(), "Live at Glastonbury"),
            coded(track("Blue Monday (Live)", "New Order", 700), CODE),
        ];
        for other in &apart {
            let other_names = (&other.name, &other.artist_refs, &other.album);
            let studio = coded(studio(), CODE);
            assert_eq!(same(&studio, other), None, "{other_names:?}");
            assert_eq!(same(other, &studio), None, "{other_names:?}");
        }
    }

    fn judged(song: &SongRef, track: Track) -> (Verdict, Vec<Doubt>) {
        let weighed = weigh(song, vec![track], false, EVERYONE);
        (weighed[0].verdict, weighed[0].doubts.clone())
    }

    #[test]
    fn tricky_pairs_land_where_a_listener_would_put_them() {
        use Verdict::{Sure, Unlike, Unsure};
        type Side = (&'static str, &'static str, u64);
        let table: &[(Side, Side, Verdict)] = &[
            (
                ("Blue Monday", "New Order", 447),
                ("Blue Monday", "New Order", 448),
                Sure,
            ),
            (
                ("Blue Monday", "New Order", 447),
                ("Blue Monday (Live)", "New Order", 447),
                Unsure,
            ),
            (
                ("Blue Monday (Live)", "New Order", 447),
                ("Blue Monday", "New Order", 447),
                Unsure,
            ),
            (
                ("Blue Monday - Live", "New Order", 447),
                ("Blue Monday (Live)", "New Order", 447),
                Sure,
            ),
            (
                ("Blue Monday Live", "New Order", 447),
                ("Blue Monday (Live)", "New Order", 447),
                Sure,
            ),
            (
                ("Alive (Live at Wembley)", "Band", 300),
                ("Alive (Live in Paris)", "Band", 300),
                Unsure,
            ),
            (
                ("Levels", "Avicii", 200),
                ("Levels - Skrillex Remix", "Avicii / Skrillex", 201),
                Unsure,
            ),
            (
                ("Levels (Skrillex Remix)", "Avicii", 281),
                ("Levels - Skrillex Remix", "Avicii / Skrillex", 281),
                Sure,
            ),
            (
                ("Levels (Skrillex Remix)", "Avicii", 281),
                ("Levels (Tiesto Remix)", "Avicii", 281),
                Unsure,
            ),
            (
                ("Levels - Radio Edit", "Avicii", 200),
                ("Levels (Radio Edit)", "Avicii", 199),
                Sure,
            ),
            (
                ("Levels - Original Mix", "Avicii", 339),
                ("Levels", "Avicii", 339),
                Sure,
            ),
            (
                ("Levels - Extended Mix", "Avicii", 339),
                ("Levels", "Avicii", 339),
                Unsure,
            ),
            (
                ("Heat Waves", "Glass Animals", 239),
                ("Heat Waves (Sped Up)", "Glass Animals", 238),
                Unsure,
            ),
            (
                ("Heat Waves (sped up)", "Glass Animals", 200),
                ("Heat Waves - Sped Up", "Glass Animals", 200),
                Sure,
            ),
            (
                ("Heat Waves", "Glass Animals", 239),
                ("Heat Waves Slowed", "Glass Animals", 239),
                Unsure,
            ),
            (
                ("Heat Waves", "Glass Animals", 239),
                ("Heat Waves (Nightcore)", "Night Studio", 239),
                Unlike,
            ),
            (
                ("Hurt", "Johnny Cash", 218),
                ("Hurt", "Nine Inch Nails", 373),
                Unlike,
            ),
            (
                ("Hurt", "Johnny Cash", 218),
                ("Hurt", "Some Tribute Band", 218),
                Unlike,
            ),
            (
                ("Hallelujah", "Jeff Buckley", 413),
                ("Hallelujah (Jeff Buckley Cover)", "Bedroom Singer", 412),
                Unlike,
            ),
            (
                ("Bohemian Rhapsody", "Queen", 354),
                (
                    "Bohemian Rhapsody (Karaoke Version) [Originally by Queen]",
                    "Sing King",
                    354,
                ),
                Unlike,
            ),
            (
                ("Bohemian Rhapsody", "Queen", 354),
                (
                    "Queen - Bohemian Rhapsody (Official Video)",
                    "Queen Official",
                    355,
                ),
                Sure,
            ),
            (
                ("Bohemian Rhapsody", "Queen", 354),
                ("Queen - Bohemian Rhapsody (Lyrics)", "Lyrics World", 355),
                Unsure,
            ),
            (
                ("Queen - Bohemian Rhapsody", "someuploader", 354),
                ("Bohemian Rhapsody", "Queen", 355),
                Sure,
            ),
            (
                ("Bohemian Rhapsody - Remastered 2011", "Queen", 354),
                ("Bohemian Rhapsody", "Queen", 355),
                Sure,
            ),
            (
                ("Bohemian Rhapsody", "Queen", 354),
                ("Bohemian Rhapsody (2011 Remaster)", "Queen", 354),
                Sure,
            ),
            (
                ("Stay (feat. Justin Bieber)", "The Kid LAROI", 141),
                ("STAY", "The Kid LAROI / Justin Bieber", 142),
                Sure,
            ),
            (
                ("Stay ft. Justin Bieber", "The Kid LAROI", 141),
                ("Stay (with Justin Bieber)", "The Kid LAROI", 142),
                Sure,
            ),
            (
                ("Stay", "The Kid LAROI / Justin Bieber", 141),
                ("Stay (feat. Justin Bieber)", "Kid LAROI", 141),
                Sure,
            ),
            (
                ("bad guy", "Billie Eilish", 194),
                (
                    "bad guy (with Justin Bieber)",
                    "Billie Eilish / Justin Bieber",
                    195,
                ),
                Unsure,
            ),
            (
                ("bad guy (with Justin Bieber)", "Billie Eilish", 194),
                ("bad guy", "Billie Eilish", 194),
                Unsure,
            ),
            (
                (
                    "Get Lucky",
                    "Daft Punk, Pharrell Williams, & Nile Rodgers",
                    369,
                ),
                ("Get Lucky", "Daft Punk", 369),
                Sure,
            ),
            (
                ("The Boxer", "Simon & Garfunkel", 308),
                ("The Boxer", "Simon and Garfunkel", 308),
                Sure,
            ),
            (
                ("Rock & Roll", "The Velvet Underground", 280),
                ("Rock and Roll", "Velvet Underground", 281),
                Sure,
            ),
            (
                ("Shine On You Crazy Diamond (Pts. 1-5)", "Pink Floyd", 811),
                ("Shine On You Crazy Diamond, Parts 1-5", "Pink Floyd", 811),
                Sure,
            ),
            (
                ("Shine On You Crazy Diamond (Pts. 1-5)", "Pink Floyd", 811),
                ("Shine On You Crazy Diamond (Pts. 6-9)", "Pink Floyd", 811),
                Unlike,
            ),
            (
                ("Hurricane, Pt. 1", "Band", 200),
                ("Hurricane, Pt. 2", "Band", 200),
                Unlike,
            ),
            (
                ("Don't You (Forget About Me)", "Simple Minds", 260),
                ("Don’t You Forget About Me", "Simple Minds", 260),
                Sure,
            ),
            (
                ("(I Can't Get No) Satisfaction", "The Rolling Stones", 222),
                (
                    "(I Can’t Get No) Satisfaction - Mono Version",
                    "The Rolling Stones",
                    222,
                ),
                Unsure,
            ),
            (
                ("Love Story", "Taylor Swift", 235),
                ("Love Story (Taylor’s Version)", "Taylor Swift", 235),
                Unsure,
            ),
            (("Love", "Artist", 200), ("Love Me", "Artist", 200), Unsure),
            (("Grow Up", "Artist", 200), ("Grow", "Artist", 200), Unsure),
            (
                ("Long Live", "Taylor Swift", 317),
                ("Long", "Taylor Swift", 317),
                Unsure,
            ),
            (
                ("Hurt", "Johnny Cash", 218),
                ("Hurt", "Johnny Cash", 224),
                Unsure,
            ),
            (
                ("Hurt", "Johnny Cash", 218),
                ("Hurt", "Johnny Cash", 260),
                Unlike,
            ),
            (
                ("Hurt", "Johnny Cash", 0),
                ("Hurt", "Johnny Cash", 218),
                Unsure,
            ),
            (
                ("Hurt", "Unknown Artist", 218),
                ("Hurt", "Johnny Cash", 218),
                Unsure,
            ),
            (
                ("Fuck You", "CeeLo Green", 222),
                ("F**k You", "CeeLo Green", 222),
                Sure,
            ),
            (
                ("Humble (Clean)", "Kendrick Lamar", 177),
                ("Humble", "Kendrick Lamar", 177),
                Sure,
            ),
            (
                ("Humble (Explicit)", "Kendrick Lamar", 177),
                ("Humble", "Kendrick Lamar", 177),
                Unsure,
            ),
            (
                ("Zażółć gęślą jaźń", "Żółw", 200),
                ("Zazolc gesla jazn", "Zolw", 200),
                Sure,
            ),
            (
                ("Déjà Vu", "Beyoncé", 240),
                ("Deja Vu", "Beyonce", 241),
                Sure,
            ),
            (
                ("Группа крови", "Кино", 285),
                ("Группа крови", "Kino", 285),
                Sure,
            ),
            (
                ("Группа крови", "Кино", 285),
                ("Gruppa krovi", "Kino", 285),
                Sure,
            ),
            (
                ("プラスティック・ラブ", "竹内まりや", 294),
                ("プラスティック・ラブ", "竹内まりや", 294),
                Sure,
            ),
            (
                ("プラスティック・ラブ", "竹内まりや", 294),
                ("プラスティック・ラブ", "Mariya Takeuchi", 294),
                Unsure,
            ),
            (
                ("プラスティック・ラブ", "竹内まりや", 294),
                ("Plastic Love", "Mariya Takeuchi", 294),
                Unlike,
            ),
            (
                ("Plastic Love", "Mariya Takeuchi", 294),
                (
                    "プラスティック・ラブ - Plastic Love",
                    "Takeuchi Mariya",
                    294,
                ),
                Sure,
            ),
            (
                ("Kiss Me - Japanese Version", "Sixpence", 200),
                ("Kiss Me", "Sixpence", 200),
                Unsure,
            ),
            (
                ("Kiss Me - Japanese Version", "Sixpence", 200),
                ("Kiss Me (Japanese Version)", "Sixpence", 200),
                Sure,
            ),
            (
                ("Kiss Me - Japanese Version", "Sixpence", 200),
                ("Hold On - Japanese Version", "Sixpence", 200),
                Unsure,
            ),
            (
                ("Mała chmura", "Zespół", 200),
                ("Mała chmura - Na żywo", "Zespół", 200),
                Unsure,
            ),
            (
                ("Love Story", "Taylor Swift", 235),
                ("Love Story - Taylor’s Version", "Taylor Swift", 235),
                Unsure,
            ),
            (
                (
                    "Taylor Swift - Love Story (Taylor’s Version)",
                    "TaylorSwiftVEVO",
                    235,
                ),
                ("Love Story", "Taylor Swift", 235),
                Unsure,
            ),
            (
                (
                    "Taylor Swift - Love Story (Taylor’s Version)",
                    "TaylorSwiftVEVO",
                    235,
                ),
                ("Love Story (Taylor’s Version)", "Taylor Swift", 235),
                Sure,
            ),
            (
                ("Requiem, K. 626 - Lacrimosa", "Orchestra", 200),
                ("Requiem, K. 626 - Confutatis", "Orchestra", 200),
                Unsure,
            ),
            (
                ("Bohemian Rhapsody | Queen", "Queen", 354),
                ("Bohemian Rhapsody", "Queen", 354),
                Sure,
            ),
            (
                ("Shallow | Lady Gaga & Bradley Cooper", "Lady Gaga", 216),
                ("Shallow", "Lady Gaga / Bradley Cooper", 216),
                Sure,
            ),
            (
                ("F**k It", "Eamon", 225),
                ("Fuck It (I Don't Want You Back)", "Eamon", 225),
                Unsure,
            ),
            (("她", "歌手", 200), ("他", "歌手", 200), Unsure),
            (("…", "Artist", 200), ("…", "Artist", 200), Sure),
            (
                ("Song", "Artist A / Artist B", 200),
                ("Song", "Artist B / Artist A", 200),
                Sure,
            ),
            (
                ("Song", "Artist", 200),
                ("Another Tune", "Artist", 200),
                Unlike,
            ),
        ];
        let mut wrong = Vec::new();
        for ((title, artist, secs), (theirs, by, long), expected) in table {
            let (verdict, doubts) = judged(&song(title, artist, *secs), track(theirs, by, *long));
            if verdict != *expected {
                wrong.push(format!(
                    "{title} by {artist} against {theirs} by {by}: {verdict:?} {doubts:?}, expected {expected:?}"
                ));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn a_shared_isrc_outweighs_a_translated_name() {
        let mut wanted = song("Plastic Love", "Mariya Takeuchi", 294);
        wanted.isrc = Isrc::read("JPWP08400660");
        let found = coded(
            track("プラスティック・ラブ", "竹内まりや", 294),
            "JPWP08400660",
        );
        assert_eq!(judged(&wanted, found), (Verdict::Sure, Vec::new()));
    }

    #[test]
    fn a_shared_isrc_on_a_cut_of_another_length_is_unsure() {
        let mut wanted = song("Levels", "Avicii", 200);
        wanted.isrc = Isrc::read("SE5BU1100001");
        let longer = coded(track("Levels", "Avicii", 339), "SE5BU1100001");
        assert_eq!(
            judged(&wanted, longer),
            (Verdict::Unsure, vec![Doubt::Length])
        );
        let live = coded(track("Levels (Live)", "Avicii", 206), "SE5BU1100001");
        assert_eq!(
            judged(&wanted, live),
            (Verdict::Unsure, vec![Doubt::Version])
        );
    }

    #[test]
    fn the_release_with_the_isrc_is_offered_before_a_lookalike() {
        let mut wanted = song("Song", "Artist", 200);
        wanted.isrc = Isrc::read("GBAAP0300011");
        let found = vec![
            track("Song", "Artist", 200),
            coded(track("Song", "Artist", 201), "GBAAP0300011"),
        ];
        let weighed = weigh(&wanted, found, false, EVERYONE);
        assert!(weighed[0].track.meta.isrc.is_some());
    }

    #[test]
    fn a_clean_copy_of_an_explicit_song_is_unsure_only_where_the_service_says_so() {
        let mut wanted = song("Humble", "Kendrick Lamar", 177);
        wanted.explicit = true;
        let found = track("Humble", "Kendrick Lamar", 177);
        assert_eq!(
            judged(&wanted, found.clone()),
            (Verdict::Unsure, vec![Doubt::Explicit])
        );
        let own_server = Marks {
            source: true,
            target: false,
        };
        let weighed = weigh(&wanted, vec![found], false, own_server);
        assert_eq!(weighed[0].verdict, Verdict::Sure);
    }

    #[test]
    fn a_plain_title_on_a_concert_album_is_unsure() {
        let mut wanted = song("Bohemian Rhapsody", "Queen", 354);
        wanted.album = "A Night at the Opera".into();
        let concert = on(track("Bohemian Rhapsody", "Queen", 354), "Live at Wembley");
        assert_eq!(
            judged(&wanted, concert),
            (Verdict::Unsure, vec![Doubt::Version])
        );
        let studio = on(track("Bohemian Rhapsody", "Queen", 354), "Greatest Hits");
        assert_eq!(judged(&wanted, studio).0, Verdict::Sure);
        let named = on(track("Violet", "Hole", 204), "Live Through This");
        let mut violet = song("Violet", "Hole", 204);
        violet.album = "Live Through This".into();
        assert_eq!(judged(&violet, named).0, Verdict::Sure);
    }

    #[test]
    fn the_same_album_and_master_come_first_among_sure_ones() {
        let mut wanted = song("Song", "Artist", 200);
        wanted.album = "The Album".into();
        let found = vec![
            on(track("Song - 2011 Remaster", "Artist", 200), "Best Of"),
            on(track("Song", "Artist", 201), "The Album"),
        ];
        let weighed = weigh(&wanted, found, false, EVERYONE);
        assert_eq!(&*weighed[0].track.album, "The Album");
        assert!(weighed.iter().all(|one| one.verdict == Verdict::Sure));
    }

    #[test]
    fn a_song_that_does_not_play_there_is_never_offered() {
        let mut gone = track("Song", "Artist", 200);
        gone.playable = false;
        assert!(weigh(&song("Song", "Artist", 200), vec![gone], false, EVERYONE).is_empty());
    }

    #[test]
    fn the_search_names_the_version_and_then_lets_go_of_it() {
        assert_eq!(
            queries(&song("Levels (Skrillex Remix)", "Avicii", 281)),
            ["Avicii Levels Skrillex Remix", "Avicii Levels", "Levels"]
        );
        assert_eq!(
            queries(&song("Stay (feat. Justin Bieber)", "The Kid LAROI", 141)),
            ["The Kid LAROI Stay", "Stay"]
        );
        assert_eq!(
            queries(&song("Queen - Bohemian Rhapsody", "Queen", 354)),
            ["Queen Bohemian Rhapsody", "Bohemian Rhapsody"]
        );
        assert_eq!(
            queries(&song("Queen - Bohemian Rhapsody", "someuploader", 354)),
            [
                "Queen Bohemian Rhapsody",
                "someuploader Queen",
                "Queen",
                "Bohemian Rhapsody"
            ]
        );
    }
}
