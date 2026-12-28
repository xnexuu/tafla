use std::ffi::OsStr;
use std::path::{Component, Path, Prefix};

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
}
