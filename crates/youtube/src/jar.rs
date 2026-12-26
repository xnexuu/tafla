use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use anyhow::{Result, ensure};
use music::credentials;
use serde_json::Value;
use ytmusic::CookieFile;
use ytmusic::client::write_private;

pub(crate) struct Jar {
    path: PathBuf,
    reign: Mutex<u64>,
}

struct Holder {
    jar: Arc<Jar>,
    reign: u64,
    known: Mutex<Cookies>,
}

type Cookies = BTreeMap<[String; 3], Value>;

impl Jar {
    pub fn new(path: PathBuf) -> Arc<Self> {
        Arc::new(Self {
            path,
            reign: Mutex::new(0),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn reign(&self) -> u64 {
        *self.held()
    }

    pub fn holder(self: &Arc<Self>, reign: u64) -> Arc<dyn CookieFile> {
        Arc::new(Holder {
            jar: self.clone(),
            reign,
            known: Mutex::default(),
        })
    }

    pub fn empty(&self) {
        let mut reign = self.held();
        *reign += 1;
        credentials::remove(&self.path);
    }

    pub fn change(&self, account: impl FnOnce() -> Result<()>) -> Result<u64> {
        let mut reign = self.held();
        let before = std::fs::read(&self.path).ok();
        credentials::remove(&self.path);
        ensure!(
            !self.path.exists(),
            "cannot clear the cookies of the last sign-in"
        );
        if let Err(error) = account() {
            if let Some(before) = before
                && let Err(error) = write_private(&self.path, &before)
            {
                log::warn!("youtube: cannot put the cookies back: {error:#}");
            }
            return Err(error);
        }
        *reign += 1;
        Ok(*reign)
    }

    fn held(&self) -> MutexGuard<'_, u64> {
        self.reign.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl CookieFile for Holder {
    fn open(&self, seeded: &[u8]) -> Option<Vec<u8>> {
        let reign = self.jar.held();
        let kept = std::fs::read(&self.jar.path)
            .ok()
            .filter(|_| *reign == self.reign);
        let known = kept.as_deref().and_then(read).or_else(|| read(seeded));
        *self.known() = known.unwrap_or_default();
        kept
    }

    fn save(&self, cookies: &[u8]) -> Result<Option<Vec<u8>>> {
        let reign = self.jar.held();
        if *reign != self.reign {
            log::debug!("youtube: a client of an account that left keeps its cookies to itself");
            return Ok(None);
        }
        let mut known = self.known();
        let kept = std::fs::read(&self.jar.path).ok();
        let kept = kept.as_deref().and_then(read);
        let Some((held, kept)) = read(cookies).zip(kept) else {
            write_private(&self.jar.path, cookies)?;
            *known = read(cookies).unwrap_or_default();
            return Ok(None);
        };
        let merged = merged(&known, &held, kept);
        if merged == held {
            write_private(&self.jar.path, cookies)?;
            *known = held;
            return Ok(None);
        }
        let body = serde_json::to_vec_pretty(&merged.values().collect::<Vec<_>>())?;
        write_private(&self.jar.path, &body)?;
        *known = merged;
        Ok(Some(body))
    }
}

impl Holder {
    fn known(&self) -> MutexGuard<'_, Cookies> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn read(body: &[u8]) -> Option<Cookies> {
    let cookies: Vec<Value> = serde_json::from_slice(body).ok()?;
    let named = |cookie: Value| {
        let name = cookie["raw_cookie"].as_str()?.split('=').next()?.trim();
        let place = [
            name.to_owned(),
            cookie["domain"].to_string(),
            cookie["path"][0].to_string(),
        ];
        Some((place, cookie))
    };
    Some(cookies.into_iter().filter_map(named).collect())
}

fn merged(known: &Cookies, held: &Cookies, mut kept: Cookies) -> Cookies {
    let mut merged = Cookies::new();
    for (place, ours) in held {
        let theirs = kept.remove(place);
        let before = known.get(place);
        let winner = match theirs {
            _ if before == Some(ours) => theirs,
            Some(theirs) if before != Some(&theirs) && lasts(&theirs) > lasts(ours) => Some(theirs),
            _ => Some(ours.clone()),
        };
        merged.extend(winner.map(|cookie| (place.clone(), cookie)));
    }
    merged.extend(
        kept.into_iter()
            .filter(|(place, theirs)| known.get(place) != Some(theirs)),
    );
    merged
}

fn lasts(cookie: &Value) -> &str {
    cookie["expires"]["AtUtc"].as_str().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use anyhow::bail;
    use serde_json::json;

    use super::*;

    fn jar(cookies: &[(&str, &str, u32)]) -> Vec<u8> {
        let cookies: Vec<Value> = cookies
            .iter()
            .map(|(name, value, day)| {
                json!({
                    "raw_cookie": format!("{name}={value}; Domain=youtube.com; Path=/; Secure"),
                    "path": ["/", true],
                    "domain": { "Suffix": "youtube.com" },
                    "expires": { "AtUtc": format!("2099-01-{day:02}T00:00:00Z") },
                })
            })
            .collect();
        serde_json::to_vec(&cookies).unwrap()
    }

    fn values(body: &[u8]) -> Vec<String> {
        read(body)
            .unwrap()
            .values()
            .map(|cookie| {
                let raw = cookie["raw_cookie"].as_str().unwrap();
                raw.split(';').next().unwrap().to_owned()
            })
            .collect()
    }

    struct Folder {
        jar: Arc<Jar>,
        _root: tempfile::TempDir,
    }

    impl Folder {
        fn new() -> Self {
            let root = tempfile::tempdir().unwrap();
            Self {
                jar: Jar::new(root.path().join("cookies.json")),
                _root: root,
            }
        }

        fn client(&self, seeded: &[u8]) -> (Arc<dyn CookieFile>, Option<Vec<u8>>) {
            let holder = self.jar.holder(self.jar.reign());
            let kept = holder.open(seeded);
            (holder, kept)
        }

        fn kept(&self) -> Option<Vec<String>> {
            Some(values(&std::fs::read(self.jar.path()).ok()?))
        }
    }

    #[test]
    fn two_clients_of_one_account_keep_the_newest_of_every_cookie() {
        let folder = Folder::new();
        let pasted = jar(&[("LOGIN", "a", 1), ("SAPISID", "s", 1), ("TS", "1", 1)]);
        let (old, kept) = folder.client(&pasted);
        assert_eq!(kept, None);
        let first = jar(&[("LOGIN", "a", 1), ("SAPISID", "s", 1), ("TS", "2", 2)]);
        assert_eq!(old.save(&first).unwrap(), None);
        let (new, kept) = folder.client(&pasted);
        assert_eq!(kept, Some(first));

        let newer = jar(&[("LOGIN", "a", 1), ("SAPISID", "s", 1), ("TS", "3", 3)]);
        assert_eq!(new.save(&newer).unwrap(), None);
        let stale = jar(&[("LOGIN", "b", 4), ("SAPISID", "s", 1), ("TS", "2", 2)]);
        let both = ["LOGIN=b", "SAPISID=s", "TS=3"];
        assert_eq!(values(&old.save(&stale).unwrap().unwrap()), both);
        assert_eq!(folder.kept().unwrap(), both);

        let ahead = jar(&[("LOGIN", "b", 4), ("SAPISID", "s", 1), ("TS", "5", 5)]);
        assert_eq!(old.save(&ahead).unwrap(), None);
        let behind = jar(&[("LOGIN", "a", 1), ("SAPISID", "s", 1), ("TS", "4", 4)]);
        new.save(&behind).unwrap();
        assert_eq!(folder.kept().unwrap(), ["LOGIN=b", "SAPISID=s", "TS=5"]);

        let dropped = jar(&[("SAPISID", "s", 1), ("TS", "5", 5)]);
        old.save(&dropped).unwrap();
        assert_eq!(folder.kept().unwrap(), ["SAPISID=s", "TS=5"]);
        let unaware = jar(&[("LOGIN", "b", 4), ("SAPISID", "s", 1), ("TS", "6", 6)]);
        new.save(&unaware).unwrap();
        assert_eq!(folder.kept().unwrap(), ["SAPISID=s", "TS=6"]);
    }

    #[test]
    fn pasted_cookies_never_replace_renewed_ones() {
        let folder = Folder::new();
        let pasted = |day| jar(&[("SAPISID", "s", day), ("TS", "pasted", day)]);
        let (first, _) = folder.client(&pasted(20));
        let (second, _) = folder.client(&pasted(21));
        first
            .save(&jar(&[("SAPISID", "s", 20), ("TS", "renewed", 9)]))
            .unwrap();
        second
            .save(&jar(&[
                ("PREF", "x", 1),
                ("SAPISID", "s", 21),
                ("TS", "pasted", 21),
            ]))
            .unwrap();
        assert_eq!(
            folder.kept().unwrap(),
            ["PREF=x", "SAPISID=s", "TS=renewed"]
        );
    }

    #[test]
    fn a_client_of_an_account_that_left_writes_nothing() {
        let folder = Folder::new();
        let theirs = jar(&[("SAPISID", "old", 1)]);
        let (old, _) = folder.client(&theirs);
        old.save(&theirs).unwrap();
        folder.jar.empty();
        assert_eq!(old.save(&theirs).unwrap(), None);
        assert_eq!(folder.kept(), None);

        folder.jar.change(|| Ok(())).unwrap();
        let ours = jar(&[("SAPISID", "new", 1)]);
        let (new, kept) = folder.client(&ours);
        assert_eq!(kept, None);
        old.save(&theirs).unwrap();
        new.save(&ours).unwrap();
        old.save(&theirs).unwrap();
        assert_eq!(folder.kept().unwrap(), ["SAPISID=new"]);
    }

    #[test]
    fn a_sign_in_that_cannot_be_stored_leaves_the_last_one_whole() {
        let folder = Folder::new();
        let theirs = jar(&[("SAPISID", "s", 1), ("TS", "1", 1)]);
        let (client, _) = folder.client(&theirs);
        client.save(&theirs).unwrap();
        assert!(folder.jar.change(|| bail!("the disk is full")).is_err());
        assert_eq!(folder.kept().unwrap(), ["SAPISID=s", "TS=1"]);
        client
            .save(&jar(&[("SAPISID", "s", 1), ("TS", "2", 2)]))
            .unwrap();
        assert_eq!(folder.kept().unwrap(), ["SAPISID=s", "TS=2"]);
    }

    #[test]
    fn a_broken_file_is_replaced() {
        let folder = Folder::new();
        std::fs::write(folder.jar.path(), "{").unwrap();
        let ours = jar(&[("SAPISID", "s", 1)]);
        let (client, _) = folder.client(&ours);
        client.save(&ours).unwrap();
        assert_eq!(folder.kept().unwrap(), ["SAPISID=s"]);
    }
}
