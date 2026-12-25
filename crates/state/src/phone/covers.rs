use std::collections::{HashMap, VecDeque};
use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context as _, Result, bail};
use image::codecs::jpeg::JpegEncoder;
use image::{ImageFormat, ImageReader};

use super::token::{hex, random};

const KEPT: usize = 6;
const MAX_SOURCE: usize = 24 * 1024 * 1024;
const MAX_DECODED: u64 = 256 * 1024 * 1024;
const QUALITY: u8 = 85;
const TIMEOUT: Duration = Duration::from_secs(20);
const KEY: usize = 16;
const LISTED: usize = 64;

#[derive(Clone, Copy)]
pub(super) struct Fit {
    plain: usize,
    most: u32,
    side: u32,
}

impl Fit {
    pub(super) const PLAYING: Self = Self {
        plain: 400 * 1024,
        most: 1200,
        side: 900,
    };
    pub(super) const LISTED: Self = Self {
        plain: 120 * 1024,
        most: 640,
        side: 480,
    };
}

#[derive(Clone)]
pub(super) struct Picture {
    pub(super) kind: &'static str,
    pub(super) bytes: Arc<[u8]>,
}

struct Kept {
    key: String,
    source: String,
    picture: Picture,
}

#[derive(Default)]
pub(super) struct Covers {
    playing: VecDeque<Kept>,
    keys: HashMap<String, String>,
    sources: HashMap<String, String>,
    listed: VecDeque<(String, Picture)>,
}

pub(super) enum Found {
    Ready(Picture),
    Promised(String),
}

impl Covers {
    pub(super) fn key_of(&self, source: &str) -> Option<String> {
        self.playing
            .iter()
            .find(|kept| kept.source == source)
            .map(|kept| kept.key.clone())
    }

    pub(super) fn find(&self, key: &str) -> Option<Found> {
        let playing = self
            .playing
            .iter()
            .find(|kept| kept.key == key)
            .map(|kept| &kept.picture);
        let listed = || {
            self.listed
                .iter()
                .find(|(listed, _)| listed == key)
                .map(|(_, picture)| picture)
        };
        match playing.or_else(listed) {
            Some(picture) => Some(Found::Ready(picture.clone())),
            None => self.sources.get(key).cloned().map(Found::Promised),
        }
    }

    pub(super) fn keep(&mut self, source: String, picture: Picture) -> Result<String> {
        let key = hex(&random::<KEY>()?);
        self.playing.retain(|kept| kept.source != source);
        while self.playing.len() >= KEPT {
            self.playing.pop_front();
        }
        self.playing.push_back(Kept {
            key: key.clone(),
            source,
            picture,
        });
        Ok(key)
    }

    pub(super) fn promise(&mut self, source: &str) -> Option<String> {
        if let Some(key) = self.keys.get(source) {
            return Some(key.clone());
        }
        let key = hex(&random::<KEY>().ok()?);
        self.keys.insert(source.to_owned(), key.clone());
        self.sources.insert(key.clone(), source.to_owned());
        Some(key)
    }

    pub(super) fn keep_promised(&mut self, wanted: impl Fn(&str) -> bool) {
        self.keys.retain(|source, _| wanted(source));
        self.sources.retain(|_, source| wanted(source));
        self.listed
            .retain(|(key, _)| self.sources.contains_key(key));
    }

    pub(super) fn fulfil(&mut self, key: &str, picture: Picture) {
        if !self.sources.contains_key(key) || self.listed.iter().any(|(listed, _)| listed == key) {
            return;
        }
        while self.listed.len() >= LISTED {
            self.listed.pop_front();
        }
        self.listed.push_back((key.to_owned(), picture));
    }

    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }
}

pub(super) async fn load(source: String, fit: Fit) -> Result<Picture> {
    let bytes = match source.strip_prefix("file://") {
        Some(path) => from_disk(Path::new(path)).await?,
        None if source.starts_with("https://") || source.starts_with("http://") => {
            download(&source).await.map_err(|error| match error {
                Fetch::Request(error) => anyhow::Error::from(error.without_url()),
                Fetch::TooLarge => anyhow::anyhow!("the cover is too large"),
            })?
        }
        None => bail!("the cover is neither a file nor a web address"),
    };
    tokio::task::spawn_blocking(move || prepared(bytes, fit)).await?
}

enum Fetch {
    Request(reqwest::Error),
    TooLarge,
}

impl From<reqwest::Error> for Fetch {
    fn from(error: reqwest::Error) -> Self {
        Self::Request(error)
    }
}

