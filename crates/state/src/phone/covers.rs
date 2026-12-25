use std::collections::VecDeque;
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
const MAX_PLAIN: usize = 400 * 1024;
const MAX_SIDE: u32 = 1200;
const MAX_DECODED: u64 = 256 * 1024 * 1024;
const SIDE: u32 = 900;
const QUALITY: u8 = 85;
const TIMEOUT: Duration = Duration::from_secs(20);
const KEY: usize = 16;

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
pub(super) struct Covers(VecDeque<Kept>);

impl Covers {
    pub(super) fn key_of(&self, source: &str) -> Option<String> {
        self.0
            .iter()
            .find(|kept| kept.source == source)
            .map(|kept| kept.key.clone())
    }

    pub(super) fn picture(&self, key: &str) -> Option<Picture> {
        self.0
            .iter()
            .find(|kept| kept.key == key)
            .map(|kept| kept.picture.clone())
    }

    pub(super) fn keep(&mut self, source: String, picture: Picture) -> Result<String> {
        let key = hex(&random::<KEY>()?);
        self.0.retain(|kept| kept.source != source);
        while self.0.len() >= KEPT {
            self.0.pop_front();
        }
        self.0.push_back(Kept {
            key: key.clone(),
            source,
            picture,
        });
        Ok(key)
    }

    pub(super) fn clear(&mut self) {
        self.0.clear();
    }
}

pub(super) async fn load(source: String) -> Result<Picture> {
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
    tokio::task::spawn_blocking(move || prepared(bytes)).await?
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

fn prepared(bytes: Vec<u8>) -> Result<Picture> {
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
    if bytes.len() <= MAX_PLAIN && width.max(height) <= MAX_SIDE {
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
        .thumbnail(SIDE, SIDE)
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
        let small = load(source.clone()).await.unwrap();
        assert_eq!(small.kind, "image/png");
        assert_eq!(small.bytes[..], png(64));

        std::fs::write(&path, png(2000)).unwrap();
        let large = load(source).await.unwrap();
        let size = ImageReader::with_format(Cursor::new(&large.bytes), ImageFormat::Jpeg)
            .into_dimensions()
            .unwrap();
        assert_eq!((large.kind, size), ("image/jpeg", (SIDE, SIDE)));
    }

    #[tokio::test]
    async fn a_file_that_is_no_picture_never_leaves_and_its_path_is_not_told() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("secret.txt");
        std::fs::write(&path, "password").unwrap();
        for path in [path, root.path().join("gone.png")] {
            let error = load(format!("file://{}", path.display()))
                .await
                .err()
                .unwrap();
            let told = format!("{error:#}");
            assert!(!told.contains(&*root.path().to_string_lossy()), "{told}");
        }
        assert!(load("data:image/png;base64,AA".into()).await.is_err());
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
        assert!(covers.picture(&keys[0]).is_none());
        assert!(covers.picture(&keys[KEPT + 1]).is_some());
        assert!(covers.picture("0").is_none());
        assert_eq!(covers.key_of("7").as_ref(), Some(&keys[7]));
        assert_eq!(covers.0.len(), KEPT);
    }
}
