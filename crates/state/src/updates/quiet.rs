use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context as _, Result};
use gpui::App;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use super::Channel;
use super::staged::Staged;
use crate::{CdmState, PlaybackState, SessionState, SoloistState, Sonora, TransferStage};

pub(super) const LULL: Duration = Duration::from_secs(15 * 60);
pub(super) const GLANCE: Duration = Duration::from_secs(60);
const GAP: Duration = Duration::from_secs(5 * 60);
const ARRIVAL: Duration = Duration::from_secs(5 * 60);
pub(super) const SETTLING: Duration = Duration::from_secs(20);
pub(super) const TIDYING: Duration = Duration::from_secs(20);
const RECORD: &str = "quiet-restart.json";
const HASHED_AT_ONCE: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Signs {
    pub window: bool,
    pub playing: bool,
    pub elsewhere: bool,
    pub jam: bool,
    pub session: bool,
    pub download: bool,
    pub copying: bool,
    pub sleep: bool,
    pub signing_in: bool,
    pub dialog: bool,
    pub editing: bool,
}

impl Signs {
    pub fn calm(&self) -> bool {
        *self == Self::default()
    }

    pub fn read(cx: &App) -> Option<Self> {
        let sonora = cx.try_global::<Sonora>()?;
        let playback = sonora.playback.read(cx);
        let devices = sonora.devices.read(cx);
        let listening = sonora.listening.read(cx);
        let transfer = sonora.transfer.read(cx);
        let drm = sonora.drm.read(cx).state();
        Some(Self {
            window: !cx.windows().is_empty(),
            playing: playback.wants_playing()
                || matches!(
                    playback.state(),
                    PlaybackState::Playing | PlaybackState::Loading
                ),
            elsewhere: devices
                .elsewhere()
                .is_some_and(|elsewhere| elsewhere.state.playing)
                || devices.connecting().is_some(),
            jam: devices.jam().is_some() || devices.invite().is_some(),
            session: listening.room().is_some() || listening.asking(),
            download: sonora.downloads.read(cx).remaining().is_some()
                || sonora.scan.read(cx).progress().is_some()
                || matches!(drm, CdmState::Offering),
            copying: copies(
                transfer.stage(),
                transfer.copying(),
                transfer.draft().rows().len(),
            ),
            sleep: playback.sleep().is_some(),
            signing_in: matches!(
                sonora.session.read(cx).state(),
                SessionState::Restoring | SessionState::Authorizing(_)
            ) || sonora.session.read(cx).signing_in()
                || sonora
                    .scrobbling
                    .read(cx)
                    .rows()
                    .iter()
                    .any(|row| row.linking()),
            dialog: sonora.challenges.read(cx).is_open()
                || matches!(sonora.soloist.read(cx).state(), SoloistState::Setup(_))
                || matches!(drm, CdmState::Wanted | CdmState::Offered(_)),
            editing: sonora.settings.read(cx).previews_theme(),
        })
    }
}

