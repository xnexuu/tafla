use std::sync::{Arc, Mutex};

use gpui::{AppContext as _, TestAppContext};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;

use super::*;

type Heard = Arc<Mutex<Vec<String>>>;

struct Server {
    address: String,
    heard: Heard,
    answers: Arc<Mutex<String>>,
}

impl Server {
    fn start(io: &Io, answer: String) -> Self {
        let listener = io
            .handle()
            .block_on(TcpListener::bind("127.0.0.1:0"))
            .unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let heard = Heard::default();
        let answers = Arc::new(Mutex::new(answer));
        let noted = heard.clone();
        let next = answers.clone();
        io.spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let mut request = Vec::new();
                while !request.windows(4).any(|end| end == b"\r\n\r\n") {
                    let mut chunk = [0; 1024];
                    let read = stream.read(&mut chunk).await.unwrap();
                    assert_ne!(read, 0, "the request ended early");
                    request.extend_from_slice(&chunk[..read]);
                }
                noted
                    .lock()
                    .unwrap()
                    .push(String::from_utf8_lossy(&request).into_owned());
                let answer = next.lock().unwrap().clone();
                stream.write_all(answer.as_bytes()).await.ok();
            }
        });
        Self {
            address,
            heard,
            answers,
        }
    }

    fn answer(&self, answer: String) {
        *self.answers.lock().unwrap() = answer;
    }

    fn asked(&self) -> usize {
        self.heard.lock().unwrap().len()
    }

    fn request(&self, at: usize) -> String {
        self.heard.lock().unwrap()[at].to_ascii_lowercase()
    }
}

fn answer(status: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\netag: \"one\"\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    )
}

fn announced(id: &str) -> String {
    let until = Timestamp::now() + jiff::SignedDuration::from_hours(1);
    let body = format!(
        r#"{{"id":"{id}","kind":"outage","until":"{until}","title":{{"en":"Outage"}},"text":{{"en":"Not us."}}}}"#
    );
    answer("200 OK", &body)
}

struct Bench {
    server: Server,
    settings: Entity<AppSettings>,
    announcements: Entity<Announcements>,
    _root: tempfile::TempDir,
}

impl Bench {
    fn new(first: String, enabled: bool, cx: &mut TestAppContext) -> Self {
        Self::signed_into(first, enabled, Rc::new(|_: &str, _: &App| false), cx)
    }

    fn signed_into(
        first: String,
        enabled: bool,
        signed_in: SignedIn,
        cx: &mut TestAppContext,
    ) -> Self {
        rustls::crypto::ring::default_provider()
            .install_default()
            .ok();
        cx.executor().allow_parking();
        let root = tempfile::tempdir().unwrap();
        let io = Io::new().unwrap();
        cx.update(|cx| cx.set_global(io.clone()));
        let server = Server::start(&io, first);
        let settings = cx.new(|_| AppSettings::scratch(root.path()));
        settings.update(cx, |settings, cx| settings.set_announcements(enabled, cx));
        let announcements = cx
            .new(|cx| Announcements::reading(&server.address, settings.clone(), signed_in, io, cx));
        Self {
            server,
            settings,
            announcements,
            _root: root,
        }
    }

