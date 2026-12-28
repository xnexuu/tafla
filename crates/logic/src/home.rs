//! What the home page is made of: the provider's shelves without their empty cards, the shelves
//! Sonora adds among them and the Quick picks mixed from the library.

use std::cmp::Reverse;
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context as _, Result};
use music::features::{AiMarks, Radio};
use music::{
    Album, GenreDetail, GenreItem, GenreSection, ItemId, MediaKind, ReleaseType, SectionLink,
    SideListing, Track, TrackId,
};

use crate::ai::drop_marked;
use crate::matching::fold;
use crate::station;

/// How many rows a mix of the library has at most.
const LIMIT: usize = PICKS_LIMIT;
/// How many rows of a mix share one album.
const ALBUM_EVERY: usize = 5;
/// How many of a mix's rows are albums.
const ALBUM_COUNT: usize = LIMIT / ALBUM_EVERY;
/// How many of a mix's rows are songs the library does not have.
const SIMILAR_COUNT: usize = 12;
/// How long a mix waits for the radio before it makes do with what came.
const SIMILAR_WAIT: Duration = Duration::from_secs(6);

/// How long to wait before asking for the feed again after nothing of it arrived, per try;
/// a provider that answers 503 for a moment is usually back by the second one.
pub const RETRIES: [Duration; 3] = [
    Duration::from_secs(3),
    Duration::from_secs(10),
    Duration::from_secs(30),
];

/// How many rows Quick picks holds at most: the provider's own recent items first, then its
/// picks up to here.
pub const PICKS_LIMIT: usize = 30;

/// How many of the provider's recent items lead Quick picks at most, whatever the provider
/// lists.
pub const RECENT_LIMIT: usize = 10;

/// How many cards a shelf holds that Sonora adds to the provider's feed.
pub const ADDED_LIMIT: usize = 20;

/// Where an added shelf goes when the feed has no shelf to follow: after the provider's first.
const ADDED_PLACE: usize = 1;

/// The Fluent keys the added shelves are titled with, the names of the pages they open.
pub const RELEASES_TITLE: &str = "nav-releases";
pub const EDITORS_TITLE: &str = "nav-new";

/// The Fluent key over the shelf of what was played lately.
pub const PLAYED_TITLE: &str = "home-recently-played";

/// What services call a shelf of what was played lately.
const PLAYED_NAMES: [&str; 48] = [
    "recently played",
    "continue streaming",
    "continue listening",
    "ostatnio odtwarzane",
    "ostatnio słuchane",
    "słuchaj dalej",
    "zuletzt gehört",
    "zuletzt gespielt",
    "kürzlich gehört",
    "kürzlich gespielt",
    "écoutés récemment",
    "récemment écoutés",
    "titres récemment écoutés",
    "reproducido recientemente",
    "escuchado recientemente",
    "escuchados recientemente",
    "ascoltati di recente",
    "riprodotti di recente",
    "tocadas recentemente",
    "tocados recentemente",
    "tocado recentemente",
    "reproduzido recentemente",
    "reproduzidos recentemente",
    "reproduït recentment",
    "escoltat recentment",
    "nedávno přehrávané",
    "nedávno přehráno",
    "недавно прослушано",
    "недавно прослушанные",
    "вы недавно слушали",
    "нещодавно відтворене",
    "нещодавно прослухане",
    "son çalınanlar",
    "yakınlarda çalınanlar",
    "baru diputar",
    "baru saja diputar",
    "mới phát gần đây",
    "đã phát gần đây",
    "最近再生した項目",
    "最近再生したアイテム",
    "최근 재생한 항목",
    "최근 재생",
    "最近播放",
    "最近播放內容",
    "dëgjuar së fundi",
    "luajtur së fundi",
    "اخیراً پخش شده",
    "اخیراً پخش‌شده",
];
/// What services call a shelf of new releases.
const RELEASES_NAMES: [&str; 6] = [
    "new releases",
    "new releases for you",
    "newest releases",
    "nowe wydania",
    "nowe wydania dla ciebie",
    "najnowsze wydania",
];

fn named(section: &GenreSection, names: &[&str]) -> bool {
    names.contains(&section.title.trim().to_lowercase().as_str())
}

