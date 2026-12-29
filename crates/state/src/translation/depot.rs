use std::fmt;
use std::fs::File;
use std::io::{self, BufReader, Read as _, Write as _};
use std::mem::DropGuard;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use anyhow::{Context as _, Result, bail, ensure};
use flate2::read::GzDecoder;
use futures::FutureExt as _;
use futures::channel::oneshot;
use futures::future::BoxFuture;
use reqwest::header::{CONTENT_RANGE, RANGE, USER_AGENT};
use reqwest::{StatusCode, Url};
use sha2::{Digest as _, Sha256};
use tokio::io::AsyncWriteExt as _;
use tokio::task::AbortHandle;
use translate::{Job, Language, Order, Pack, PackFile, Pair, Priority};

use super::room;
use super::text::Flat;
use crate::Io;
use crate::updates::AGENT;

const BASE: &str = "https://github.com/xnexuu/tafla/releases/download/language-packs-1/";
#[cfg(debug_assertions)]
const BASE_VARIABLE: &str = "TAFLA_LANGUAGE_PACKS";
const FILES: &str = "githubusercontent.com";
const REDIRECTS: usize = 5;
const CONNECT_PATIENCE: Duration = Duration::from_secs(15);
const STALLED: Duration = Duration::from_secs(30);
const TRIES: usize = 2;
const SPARE: u64 = 64 * 1024 * 1024;
const WRAPPING: u64 = 256 * 1024;
const FORGOTTEN: Duration = Duration::from_secs(7 * 24 * 60 * 60);
const PART: &str = "part";
const CHUNK: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackTrouble {
    Room,
    Failed,
}

#[derive(Default)]
pub(super) struct Progress {
    done: AtomicU64,
    size: AtomicU64,
}

pub(super) trait Shop: Send + Sync {
    fn missing(&self, steps: &[Pair]) -> Vec<Pair>;

    fn fetch(
        &self,
        pair: Pair,
        progress: Arc<Progress>,
    ) -> BoxFuture<'static, Result<(), PackTrouble>>;

    fn make(
        &self,
        lines: &[String],
        from: Language,
        to: Language,
    ) -> BoxFuture<'static, Result<Option<Flat>>>;

    fn weed(&self, steps: &[Pair]) -> Vec<Pair>;

    fn held(&self) -> Vec<(Pair, u64)>;

    fn remove(&self, pair: Pair);
}

#[derive(Clone)]
pub(super) struct Depot {
    folder: PathBuf,
    base: Url,
    http: Option<reqwest::Client>,
    io: Io,
    free: fn(&Path) -> Option<u64>,
    counter: Arc<tokio::sync::Mutex<()>>,
}

#[derive(Debug)]
struct Refused(StatusCode);

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the server answered {}", self.0)
    }
}

impl std::error::Error for Refused {}

impl Progress {
    pub(super) fn done(&self) -> u64 {
        self.done.load(Ordering::Relaxed)
    }

    pub(super) fn size(&self) -> Option<u64> {
        Some(self.size.load(Ordering::Relaxed)).filter(|size| *size > 0)
    }

    pub(super) fn set(&self, done: u64, size: u64) {
        self.done.store(done, Ordering::Relaxed);
        self.size.store(size, Ordering::Relaxed);
    }
}

impl Depot {
    pub(super) fn standard(io: Io) -> Self {
        let folder = dirs::data_local_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("tafla")
            .join("languages");
        Self::over(folder, base(), io)
    }

    fn over(folder: PathBuf, base: Url, io: Io) -> Self {
        Self {
            http: client(&base)
                .inspect_err(|error| log::warn!("translation: {error:#}"))
                .ok(),
            folder,
            base,
            io,
            free: room::free,
            counter: Arc::default(),
        }
    }

    async fn bring(&self, pair: Pair, progress: &Progress) -> Result<()> {
        let _alone = self.counter.lock().await;
        let folder = self.folder.join(pair.folder());
        let (depot, place) = (self.clone(), folder.clone());
        let files = tokio::task::spawn_blocking(move || depot.prepare(pair, &place)).await??;
        let last = files.len().saturating_sub(1);
        let mut before = 0;
        for (at, file) in files.iter().enumerate() {
            before += self
                .file(pair, &folder, file, (before, at == last), progress)
                .await?;
        }
        Ok(())
    }

