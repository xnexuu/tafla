use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui::{AppContext as _, Entity, TestAppContext};
use music::equalizer::{Curve, Filter, Kind, Preset, Width};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};

use super::*;
use crate::AppSettings;
use crate::equalizer::{DeviceRule, RuleDevice, Sound};

const NOVA_5: &str = "SteelSeries Arctis Nova 5";
const HD_650: &str = "Sennheiser HD 650";
const HEADSET: &str = "Słuchawki (2 \u{2014} SteelSeries Arctis Nova 5)";
const LOW: &str = "Preamp: -3.0 dB\nFilter 1: ON LSC Fc 100 Hz Gain 3.0 dB Q 0.70\n";
const HIGH: &str = "Preamp: -2.0 dB\nFilter 1: ON HSC Fc 8000 Hz Gain 2.0 dB Q 0.70\n";

type Heard = Arc<Mutex<Vec<(String, Option<TcpStream>)>>>;

struct Server {
    address: String,
    heard: Heard,
    io: Io,
}

impl Server {
    fn start(io: &Io) -> Self {
        let listener = io
            .handle()
            .block_on(TcpListener::bind("127.0.0.1:0"))
            .unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let heard = Heard::default();
        let noted = heard.clone();
        io.spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let mut request = Vec::new();
                while !request.windows(4).any(|end| end == b"\r\n\r\n") {
                    let mut chunk = [0; 1024];
                    let read = stream.read(&mut chunk).await.unwrap();
                    assert_ne!(read, 0, "the request ended early");
                    request.extend_from_slice(&chunk[..read]);
                }
                let request = String::from_utf8_lossy(&request).into_owned();
                noted.lock().unwrap().push((request, Some(stream)));
            }
        });
        Self {
            address,
            heard,
            io: io.clone(),
        }
    }

    fn asked(&self) -> usize {
        self.heard.lock().unwrap().len()
    }

    fn request(&self, at: usize) -> String {
        self.heard.lock().unwrap()[at].0.clone()
    }

    fn reply(&self, at: usize, status: &str, body: &[u8]) {
        let mut stream = self.heard.lock().unwrap()[at].1.take().unwrap();
        let head = format!(
            "HTTP/1.1 {status}\r\nlocation: http://127.0.0.1:1/\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
            body.len()
        );
        self.io.handle().block_on(async move {
            stream.write_all(head.as_bytes()).await.ok();
            stream.write_all(body).await.ok();
            stream.shutdown().await.ok();
        });
    }
}

struct Bench {
    server: Server,
    settings: Entity<AppSettings>,
    equalizer: Entity<Equalizer>,
    root: tempfile::TempDir,
}

impl Bench {
    fn new(cx: &mut TestAppContext) -> Self {
        rustls::crypto::ring::default_provider()
            .install_default()
            .ok();
        cx.executor().allow_parking();
        let root = tempfile::tempdir().unwrap();
        let io = Io::new().unwrap();
        cx.update(|cx| cx.set_global(io.clone()));
        let server = Server::start(&io);
        let (settings, equalizer) = started(root.path(), &server.address, cx);
        Self {
            server,
            settings,
            equalizer,
            root,
        }
    }

    fn update<T>(
        &self,
        cx: &mut TestAppContext,
        change: impl FnOnce(&mut Equalizer, &mut Context<Equalizer>) -> T,
    ) -> T {
        self.equalizer.update(cx, change)
    }

    fn plug_in(&self, id: &str, name: &str, cx: &mut TestAppContext) {
        let output = OutputId {
            id: id.to_owned(),
            name: name.to_owned(),
        };
        self.update(cx, |equalizer, cx| equalizer.follow_output(output, cx));
    }

    fn pick(&self, name: &str, cx: &mut TestAppContext) {
        let model = Headphones::bundled().find(name).unwrap();
        self.update(cx, |equalizer, cx| equalizer.wear(model, cx));
    }