pub fn is_played(section: &GenreSection) -> bool {
    section.title == PLAYED_TITLE || named(section, &PLAYED_NAMES)
}

pub fn is_new_releases(section: &GenreSection) -> bool {
    section.more == Some(SectionLink::Releases) || named(section, &RELEASES_NAMES)
}

fn is_picks(section: &GenreSection) -> bool {
    section.more == Some(SectionLink::Picks)
}

/// Whether a card has nothing to show yet, as a playlist does that came without its name.
pub fn blank(item: &GenreItem) -> bool {
    match item {
        GenreItem::Playlist(playlist) => playlist.name.is_empty(),
        _ => false,
    }
}

/// The shelves without their blank cards, and without the shelves that leaves empty.
pub fn pruned(sections: &[GenreSection]) -> Vec<GenreSection> {
    sections
        .iter()
        .filter_map(|section| {
            let items: Vec<GenreItem> = section
                .items
                .iter()
                .filter(|item| !blank(item))
                .cloned()
                .collect();

            (!items.is_empty()).then(|| GenreSection {
                title: section.title.clone(),
                items,
                more: section.more.clone(),
            })
        })
        .collect()
}

/// The shelf of editors' picks a provider's page of them makes: what the page leads with, or
/// its first shelf when it leads with nothing. `None` for a page with neither.
pub fn editors_shelf(detail: GenreDetail) -> Option<GenreSection> {
    let mut items: Vec<GenreItem> = detail
        .featured
        .into_iter()
        .map(|featured| featured.item)
        .collect();
    if items.is_empty() {
        items = detail
            .sections
            .into_iter()
            .find(|section| !section.items.is_empty())?
            .items;
    }
    items.truncate(ADDED_LIMIT);

    Some(GenreSection {
        title: EDITORS_TITLE.to_owned(),
        items,
        more: Some(SectionLink::Picks),
    })
}

/// The shelf of what `plays` came from, the newest play first: each album once, and the song itself
/// where it names no album. A song of another service is left out unless `reaches` that service.
/// `None` when nothing was played.
pub fn played_shelf(plays: &[Track], reaches: impl Fn(&str) -> bool) -> Option<GenreSection> {
    let mut ids = HashSet::new();
    let mut names = HashSet::new();
    let mut songs = HashSet::new();
    let items: Vec<GenreItem> = plays
        .iter()
        .filter(|track| {
            let side = track.id.as_ref().and_then(TrackId::side);
            side.is_none_or(|side| reaches(&side.slot))
        })
        .filter_map(|track| match release_of(track) {
            Some((id, release)) => {
                let name = (
                    track.album.to_lowercase(),
                    lead_artist(track).to_lowercase(),
                );
                (ids.insert(id) && names.insert(name)).then_some(release)
            }
            None => {
                let song = track.id.as_ref()?;
                songs.insert(song).then(|| GenreItem::Track(track.clone()))
            }
        })
        .take(ADDED_LIMIT)
        .collect();

    (!items.is_empty()).then(|| GenreSection {
        title: PLAYED_TITLE.to_owned(),
        items,
        more: None,
    })
}

fn release_of(track: &Track) -> Option<(String, GenreItem)> {
    if !track.is_side() {
        let album = record_of(track)?;
        return Some((album.id.to_string(), GenreItem::Album(album)));
    }
    let at = track
        .side_album()
        .filter(|_| !track.album.trim().is_empty())?;
    let listing = SideListing {
        name: track.album.to_string(),
        owner: track.artists.to_string(),
        cover: track.cover.as_deref().map(str::to_owned),
        release: Some(ReleaseType::default()),
        ..SideListing::bare(at.clone(), MediaKind::Album)
    };
    Some((at.to_string(), GenreItem::Listing(listing)))
}

/// Songs from the radios of a few of `songs` that are not among them, as many as come within
/// [`SIMILAR_WAIT`]. Songs `marks` says are made by AI are left out.
pub async fn similar(
    radio: &dyn Radio,
    songs: &[Track],
    marks: Option<Arc<dyn AiMarks>>,
) -> Result<Vec<Track>> {
    similar_within(radio, songs, marks, SIMILAR_WAIT).await
}

