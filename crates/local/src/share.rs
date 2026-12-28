use std::collections::HashSet;
use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf, Prefix};

/// The server and the name of a Windows network share, in lowercase.
pub type Share = (String, String);

/// The network share `path` lies on. Only Windows reads one out of a path, so it is `None`
/// anywhere else.
pub fn of(path: &Path) -> Option<Share> {
    let Some(Component::Prefix(prefix)) = path.components().next() else {
        return None;
    };
    let lower = |part: &OsStr| part.to_string_lossy().to_lowercase();
    match prefix.kind() {
        Prefix::UNC(server, share) | Prefix::VerbatimUNC(server, share) => {
            Some((lower(server), lower(share)))
        }
        // `\\?\` and `\\.\` reach a share by more names than can be listed here
        Prefix::DeviceNS(name) | Prefix::Verbatim(name) => Some((String::new(), lower(name))),
        Prefix::Disk(_) | Prefix::VerbatimDisk(_) => None,
    }
}

pub fn beside(path: &Path, folder: &Path) -> bool {
    of(path).is_none_or(|share| of(folder) == Some(share))
}

pub fn known(files: Vec<PathBuf>, beside: &Path, folders: &[PathBuf]) -> Vec<PathBuf> {
    let mut ours: Option<HashSet<Share>> = None;
    let mut left = 0;
    let kept = files
        .into_iter()
        .filter(|file| {
            let Some(share) = of(file) else {
                return true;
            };
            let ours = ours.get_or_insert_with(|| {
                let real = folders
                    .iter()
                    .filter_map(|it| std::fs::canonicalize(it).ok());
                let written = folders.iter().cloned().chain([beside.to_path_buf()]);
                real.chain(written).filter_map(|it| of(&it)).collect()
            });
            let held = ours.contains(&share);
            left += usize::from(!held);
            held
        })
        .collect();
    if left > 0 {
        log::warn!("local: left out {left} playlist entries on unknown network shares");
    }
    kept
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn a_share_is_told_by_its_server_and_name_however_it_is_written() {
        let nas = Some(("nas".to_owned(), "music".to_owned()));
        assert_eq!(of(Path::new(r"\\NAS\Music\a.flac")), nas);
        assert_eq!(of(Path::new(r"\\?\UNC\nas\music\a.flac")), nas);
        assert_eq!(of(Path::new(r"C:\Music\a.flac")), None);
        assert_ne!(of(Path::new(r"\\evil.example\music\a.flac")), nas);
    }

    #[test]
    fn an_opened_playlist_plays_only_from_shares_the_listener_uses() {
        let files = [
            r"C:\Music\a.flac",
            r"\\evil.example\music\a.flac",
            r"\\nas\music\b.flac",
            r"\\?\UNC\evil.example\music\a.flac",
            r"\\.\UNC\evil.example\music\a.flac",
        ];
        let plays = |beside: &str, folders: &[&str]| {
            let folders: Vec<PathBuf> = folders.iter().map(PathBuf::from).collect();
            let files = files.iter().map(PathBuf::from).collect();
            known(files, Path::new(beside), &folders)
        };
        assert_eq!(plays(r"C:\Lists", &[]), [Path::new(files[0])]);
        let home = [Path::new(files[0]), Path::new(files[2])];
        assert_eq!(plays(r"\\NAS\music\lists", &[]), home);
        assert_eq!(plays(r"C:\Lists", &[r"\\?\UNC\nas\Music\rock"]), home);
    }
}