fn copies(stage: Option<&TransferStage>, kept: bool, songs: usize) -> bool {
    match stage {
        Some(
            TransferStage::Opening
            | TransferStage::Looking
            | TransferStage::Review
            | TransferStage::Copying,
        ) => true,
        Some(TransferStage::Paused(_)) => !kept && songs > 0,
        _ => false,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Standing {
    pub automatic: bool,
    pub unseen: bool,
    pub tray: bool,
    pub errand: bool,
    pub same_channel: bool,
}

impl Standing {
    pub fn allows(&self) -> bool {
        self.automatic && self.unseen && self.tray && !self.errand && self.same_channel
    }
}

#[derive(Debug, Default)]
pub(super) struct Wait {
    since: Option<Instant>,
    seen: Option<Instant>,
}

impl Wait {
    pub fn reset(&mut self) {
        self.since = None;
    }

    pub fn running(&self) -> bool {
        self.since.is_some()
    }

    pub fn over(&mut self, calm: bool, now: Instant) -> bool {
        let slept = self
            .seen
            .replace(now)
            .is_some_and(|seen| now.saturating_duration_since(seen) > GAP);
        if !calm || slept {
            self.since = None;
            return false;
        }
        let since = *self.since.get_or_insert(now);
        now.saturating_duration_since(since) >= LULL
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Attempt {
    pub version: String,
    pub at: u64,
    #[serde(default)]
    pub landed: bool,
    #[serde(default)]
    pub settled: bool,
    #[serde(default)]
    pub undone: Option<String>,
}

impl Attempt {
    pub fn read(home: &Path) -> Option<Self> {
        let bytes = std::fs::read(home.join(RECORD)).ok()?;
        serde_json::from_slice(&bytes).ok()
    }

    pub fn write(&self, home: &Path) -> Result<()> {
        std::fs::create_dir_all(home).context("cannot make the cache folder")?;
        let bytes = serde_json::to_vec(self).context("cannot write the restart record")?;
        std::fs::write(home.join(RECORD), bytes).context("cannot keep the restart record")
    }

    fn arrives(&self, running: &str, now: SystemTime) -> bool {
        let age = seconds(now).saturating_sub(self.at);
        let meant = self.undone.is_some() || same(&self.version, running);
        meant && !self.landed && age < ARRIVAL.as_secs()
    }
}

#[derive(Debug)]
pub(super) enum Stopped {
    Gone,
    Tried,
    Unsummed,
    Unverified,
    Failed(anyhow::Error),
}

pub(super) fn home() -> Option<PathBuf> {
    Some(dirs::cache_dir()?.join("tafla"))
}

pub(super) fn checked(
    version: &str,
    channel: Channel,
    folder: &Path,
    home: &Path,
) -> Result<Staged, Stopped> {
    let staged = Staged::read_in(folder)
        .filter(|staged| staged.holds(version, channel))
        .ok_or(Stopped::Gone)?;
    if Attempt::read(home).is_some_and(|attempt| attempt.version == version) {
        return Err(Stopped::Tried);
    }
    let (Some(prepared), Some(expected)) = (&staged.prepared, &staged.sha256) else {
        return Err(Stopped::Unsummed);
    };
    match checksum(prepared) {
        Ok(found) if found.eq_ignore_ascii_case(expected) => Ok(staged),
        _ => Err(Stopped::Unverified),
    }
}

pub(super) fn undone(home: &Path, version: &str) -> bool {
    Attempt::read(home)
        .is_some_and(|attempt| attempt.version == version && attempt.undone.is_some())
}

pub(super) fn begin(
    staged: Staged,
    folder: &Path,
    home: &Path,
    now: SystemTime,
    swap: impl FnOnce(&Path) -> Result<()>,
) -> Result<(), Stopped> {
    if Attempt::read(home).is_some_and(|attempt| attempt.version == staged.version) {
        return Err(Stopped::Tried);
    }
    let attempt = Attempt {
        version: staged.version.clone(),
        at: seconds(now),
        landed: false,
        settled: false,
        undone: None,
    };
    attempt.write(home).map_err(Stopped::Failed)?;
    staged.begin_in(folder, swap).map_err(Stopped::Failed)
}

pub(super) fn arrived(home: &Path, running: &str, now: SystemTime) -> bool {
    let Some(attempt) = Attempt::read(home) else {
        return false;
    };
    if attempt.landed {
        return false;
    }
    let arrives = attempt.arrives(running, now);
    if let Some(trouble) = &attempt.undone {
        log::warn!(
            "updates: {} did not start well and {running} is back: {trouble}",
            attempt.version
        );
    } else if !same(&attempt.version, running) {
        log::warn!(
            "updates: the restart into {} did not bring it up",
            attempt.version
        );
    }
    let landed = Attempt {
        landed: true,
        ..attempt
    };
    match landed.write(home) {
        Ok(()) => arrives,
        Err(error) => {
            log::warn!("updates: cannot note the restart: {error:#}");
            false
        }
    }
}

pub(super) fn settle(home: &Path, running: &str) {
    let Some(attempt) = Attempt::read(home) else {
        return;
    };
    if attempt.settled || attempt.undone.is_some() || !same(&attempt.version, running) {
        return;
    }
    let settled = Attempt {
        settled: true,
        ..attempt
    };
    if let Err(error) = settled.write(home) {
        log::warn!("updates: cannot note the good start: {error:#}");
    }
}

pub(super) fn checksum(path: &Path) -> Result<String> {
    let mut file = std::fs::File::open(path).context("cannot open the staged update")?;
    let mut hasher = Sha256::new();
    let mut chunk = vec![0; HASHED_AT_ONCE];
    loop {
        let read = file
            .read(&mut chunk)
            .context("cannot read the staged update")?;
        if read == 0 {
            break;
        }
        hasher.update(&chunk[..read]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

fn same(left: &str, right: &str) -> bool {
    match (super::ordered(left), super::ordered(right)) {
        (Some(left), Some(right)) => left == right,
        _ => left == right,
    }
}

pub(super) fn seconds(moment: SystemTime) -> u64 {
    moment
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;
    use crate::TransferProblem;

    const VERSION: &str = "1.13.0";

    struct Bench {
        root: tempfile::TempDir,
    }

    impl Bench {
        fn new() -> Self {
            Self {
                root: tempfile::tempdir().unwrap(),
            }
        }

        fn folder(&self) -> PathBuf {
            self.root.path().join("updates")
        }

        fn home(&self) -> PathBuf {
            self.root.path().to_path_buf()
        }

        fn stage(&self, sha256: Option<String>) -> Staged {
            self.stage_as(VERSION, sha256)
        }

        fn stage_as(&self, version: &str, sha256: Option<String>) -> Staged {
            let folder = self.folder();
            std::fs::create_dir_all(&folder).unwrap();
            let prepared = folder.join("Tafla-Setup.exe");
            std::fs::write(&prepared, b"the new version").unwrap();
            let staged = Staged {
                version: version.to_owned(),
                channel: Channel::Stable,
                prepared: Some(prepared),
                tried: false,
                sha256,
            };
            staged.write_in(&folder).unwrap();
            staged
        }

        fn stage_verified(&self) -> Staged {
            self.stage(Some(checksum_of(b"the new version")))
        }

        fn checked(&self) -> Result<Staged, Stopped> {
            checked(VERSION, Channel::Stable, &self.folder(), &self.home())
        }

        fn begin(&self, swap: impl FnOnce(&Path) -> Result<()>) -> Result<(), Stopped> {
            begin(
                self.checked().unwrap(),
                &self.folder(),
                &self.home(),
                moment(0),
                swap,
            )
        }
    }

    fn checksum_of(bytes: &[u8]) -> String {
        let sum = Sha256::digest(bytes);
        sum.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    fn moment(seconds: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(1_800_000_000 + seconds)
    }

    fn glances(wait: &mut Wait, calm: bool, from: u64, to: u64) -> Option<u64> {
        static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        let start = *START.get_or_init(Instant::now);
        (from..=to).find(|minute| wait.over(calm, start + GLANCE * *minute as u32))
    }

    fn standing() -> Standing {
        Standing {
            automatic: true,
            unseen: true,
            tray: true,
            errand: false,
            same_channel: true,
        }
    }

    #[test]
    fn every_sign_alone_breaks_the_calm() {
        let calm = Signs::default();
        assert!(calm.calm());
        let alone = [
            Signs {
                window: true,
                ..calm
            },
            Signs {
                playing: true,
                ..calm
            },
            Signs {
                elsewhere: true,
                ..calm
            },
            Signs { jam: true, ..calm },
            Signs {
                session: true,
                ..calm
            },
            Signs {
                download: true,
                ..calm
            },
            Signs {
                copying: true,
                ..calm
            },
            Signs {
                sleep: true,
                ..calm
            },
            Signs {
                signing_in: true,
                ..calm
            },
            Signs {
                dialog: true,
                ..calm
            },
            Signs {
                editing: true,
                ..calm
            },
        ];
        for signs in alone {
            assert!(!signs.calm(), "{signs:?}");
            let mut wait = Wait::default();
            assert_eq!(glances(&mut wait, signs.calm(), 0, 60), None, "{signs:?}");
        }
    }

    #[test]
    fn a_playlist_copy_is_a_sign_while_a_restart_would_lose_or_cut_it() {
        for stage in [
            TransferStage::Opening,
            TransferStage::Looking,
            TransferStage::Review,
            TransferStage::Copying,
        ] {
            assert!(copies(Some(&stage), false, 0), "{stage:?}");
        }
        let paused = TransferStage::Paused(TransferProblem::Offline);
        assert!(copies(Some(&paused), false, 12));
        assert!(!copies(Some(&paused), false, 0));
        assert!(!copies(Some(&paused), true, 12));
        assert!(!copies(Some(&TransferStage::Choosing), false, 0));
        assert!(!copies(None, false, 0));
    }

    #[test]
    fn the_wait_is_a_full_lull_and_any_stir_starts_it_over() {
        let mut wait = Wait::default();
        assert_eq!(glances(&mut wait, true, 0, 14), None);
        assert_eq!(glances(&mut wait, true, 15, 15), Some(15));

        assert_eq!(glances(&mut wait, false, 16, 16), None);
        assert!(!wait.running());
        assert_eq!(glances(&mut wait, true, 17, 40), Some(32));

        wait.reset();
        assert_eq!(glances(&mut wait, true, 33, 60), Some(48));
    }

    #[test]
    fn waking_from_sleep_starts_the_wait_over() {
        let mut wait = Wait::default();
        assert_eq!(glances(&mut wait, true, 0, 10), None);
        assert_eq!(glances(&mut wait, true, 600, 600), None);
        assert_eq!(glances(&mut wait, true, 601, 615), None);
        assert_eq!(glances(&mut wait, true, 616, 616), Some(616));
    }

    #[test]
    fn every_standing_condition_alone_keeps_todays_way() {
        assert!(standing().allows());
        let refused = [
            Standing {
                automatic: false,
                ..standing()
            },
            Standing {
                unseen: false,
                ..standing()
            },
            Standing {
                tray: false,
                ..standing()
            },
            Standing {
                errand: true,
                ..standing()
            },
            Standing {
                same_channel: false,
                ..standing()
            },
        ];
        for standing in refused {
            assert!(!standing.allows(), "{standing:?}");
        }
    }

    #[test]
    fn a_verified_update_is_marked_before_the_swap_runs() {
        let bench = Bench::new();
        bench.stage_verified();
        let seen = Cell::new(None);
        bench
            .begin(|prepared| {
                let attempt = Attempt::read(&bench.home()).unwrap();
                let staged = Staged::read_in(&bench.folder()).unwrap();
                seen.set(Some((attempt.version, attempt.landed, staged.tried)));
                assert!(prepared.ends_with("Tafla-Setup.exe"));
                Ok(())
            })
            .unwrap();
        assert_eq!(seen.take(), Some((VERSION.to_owned(), false, true)));
    }

    #[test]
    fn the_first_major_update_goes_in_over_an_earlier_one_and_lands() {
        const NEXT: &str = "2.0.0";
        let bench = Bench::new();
        let earlier = Attempt {
            version: "1.16.2".to_owned(),
            at: seconds(moment(0)),
            landed: true,
            settled: true,
            undone: None,
        };
        earlier.write(&bench.home()).unwrap();
        bench.stage_as(NEXT, Some(checksum_of(b"the new version")));
        let staged = checked(NEXT, Channel::Stable, &bench.folder(), &bench.home()).unwrap();
        let installed = Cell::new(false);
        let swap = |prepared: &Path| {
            installed.set(std::fs::read(prepared)? == b"the new version");
            Ok(())
        };
        begin(staged, &bench.folder(), &bench.home(), moment(60), swap).unwrap();
        assert!(installed.get());

        assert!(arrived(&bench.home(), NEXT, moment(90)));
        settle(&bench.home(), NEXT);
        let attempt = Attempt::read(&bench.home()).unwrap();
        assert_eq!(attempt.version, NEXT);
        assert!(attempt.landed && attempt.settled);
        assert!(!undone(&bench.home(), NEXT));
    }

    #[test]
    fn a_version_is_tried_once() {
        let bench = Bench::new();
        bench.stage_verified();
        bench.begin(|_| Ok(())).unwrap();
        assert!(matches!(bench.checked(), Err(Stopped::Gone)));

        bench.stage_verified();
        assert!(matches!(bench.checked(), Err(Stopped::Tried)));

        let staged = Staged::read_in(&bench.folder()).unwrap();
        let swapped = Cell::new(false);
        let again = begin(staged, &bench.folder(), &bench.home(), moment(60), |_| {
            swapped.set(true);
            Ok(())
        });
        assert!(matches!(again, Err(Stopped::Tried)));
        assert!(!swapped.get());
    }

    #[test]
    fn another_version_gets_its_own_try() {
        let bench = Bench::new();
        bench.stage_verified();
        bench.begin(|_| Ok(())).unwrap();
        let next = Staged {
            version: "1.13.1".to_owned(),
            ..bench.stage_verified()
        };
        next.write_in(&bench.folder()).unwrap();
        let staged = checked("1.13.1", Channel::Stable, &bench.folder(), &bench.home());
        assert_eq!(staged.unwrap().version, "1.13.1");
    }

    #[test]
    fn a_file_that_fails_its_checksum_is_never_run() {
        let bench = Bench::new();
        let staged = bench.stage_verified();
        std::fs::write(staged.prepared.unwrap(), b"something else").unwrap();
        assert!(matches!(bench.checked(), Err(Stopped::Unverified)));
        assert_eq!(Attempt::read(&bench.home()), None);
    }

    #[test]
    fn an_update_staged_without_a_checksum_or_a_missing_file_is_never_run() {
        let bench = Bench::new();
        bench.stage(None);
        assert!(matches!(bench.checked(), Err(Stopped::Unsummed)));

        let staged = bench.stage_verified();
        std::fs::remove_file(staged.prepared.unwrap()).unwrap();
        assert!(matches!(bench.checked(), Err(Stopped::Unverified)));
    }

    #[test]
    fn an_update_that_is_gone_or_meant_for_another_channel_is_left() {
        let bench = Bench::new();
        assert!(matches!(bench.checked(), Err(Stopped::Gone)));
        bench.stage_verified();
        let other = checked(VERSION, Channel::Nightly, &bench.folder(), &bench.home());
        assert!(matches!(other, Err(Stopped::Gone)));
    }

    #[test]
    fn a_swap_that_fails_is_not_tried_again() {
        let bench = Bench::new();
        bench.stage_verified();
        let failed = bench.begin(|_| anyhow::bail!("cannot start the installer"));
        assert!(matches!(failed, Err(Stopped::Failed(_))));
        assert!(Staged::read_in(&bench.folder()).unwrap().tried);
        assert!(matches!(bench.checked(), Err(Stopped::Gone)));
        bench.stage_verified();
        assert!(matches!(bench.checked(), Err(Stopped::Tried)));
    }

    #[test]
    fn the_new_version_returns_to_the_tray_once() {
        let bench = Bench::new();
        bench.stage_verified();
        bench.begin(|_| Ok(())).unwrap();
        assert!(arrived(&bench.home(), VERSION, moment(30)));
        assert!(!arrived(&bench.home(), VERSION, moment(40)));
        assert!(Attempt::read(&bench.home()).unwrap().landed);
    }

    #[test]
    fn the_old_version_coming_back_opens_as_usual_and_stays_put() {
        let bench = Bench::new();
        bench.stage_verified();
        bench.begin(|_| Ok(())).unwrap();
        assert!(!arrived(&bench.home(), "1.12.0", moment(30)));
        assert!(!arrived(&bench.home(), "1.12.0", moment(40)));
        bench.stage_verified();
        assert!(matches!(bench.checked(), Err(Stopped::Tried)));
    }

    #[test]
    fn the_same_version_written_another_way_still_counts_as_arrived() {
        let bench = Bench::new();
        bench.stage_verified();
        bench.begin(|_| Ok(())).unwrap();
        assert!(arrived(&bench.home(), " 1.13.0+build.7", moment(30)));
        assert!(same("0.44.2-nightly.20261026", "0.44.2-nightly.20261026"));
        assert!(!same("0.44.2-nightly.20261026", "0.44.2-nightly.20261027"));
        assert!(!same("1.9.0", "1.10.0"));
    }

    #[test]
    fn a_good_start_is_noted_only_for_the_version_that_was_put_in() {
        let bench = Bench::new();
        settle(&bench.home(), VERSION);
        assert_eq!(Attempt::read(&bench.home()), None);
        bench.stage_verified();
        bench.begin(|_| Ok(())).unwrap();
        settle(&bench.home(), "1.12.0");
        assert!(!Attempt::read(&bench.home()).unwrap().settled);
        settle(&bench.home(), VERSION);
        assert!(Attempt::read(&bench.home()).unwrap().settled);
    }

    #[test]
    fn a_version_put_back_returns_to_the_tray_once_and_the_bad_one_is_not_tried_again() {
        let bench = Bench::new();
        bench.stage_verified();
        bench.begin(|_| Ok(())).unwrap();
        let undone = Attempt {
            undone: Some("the new version never came up".to_owned()),
            ..Attempt::read(&bench.home()).unwrap()
        };
        undone.write(&bench.home()).unwrap();
        assert!(arrived(&bench.home(), "1.12.0", moment(30)));
        assert!(!arrived(&bench.home(), "1.12.0", moment(40)));
        settle(&bench.home(), VERSION);
        assert!(!Attempt::read(&bench.home()).unwrap().settled);
        bench.stage_verified();
        assert!(matches!(bench.checked(), Err(Stopped::Tried)));
    }

    #[test]
    fn only_a_version_that_was_put_back_is_refused_by_later_starts() {
        let bench = Bench::new();
        assert!(!undone(&bench.home(), VERSION));
        bench.stage_verified();
        bench.begin(|_| Ok(())).unwrap();
        assert!(!undone(&bench.home(), VERSION));
        let attempt = Attempt {
            undone: Some("the new version never came up".to_owned()),
            ..Attempt::read(&bench.home()).unwrap()
        };
        attempt.write(&bench.home()).unwrap();
        assert!(undone(&bench.home(), VERSION));
        assert!(!undone(&bench.home(), "1.13.1"));
        arrived(&bench.home(), "1.12.0", moment(30));
        assert!(undone(&bench.home(), VERSION));
    }

    #[test]
    fn a_late_or_unrecorded_start_opens_as_usual() {
        let bench = Bench::new();
        assert!(!arrived(&bench.home(), VERSION, moment(0)));
        bench.stage_verified();
        bench.begin(|_| Ok(())).unwrap();
        assert!(!arrived(
            &bench.home(),
            VERSION,
            moment(ARRIVAL.as_secs() + 1)
        ));
    }

    #[test]
    fn a_manifest_from_an_older_version_still_reads() {
        let old = br#"{"version":"1.13.0","channel":"stable","prepared":"C:\\x\\Tafla-Setup.exe","tried":false}"#;
        let staged: Staged = serde_json::from_slice(old).unwrap();
        assert_eq!(staged.sha256, None);
        assert!(staged.holds(VERSION, Channel::Stable));
    }
}