async fn similar_within(
    radio: &dyn Radio,
    songs: &[Track],
    marks: Option<Arc<dyn AiMarks>>,
    wait: Duration,
) -> Result<Vec<Track>> {
    let seeds: Vec<String> = songs
        .iter()
        .filter(|song| song.playable)
        .filter_map(|song| song.provider_id().map(str::to_owned))
        .collect();
    if seeds.is_empty() {
        return Ok(Vec::new());
    }
    let search = async {
        let (mut found, _) = station::songs_radio(radio, &seeds, None).await?;
        unowned(songs, &mut found);
        drop_marked(marks, &mut found).await;
        Ok(found)
    };
    tokio::time::timeout(wait, search)
        .await
        .context("the radio took too long")?
}

/// Leaves out of `found` what `songs` hold, by id and by name.
fn unowned(songs: &[Track], found: &mut Vec<Track>) {
    let known: HashSet<TrackId> = songs.iter().filter_map(|song| song.id.clone()).collect();
    let mut titles: HashSet<(String, String)> = songs.iter().map(title_key).collect();
    station::unheard(found, &known);
    found.retain(|track| titles.insert(title_key(track)));
}

/// A mix for a provider that picks nothing itself: songs of the library, the songs `similar` to
/// them that are not in it, and albums of both. Without similar songs the library fills it alone.
pub fn library_mix(songs: &[Track], albums: &[Album], mut similar: Vec<Track>) -> Vec<GenreItem> {
    unowned(songs, &mut similar);
    mixed(songs, albums, &similar, fastrand::u64(..))
}

/// The mix of the library's `songs` and `albums` with the songs `similar` to them. Every five rows
/// hold an album as long as there are any. The same `seed` gives the same mix.
fn mixed(songs: &[Track], albums: &[Album], similar: &[Track], seed: u64) -> Vec<GenreItem> {
    let mut random = fastrand::Rng::with_seed(seed);
    let mut songs: Vec<&Track> = songs
        .iter()
        .filter(|track| track.playable && track.id.is_some())
        .collect();
    // Deezer lists its songs by name. A list without dates comes newest first and stays as it is.
    songs.sort_by_key(|track| Reverse(track.added_at));
    let mut similar: Vec<&Track> = similar.iter().collect();
    random.shuffle(&mut similar);

    let albums = mixed_albums(albums, &similar, &songs, &mut random);
    let room = LIMIT - albums.len();
    let mut artists = HashSet::new();
    let mut tracks = own_tracks(
        &songs,
        room - SIMILAR_COUNT.min(similar.len()),
        &mut artists,
        &mut random,
    );
    let left = room - tracks.len();
    tracks.extend(varied(similar, left, &mut artists));
    random.shuffle(&mut tracks);

    let mut tracks = tracks.into_iter().cloned().map(GenreItem::Track);
    let mut mix = Vec::with_capacity(LIMIT);
    for album in albums {
        let mut rows: Vec<GenreItem> = tracks.by_ref().take(ALBUM_EVERY - 1).collect();
        rows.insert(random.usize(..=rows.len()), GenreItem::Album(album));
        mix.append(&mut rows);
    }
    mix.extend(tracks);
    mix
}

/// Up to `count` of the library's songs: a third the latest, a third at random and the rest by
/// artists not among them yet.
fn own_tracks<'a>(
    songs: &[&'a Track],
    count: usize,
    artists: &mut HashSet<&'a str>,
    random: &mut fastrand::Rng,
) -> Vec<&'a Track> {
    let group = count.div_ceil(3);
    let (latest, rest) = songs.split_at(group.min(songs.len()));
    let mut rest = rest.to_vec();
    random.shuffle(&mut rest);
    let mut selected = latest.to_vec();
    selected.extend(rest.drain(..group.min(rest.len())));
    selected.truncate(count);
    artists.extend(selected.iter().map(|track| artist_key(track)));
    let left = count - selected.len();
    selected.extend(varied(rest, left, artists));
    selected
}

