use futures::FutureExt as _;
use futures::future::BoxFuture;
use gpui::http_client::{AsyncBody, HttpClient, Request, Response, Url, http::HeaderValue};
use image::{ImageFormat, Rgba, RgbaImage};

use super::*;

const SPOTIFY: &str = "https://i.scdn.co/image/ab67616d00004851";
const HASH: &str = "0123456789abcdef0123456";

#[derive(Default)]
struct Pictures(Mutex<Vec<String>>);

impl Pictures {
    fn asked(&self) -> Vec<String> {
        std::mem::take(&mut *self.0.lock().unwrap())
    }
}

struct Http(Arc<Pictures>);

impl HttpClient for Http {
    fn user_agent(&self) -> Option<&HeaderValue> {
        None
    }

    fn proxy(&self) -> Option<&Url> {
        None
    }

    fn send(&self, request: Request<AsyncBody>) -> BoxFuture<'static, Result<Response<AsyncBody>>> {
        self.0.0.lock().unwrap().push(request.uri().to_string());
        async { Ok(Response::builder().body(AsyncBody::from(picture()))?) }.boxed()
    }
}

fn picture() -> Vec<u8> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    RgbaImage::from_pixel(300, 300, Rgba([200, 40, 60, 255]))
        .write_to(&mut bytes, ImageFormat::Png)
        .unwrap();
    bytes.into_inner()
}

fn covered(track: Track, cover: String) -> Track {
    Track {
        cover: Some(cover.into()),
        ..track
    }
}

fn cover(run: &Run, cx: &mut TestAppContext) -> String {
    let listed = run.library.read_with(cx, |library, _| {
        let road = listed(library).find(|it| it.name == "Road");
        road.and_then(|road| road.cover.clone())
    });
    listed.unwrap_or_default()
}

fn drawn(cover: &str) -> bool {
    cover.starts_with("file://") && cover.contains("tafla-mosaics-")
}

fn wears_another(run: &Run, before: &str, cx: &mut TestAppContext) -> String {
    run.until("another mosaic", cx, |run, cx| {
        let shown = cover(run, cx);
        drawn(&shown) && shown != before
    });
    let shown = cover(run, cx);
    run.until("the page follows", cx, |run, cx| {
        let page = run
            .page
            .read_with(cx, |page, _| page.header().and_then(|it| it.cover.clone()));
        page.as_ref() == Some(&shown)
    });
    shown
}

#[gpui::test]
fn a_playlist_wears_the_covers_of_its_first_songs_from_every_service(cx: &mut TestAppContext) {
    let _alone = alone();
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    let folder = root.join("music");
    std::fs::create_dir(&folder).unwrap();
    write_song(&folder.join("own.wav"));
    std::fs::write(folder.join("cover.png"), picture()).unwrap();
    let pictures = Arc::new(Pictures::default());
    let http = Arc::new(Http(pictures.clone()));
    cx.update(|cx| cx.set_http_client(http));
    let services = [MAIN, SIDE, TUBE].map(Service::new);
    let run = Run::start(root, &services, cx);
    let own = Track {
        id: Some(TrackId::Local(folder.join("own.wav"))),
        ..Track::default()
    };
    let tube = |size| format!("https://lh3.googleusercontent.com/tube=w{size}-h{size}-l90-rj");
    let cloud = |size: &str| format!("https://i1.sndcdn.com/artworks-1-{size}.jpg");
    let songs = vec![
        covered(song(MAIN, "7"), format!("{SPOTIFY}{HASH}7")),
        own,
        covered(song(SIDE, "7").into_side(SIDE), cloud("t500x500")),
        covered(song(TUBE, "7").into_side(TUBE), tube(60)),
        covered(song(MAIN, MAIN), format!("{SPOTIFY}{HASH}8")),
    ];
    run.makes(songs, cx);
    run.opens(cx);
    let first = wears_another(&run, "", cx);
    let medium =
        |at: u8| format!("https://image-cdn-fa.spotifycdn.com/image/ab67616d00001e02{HASH}{at}");
    assert_eq!(pictures.asked(), [medium(7), cloud("t300x300"), tube(256)]);

    drop(run);
    let run = Run::start(root, &services, cx);
    run.opens(cx);
    assert_eq!(wears_another(&run, "", cx), first);
    run.switches(false, cx);
    let songs = |sides| {
        [
            ("7", true),
            (FILE, true),
            ("side:soundcloud:7", sides),
            ("side:youtube:7", sides),
            (MAIN, true),
        ]
    };
    run.shows("switched off", &songs(false), cx);
    assert_eq!(cover(&run, cx), first);
    run.switches(true, cx);
    run.shows("switched on", &songs(true), cx);
    assert_eq!(cover(&run, cx), first);
    assert_eq!(pictures.asked(), [""; 0]);

    let mut reordered = songs(true);
    reordered.rotate_right(1);
    assert!(run.page.update(cx, |page, cx| page.move_track(4, 0, cx)));
    let moved = wears_another(&run, &first, cx);
    assert_eq!(pictures.asked(), [medium(8), medium(7), cloud("t300x300")]);

    drop(run);
    let run = Run::launch(root, &services, cx);
    run.until("listed again", cx, |run, cx| {
        run.library
            .read_with(cx, |library, _| listed(library).next().is_some())
    });
    assert_eq!(cover(&run, cx), moved);
    run.opens(cx);
    run.led_by(MAIN, cx);
    run.shows("started again", &reordered, cx);
    assert_eq!(pictures.asked(), [""; 0]);

    let gone = run
        .page
        .read_with(cx, |page, _| page.tracks()[0].id.clone().unwrap());
    run.page
        .update(cx, |page, cx| page.remove_from_playlist(gone, cx));
    assert_eq!(cover(&run, cx), moved);
    assert_eq!(wears_another(&run, &moved, cx), first);
    asked_nothing_foreign(&services);
}