    fn prepare(&self, pair: Pair, folder: &Path) -> Result<Vec<PackFile>> {
        self.sweep();
        let mut files = pair
            .files()
            .filter(|file| {
                !folder
                    .join(file.name)
                    .metadata()
                    .is_ok_and(|found| found.len() == file.size)
            })
            .collect::<Vec<_>>();
        files.sort_by_key(|file| file.size);
        let whole = files.iter().map(|file| file.size).sum::<u64>();
        let packed = files.last().map_or(0, |file| file.size);
        let needed = whole + packed + SPARE;
        if (self.free)(folder).is_some_and(|free| free < needed) {
            return Err(io::Error::from(io::ErrorKind::StorageFull).into());
        }
        std::fs::create_dir_all(folder).context("cannot make a folder for the language")?;
        Ok(files)
    }

    async fn file(
        &self,
        pair: Pair,
        folder: &Path,
        file: &PackFile,
        (before, last): (u64, bool),
        progress: &Progress,
    ) -> Result<u64> {
        let name = asset(pair, file);
        let url = self.base.join(&name).context("cannot name the file")?;
        let part = folder.join(format!("{name}.{PART}"));
        let mut tried = 0;
        loop {
            tried += 1;
            let told = |done: u64, size: Option<u64>| {
                let size = size.filter(|_| last).map(|size| before + size);
                progress.set(before + done, size.unwrap_or_default());
            };
            let brought = match self.part(url.clone(), &part, file.size, told).await {
                Ok(size) => {
                    let (part, target) = (part.clone(), folder.join(file.name));
                    let (size_out, hash) = (file.size, file.hash);
                    let unpacked = tokio::task::spawn_blocking(move || {
                        let unpacked = unpack(&part, &target, size_out, hash);
                        std::fs::remove_file(&part).ok();
                        unpacked
                    });
                    unpacked.await?.map(|()| size)
                }
                Err(error) => Err(error),
            };
            match brought {
                Ok(size) => return Ok(size),
                Err(error) if tried < TRIES && !error.is::<Refused>() && !full(&error) => {
                    log::warn!("translation: {name} is asked for again: {error:#}");
                }
                Err(error) => return Err(error.context(format!("cannot get {name}"))),
            }
        }
    }

    async fn part(
        &self,
        url: Url,
        part: &Path,
        size: u64,
        told: impl Fn(u64, Option<u64>),
    ) -> Result<u64> {
        let http = self.http.as_ref().context("there is no http client")?;
        let most = size + WRAPPING;
        let have = tokio::fs::metadata(part)
            .await
            .map_or(0, |found| found.len());
        let mut asked = http.get(url).header(USER_AGENT, AGENT);
        if have > 0 && have < most {
            asked = asked.header(RANGE, format!("bytes={have}-"));
        }
        let mut answer = moving(asked.send()).await.context("cannot reach it")?;
        if answer.status() == StatusCode::RANGE_NOT_SATISFIABLE {
            return Ok(have);
        }
        let carries_on = answer.status() == StatusCode::PARTIAL_CONTENT
            && answer
                .headers()
                .get(CONTENT_RANGE)
                .and_then(|range| range.to_str().ok())
                .is_some_and(|range| range.starts_with(&format!("bytes {have}-")));
        if !carries_on && answer.status() != StatusCode::OK {
            return Err(Refused(answer.status()).into());
        }
        let mut done = match carries_on {
            true => have,
            false => 0,
        };
        let whole = answer.content_length().map(|left| done + left);
        ensure!(
            whole.is_none_or(|whole| whole <= most),
            "it is larger than a language can be"
        );
        let mut kept = tokio::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .append(carries_on)
            .truncate(!carries_on)
            .open(part)
            .await
            .context("cannot keep it")?;
        told(done, whole);
        while let Some(chunk) = moving(answer.chunk()).await.context("cannot read it")? {
            done += chunk.len() as u64;
            ensure!(done <= most, "it is larger than a language can be");
            kept.write_all(&chunk).await.context("cannot keep it")?;
            told(done, whole);
        }
        kept.flush().await.context("cannot keep it")?;
        ensure!(
            whole.is_none_or(|whole| whole == done),
            "it ended before its end"
        );
        Ok(done)
    }