    fn wait(&self, span: Duration, cx: &mut TestAppContext) {
        cx.executor().advance_clock(span);
        for _ in 0..500 {
            cx.run_until_parked();
            let looking = self
                .announcements
                .read_with(cx, |this, _| this.looking.is_some());
            if !looking {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("the look never ended");
    }

    fn shown(&self, cx: &mut TestAppContext) -> Option<String> {
        self.announcements.read_with(cx, |this, cx| {
            this.current(cx).map(|announcement| announcement.id.clone())
        })
    }

    fn hurry(&self, cx: &mut TestAppContext) {
        self.announcements.update(cx, |this, cx| this.check_now(cx));
        self.wait(Duration::ZERO, cx);
    }
}

#[gpui::test]
fn it_looks_soon_after_start_and_then_every_ten_minutes(cx: &mut TestAppContext) {
    let bench = Bench::new(announced("a"), true, cx);
    cx.run_until_parked();
    assert_eq!(bench.server.asked(), 0);
    bench.wait(SOON, cx);
    assert_eq!(bench.server.asked(), 1);
    assert_eq!(bench.shown(cx).as_deref(), Some("a"));
    bench.wait(EVERY - Duration::from_secs(1), cx);
    assert_eq!(bench.server.asked(), 1);
    bench.wait(Duration::from_secs(1), cx);
    assert_eq!(bench.server.asked(), 2);
}

#[gpui::test]
fn the_request_carries_only_the_agent_and_the_etag(cx: &mut TestAppContext) {
    let bench = Bench::new(announced("a"), true, cx);
    bench.wait(SOON, cx);
    bench.wait(EVERY, cx);
    let first = bench.server.request(0);
    assert!(first.starts_with("get /v1/announcement http/1.1\r\n"));
    let names = |request: &str| {
        let mut names: Vec<String> = request
            .lines()
            .skip(1)
            .filter_map(|line| Some(line.split_once(':')?.0.to_owned()))
            .filter(|name| name != "accept-encoding")
            .collect();
        names.sort();
        names
    };
    assert_eq!(names(&first), ["accept", "host", "user-agent"]);
    assert!(first.contains(&AGENT.to_ascii_lowercase()));
    let second = bench.server.request(1);
    assert_eq!(
        names(&second),
        ["accept", "host", "if-none-match", "user-agent"]
    );
    assert!(second.contains("if-none-match: \"one\""));
}

#[gpui::test]
fn unchanged_and_failed_answers_keep_it_and_an_empty_one_takes_it_away(cx: &mut TestAppContext) {
    let bench = Bench::new(announced("a"), true, cx);
    bench.wait(SOON, cx);
    let oversize = " ".repeat(parse::LARGEST + 1);
    for kept in [
        answer("304 Not Modified", ""),
        answer("500 Internal Server Error", ""),
        answer("200 OK", "{broken"),
        answer("200 OK", &oversize),
        String::new(),
    ] {
        bench.server.answer(kept);
        bench.wait(EVERY, cx);
        assert_eq!(bench.shown(cx).as_deref(), Some("a"));
    }
    bench.server.answer(answer("200 OK", "{}"));
    bench.wait(EVERY, cx);
    assert_eq!(bench.shown(cx), None);
}

#[gpui::test]
fn a_missing_route_is_no_announcement(cx: &mut TestAppContext) {
    let bench = Bench::new(announced("a"), true, cx);
    bench.wait(SOON, cx);
    bench.server.answer(answer("404 Not Found", "not here"));
    bench.wait(EVERY, cx);
    assert_eq!(bench.shown(cx), None);
}

#[gpui::test]
fn a_refused_answer_is_asked_for_again_in_full(cx: &mut TestAppContext) {
    let far = Timestamp::now() + jiff::SignedDuration::from_hours(9 * 24);
    let body = format!(r#"{{"id":"a","until":"{far}","title":{{"en":"Later"}}}}"#);
    let bench = Bench::new(announced("a"), true, cx);
    bench.wait(SOON, cx);
    bench.server.answer(answer("200 OK", &body));
    bench.wait(EVERY, cx);
    assert_eq!(bench.shown(cx), None);
    bench.server.answer(announced("b"));
    bench.wait(EVERY, cx);
    assert!(!bench.server.request(2).contains("if-none-match"));
    assert_eq!(bench.shown(cx).as_deref(), Some("b"));
}

#[gpui::test]
fn one_held_back_by_its_provider_shows_after_signing_in(cx: &mut TestAppContext) {
    let account = Rc::new(Cell::new(false));
    let signed = account.clone();
    let reads = Rc::new(Cell::new(0));
    let read = reads.clone();
    let signed_in: SignedIn = Rc::new(move |kind, _| {
        read.set(read.get() + 1);
        kind == "spotify" && signed.get()
    });
    let until = Timestamp::now() + jiff::SignedDuration::from_hours(1);
    let body =
        format!(r#"{{"id":"a","until":"{until}","provider":"spotify","title":{{"en":"Outage"}}}}"#);
    let bench = Bench::signed_into(answer("200 OK", &body), true, signed_in, cx);
    bench.wait(SOON, cx);
    assert_eq!(bench.shown(cx), None);
    bench.server.answer(answer("304 Not Modified", ""));
    bench.wait(EVERY, cx);
    account.set(true);
    let recheck = |cx: &mut TestAppContext| {
        bench
            .announcements
            .update(cx, |this, cx| this.recheck_account(cx));
        reads.set(0);
    };
    recheck(cx);
    for _ in 0..3 {
        assert_eq!(bench.shown(cx).as_deref(), Some("a"));
    }
    assert_eq!(reads.get(), 1);

    bench.announcements.update(cx, |this, cx| this.close(cx));
    recheck(cx);
    assert_eq!(bench.shown(cx), None);
    assert_eq!(reads.get(), 0);
}

#[gpui::test]
fn a_closed_one_stays_closed_and_a_new_one_shows(cx: &mut TestAppContext) {
    let bench = Bench::new(announced("a"), true, cx);
    bench.wait(SOON, cx);
    bench.announcements.update(cx, |this, cx| this.close(cx));
    assert_eq!(bench.shown(cx), None);
    bench.wait(EVERY, cx);
    assert_eq!(bench.shown(cx), None);
    bench.server.answer(announced("b"));
    bench.wait(EVERY, cx);
    assert_eq!(bench.shown(cx).as_deref(), Some("b"));
}

#[gpui::test]
fn a_closed_important_update_returns_only_in_another_run(cx: &mut TestAppContext) {
    let until = Timestamp::now() + jiff::SignedDuration::from_hours(1);
    let important = |below: &str| {
        let body = format!(
            r#"{{"id":"u","kind":"info","until":"{until}","update_below":"{below}","title":{{"en":"Update Tafla"}},"text":{{"en":"A fix."}}}}"#
        );
        answer("200 OK", &body)
    };
    let bench = Bench::new(important("9999.0.0"), true, cx);
    bench.wait(SOON, cx);
    assert_eq!(bench.shown(cx).as_deref(), Some("u"));
    bench.announcements.update(cx, |this, cx| this.close(cx));
    assert_eq!(bench.shown(cx), None);
    bench.wait(EVERY, cx);
    assert_eq!(bench.shown(cx), None);
    assert!(
        !bench
            .settings
            .read_with(cx, |settings, _| settings.announcement_closed("u"))
    );

    let io = cx.update(|cx| Io::global(cx));
    let signed_in: SignedIn = Rc::new(|_: &str, _: &App| false);
    let settings = bench.settings.clone();
    let address = bench.server.address.clone();
    let next = cx.new(|cx| Announcements::reading(&address, settings, signed_in, io, cx));
    cx.executor().advance_clock(SOON);
    for _ in 0..500 {
        cx.run_until_parked();
        if next.read_with(cx, |this, cx| this.current(cx).is_some()) {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(next.read_with(cx, |this, cx| this.current(cx).is_some()));

    bench.server.answer(important("0.0.1"));
    bench.wait(EVERY, cx);
    assert_eq!(bench.shown(cx), None);
    bench
        .announcements
        .update(cx, |this, _| this.put_off = None);
    assert_eq!(bench.shown(cx), None);
}

#[gpui::test]
fn looking_right_away_is_limited_to_once_in_two_minutes(cx: &mut TestAppContext) {
    let bench = Bench::new(announced("a"), true, cx);
    bench.hurry(cx);
    bench.hurry(cx);
    assert_eq!(bench.server.asked(), 1);
    bench.wait(HASTE, cx);
    let before = bench.server.asked();
    bench.hurry(cx);
    assert_eq!(bench.server.asked(), before + 1);
}

#[gpui::test]
fn the_switch_off_means_no_request_at_all(cx: &mut TestAppContext) {
    let bench = Bench::new(announced("a"), false, cx);
    bench.wait(SOON, cx);
    bench.wait(EVERY, cx);
    bench.hurry(cx);
    assert_eq!(bench.server.asked(), 0);

    bench
        .settings
        .update(cx, |settings, cx| settings.set_announcements(true, cx));
    cx.run_until_parked();
    bench.wait(Duration::ZERO, cx);
    assert_eq!(bench.shown(cx).as_deref(), Some("a"));

    bench
        .settings
        .update(cx, |settings, cx| settings.set_announcements(false, cx));
    cx.run_until_parked();
    assert_eq!(bench.shown(cx), None);
    bench.wait(EVERY, cx);
    assert_eq!(bench.server.asked(), 1);
}
