use std::sync::atomic::{AtomicUsize, Ordering};

use anyhow::{Result, bail};
use async_trait::async_trait;
use gpui::TestAppContext;
use jiff::civil::Date;
use logic::transfer::shop::Shop;
use music::features::NewReleases;
use music::{ArtistCatalogue, ArtistRef, Features, ReleaseDate, SavedArtist, UserProfile};

use super::*;
use crate::playback::tests::{Deck, Spotify};

const PATIENCE: Duration = Duration::from_secs(60);
const FOLLOWED: usize = 500;
const LIMIT: usize = 24;
const RADIOS: usize = 3;

#[test]
fn a_feed_with_nothing_in_it_is_no_sign_of_a_network() {
    let feed = |picks| HomeFeed {
        quick_picks: Some(picks),
        ..Default::default()
    };

    assert!(!answered(&feed(Vec::new())));
    assert!(answered(&feed(vec![Track::default()])));
}

struct Counted {
    limit: usize,
    refuses: bool,
    radios: AtomicUsize,
    artists: AtomicUsize,
    batches: AtomicUsize,
    now: AtomicUsize,
    busiest: AtomicUsize,
}

impl Counted {
    fn new(limit: usize, refuses: bool) -> Arc<Self> {
        Arc::new(Self {
            limit,
            refuses,
            radios: AtomicUsize::new(0),
            artists: AtomicUsize::new(0),
            batches: AtomicUsize::new(0),
            now: AtomicUsize::new(0),
            busiest: AtomicUsize::new(0),
        })
    }

    fn asked(&self) -> [usize; 2] {
        [&self.radios, &self.artists].map(|count| count.load(Ordering::SeqCst))
    }
}

#[async_trait]
impl Radio for Counted {
    async fn track_radio(&self, _: &str, _: Option<&str>) -> Result<(Vec<Track>, Option<String>)> {
        self.radios.fetch_add(1, Ordering::SeqCst);
        Ok(((0..40).map(|at| song("like", at)).collect(), None))
    }
}

#[async_trait]
impl NewReleases for Counted {
    fn unasked(&self) -> usize {
        self.limit
    }

    async fn releases_since(
        &self,
        artists: &[String],
        since: Date,
        _: bool,
    ) -> Result<Vec<Result<(ArtistCatalogue, bool)>>> {
        let now = self.now.fetch_add(1, Ordering::SeqCst) + 1;
        self.busiest.fetch_max(now, Ordering::SeqCst);
        self.artists.fetch_add(artists.len(), Ordering::SeqCst);
        self.batches.fetch_add(1, Ordering::SeqCst);
        tokio::time::sleep(Duration::from_millis(2)).await;
        self.now.fetch_sub(1, Ordering::SeqCst);
        if self.refuses {
            bail!("too many requests");
        }
        let day = since.tomorrow().unwrap().to_string();
        let album = |id: &String| Album {
            id: ItemId::provider(format!("new-{id}")),
            name: id.clone(),
            release_date: ReleaseDate::parse(&day),
            ..Album::default()
        };
        let catalogue = |id| ArtistCatalogue {
            albums: vec![album(id)],
            ..ArtistCatalogue::default()
        };
        Ok(artists.iter().map(|id| Ok((catalogue(id), true))).collect())
    }
}

fn song(name: &str, at: usize) -> Track {
    Track {
        id: Some(TrackId::from(format!("{name}-{at}"))),
        name: format!("{name} {at}"),
        playable: true,
        artists: format!("Artist {at}").into(),
        artist_refs: Arc::from([ArtistRef {
            name: format!("Artist {at}"),
            id: Some(ItemId::provider(at.to_string())),
            channel: false,
        }]),
        ..Track::default()
    }
}

struct Bench<'a> {
    deck: Deck<'a>,
    root: tempfile::TempDir,
}

struct Page {
    home: Entity<Home>,
    releases: Entity<Releases>,
    library: Entity<Library>,
}

impl<'a> Bench<'a> {
    fn new(service: &Arc<Counted>, cx: &'a mut TestAppContext) -> Self {
        cx.executor().allow_parking();
        let mut deck = Deck::new(false, &["a"], cx);
        let (session, _) = deck.owners();
        let shelf = GenreSection {
            title: "Mixes".to_owned(),
            items: vec![GenreItem::Album(Album::default())],
            more: None,
        };
        let shop = Arc::new(Shop {
            songs: (0..60).map(|at| song("own", at)).collect(),
            followed: (0..FOLLOWED)
                .map(|at| SavedArtist {
                    id: ItemId::provider(at.to_string()),
                    name: format!("Artist {at}"),
                    ..SavedArtist::default()
                })
                .collect(),
            feed: HomeFeed {
                sections: vec![shelf],
                ..HomeFeed::default()
            },
            ..Shop::default()
        });
        session.update(deck.cx, |session, _| {
            let features = Features::default()
                .with::<dyn Radio>(service.clone())
                .with::<dyn NewReleases>(service.clone());
            session.use_provider(Arc::new(Spotify));
            session.serve("spotify", shop, features.clone());
            let profile = UserProfile {
                id: "me".to_owned(),
                ..UserProfile::default()
            };
            session.sign_in_as(Some(profile), features);
        });
        Self {
            deck,
            root: tempfile::tempdir().unwrap(),
        }
    }