async fn download(url: &str) -> std::result::Result<Vec<u8>, Fetch> {
    let mut answer = music::tls::client()
        .get(url)
        .timeout(TIMEOUT)
        .send()
        .await?
        .error_for_status()?;
    let mut bytes = Vec::new();
    while let Some(chunk) = answer.chunk().await? {
        if bytes.len() + chunk.len() > MAX_SOURCE {
            return Err(Fetch::TooLarge);
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

async fn from_disk(path: &Path) -> Result<Vec<u8>> {
    let about = tokio::fs::metadata(path)
        .await
        .context("cannot find the cover file")?;
    if !about.is_file() || about.len() > MAX_SOURCE as u64 {
        bail!("the cover file is too large");
    }
    tokio::fs::read(path)
        .await
        .context("cannot read the cover file")
}

fn prepared(bytes: Vec<u8>, fit: Fit) -> Result<Picture> {
    let format = image::guess_format(&bytes).context("cannot tell the cover format")?;
    let kind = match format {
        ImageFormat::Jpeg => "image/jpeg",
        ImageFormat::Png => "image/png",
        ImageFormat::WebP => "image/webp",
        _ => bail!("the cover format is not supported"),
    };
    let (width, height) = ImageReader::with_format(Cursor::new(&bytes), format)
        .into_dimensions()
        .context("cannot read the cover size")?;
    if bytes.len() <= fit.plain && width.max(height) <= fit.most {
        return Ok(Picture {
            kind,
            bytes: bytes.into(),
        });
    }

    let mut limits = image::Limits::default();
    limits.max_alloc = Some(MAX_DECODED);
    let mut reader = ImageReader::with_format(Cursor::new(&bytes), format);
    reader.limits(limits);
    let small = reader
        .decode()
        .context("cannot decode the cover")?
        .thumbnail(fit.side, fit.side)
        .to_rgb8();
    let mut encoded = Vec::new();
    small
        .write_with_encoder(JpegEncoder::new_with_quality(&mut encoded, QUALITY))
        .context("cannot encode the cover")?;
    Ok(Picture {
        kind: "image/jpeg",
        bytes: encoded.into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(side: u32) -> Vec<u8> {
        let mut bytes = Cursor::new(Vec::new());
        image::RgbImage::new(side, side)
            .write_to(&mut bytes, ImageFormat::Png)
            .unwrap();
        bytes.into_inner()
    }

    #[tokio::test]
    async fn a_large_cover_is_shrunk_and_a_small_one_is_left_as_it_is() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("cover.png");
        let source = format!("file://{}", path.display());

        std::fs::write(&path, png(64)).unwrap();
        let small = load(source.clone(), Fit::PLAYING).await.unwrap();
        assert_eq!(small.kind, "image/png");
        assert_eq!(small.bytes[..], png(64));

        std::fs::write(&path, png(2000)).unwrap();
        let large = load(source, Fit::LISTED).await.unwrap();
        let size = ImageReader::with_format(Cursor::new(&large.bytes), ImageFormat::Jpeg)
            .into_dimensions()
            .unwrap();
        assert_eq!((large.kind, size), ("image/jpeg", (480, 480)));
    }

    #[tokio::test]
    async fn a_file_that_is_no_picture_never_leaves_and_its_path_is_not_told() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("secret.txt");
        std::fs::write(&path, "password").unwrap();
        for path in [path, root.path().join("gone.png")] {
            let error = load(format!("file://{}", path.display()), Fit::PLAYING)
                .await
                .err()
                .unwrap();
            let told = format!("{error:#}");
            assert!(!told.contains(&*root.path().to_string_lossy()), "{told}");
        }
        assert!(
            load("data:image/png;base64,AA".into(), Fit::PLAYING)
                .await
                .is_err()
        );
    }

    #[test]
    fn the_store_keeps_a_few_covers_under_keys_of_their_own() {
        let mut covers = Covers::default();
        let picture = Picture {
            kind: "image/png",
            bytes: [1].into(),
        };
        let keys: Vec<String> = (0..KEPT + 2)
            .map(|at| covers.keep(at.to_string(), picture.clone()).unwrap())
            .collect();

        assert!(keys.iter().all(|key| key.len() == KEY * 2));
        assert!(covers.find(&keys[0]).is_none());
        assert!(matches!(
            covers.find(&keys[KEPT + 1]),
            Some(Found::Ready(_))
        ));
        assert!(covers.find("0").is_none());
        assert_eq!(covers.key_of("7").as_ref(), Some(&keys[7]));
        assert_eq!(covers.playing.len(), KEPT);

        let promised: Vec<String> = (0..LISTED + 1)
            .map(|at| covers.promise(&at.to_string()).unwrap())
            .collect();
        assert_eq!(covers.promise("1").as_ref(), Some(&promised[1]));
        assert!(
            matches!(covers.find(&promised[1]), Some(Found::Promised(source)) if source == "1")
        );
        for key in &promised {
            covers.fulfil(key, picture.clone());
        }
        assert_eq!(covers.listed.len(), LISTED);
        covers.keep_promised(|source| source == "5");
        assert!(matches!(covers.find(&promised[5]), Some(Found::Ready(_))));
        assert!(covers.find(&promised[6]).is_none());
        covers.fulfil(&promised[6], picture);
        assert_eq!(covers.listed.len(), 1);
    }
}