/// Up to `count` tracks of `pool`, the ones by artists not among `artists` first. The artists of
/// those are added to `artists`.
fn varied<'a>(
    pool: Vec<&'a Track>,
    count: usize,
    artists: &mut HashSet<&'a str>,
) -> Vec<&'a Track> {
    let mut selected = Vec::new();
    let mut others = Vec::new();
    for track in pool {
        match selected.len() < count && artists.insert(artist_key(track)) {
            true => selected.push(track),
            false => others.push(track),
        }
    }
    others.truncate(count - selected.len());
    selected.extend(others);
    selected
}

/// Up to [`ALBUM_COUNT`] albums, half of them saved ones other than singles and half the albums
/// `similar` songs are on. Where one half is short the other fills it, and the albums of the
/// library's own songs come last.
fn mixed_albums(
    saved: &[Album],
    similar: &[&Track],
    songs: &[&Track],
    random: &mut fastrand::Rng,
) -> Vec<Album> {
    let mut seen: HashSet<ItemId> = HashSet::new();
    let mut kept: Vec<Album> = random
        .choose_multiple(
            saved.iter().filter(|album| {
                matches!(
                    album.release_type,
                    ReleaseType::Album | ReleaseType::Ep | ReleaseType::Compilation
                )
            }),
            ALBUM_COUNT,
        )
        .into_iter()
        .filter(|album| seen.insert(album.id.clone()))
        .cloned()
        .collect();
    random.shuffle(&mut kept);
    let owned: HashSet<&ItemId> = saved.iter().map(|album| &album.id).collect();
    let fresh = similar
        .iter()
        .filter_map(|track| album_of(track))
        .filter(|album| !owned.contains(&album.id));

    let mut spare = kept.split_off(kept.len().min(ALBUM_COUNT / 2)).into_iter();
    let mut albums = kept;
    for album in fresh {
        if albums.len() == ALBUM_COUNT {
            break;
        }
        if seen.insert(album.id.clone()) {
            albums.push(album);
        }
    }
    while albums.len() < ALBUM_COUNT
        && let Some(album) = spare.next()
    {
        albums.push(album);
    }
    if albums.len() < ALBUM_COUNT {
        let mut own: Vec<Album> = songs.iter().filter_map(|track| album_of(track)).collect();
        random.shuffle(&mut own);
        own.retain(|album| seen.insert(album.id.clone()));
        own.truncate(ALBUM_COUNT - albums.len());
        albums.append(&mut own);
    }
    random.shuffle(&mut albums);
    albums
}

/// The album `track` is on, unless it is called like the song, since that is mostly a single.
fn album_of(track: &Track) -> Option<Album> {
    let (title, _) = track.title_parts();
    let (name, title) = (fold(&track.album), fold(title));
    if !title.is_empty() && name.starts_with(&title) {
        return None;
    }
    record_of(track)
}

/// The release `track` is on, as far as the track tells. `None` when it names none.
fn record_of(track: &Track) -> Option<Album> {
    let id = record_id(track)?.clone();
    let credited = !track.album_artist.is_empty() && track.album_artist != track.artists;
    Some(Album {
        id,
        name: track.album.to_string(),
        artists: match credited {
            true => track.album_artist.to_string(),
            false => track.artists.to_string(),
        },
        artist_refs: match credited {
            true => Vec::new(),
            false => track.artist_refs.to_vec(),
        },
        cover: track.cover.as_deref().map(str::to_owned),
        year: track.release_date.map_or(0, |date| date.year() as i32),
        release_date: track.release_date,
        ..Album::default()
    })
}

fn record_id(track: &Track) -> Option<&ItemId> {
    track
        .album_id
        .as_ref()
        .filter(|_| !track.album.trim().is_empty())
}

/// What tells a song by its name: the same song often has one id in the library and another in the
/// catalog a radio draws from.
fn title_key(track: &Track) -> (String, String) {
    (fold(&track.name), fold(lead_artist(track)))
}

fn lead_artist(track: &Track) -> &str {
    track
        .artist_refs
        .first()
        .map_or(&*track.artists, |artist| &artist.name)
}

fn artist_key(track: &Track) -> &str {
    track
        .artist_refs
        .first()
        .map(|artist| {
            artist
                .id
                .as_ref()
                .map(ItemId::as_str)
                .unwrap_or(&artist.name)
        })
        .unwrap_or(&track.artists)
}

