use std::sync::Mutex;

use futures::FutureExt as _;
use futures::future::BoxFuture;
use gpui::http_client::{AsyncBody, HttpClient, Request, Response, Url, http::HeaderValue};
use gpui::{AppContext as _, Entity, TestAppContext};
use image::{ImageFormat, Rgba, RgbaImage};
use music::Playlist;

use super::super::shelf_tests::{Account, Stand, waits};
use super::super::{LibraryState, Ready};
use super::*;
use crate::{AppSettings, Network};

const PATHS: [&str; 5] = ["red", "green", "blue", "white", "black"];

#[derive(Default)]
struct Shop {
    asked: Mutex<Vec<String>>,
    broken: Mutex<Option<String>>,
    gate: Option<Semaphore>,
}

impl Shop {
    fn open() -> Arc<Self> {
        Arc::new(Self::default())
    }

    fn held() -> Arc<Self> {
        Arc::new(Self {
            gate: Some(Semaphore::new(0)),
            ..Self::default()
        })
    }

    fn asked(&self) -> usize {
        self.asked.lock().unwrap().len()
    }

    fn breaks(&self, name: Option<&str>) {
        *self.broken.lock().unwrap() = name.map(str::to_owned);
    }
}

struct Http(Arc<Shop>);

impl HttpClient for Http {
    fn user_agent(&self) -> Option<&HeaderValue> {
        None
    }

    fn proxy(&self) -> Option<&Url> {
        None
    }

    fn send(
        &self,
        request: Request<AsyncBody>,
    ) -> BoxFuture<'static, anyhow::Result<Response<AsyncBody>>> {
        let shop = self.0.clone();
        let url = request.uri().to_string();
        async move {
            shop.asked.lock().unwrap().push(url.clone());
            if let Some(gate) = &shop.gate {
                gate.acquire().await?.forget();
            }
            let broken = shop.broken.lock().unwrap().clone();
            let status = match broken.is_some_and(|name| url.ends_with(&name)) {
                true => 404,
                false => 200,
            };
            let answer = Response::builder().status(status);
            Ok(answer.body(AsyncBody::from(picture(url.len() as u8)))?)
        }
        .boxed()
    }
}

fn picture(shade: u8) -> Vec<u8> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    RgbaImage::from_pixel(300, 300, Rgba([shade, 0, 0, 255]))
        .write_to(&mut bytes, ImageFormat::Png)
        .unwrap();
    bytes.into_inner()
}

fn covers(names: &[&str]) -> Vec<String> {
    names
        .iter()
        .map(|name| format!("https://art/{name}"))
        .collect()
}

fn origin(names: &[&str]) -> CoverOrigin {
    CoverOrigin::Songs(covers(names))
}

fn row(id: &str, cover_origin: CoverOrigin) -> Playlist {
    Playlist {
        id: ItemId::local(id),
        cover: Some("https://art/whole".to_owned()),
        cover_origin,
        track_count: 9,
        ..Playlist::default()
    }
}

struct Desk {
    stand: Stand,
    shop: Arc<Shop>,
}

impl Desk {
    fn new(shop: Arc<Shop>, cx: &mut TestAppContext) -> Self {
        let stand = Stand::new(&Account::new(&[], &[]), cx);
        let http = Arc::new(Http(shop.clone()));
        cx.update(|cx| cx.set_http_client(http));
        Self { stand, shop }
    }

    fn lands(&self, rows: Vec<Playlist>, cx: &mut TestAppContext) {
        self.stand.library.update(cx, |library, cx| {
            library.held_mut(Shelf::Local).state = LibraryState::Ready(Ready {
                playlists: rows.into(),
                ..Ready::default()
            });
            library.settle_song_covers(None, cx);
        });
    }

    fn cover(&self, id: &str, cx: &TestAppContext) -> String {
        self.stand.library.read_with(cx, |library, _| {
            let row = library.playlist(&ItemId::local(id)).unwrap();
            row.cover.clone().unwrap_or_default()
        })
    }

    fn settles(&self, cx: &mut TestAppContext) {
        let library = self.stand.library.clone();
        waits(cx, "the covers are drawn", |cx| {
            library.read_with(cx, |library, _| library.song_covers.drawing.is_empty())
        });
    }

    fn follows(&self, id: &str, names: &[&str], cx: &mut TestAppContext) {
        let whole = Some("https://art/whole".to_owned());
        self.stand.library.update(cx, |library, cx| {
            library.follow_song_cover(&ItemId::local(id), whole, origin(names), cx)
        });
    }

    fn network(&self, root: &std::path::Path, cx: &mut TestAppContext) -> Entity<Network> {
        let settings = cx.new(|_| AppSettings::scratch(root));
        let (session, io) = (self.stand.session.clone(), self.stand.io.clone());
        let network = cx.new(|cx| Network::new(session, settings, io, cx));
        self.stand
            .library
            .update(cx, |library, cx| library.follow_network(&network, cx));
        network
    }
}