    fn sweep(&self) {
        let old = |path: &Path| {
            let since = path.metadata().and_then(|found| found.modified()).ok();
            since
                .and_then(|since| SystemTime::now().duration_since(since).ok())
                .is_some_and(|age| age > FORGOTTEN)
        };
        let listed = |folder: &Path| std::fs::read_dir(folder).into_iter().flatten().flatten();
        for folder in listed(&self.folder) {
            for file in listed(&folder.path()) {
                let path = file.path();
                if path.extension().is_some_and(|kind| kind == PART) && old(&path) {
                    std::fs::remove_file(&path).ok();
                }
            }
        }
    }
}

impl Shop for Depot {
    fn missing(&self, steps: &[Pair]) -> Vec<Pair> {
        steps
            .iter()
            .copied()
            .filter(|step| !Pack::present(&self.folder, *step))
            .collect()
    }

    fn fetch(
        &self,
        pair: Pair,
        progress: Arc<Progress>,
    ) -> BoxFuture<'static, Result<(), PackTrouble>> {
        let depot = self.clone();
        let bringing = self
            .io
            .spawn(async move { depot.bring(pair, &progress).await });
        let abandon = DropGuard::new(bringing.abort_handle(), |handle: AbortHandle| {
            handle.abort()
        });
        async move {
            let _abandon = abandon;
            crate::join(bringing).await.map_err(|error| {
                log::warn!("translation: cannot get {}: {error:#}", pair.folder());
                match full(&error) {
                    true => PackTrouble::Room,
                    false => PackTrouble::Failed,
                }
            })
        }
        .boxed()
    }

    fn make(
        &self,
        lines: &[String],
        from: Language,
        to: Language,
    ) -> BoxFuture<'static, Result<Option<Flat>>> {
        let order = Order {
            folder: self.folder.clone(),
            lines: lines.to_vec(),
            from,
            to,
            threads: 1,
            priority: Priority::Low,
        };
        let (sender, answer) = oneshot::channel();
        let job = Job::start(order, move |made| {
            sender.send(made).ok();
        });
        async move {
            let _job = job?;
            answer.await.context("the translation broke off")?
        }
        .boxed()
    }

    fn weed(&self, steps: &[Pair]) -> Vec<Pair> {
        steps
            .iter()
            .copied()
            .filter(|step| Pack::load(&self.folder, *step).is_err())
            .inspect(|step| self.remove(*step))
            .collect()
    }

    fn held(&self) -> Vec<(Pair, u64)> {
        Pair::all()
            .filter(|pair| Pack::present(&self.folder, *pair))
            .map(|pair| (pair, pair.files().map(|file| file.size).sum()))
            .collect()
    }

    fn remove(&self, pair: Pair) {
        let folder = self.folder.join(pair.folder());
        if let Err(error) = std::fs::remove_dir_all(&folder)
            && error.kind() != io::ErrorKind::NotFound
        {
            log::warn!("translation: cannot remove {}: {error}", pair.folder());
        }
    }
}

fn base() -> Url {
    #[cfg(debug_assertions)]
    if let Some(base) = std::env::var(BASE_VARIABLE)
        .ok()
        .and_then(|base| Url::parse(&base).ok())
    {
        return base;
    }
    Url::parse(BASE).expect("a constant address")
}

fn asset(pair: Pair, file: &PackFile) -> String {
    format!("{}.{}.gz", pair.folder(), file.name)
}

fn client(base: &Url) -> Result<reqwest::Client> {
    let named = base.clone();
    let redirects = reqwest::redirect::Policy::custom(move |attempt| {
        match trusted(attempt.url(), &named) && attempt.previous().len() <= REDIRECTS {
            true => attempt.follow(),
            false => attempt.error("the language was sent for somewhere unexpected"),
        }
    });
    music::tls::preconfigure(reqwest::Client::builder())
        .redirect(redirects)
        .https_only(base.scheme() == "https")
        .connect_timeout(CONNECT_PATIENCE)
        .no_gzip()
        .no_brotli()
        .no_deflate()
        .build()
        .context("cannot build an http client for the languages")
}