pub struct Added<'a> {
    pub played: Option<&'a GenreSection>,
    pub released: &'a [Album],
    pub editors: Option<&'a GenreSection>,
}

type Kind = fn(&GenreSection) -> bool;

pub fn composed(
    sections: &[GenreSection],
    added: Added,
    drawn: Option<&[GenreSection]>,
) -> Vec<GenreSection> {
    let mut page = sections.to_vec();
    let lead = usize::from(added.played.is_some());
    if added.played.is_some() {
        page.retain(|section| !is_played(section));
    }
    let releases = (!added.released.is_empty()).then(|| GenreSection {
        title: RELEASES_TITLE.to_owned(),
        items: added
            .released
            .iter()
            .take(ADDED_LIMIT)
            .cloned()
            .map(GenreItem::Album)
            .collect(),
        more: Some(SectionLink::Releases),
    });
    let extras: [(Kind, Option<GenreSection>); 3] = [
        (is_played, added.played.cloned()),
        (is_new_releases, releases),
        (is_picks, added.editors.cloned()),
    ];
    let mut extras = extras.map(|(kind, shelf)| {
        let place = drawn.and_then(|drawn| drawn.iter().position(kind));
        (place, kind, shelf)
    });
    // The drawn ones go back first and from the top down, so each lands where it was.
    extras.sort_by_key(|(place, ..)| place.unwrap_or(usize::MAX));
    for (place, kind, shelf) in extras {
        if page.iter().any(kind) {
            continue;
        }
        let kept = drawn.zip(place).map(|(drawn, at)| (at, drawn[at].clone()));
        let landed = kept.or_else(|| {
            let shelf = shelf?;
            let at = match drawn {
                Some(_) => page.len(),
                None if is_played(&shelf) => 0,
                // The editors' picks follow the new releases, whichever of the two put that shelf
                // on the page.
                None => page
                    .iter()
                    .position(is_new_releases)
                    .map_or(lead + ADDED_PLACE, |at| at + 1),
            };
            Some((at, shelf))
        });
        if let Some((at, shelf)) = landed {
            page.insert(at.min(page.len()), shelf);
        }
    }
    page
}