#[gpui::test]
fn the_first_cover_stands_until_the_mosaic_is_drawn_and_is_there_at_once_later(
    cx: &mut TestAppContext,
) {
    let desk = Desk::new(Shop::held(), cx);
    desk.lands(vec![row("list-first", origin(&PATHS[..4]))], cx);
    waits(cx, "a cover is asked for", |_| desk.shop.asked() == 1);
    assert_eq!(desk.cover("list-first", cx), "https://art/whole");
    desk.shop.gate.as_ref().unwrap().add_permits(4);
    desk.settles(cx);
    let drawn = desk.cover("list-first", cx);
    assert!(mosaic::drawn(&drawn), "{drawn}");
    assert_eq!(*desk.shop.asked.lock().unwrap(), covers(&PATHS[..4]));

    desk.lands(vec![row("list-first", origin(&PATHS[..4]))], cx);
    assert_eq!(desk.cover("list-first", cx), drawn);
    assert_eq!(desk.shop.asked(), 4);
}

#[gpui::test]
fn only_a_change_among_the_first_four_draws_again_and_the_old_one_stays_till_then(
    cx: &mut TestAppContext,
) {
    let desk = Desk::new(Shop::open(), cx);
    desk.lands(vec![row("list-moves", origin(&PATHS[..4]))], cx);
    desk.settles(cx);
    let first = desk.cover("list-moves", cx);
    desk.follows("list-moves", &PATHS[..4], cx);
    assert_eq!(desk.cover("list-moves", cx), first);
    assert_eq!(desk.shop.asked(), 4);

    desk.follows("list-moves", &["green", "red", "blue", "white"], cx);
    assert_eq!(desk.cover("list-moves", cx), first);
    desk.settles(cx);
    let second = desk.cover("list-moves", cx);
    assert!(mosaic::drawn(&second) && second != first, "{second}");
    let held = |cover: &str| std::path::Path::new(&cover["file://".len()..]).exists();
    assert!(held(&second) && !held(&first));
}

#[gpui::test]
fn a_cover_that_cannot_be_had_leaves_the_first_one(cx: &mut TestAppContext) {
    let desk = Desk::new(Shop::open(), cx);
    desk.lands(vec![row("list-broken", origin(&PATHS[..4]))], cx);
    desk.settles(cx);
    desk.shop.breaks(Some("black"));
    desk.follows("list-broken", &PATHS[1..], cx);
    desk.settles(cx);
    assert_eq!(desk.cover("list-broken", cx), "https://art/whole");

    desk.shop.breaks(None);
    desk.lands(vec![row("list-broken", origin(&PATHS[1..]))], cx);
    desk.settles(cx);
    assert!(mosaic::drawn(&desk.cover("list-broken", cx)));
}

#[gpui::test]
fn a_picture_of_the_listeners_own_stays_and_nothing_is_asked_until_it_comes_off(
    cx: &mut TestAppContext,
) {
    let desk = Desk::new(Shop::open(), cx);
    let id = ItemId::local("list-own");
    let own = CoverOrigin::OwnOverSongs(covers(&PATHS[..4]));
    desk.lands(vec![row("list-own", own.clone())], cx);
    cx.run_until_parked();
    assert_eq!(desk.shop.asked(), 0);
    let library = desk.stand.library.clone();
    library.update(cx, |library, cx| library.draw_beneath(&id, cx));
    desk.settles(cx);
    let beneath = library.read_with(cx, |library, _| library.beneath(&id).map(str::to_owned));
    assert!(beneath.as_deref().is_some_and(mosaic::drawn));
    assert_eq!(desk.cover("list-own", cx), "https://art/whole");

    desk.lands(vec![row("list-own", own.removed())], cx);
    assert_eq!(Some(desk.cover("list-own", cx)), beneath);
    assert_eq!(desk.shop.asked(), 4);
}

#[gpui::test]
fn a_few_are_drawn_at_a_time_and_none_without_a_network(cx: &mut TestAppContext) {
    let root = tempfile::tempdir().unwrap();
    let desk = Desk::new(Shop::held(), cx);
    let network = desk.network(root.path(), cx);
    let rows = || -> Vec<Playlist> {
        (0..100)
            .map(|at| row(&format!("list-many-{at}"), origin(&PATHS[..4])))
            .collect()
    };
    desk.lands(rows(), cx);
    waits(cx, "the first ones start", |_| desk.shop.asked() == 2);
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert_eq!(desk.shop.asked(), 2);

    network.update(cx, |network, cx| network.set_offline(true, cx));
    desk.settles(cx);
    desk.shop.gate.as_ref().unwrap().add_permits(1000);
    desk.lands(rows(), cx);
    std::thread::sleep(std::time::Duration::from_millis(50));
    cx.run_until_parked();
    assert_eq!(desk.shop.asked(), 2);
    assert_eq!(desk.cover("list-many-7", cx), "https://art/whole");

    network.update(cx, |network, cx| network.set_offline(false, cx));
    cx.run_until_parked();
    desk.settles(cx);
    assert!(mosaic::drawn(&desk.cover("list-many-99", cx)));
}

#[gpui::test]
fn covers_on_the_disk_are_drawn_without_a_network(cx: &mut TestAppContext) {
    let root = tempfile::tempdir().unwrap();
    let desk = Desk::new(Shop::open(), cx);
    let network = desk.network(root.path(), cx);
    network.update(cx, |network, cx| network.set_offline(true, cx));
    let files = (0..4)
        .map(|at| {
            let path = root.path().join(format!("{at}.png"));
            std::fs::write(&path, picture(at)).unwrap();
            format!("file://{}", path.display())
        })
        .collect();
    desk.lands(vec![row("list-files", CoverOrigin::Songs(files))], cx);
    desk.settles(cx);
    assert!(mosaic::drawn(&desk.cover("list-files", cx)));
    assert_eq!(desk.shop.asked(), 0);
}