fn trusted(url: &Url, base: &Url) -> bool {
    let hosts_files = url.host_str().is_some_and(|host| {
        host.strip_suffix(FILES)
            .is_some_and(|front| front.is_empty() || front.ends_with('.'))
    });
    url.origin() == base.origin()
        || url.scheme() == "https" && hosts_files && url.port_or_known_default() == Some(443)
}

async fn moving<T, E>(step: impl Future<Output = std::result::Result<T, E>>) -> Result<T>
where
    E: Into<anyhow::Error>,
{
    tokio::time::timeout(STALLED, step)
        .await
        .context("the connection stalled")?
        .map_err(Into::into)
}

fn unpack(part: &Path, target: &Path, size: u64, hash: &str) -> Result<()> {
    let folder = target.parent().context("the language has no folder")?;
    let packed = BufReader::new(File::open(part).context("cannot open what was kept")?);
    let mut packed = GzDecoder::new(packed).take(size + 1);
    let mut file = tempfile::NamedTempFile::new_in(folder).context("cannot unpack it")?;
    let mut hasher = Sha256::new();
    let mut chunk = vec![0; CHUNK];
    let mut written = 0;
    loop {
        let read = packed.read(&mut chunk).context("it does not unpack")?;
        if read == 0 {
            break;
        }
        hasher.update(&chunk[..read]);
        file.write_all(&chunk[..read]).context("cannot unpack it")?;
        written += read as u64;
    }
    let found = hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    if written != size || found != hash {
        bail!("it is damaged");
    }
    file.as_file().sync_all().context("cannot unpack it")?;
    file.persist(target)
        .map_err(|error| error.error)
        .context("cannot put it in place")?;
    Ok(())
}