    fn starts(&mut self) -> Page {
        let (session, settings) = self.deck.owners();
        let playback = self.deck.playback.clone();
        let cx = &mut self.deck.cx;
        let io = cx.update(|cx| Io::global(cx));
        let cache = storage::Cache::at(self.root.path().join("cache.sqlite"));
        let database = storage::Database::at(self.root.path().join("state.sqlite"));
        let library = cx.new(|cx| Library::new(session.clone(), io.clone(), cache.clone(), cx));
        let history =
            cx.new(|cx| History::new(session.clone(), playback, database, io.clone(), cx));
        let releases =
            cx.new(|cx| Releases::over(session.clone(), &library, io.clone(), cache.clone(), cx));
        let home = cx.new(|cx| {
            let shelves = (library.clone(), history);
            Home::over(shelves, session, settings, releases.clone(), io, cache, cx)
        });
        library.update(*cx, |library, cx| library.refresh(Shelf::Streaming, cx));
        let page = Page {
            home,
            releases,
            library,
        };
        self.until(
            "the library and the feed are in",
            &page,
            |home, library, _| {
                !home.feeding
                    && !home.sections.is_empty()
                    && library.state(Shelf::Streaming).tracks().len() == 60
            },
        );
        self.rests();
        page
    }

    fn until(&mut self, what: &str, page: &Page, met: impl Fn(&Home, &Library, &Releases) -> bool) {
        let start = Instant::now();
        loop {
            self.deck.cx.run_until_parked();
            let met = self.deck.cx.update(|cx| {
                let (library, releases) = (page.library.read(cx), page.releases.read(cx));
                met(page.home.read(cx), library, releases)
            });
            if met {
                return;
            }
            assert!(start.elapsed() < PATIENCE, "it never happened: {what}");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn rests(&mut self) {
        for _ in 0..40 {
            self.deck.cx.run_until_parked();
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn shows(&mut self, page: &Page, visible: bool) {
        page.home
            .update(self.deck.cx, |home, cx| home.set_visible(visible, cx));
    }

    fn titles(&mut self, page: &Page) -> Vec<String> {
        page.home.read_with(self.deck.cx, |home, _| {
            let titles = home.sections();
            titles.iter().map(|section| section.title.clone()).collect()
        })
    }
}

fn mixed_in(home: &Home) -> usize {
    let like = |item: &&GenreItem| match item {
        GenreItem::Track(track) => track.name.starts_with("like"),
        _ => false,
    };
    home.quick_picks().iter().filter(like).count()
}

#[gpui::test]
fn home_asks_for_nothing_before_it_is_shown_and_for_little_after(cx: &mut TestAppContext) {
    let service = Counted::new(LIMIT, false);
    let mut bench = Bench::new(&service, cx);
    let page = bench.starts();
    assert_eq!(service.asked(), [0, 0]);

    bench.shows(&page, true);
    bench.until("the page fills", &page, |home, _, releases| {
        mixed_in(home) == 12 && releases.latest().len() == 20
    });
    assert_eq!(service.asked(), [RADIOS, LIMIT]);
    assert_eq!(service.busiest.load(Ordering::SeqCst), 1);
    bench.shows(&page, false);
    assert_eq!(bench.titles(&page), ["Mixes", "nav-releases"]);
    bench.shows(&page, true);
    bench.rests();
    assert_eq!(service.asked(), [RADIOS, LIMIT]);
    drop(page);

    let page = bench.starts();
    bench.shows(&page, true);
    bench.until("the kept songs are mixed in", &page, |home, _, _| {
        mixed_in(home) == 12
    });
    bench.rests();
    bench.shows(&page, false);
    assert_eq!(bench.titles(&page), ["Mixes", "nav-releases"]);
    assert_eq!(service.asked(), [RADIOS, LIMIT]);
}

#[gpui::test]
fn a_service_that_takes_bursts_for_bots_is_read_only_from_its_own_page(cx: &mut TestAppContext) {
    let service = Counted::new(0, false);
    let mut bench = Bench::new(&service, cx);
    let page = bench.starts();
    bench.shows(&page, true);
    bench.until("the page fills", &page, |home, _, _| mixed_in(home) == 12);
    bench.rests();
    assert_eq!(service.asked(), [RADIOS, 0]);

    page.releases
        .update(bench.deck.cx, |releases, cx| releases.load(cx));
    bench.until(
        "the page of new releases is read",
        &page,
        |_, _, releases| releases.progress() == (FOLLOWED, FOLLOWED) && !releases.is_loading(),
    );
    bench.shows(&page, false);
    assert_eq!(bench.titles(&page), ["Mixes", "nav-releases"]);
}

#[gpui::test]
fn a_refusal_ends_the_read_for_home(cx: &mut TestAppContext) {
    let service = Counted::new(LIMIT, true);
    let mut bench = Bench::new(&service, cx);
    let page = bench.starts();
    bench.shows(&page, true);
    bench.until("the service is asked and refuses", &page, |_, _, _| {
        service.batches.load(Ordering::SeqCst) == 1 && service.now.load(Ordering::SeqCst) == 0
    });
    for _ in 0..3 {
        bench.shows(&page, true);
        bench.rests();
        bench.shows(&page, false);
    }
    assert_eq!(service.batches.load(Ordering::SeqCst), 1);
    assert_eq!(bench.titles(&page), ["Mixes"]);
}

#[gpui::test]
fn home_asks_for_nothing_offline(cx: &mut TestAppContext) {
    let service = Counted::new(LIMIT, false);
    let mut bench = Bench::new(&service, cx);
    let page = bench.starts();
    let (session, _) = bench.deck.owners();
    session.update(bench.deck.cx, |session, cx| session.go_offline(cx));
    bench.rests();
    bench.shows(&page, true);
    bench.rests();
    assert_eq!(service.asked(), [0, 0]);
}
