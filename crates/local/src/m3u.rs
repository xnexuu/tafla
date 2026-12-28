//! M3U and M3U8 playlists, the plain lists of file paths most players read and write.

use std::path::{Component, Path, PathBuf};

use music::{Track, TrackId};
use percent_encoding::percent_decode_str;

use super::{share, text};

const HEADER: &str = "#EXTM3U";
const FILE_URL: &str = "file://";

/// The files an M3U playlist names, in its order. A relative entry is read against `folder`, the
/// folder the playlist sits in, and a `file://` URL is turned back into a path. Comments, `#EXT`
/// lines and web addresses are left out.
pub fn read(bytes: &[u8], folder: &Path) -> Vec<PathBuf> {
    match text::unicode(bytes) {
        Some(text) => text
            .lines()
            .filter_map(|line| entry(line.trim(), folder))
            .collect(),
        None => bytes
            .split(|&byte| byte == b'\n')
            .filter_map(|line| legacy(line, folder))
            .collect(),
    }
}

/// `tracks` as an M3U8 playlist to be saved in `folder`. A track inside `folder` is written
/// relative to it, so the folder can be moved or copied whole with its playlist, and any other
/// track keeps its full path.
pub fn write(tracks: &[Track], folder: &Path) -> String {
    let mut text = format!("{HEADER}\n");
    for track in tracks {
        let Some(path) = track.id.as_ref().and_then(TrackId::local) else {
            continue;
        };
        let path = path.strip_prefix(folder).unwrap_or(path);
        let title = match track.artists.is_empty() {
            true => track.name.clone(),
            false => format!("{} - {}", track.artists, track.name),
        };
        text.push_str(&format!(
            "#EXTINF:{},{}\n{}\n",
            track.duration.as_secs(),
            title.replace(['\r', '\n'], " "),
            path.display()
        ));
    }
    text
}

fn legacy(line: &[u8], folder: &Path) -> Option<PathBuf> {
    let latin1 = entry(text::latin1(line).trim(), folder);
    if line.is_ascii() {
        return latin1;
    }
    let there = |path: &Path| share::beside(path, folder) && path.exists();
    let system = text::system(line).and_then(|text| entry(text.trim(), folder));
    match system {
        Some(path) if there(&path) => Some(path),
        Some(path) => latin1.filter(|other| there(other)).or(Some(path)),
        None => latin1,
    }
}

/// The file one line of a playlist names, if it names one.
fn entry(line: &str, folder: &Path) -> Option<PathBuf> {
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    let path = match line.get(..FILE_URL.len()) {
        Some(scheme) if scheme.eq_ignore_ascii_case(FILE_URL) => file_url(&line[FILE_URL.len()..]),
        _ if line.contains("://") => return None,
        _ => separated(line),
    };
    // Joining an absolute path, or a rooted one on Windows, keeps it rather than the folder.
    Some(folder.join(path))
}

/// The path a `file://` URL points at, given what follows the scheme. An empty or `localhost`
/// host means this computer, and a Windows drive letter loses the slash in front of it.
fn file_url(rest: &str) -> PathBuf {
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    let decoded = percent_decode_str(rest).decode_utf8_lossy().into_owned();
    let drive = decoded.as_bytes();
    let path = match drive {
        [b'/', letter, b':', ..] if cfg!(windows) && letter.is_ascii_alphabetic() => &decoded[1..],
        _ => &decoded,
    };
    separated(path)
}

/// A path written with the other system's separator, such as a playlist made on Windows read on
/// Linux, turned into this system's. A line that already uses this system's separator is kept
/// as it is, since a Unix file name may hold a backslash.
fn separated(path: &str) -> PathBuf {
    let path = match cfg!(windows) {
        true => path.replace('/', "\\"),
        false if !path.contains('/') => path.replace('\\', "/"),
        false => path.to_owned(),
    };
    PathBuf::from(path)
        .components()
        .filter(|component| !matches!(component, Component::CurDir))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_playlist_from_before_unicode_finds_the_file_that_is_there() {
        let root = tempfile::tempdir().unwrap();
        let song = root.path().join("Caf\u{e8}.mp3");
        std::fs::write(&song, []).unwrap();

        let listed = read(b"#EXTM3U\r\nplain.mp3\r\nCaf\xE8.mp3\r\n", root.path());
        assert_eq!(listed, [root.path().join("plain.mp3"), song]);
    }

    #[test]
    fn a_playlist_in_utf_16_is_read_by_its_mark() {
        let mut bytes = b"\xFF\xFE".to_vec();
        bytes.extend(
            "\u{17b}\u{f3}\u{142}w.mp3\r\n"
                .encode_utf16()
                .flat_map(u16::to_le_bytes),
        );

        let folder = Path::new("music");
        assert_eq!(
            read(&bytes, folder),
            [folder.join("\u{17b}\u{f3}\u{142}w.mp3")]
        );
    }
}