    fn until(&self, cx: &mut TestAppContext, done: impl Fn(&Self, &mut TestAppContext) -> bool) {
        for _ in 0..1_000 {
            cx.run_until_parked();
            if done(self, cx) {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("it never happened");
    }

    fn asked(&self, count: usize, cx: &mut TestAppContext) {
        self.until(cx, |bench, _| bench.server.asked() == count);
    }

    fn settle(&self, cx: &mut TestAppContext) {
        self.until(cx, |bench, cx| {
            !matches!(bench.state(cx), Some((_, Fetch::Loading)))
        });
    }

    fn pause(&self, cx: &mut TestAppContext) {
        for _ in 0..20 {
            cx.run_until_parked();
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn state(&self, cx: &mut TestAppContext) -> Option<(String, Fetch)> {
        self.equalizer.read_with(cx, |equalizer, _| {
            equalizer
                .picking()
                .map(|(model, state)| (model.name().to_owned(), state))
        })
    }

    fn worn(&self, cx: &mut TestAppContext) -> Option<String> {
        self.equalizer.read_with(cx, |equalizer, cx| {
            equalizer.headphones(cx).map(|worn| worn.model)
        })
    }

    fn heard(&self, cx: &mut TestAppContext) -> Vec<Filter> {
        self.equalizer.read_with(cx, |equalizer, _| {
            equalizer
                .correction()
                .map(|correction| correction.filters().to_vec())
                .unwrap_or_default()
        })
    }

    fn suggested(&self, cx: &mut TestAppContext) -> Vec<String> {
        self.equalizer.read_with(cx, |equalizer, cx| {
            let found = equalizer.suggested(cx);
            found.iter().map(|model| model.name().to_owned()).collect()
        })
    }

    fn wear_low(&self, cx: &mut TestAppContext) {
        let asked = self.server.asked();
        self.pick(NOVA_5, cx);
        self.asked(asked + 1, cx);
        self.server.reply(asked, "200 OK", LOW.as_bytes());
        self.settle(cx);
        assert_eq!(self.heard(cx), low());
    }

    fn restart(&mut self, cx: &mut TestAppContext) {
        cx.executor().advance_clock(Duration::from_secs(5));
        cx.run_until_parked();
        let (settings, equalizer) = started(self.root.path(), &self.server.address, cx);
        self.settings = settings;
        self.equalizer = equalizer;
    }
}

fn started(
    root: &std::path::Path,
    host: &str,
    cx: &mut TestAppContext,
) -> (Entity<AppSettings>, Entity<Equalizer>) {
    let settings = cx.new(|_| AppSettings::scratch(root));
    let equalizer = cx.new(|cx| {
        let mut equalizer = Equalizer::new(settings.clone(), cx);
        equalizer.headset.host = host.to_owned();
        equalizer
    });
    (settings, equalizer)
}

fn low() -> Vec<Filter> {
    vec![Filter::new(Kind::LowShelf, 100., 3., Width::Q(0.7), true).unwrap()]
}

fn high() -> Vec<Filter> {
    vec![Filter::new(Kind::HighShelf, 8_000., 2., Width::Q(0.7), true).unwrap()]
}

#[gpui::test]
fn a_pick_is_fetched_and_the_old_correction_plays_meanwhile(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    bench.plug_in("headset", "The headset", cx);
    bench.pick(NOVA_5, cx);
    bench.asked(1, cx);
    assert_eq!(bench.state(cx), Some((NOVA_5.to_owned(), Fetch::Loading)));
    assert!(bench.heard(cx).is_empty() && bench.worn(cx).is_none());
    assert!(!bench.equalizer.read_with(cx, |this, _| this.enabled()));

    let request = bench.server.request(0);
    let model = Headphones::bundled().find(NOVA_5).unwrap();
    let address = Headphones::bundled().address(model);
    assert!(request.starts_with(&format!("GET /{address} HTTP/1.1\r\n")));
    let mut names: Vec<String> = request
        .to_ascii_lowercase()
        .lines()
        .skip(1)
        .filter_map(|line| Some(line.split_once(':')?.0.to_owned()))
        .filter(|name| name != "accept-encoding")
        .collect();
    names.sort();
    assert_eq!(names, ["accept", "host", "user-agent"]);
    assert!(request.contains(AGENT));

    bench.server.reply(0, "200 OK", LOW.as_bytes());
    bench.settle(cx);
    assert_eq!(bench.state(cx), None);
    assert_eq!(bench.heard(cx), low());
    assert!(bench.equalizer.read_with(cx, |this, _| this.enabled()));

    bench.pick(HD_650, cx);
    bench.asked(2, cx);
    assert_eq!(bench.heard(cx), low());
    assert_eq!(bench.worn(cx).as_deref(), Some(NOVA_5));
    bench.server.reply(1, "200 OK", HIGH.as_bytes());
    bench.settle(cx);
    assert_eq!(bench.heard(cx), high());
    assert_eq!(bench.worn(cx).as_deref(), Some(HD_650));
}

#[gpui::test]
fn a_fetched_correction_is_reused_offline_after_a_restart(cx: &mut TestAppContext) {
    let mut bench = Bench::new(cx);
    bench.plug_in("headset", "The headset", cx);
    bench.wear_low(cx);
    bench
        .settings
        .update(cx, |settings, cx| settings.set_offline_mode(true, cx));
    bench.restart(cx);
    bench.plug_in("headset", "The headset", cx);
    assert_eq!(bench.heard(cx), low());

    bench.plug_in("dongle", "The dongle", cx);
    assert!(bench.heard(cx).is_empty());
    bench.pick(NOVA_5, cx);
    assert_eq!(bench.state(cx), None);
    assert_eq!(bench.heard(cx), low());
    bench.update(cx, |equalizer, cx| equalizer.set_corrected(false, cx));
    assert!(bench.heard(cx).is_empty());
    bench.pick(NOVA_5, cx);
    assert_eq!(bench.heard(cx), low());
    bench.pause(cx);
    assert_eq!(bench.server.asked(), 1);
}

#[gpui::test]
fn a_late_answer_for_an_earlier_pick_changes_nothing(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    bench.plug_in("headset", "The headset", cx);
    bench.pick(NOVA_5, cx);
    bench.asked(1, cx);
    bench.pick(HD_650, cx);
    bench.asked(2, cx);
    bench.server.reply(1, "200 OK", HIGH.as_bytes());
    bench.settle(cx);
    bench.server.reply(0, "200 OK", LOW.as_bytes());
    bench.pause(cx);
    assert_eq!(bench.worn(cx).as_deref(), Some(HD_650));
    assert_eq!(bench.heard(cx), high());
    assert_eq!(bench.state(cx), None);

    bench.update(cx, |equalizer, cx| equalizer.take_off_headphones(cx));
    bench.pick(NOVA_5, cx);
    bench.asked(3, cx);
    bench.pick("Sony WH-1000XM5", cx);
    bench.asked(4, cx);
    bench.server.reply(2, "200 OK", LOW.as_bytes());
    bench.pause(cx);
    assert!(bench.worn(cx).is_none() && bench.heard(cx).is_empty());
    bench.update(cx, |equalizer, cx| equalizer.cancel_headphones(cx));
    bench.server.reply(3, "200 OK", LOW.as_bytes());
    bench.pause(cx);
    assert!(bench.worn(cx).is_none() && bench.state(cx).is_none());
}

#[gpui::test]
fn an_answer_goes_to_the_output_it_was_picked_for(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    bench.plug_in("headset", "The headset", cx);
    bench.pick(NOVA_5, cx);
    bench.asked(1, cx);
    bench.plug_in("speakers", "The speakers", cx);
    assert_eq!(bench.state(cx), None);
    bench.server.reply(0, "200 OK", LOW.as_bytes());
    bench.until(cx, |bench, cx| {
        bench
            .settings
            .read_with(cx, |settings, _| settings.equalizer_headphones().len() == 1)
    });
    assert!(bench.heard(cx).is_empty());
    assert!(!bench.equalizer.read_with(cx, |this, _| this.enabled()));
    bench.plug_in("headset", "The headset", cx);
    assert_eq!(bench.heard(cx), low());
}

#[gpui::test]
fn without_a_network_the_pick_waits_to_be_tried_again(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    bench.plug_in("headset", "The headset", cx);
    bench.wear_low(cx);
    let nobody = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let closed = format!("http://{}", nobody.local_addr().unwrap());
    drop(nobody);
    bench.update(cx, |equalizer, _| equalizer.headset.host = closed);
    bench.pick(HD_650, cx);
    bench.settle(cx);
    assert_eq!(
        bench.state(cx),
        Some((HD_650.to_owned(), Fetch::Unreachable))
    );
    assert_eq!(bench.heard(cx), low());
    assert_eq!(bench.worn(cx).as_deref(), Some(NOVA_5));

    let address = bench.server.address.clone();
    bench.update(cx, |equalizer, _| equalizer.headset.host = address);
    bench.update(cx, |equalizer, cx| equalizer.retry_headphones(cx));
    bench.asked(2, cx);
    bench.server.reply(1, "200 OK", HIGH.as_bytes());
    bench.settle(cx);
    assert_eq!(bench.heard(cx), high());
}

#[gpui::test]
fn offline_mode_asks_nobody(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    bench.plug_in("headset", "The headset", cx);
    bench
        .settings
        .update(cx, |settings, cx| settings.set_offline_mode(true, cx));
    bench.pick(NOVA_5, cx);
    bench.pause(cx);
    assert_eq!(bench.state(cx), Some((NOVA_5.to_owned(), Fetch::Offline)));
    assert_eq!(bench.server.asked(), 0);
    bench
        .settings
        .update(cx, |settings, cx| settings.set_offline_mode(false, cx));
    bench.update(cx, |equalizer, cx| equalizer.retry_headphones(cx));
    bench.asked(1, cx);
}

#[gpui::test]
fn a_bad_answer_is_refused_and_nothing_is_stored(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    bench.plug_in("headset", "The headset", cx);
    bench.wear_low(cx);
    let oversize = format!("{HIGH}{}", "\n".repeat(LARGEST_ANSWER));
    let wild = HIGH.replace("2.0 dB Q", "99 dB Q");
    let answers = [
        ("200 OK", oversize.as_str(), Fetch::Unusable),
        ("200 OK", "<html>sign in</html>", Fetch::Unusable),
        ("200 OK", "", Fetch::Unusable),
        ("200 OK", wild.as_str(), Fetch::Unusable),
        ("404 Not Found", HIGH, Fetch::Unreachable),
        ("500 Internal Server Error", HIGH, Fetch::Unreachable),
        ("302 Found", HIGH, Fetch::Unreachable),
    ];
    for (at, (status, body, expected)) in answers.into_iter().enumerate() {
        bench.pick(HD_650, cx);
        bench.asked(at + 2, cx);
        bench.server.reply(at + 1, status, body.as_bytes());
        bench.settle(cx);
        assert_eq!(bench.state(cx), Some((HD_650.to_owned(), expected)), "{at}");
        assert_eq!(bench.heard(cx), low(), "{at}");
        assert_eq!(bench.worn(cx).as_deref(), Some(NOVA_5), "{at}");
    }
}

#[gpui::test]
fn a_headset_is_only_suggested_until_it_is_chosen(cx: &mut TestAppContext) {
    let mut bench = Bench::new(cx);
    bench.plug_in("headset", HEADSET, cx);
    assert_eq!(bench.suggested(cx), [NOVA_5]);
    assert!(!Headphones::bundled().search("nova").is_empty());
    bench.pause(cx);
    assert_eq!(bench.server.asked(), 0);
    assert!(bench.heard(cx).is_empty() && bench.worn(cx).is_none());

    bench.plug_in("speakers", "Speakers (NVIDIA Broadcast)", cx);
    assert!(bench.suggested(cx).is_empty());
    bench.plug_in("headset", HEADSET, cx);
    bench.pick(NOVA_5, cx);
    assert!(bench.suggested(cx).is_empty());
    bench.asked(1, cx);
    bench.server.reply(0, "200 OK", LOW.as_bytes());
    bench.settle(cx);
    assert!(bench.suggested(cx).is_empty());

    bench.plug_in("jack", HEADSET, cx);
    assert_eq!(bench.suggested(cx), [NOVA_5]);
    bench.update(cx, |equalizer, cx| equalizer.dismiss_suggestion(cx));
    assert!(bench.suggested(cx).is_empty());
    bench.restart(cx);
    bench.plug_in("jack", HEADSET, cx);
    assert!(bench.suggested(cx).is_empty());
    bench.plug_in("dongle", HEADSET, cx);
    assert_eq!(bench.suggested(cx), [NOVA_5]);
    bench.pause(cx);
    assert_eq!(bench.server.asked(), 1);
}

#[test]
fn every_address_stays_as_written_on_the_way_out() {
    assert!(HOST.starts_with("https://"));
    let headphones = Headphones::bundled();
    for model in headphones.models() {
        let address = headphones.address(model);
        let url = reqwest::Url::parse(&format!("{HOST}/{address}")).unwrap();
        assert_eq!(url.host_str(), Some("raw.githubusercontent.com"));
        assert_eq!(url.path(), format!("/{address}"));
        assert!(url.query().is_none() && url.fragment().is_none());
    }
}

#[gpui::test]
fn a_correction_stays_under_every_sound_and_out_of_the_saved_ones(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    bench.update(cx, |equalizer, cx| {
        equalizer.add_profile("Mine", Curve::bands(&[2., 1.]), cx)
    });
    bench.plug_in("headset", "The headset", cx);
    assert!(!bench.equalizer.read_with(cx, |this, _| this.enabled()));
    bench.wear_low(cx);
    bench.update(cx, |equalizer, cx| {
        assert_eq!(*equalizer.curve(), Curve::bands(&[2., 1.]));
        let correction = equalizer.correction().cloned().unwrap();
        let code = equalizer.export();

        equalizer.play_preset(Preset::BassBoost, cx);
        assert_eq!(equalizer.correction(), Some(&correction));
        assert_eq!(*equalizer.curve(), Preset::BassBoost.curve());
        assert!(equalizer.preamp_db() <= -correction.room() + 1e-9);
        assert_eq!(
            equalizer.played().filters().len(),
            correction.filters().len() + equalizer.shaped().filters().len()
        );
        equalizer.save_as("Bass", cx);
        let mine = Sound::Profile("Mine".to_owned());
        equalizer.play_sound(&mine, cx);
        assert_eq!(equalizer.correction(), Some(&correction));

        equalizer.set_corrected(false, cx);
        assert!(equalizer.correction().is_none() && equalizer.enabled());
        assert_eq!(equalizer.export(), code);
        assert_eq!(equalizer.headphones(cx).unwrap().model, NOVA_5);
        equalizer.set_corrected(true, cx);
        assert_eq!(equalizer.correction(), Some(&correction));
        equalizer.take_off_headphones(cx);
        assert!(equalizer.correction().is_none());
        assert!(equalizer.headphones(cx).is_none());
        assert_eq!(equalizer.played(), equalizer.shaped());
    });
    bench.settings.read_with(cx, |settings, _| {
        let named = |name| {
            let index = settings.equalizer_profile_named(name).unwrap();
            settings.equalizer_profile_curve(index).unwrap()
        };
        assert_eq!(named("Mine"), Curve::bands(&[2., 1.]));
        assert_eq!(named("Bass"), Preset::BassBoost.curve());
    });
}

#[gpui::test]
fn each_output_keeps_its_own_headphones_and_speakers_have_none(cx: &mut TestAppContext) {
    let bench = Bench::new(cx);
    bench.pick(NOVA_5, cx);
    assert!(bench.state(cx).is_none(), "no output is known yet");
    bench.plug_in("headset", "The headset", cx);
    bench.wear_low(cx);

    bench.plug_in("speakers", "The speakers", cx);
    assert!(bench.heard(cx).is_empty());
    let jack = OutputId {
        id: "jack".to_owned(),
        name: "The jack".to_owned(),
    };
    let rule = DeviceRule {
        device: RuleDevice::Output(jack),
        sound: Sound::Preset(Preset::Jazz),
    };
    bench.update(cx, |equalizer, cx| equalizer.set_rule(rule, cx));
    bench.plug_in("jack", "The jack", cx);
    bench.pick(HD_650, cx);
    bench.asked(2, cx);
    bench.server.reply(1, "200 OK", HIGH.as_bytes());
    bench.settle(cx);
    bench.update(cx, |equalizer, _| {
        assert_eq!(*equalizer.curve(), Preset::Jazz.curve())
    });

    bench.plug_in("headset", "The headset", cx);
    assert_eq!(bench.heard(cx), low());
    bench.update(cx, |equalizer, cx| equalizer.set_enabled(false, cx));
    bench.plug_in("speakers", "The speakers", cx);
    bench.plug_in("headset", "The headset", cx);
    assert_eq!(bench.heard(cx), low());
    assert!(!bench.equalizer.read_with(cx, |this, _| this.enabled()));
}