/// What Quick picks shows: the recent items, then the picks that are not among them already, up to
/// [`PICKS_LIMIT`].
pub fn quick_picks(recent: &[GenreItem], picks: &[GenreItem]) -> Vec<GenreItem> {
    let fresh = picks.iter().filter(|pick| {
        !recent.iter().any(|item| match (item, pick) {
            (GenreItem::Track(played), GenreItem::Track(pick)) => {
                pick.id.is_some() && played.id == pick.id
            }
            (GenreItem::Album(played), GenreItem::Album(pick)) => played.id == pick.id,
            _ => false,
        })
    });
    recent
        .iter()
        .chain(fresh)
        .take(PICKS_LIMIT)
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use anyhow::Result;
    use async_trait::async_trait;
    use music::features::Radio;
    use music::{
        Album, ArtistRef, GenreItem, GenreSection, ItemId, ReleaseType, SectionLink, Track, TrackId,
    };

    use super::{
        ADDED_LIMIT, ALBUM_COUNT, ALBUM_EVERY, Added, EDITORS_TITLE, LIMIT, PLAYED_TITLE,
        RELEASES_TITLE, SIMILAR_COUNT, composed, library_mix, mixed, played_shelf, quick_picks,
        similar, similar_within,
    };

    fn track(name: &str, index: usize, artist: usize) -> Track {
        Track {
            id: Some(TrackId::from(format!("{name}-{index}"))),
            name: format!("{name} {index}"),
            playable: true,
            artists: format!("Artist {artist}").into(),
            artist_refs: Arc::from([ArtistRef {
                name: format!("Artist {artist}"),
                id: Some(ItemId::provider(format!("artist-{artist}"))),
                channel: false,
            }]),
            album: format!("Record of {name} {index}").into(),
            album_id: Some(ItemId::provider(format!("album-{name}-{index}"))),
            duration: Duration::from_secs(180),
            ..Default::default()
        }
    }

    fn tracks(name: &str, count: usize) -> Vec<Track> {
        (0..count).map(|index| track(name, index, index)).collect()
    }

    fn albums(count: usize) -> Vec<Album> {
        (0..count)
            .map(|index| Album {
                id: ItemId::provider(format!("saved-{index}")),
                ..Album::default()
            })
            .collect()
    }

    fn songs(mix: &[GenreItem], name: &str) -> usize {
        let id = format!("{name}-");
        mix.iter()
            .filter(|item| match item {
                GenreItem::Track(track) => {
                    track.provider_id().is_some_and(|own| own.starts_with(&id))
                }
                _ => false,
            })
            .count()
    }

    fn album_ids(mix: &[GenreItem]) -> HashSet<&str> {
        mix.iter()
            .filter_map(|item| match item {
                GenreItem::Album(album) => Some(album.id.as_str()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_mix_holds_the_library_songs_like_it_and_albums_of_both() {
        let (own, like) = (tracks("own", 60), tracks("like", 40));
        let mix = mixed(&own, &albums(20), &like, 42);

        assert_eq!(mix, mixed(&own, &albums(20), &like, 42));
        assert_eq!(mix.len(), LIMIT);
        assert_eq!(songs(&mix, "like"), SIMILAR_COUNT);
        assert_eq!(songs(&mix, "own"), LIMIT - SIMILAR_COUNT - ALBUM_COUNT);
        let ids = album_ids(&mix);
        assert_eq!(ids.len(), ALBUM_COUNT);
        let saved = ids.iter().filter(|id| id.starts_with("saved-")).count();
        assert_eq!(saved, ALBUM_COUNT / 2);
        for rows in mix.chunks(ALBUM_EVERY) {
            assert_eq!(album_ids(rows).len(), 1, "every column has an album");
        }
        for latest in own.into_iter().take(4) {
            assert!(
                mix.contains(&GenreItem::Track(latest)),
                "the latest songs are always there"
            );
        }
    }

    #[test]
    fn what_is_missing_is_made_up_for() {
        let alone = mixed(&tracks("own", 60), &[], &[], 7);
        assert_eq!(alone.len(), LIMIT);
        assert_eq!(album_ids(&alone).len(), ALBUM_COUNT);
        assert_eq!(songs(&alone, "own"), LIMIT - ALBUM_COUNT);

        let few = mixed(&tracks("own", 3), &[], &tracks("like", 40), 7);
        assert_eq!(few.len(), LIMIT);
        assert_eq!(songs(&few, "own"), 3);

        assert!(mixed(&[], &[], &[], 7).is_empty());
        assert_eq!(mixed(&[], &albums(2), &[], 7).len(), 2);
    }

    #[test]
    fn songs_like_the_library_come_from_as_many_artists_as_they_can() {
        let own = tracks("own", 60);
        // Two songs each by artists 30 to 53, whom the library knows but the mix may not show.
        let like: Vec<Track> = (0..48)
            .map(|index| track("like", index, 30 + index / 2))
            .collect();
        for seed in 0..20 {
            let mix = mixed(&own, &[], &like, seed);
            let artists: Vec<&str> = mix
                .iter()
                .filter_map(|item| match item {
                    GenreItem::Track(track) => Some(&*track.artists),
                    _ => None,
                })
                .collect();
            let unique: HashSet<&str> = artists.iter().copied().collect();
            assert_eq!(unique.len(), artists.len());
        }
    }

    #[test]
    fn the_latest_songs_are_told_by_their_dates() {
        let mut own = tracks("own", 60);
        for (index, song) in own.iter_mut().enumerate() {
            song.added_at = Some(index as i64);
        }
        let mix = mixed(&own, &[], &[], 7);
        for latest in own.into_iter().rev().take(LIMIT.div_ceil(3) - 2) {
            assert!(mix.contains(&GenreItem::Track(latest)));
        }
    }

    #[test]
    fn unplayable_songs_and_singles_stay_out() {
        let mut own = tracks("own", 40);
        for (index, song) in own.iter_mut().enumerate() {
            song.playable = index % 2 == 0;
            song.album = format!("{} - Single", song.name).into();
        }
        let mut saved = albums(3);
        for album in &mut saved {
            album.release_type = ReleaseType::Single;
        }
        let mix = mixed(&own, &saved, &[], 7);
        assert_eq!(songs(&mix, "own"), 20);
        assert!(album_ids(&mix).is_empty());
    }

    /// A radio of the same songs whatever it is seeded with, or one that never answers.
    struct Fake(Option<Vec<Track>>, AtomicUsize);

    impl Fake {
        fn of(tracks: Option<Vec<Track>>) -> Self {
            Self(tracks, AtomicUsize::new(0))
        }
    }

    #[async_trait]
    impl Radio for Fake {
        async fn track_radio(
            &self,
            _: &str,
            _: Option<&str>,
        ) -> Result<(Vec<Track>, Option<String>)> {
            self.1.fetch_add(1, Ordering::Relaxed);
            match &self.0 {
                Some(tracks) => Ok((tracks.clone(), None)),
                None => std::future::pending().await,
            }
        }
    }

    #[tokio::test]
    async fn the_radio_brings_no_song_the_library_has_and_is_asked_three_times() {
        let own = tracks("own", 30);
        let mut songs_like = own[..10].to_vec();
        // The catalog's copy of a song in the library, under an id of its own.
        songs_like.push(Track {
            id: Some(TrackId::from("like-twin".to_owned())),
            ..own[0].clone()
        });
        songs_like.extend(tracks("like", 2));

        let radio = Fake::of(Some(songs_like));
        let found = similar(&radio, &own, None).await.unwrap();
        assert_eq!(radio.1.load(Ordering::Relaxed), 3);
        assert_eq!(found.len(), 2);
        let mix = library_mix(&own, &[], found.clone());
        assert_eq!(songs(&mix, "like"), 2);
        assert_eq!(mix.len(), LIMIT);

        let mut later = own.clone();
        later.push(found[0].clone());
        let mix = library_mix(&later, &[], found);
        assert_eq!(songs(&mix, "like") + songs(&mix, "own"), LIMIT - 6);
        assert!(
            similar(&Fake::of(Some(Vec::new())), &[], None)
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[tokio::test]
    async fn a_silent_radio_is_given_up_on() {
        let own = tracks("own", 30);
        let silent = similar_within(&Fake::of(None), &own, None, Duration::ZERO).await;
        assert!(silent.is_err());
        assert_eq!(library_mix(&own, &[], Vec::new()).len(), LIMIT);
    }

    fn shelf(title: &str, id: usize) -> GenreSection {
        GenreSection {
            title: title.to_owned(),
            items: vec![GenreItem::Track(track(title, id, id))],
            more: None,
        }
    }

    fn titles(page: &[GenreSection]) -> Vec<&str> {
        page.iter().map(|section| section.title.as_str()).collect()
    }

    fn editors() -> GenreSection {
        GenreSection {
            more: Some(SectionLink::Picks),
            ..shelf(EDITORS_TITLE, 1)
        }
    }

    #[test]
    fn what_was_played_leads_and_the_service_keeps_its_own_shelves() {
        let (played, editors) = (shelf(PLAYED_TITLE, 1), editors());
        let released = albums(1);
        let page = |feed: &[&str], played: Option<&GenreSection>| {
            let feed: Vec<_> = feed.iter().map(|title| shelf(title, 2)).collect();
            let added = Added {
                played,
                released: &released,
                editors: Some(&editors),
            };
            let page = composed(&feed, added, None);
            titles(&page).join(", ")
        };
        let lead = format!("{PLAYED_TITLE}, Mixes, {RELEASES_TITLE}, {EDITORS_TITLE}, Charts");
        assert_eq!(page(&["Mixes", "Charts"], Some(&played)), lead);
        for own in [
            "Recently played",
            "Ostatnio odtwarzane",
            "Zuletzt gehört",
            "Недавно прослушано",
            "最近播放",
        ] {
            assert_eq!(page(&["Mixes", own, "Charts"], Some(&played)), lead);
        }
        assert_eq!(
            page(&["Mixes", "Recently played"], None),
            format!("Mixes, {RELEASES_TITLE}, {EDITORS_TITLE}, Recently played")
        );
        for own in ["New releases", "Nowe wydania dla Ciebie"] {
            assert_eq!(
                page(&["Mixes", "Charts", own], Some(&played)),
                format!("{PLAYED_TITLE}, Mixes, Charts, {own}, {EDITORS_TITLE}")
            );
        }
    }

    #[test]
    fn a_drawn_page_keeps_its_shelves_in_place() {
        let feed = [shelf("Mixes", 2), shelf("Charts", 2)];
        let none = Added {
            played: None,
            released: &[],
            editors: None,
        };
        let drawn = composed(&feed, none, None);
        let (first, second) = (shelf(PLAYED_TITLE, 1), shelf(PLAYED_TITLE, 2));
        let released = albums(1);
        let added = |played| Added {
            played: Some(played),
            released: &released,
            editors: None,
        };
        let late = composed(&feed, added(&first), Some(&drawn));
        assert_eq!(
            titles(&late),
            ["Mixes", "Charts", PLAYED_TITLE, RELEASES_TITLE]
        );
        let settled = composed(&feed, added(&first), None);
        let held = composed(&feed, added(&second), Some(&settled));
        assert_eq!(held, settled);
    }

    #[test]
    fn a_shelf_of_plays_holds_each_album_once() {
        let loose = Track {
            album_id: None,
            ..track("loose", 0, 0)
        };
        let again = Track {
            id: Some(TrackId::from("another")),
            ..track("song", 1, 1)
        };
        // SoundCloud names an album anew with each of its songs.
        let pointed = Track {
            album_id: Some(ItemId::provider("second-pointer")),
            ..again.clone()
        };
        let plays = [
            track("song", 1, 1),
            loose.clone(),
            again,
            pointed,
            track("song", 2, 2),
            loose,
        ];
        let shelf = played_shelf(&plays, |_| true).unwrap();
        assert_eq!(cards(&shelf), ["album-song-1", "loose-0", "album-song-2"]);
        assert!(played_shelf(&[], |_| true).is_none());
        let many = played_shelf(&tracks("song", ADDED_LIMIT + 5), |_| true).unwrap();
        assert_eq!(many.items.len(), ADDED_LIMIT);
    }

    fn cards(shelf: &GenreSection) -> Vec<String> {
        shelf
            .items
            .iter()
            .map(|item| match item {
                GenreItem::Album(album) => album.id.to_string(),
                GenreItem::Track(track) => track.id.as_ref().unwrap().to_string(),
                GenreItem::Listing(listing) => format!("{} {}", listing.at, listing.name),
                _ => unreachable!(),
            })
            .collect()
    }

    #[test]
    fn plays_on_other_services_show_only_while_those_are_reached() {
        let side = |slot: &str, index| track("song", index, index).into_side(slot);
        let single = Track {
            album: "".into(),
            album_id: None,
            ..track("single", 4, 4)
        }
        .into_side("soundcloud");
        let plays = [
            side("soundcloud", 1),
            track("song", 2, 2),
            side("youtube", 3),
            single,
        ];
        let shown = |reached: &[&str]| {
            cards(&played_shelf(&plays, |slot| reached.contains(&slot)).unwrap())
        };
        assert_eq!(
            shown(&["soundcloud", "youtube"]),
            [
                "side:soundcloud:album-song-1 Record of song 1",
                "album-song-2",
                "side:youtube:album-song-3 Record of song 3",
                "side:soundcloud:single-4",
            ]
        );
        assert_eq!(
            shown(&["youtube"]),
            ["album-song-2", "side:youtube:album-song-3 Record of song 3"]
        );
        assert_eq!(shown(&[]), ["album-song-2"]);
        assert!(played_shelf(&plays[..1], |_| false).is_none());
    }

    #[test]
    fn picks_leave_out_what_was_played_lately() {
        let song = GenreItem::Track(track("own", 1, 1));
        let album = GenreItem::Album(albums(1).remove(0));
        let other = GenreItem::Track(track("own", 2, 2));
        let picks = [song.clone(), other.clone(), album.clone()];
        let shown = quick_picks(&[album.clone(), song.clone()], &picks);
        assert_eq!(shown, [album, song, other]);
    }
}