fn full(error: &anyhow::Error) -> bool {
    error.chain().any(|cause| {
        cause
            .downcast_ref::<io::Error>()
            .is_some_and(|cause| cause.kind() == io::ErrorKind::StorageFull)
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use flate2::Compression;
    use flate2::write::GzEncoder;
    use tokio::io::AsyncReadExt as _;
    use tokio::net::TcpListener;

    use super::*;

    type Answer = Box<dyn Fn(&str) -> Vec<u8> + Send>;

    struct Bench {
        depot: Depot,
        heard: Arc<Mutex<Vec<String>>>,
        root: tempfile::TempDir,
    }

    impl Bench {
        fn new(answers: Vec<Answer>) -> Self {
            rustls::crypto::ring::default_provider()
                .install_default()
                .ok();
            let io = Io::new().unwrap();
            let listener = io
                .handle()
                .block_on(TcpListener::bind("127.0.0.1:0"))
                .unwrap();
            let base = format!("http://{}/packs/", listener.local_addr().unwrap());
            let heard = Arc::<Mutex<Vec<String>>>::default();
            let noted = heard.clone();
            io.spawn(async move {
                for answer in answers {
                    let (mut stream, _) = listener.accept().await.unwrap();
                    let mut request = Vec::new();
                    while !request.windows(4).any(|end| end == b"\r\n\r\n") {
                        let mut chunk = [0; 1024];
                        let read = stream.read(&mut chunk).await.unwrap();
                        assert_ne!(read, 0, "the request ended early");
                        request.extend_from_slice(&chunk[..read]);
                    }
                    let request = String::from_utf8_lossy(&request).to_ascii_lowercase();
                    let told = answer(&request);
                    noted.lock().unwrap().push(request);
                    stream.write_all(&told).await.ok();
                    stream.shutdown().await.ok();
                }
            });
            let root = tempfile::tempdir().unwrap();
            let depot = Depot::over(root.path().to_owned(), Url::parse(&base).unwrap(), io);
            Self { depot, heard, root }
        }

        fn get(&self, file: &PackFile) -> Result<u64> {
            let progress = Progress::default();
            let got = self
                .depot
                .file(PAIR, self.root.path(), file, (7, true), &progress);
            let got = self.depot.io.handle().block_on(got)?;
            assert_eq!(progress.done(), 7 + got);
            assert_eq!(progress.size(), Some(7 + got));
            Ok(got)
        }

        fn left(&self) -> Vec<String> {
            let files = std::fs::read_dir(self.root.path()).unwrap();
            files
                .map(|file| file.unwrap().file_name().into_string().unwrap())
                .collect()
        }

        fn asked(&self) -> usize {
            self.heard.lock().unwrap().len()
        }
    }

    const PAIR: Pair = Pair {
        from: Language::English,
        to: Language::Polish,
    };
    const PARTED: &str = "en-pl.model.bin.gz.part";

    fn text() -> Vec<u8> {
        (0..40_000_u32)
            .flat_map(|at| at.wrapping_mul(2_654_435_761).to_le_bytes())
            .collect()
    }

    fn packed(bytes: &[u8]) -> Vec<u8> {
        let mut pack = GzEncoder::new(Vec::new(), Compression::fast());
        pack.write_all(bytes).unwrap();
        pack.finish().unwrap()
    }

    fn file(bytes: &[u8]) -> PackFile {
        let hash = Sha256::digest(bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        PackFile {
            name: "model.bin",
            size: bytes.len() as u64,
            hash: hash.leak(),
        }
    }

    fn told(status: &str, more: &str, length: usize, body: &[u8]) -> Vec<u8> {
        let head = format!(
            "HTTP/1.1 {status}\r\n{more}content-length: {length}\r\nconnection: close\r\n\r\n"
        );
        [head.as_bytes(), body].concat()
    }

    fn whole(body: Vec<u8>) -> Answer {
        Box::new(move |_| told("200 OK", "", body.len(), &body))
    }

    #[test]
    fn a_pack_is_unpacked_checked_and_put_in_place() {
        let bytes = text();
        let bench = Bench::new(vec![whole(packed(&bytes))]);
        bench.get(&file(&bytes)).unwrap();
        assert_eq!(bench.left(), ["model.bin"]);
        assert_eq!(
            std::fs::read(bench.root.path().join("model.bin")).unwrap(),
            bytes
        );
        let heard = bench.heard.lock().unwrap()[0].clone();
        assert!(
            heard.starts_with("get /packs/en-pl.model.bin.gz "),
            "{heard}"
        );
        assert!(!heard.contains("range:") && !heard.contains("accept-encoding"));
    }

    #[test]
    fn a_broken_download_carries_on_where_it_ended() {
        let bytes = text();
        let pack = packed(&bytes);
        let half = pack.len() / 2;
        let (start, rest) = (pack[..half].to_vec(), pack[half..].to_vec());
        let length = pack.len();
        let bench = Bench::new(vec![
            Box::new(move |_| told("200 OK", "", length, &start)),
            Box::new(move |heard| {
                assert!(heard.contains(&format!("range: bytes={half}-")), "{heard}");
                let range = format!("content-range: bytes {half}-{}/{length}\r\n", length - 1);
                told("206 Partial Content", &range, rest.len(), &rest)
            }),
        ]);
        assert_eq!(bench.get(&file(&bytes)).unwrap(), length as u64);
        assert_eq!(bench.left(), ["model.bin"]);
    }

    #[test]
    fn a_server_that_starts_over_replaces_what_was_there() {
        let bytes = text();
        let bench = Bench::new(vec![whole(packed(&bytes))]);
        std::fs::write(bench.root.path().join(PARTED), b"something else").unwrap();
        bench.get(&file(&bytes)).unwrap();
        assert_eq!(bench.left(), ["model.bin"]);
    }

    #[test]
    fn a_damaged_pack_is_thrown_away_and_asked_for_once_more() {
        let bytes = text();
        let mut other = bytes.clone();
        other[77] ^= 1;
        let (bad, cut) = (packed(&other), b"not a pack at all".to_vec());
        let bench = Bench::new(vec![whole(bad.clone()), whole(packed(&bytes))]);
        bench.get(&file(&bytes)).unwrap();
        assert_eq!(
            (bench.asked(), bench.left()),
            (2, vec!["model.bin".to_owned()])
        );

        let bench = Bench::new(vec![whole(bad), whole(cut)]);
        bench.get(&file(&bytes)).unwrap_err();
        assert_eq!((bench.asked(), bench.left().len()), (2, 0));
    }

    #[test]
    fn a_refusal_is_not_asked_again() {
        let bytes = text();
        let bench = Bench::new(vec![Box::new(|_| told("404 Not Found", "", 0, b""))]);
        let error = bench.get(&file(&bytes)).unwrap_err();
        assert!(error.is::<Refused>(), "{error:#}");
        assert_eq!((bench.asked(), bench.left().len()), (1, 0));
    }

    #[test]
    fn a_pack_larger_than_it_can_be_is_not_taken() {
        let bytes = text();
        let long = bytes.len() + WRAPPING as usize + 1;
        let answer = || -> Answer { Box::new(move |_| told("200 OK", "", long, b"")) };
        let bench = Bench::new(vec![answer(), answer()]);
        bench.get(&file(&bytes)).unwrap_err();
        assert!(bench.left().is_empty());
    }

    #[test]
    fn a_download_sent_elsewhere_is_not_followed() {
        let bytes = text();
        let away = "location: http://127.0.0.1:9/packs/en-pl.model.bin.gz\r\n";
        let answer = || -> Answer { Box::new(move |_| told("302 Found", away, 0, b"")) };
        let bench = Bench::new(vec![answer(), answer()]);
        let error = bench.get(&file(&bytes)).unwrap_err();
        let told = format!("{error:#}");
        assert!(told.contains("somewhere unexpected"), "{told}");
    }

    #[test]
    fn no_room_on_the_disk_asks_for_nothing() {
        let mut bench = Bench::new(Vec::new());
        bench.depot.free = |_| Some(80 * 1024 * 1024);
        let fetched = bench.depot.fetch(PAIR, Arc::default());
        let fetched = bench.depot.io.handle().block_on(fetched);
        assert_eq!(fetched, Err(PackTrouble::Room));
        assert!(bench.left().is_empty());
    }

    #[test]
    fn only_github_and_its_file_host_are_trusted() {
        let base = Url::parse(BASE).unwrap();
        let trusts = |url: &str| trusted(&Url::parse(url).unwrap(), &base);
        for url in [
            "https://github.com/xnexuu/tafla/releases/download/language-packs-1/a.gz",
            "https://release-assets.githubusercontent.com/github-production/a?sig=b",
            "https://objects.githubusercontent.com/a",
        ] {
            assert!(trusts(url), "{url}");
        }
        for url in [
            "http://github.com/a",
            "http://objects.githubusercontent.com/a",
            "https://githubusercontent.com.example.com/a",
            "https://evilgithubusercontent.com/a",
            "https://objects.githubusercontent.com:8443/a",
            "https://example.com/a",
        ] {
            assert!(!trusts(url), "{url}");
        }
    }

    #[test]
    fn every_file_of_a_release_has_a_name_of_its_own() {
        let names = Pair::all()
            .flat_map(|pair| pair.files().map(move |file| asset(pair, &file)))
            .collect::<Vec<_>>();
        let unique = names.iter().collect::<std::collections::HashSet<_>>();
        assert_eq!((names.len(), unique.len()), (81, 81));
        let plain = |letter: char| letter.is_ascii_alphanumeric() || "._-".contains(letter);
        assert!(
            names.iter().all(|name| name.chars().all(plain)),
            "{names:?}"
        );
    }

    #[test]
    fn a_missing_or_damaged_pack_is_weeded_out() {
        let bench = Bench::new(Vec::new());
        let folder = bench.root.path().join("en-pl");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("model.bin"), b"no model").unwrap();
        assert_eq!(bench.depot.missing(&[PAIR]), [PAIR]);
        assert_eq!(bench.depot.weed(&[PAIR]), [PAIR]);
        assert!(!folder.exists() && bench.depot.held().is_empty());
    }
}
