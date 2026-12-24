#![cfg_attr(not(target_os = "windows"), allow(dead_code))]

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::SystemTime;

use anyhow::{Context as _, Result};

use super::install::discard;
use super::quiet::{Attempt, seconds};

const TEND: &str = "--tend-update";
const FOLDER: &str = "guard";
const KEEPER: &str = "tafla-update.exe";
const BUILD: &str = "sonora-build.json";
const LEAVING: u32 = 120;
const INSTALLING: u32 = 1200;
const STARTING: u32 = 360;
const RELEASING: u32 = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    Settled,
    Undone,
    Left,
}

trait Hands {
    type Run;

    fn install(&mut self) -> Result<Self::Run>;
    fn start(&mut self) -> Result<Self::Run>;
    fn over(&mut self, run: &mut Self::Run) -> Option<bool>;
    fn end(&mut self, run: Self::Run);
    fn free(&mut self) -> bool;
    fn rest(&mut self);
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Job {
    app: PathBuf,
    kept: PathBuf,
    home: PathBuf,
    prepared: PathBuf,
    version: String,
}

pub(super) fn folder(home: &Path) -> PathBuf {
    home.join(FOLDER)
}

fn keep(app: &Path, kept: &Path) -> Result<()> {
    discard(kept);
    let copied = (|| {
        std::fs::create_dir_all(kept).context("cannot make a place for the running version")?;
        let size = std::fs::metadata(app)
            .context("cannot read the running version")?
            .len();
        let copied =
            std::fs::copy(app, kept.join(KEEPER)).context("cannot keep the running version")?;
        anyhow::ensure!(copied == size, "the running version was not kept whole");
        let build = app.with_file_name(BUILD);
        if build.exists() {
            std::fs::copy(build, kept.join(BUILD)).context("cannot keep the running build")?;
        }
        Ok(())
    })();
    copied.inspect_err(|_| discard(kept))
}

fn put_back(kept: &Path, app: &Path) -> Result<()> {
    let place = |from: PathBuf, to: PathBuf| -> Result<()> {
        let draft = to.with_extension("back");
        std::fs::copy(from, &draft).context("cannot copy the earlier version back")?;
        std::fs::rename(&draft, to)
            .inspect_err(|_| discard(&draft))
            .context("cannot put the earlier version back")
    };
    place(kept.join(KEEPER), app.to_path_buf())?;
    let build = app.with_file_name(BUILD);
    match kept.join(BUILD) {
        kept if kept.exists() => place(kept, build),
        _ => {
            discard(&build);
            Ok(())
        }
    }
}

fn wait<H: Hands>(hands: &mut H, beats: u32, mut done: impl FnMut(&mut H) -> bool) -> bool {
    for _ in 0..beats {
        if done(hands) {
            return true;
        }
        hands.rest();
    }
    false
}

fn tend<H: Hands>(job: &Job, hands: &mut H) -> Outcome {
    if !wait(hands, LEAVING, H::free) {
        return Outcome::Left;
    }
    let trouble = match installs(hands) {
        Ok(()) => match settles(job, hands) {
            Ok(()) => return Outcome::Settled,
            Err(trouble) => trouble,
        },
        Err(trouble) => trouble,
    };
    if !wait(hands, RELEASING, H::free) {
        return Outcome::Left;
    }
    let trouble = match put_back(&job.kept, &job.app) {
        Ok(()) => trouble,
        Err(error) => trouble.context(format!("{error:#}")),
    };
    let undone = Attempt {
        version: job.version.clone(),
        at: seconds(SystemTime::now()),
        landed: false,
        settled: false,
        undone: Some(format!("{trouble:#}")),
    };
    undone.write(&job.home).ok();
    hands.start().ok();
    Outcome::Undone
}

fn installs<H: Hands>(hands: &mut H) -> Result<()> {
    let mut run = hands.install()?;
    let mut done = None;
    wait(hands, INSTALLING, |hands| {
        done = hands.over(&mut run);
        done.is_some()
    });
    match done {
        Some(true) => Ok(()),
        Some(false) => anyhow::bail!("the installer failed"),
        None => {
            hands.end(run);
            anyhow::bail!("the installer never finished")
        }
    }
}

fn settles<H: Hands>(job: &Job, hands: &mut H) -> Result<()> {
    if let Some(attempt) = Attempt::read(&job.home) {
        let at = seconds(SystemTime::now());
        Attempt { at, ..attempt }.write(&job.home).ok();
    }
    let mut run = hands.start()?;
    let mut done = None;
    wait(hands, STARTING, |hands| {
        if Attempt::read(&job.home).is_some_and(|attempt| attempt.settled) {
            done = Some(true);
        } else if let Some(well) = hands.over(&mut run) {
            let left = well && Attempt::read(&job.home).is_some_and(|attempt| attempt.landed);
            done = Some(left || !wait(hands, RELEASING, H::free));
        }
        done.is_some()
    });
    match done {
        Some(true) => Ok(()),
        Some(false) => anyhow::bail!("the new version quit as it started"),
        None => {
            hands.end(run);
            anyhow::bail!("the new version never came up")
        }
    }
}

fn job(mut args: impl Iterator<Item = OsString>, keeper: &Path) -> Option<Job> {
    args.next()?;
    if args.next()? != TEND {
        return None;
    }
    let kept = keeper.parent()?.to_path_buf();
    Some(Job {
        home: kept.parent()?.to_path_buf(),
        kept,
        app: args.next()?.into(),
        prepared: args.next()?.into(),
        version: args.next()?.into_string().ok()?,
    })
}

pub fn tended() -> Option<ExitCode> {
    if std::env::args_os().nth(1)? != TEND {
        return None;
    }
    #[cfg(target_os = "windows")]
    if let Some(job) = std::env::current_exe()
        .ok()
        .and_then(|keeper| job(std::env::args_os(), &keeper))
    {
        return Some(match tend(&job, &mut windows::Real::new(&job)) {
            Outcome::Settled => ExitCode::SUCCESS,
            Outcome::Undone | Outcome::Left => ExitCode::FAILURE,
        });
    }
    Some(ExitCode::FAILURE)
}

#[cfg(target_os = "windows")]
pub(super) use windows::post;

#[cfg(target_os = "windows")]
mod windows {
    use std::os::windows::process::CommandExt as _;
    use std::process::{Child, Command, Stdio};
    use std::time::Duration;

    use windows_sys::Win32::System::Diagnostics::Debug::{
        SEM_FAILCRITICALERRORS, SEM_NOOPENFILEERRORBOX, SetErrorMode,
    };

    use super::super::install::installer;
    use super::*;

    const BEAT: Duration = Duration::from_millis(500);
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    pub(in super::super) fn post(home: &Path, prepared: &Path, version: &str) -> Result<()> {
        let app = std::env::current_exe().context("cannot find the running version")?;
        let kept = folder(home);
        keep(&app, &kept)?;
        let mut command = Command::new(kept.join(KEEPER));
        command.arg(TEND).arg(&app).arg(prepared).arg(version);
        spawn(command, &app)
            .context("cannot start the update")
            .inspect_err(|_| discard(&kept))?;
        Ok(())
    }

    fn spawn(mut command: Command, app: &Path) -> Result<Child> {
        if let Some(folder) = app.parent() {
            command.current_dir(folder);
        }
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(Into::into)
    }

    pub(super) struct Real<'a> {
        job: &'a Job,
    }

    impl<'a> Real<'a> {
        pub fn new(job: &'a Job) -> Self {
            unsafe { SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOOPENFILEERRORBOX) };
            Self { job }
        }
    }

    impl Hands for Real<'_> {
        type Run = Child;

        fn install(&mut self) -> Result<Child> {
            spawn(installer(&self.job.prepared, true, false), &self.job.app)
                .context("cannot start the installer")
        }

        fn start(&mut self) -> Result<Child> {
            spawn(Command::new(&self.job.app), &self.job.app)
                .context("cannot start the new version")
        }

        fn over(&mut self, run: &mut Child) -> Option<bool> {
            match run.try_wait() {
                Ok(None) => None,
                Ok(Some(status)) => Some(status.success()),
                Err(_) => Some(false),
            }
        }

        fn end(&mut self, mut run: Child) {
            let system = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
            Command::new(Path::new(&system).join(r"System32\taskkill.exe"))
                .args(["/T", "/F", "/PID", &run.id().to_string()])
                .creation_flags(CREATE_NO_WINDOW)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .ok();
            run.kill().ok();
            run.wait().ok();
        }

        fn free(&mut self) -> bool {
            free(&self.job.app)
        }

        fn rest(&mut self) {
            std::thread::sleep(BEAT);
        }
    }

    pub(super) fn free(app: &Path) -> bool {
        match std::fs::OpenOptions::new().write(true).open(app) {
            Ok(_) => true,
            Err(error) => error.kind() == std::io::ErrorKind::NotFound,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VERSION: &str = "1.13.0";

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Install {
        Good,
        FailsBefore,
        FailsAfter,
        LosesTheProgram,
        Missing,
        Hangs,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Start {
        Settles,
        Crashes,
        QuitsClean,
        QuitByHand,
        Unstartable,
        Hangs,
        HandsOver,
    }

    struct Bench {
        root: tempfile::TempDir,
        install: Install,
        start: Start,
        starts: Vec<Vec<u8>>,
        ended: usize,
        held: bool,
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Run {
        Installer,
        App,
    }

    impl Bench {
        fn new(install: Install, start: Start) -> Self {
            let bench = Self {
                root: tempfile::tempdir().unwrap(),
                install,
                start,
                starts: Vec::new(),
                ended: 0,
                held: false,
            };
            std::fs::create_dir_all(bench.app().parent().unwrap()).unwrap();
            std::fs::write(bench.app(), b"old").unwrap();
            std::fs::write(bench.build(), b"old build").unwrap();
            keep(&bench.app(), &bench.job().kept).unwrap();
            attempt().write(&bench.job().home).unwrap();
            bench
        }

        fn app(&self) -> PathBuf {
            self.root.path().join("app").join("tafla.exe")
        }

        fn build(&self) -> PathBuf {
            self.app().with_file_name(BUILD)
        }

        fn job(&self) -> Job {
            let home = self.root.path().join("home");
            Job {
                app: self.app(),
                kept: folder(&home),
                home,
                prepared: self.root.path().join("Tafla-Setup.exe"),
                version: VERSION.to_owned(),
            }
        }

        fn note(&self, change: impl FnOnce(&mut Attempt)) {
            let home = self.job().home;
            let mut attempt = Attempt::read(&home).unwrap();
            change(&mut attempt);
            attempt.write(&home).unwrap();
        }

        fn tend(&mut self) -> Outcome {
            let job = self.job();
            tend(&job, self)
        }

        fn is_back(&self) -> bool {
            std::fs::read(self.app()).unwrap() == b"old"
                && std::fs::read(self.build()).unwrap() == b"old build"
                && self.starts.last().is_some_and(|started| started == b"old")
                && Attempt::read(&self.job().home).unwrap().undone.is_some()
        }
    }

    impl Hands for Bench {
        type Run = Run;

        fn install(&mut self) -> Result<Run> {
            match self.install {
                Install::Missing => anyhow::bail!("cannot start the installer"),
                Install::FailsBefore => std::fs::remove_file(self.build())?,
                Install::LosesTheProgram => std::fs::remove_file(self.app())?,
                Install::Good | Install::FailsAfter | Install::Hangs => {
                    std::fs::write(self.app(), b"new")?;
                    std::fs::write(self.build(), b"new build")?;
                }
            }
            Ok(Run::Installer)
        }

        fn start(&mut self) -> Result<Run> {
            let program = std::fs::read(self.app()).unwrap_or_default();
            self.starts.push(program.clone());
            if program == b"new" {
                match self.start {
                    Start::Unstartable => anyhow::bail!("cannot start the new version"),
                    Start::Settles => self.note(|attempt| attempt.settled = true),
                    Start::QuitByHand => self.note(|attempt| attempt.landed = true),
                    Start::HandsOver => self.held = true,
                    Start::Crashes | Start::QuitsClean | Start::Hangs => {}
                }
            }
            Ok(Run::App)
        }

        fn over(&mut self, run: &mut Run) -> Option<bool> {
            match (run, self.install, self.start) {
                (Run::Installer, Install::Hangs, _) => None,
                (Run::Installer, install, _) => Some(install == Install::Good),
                (Run::App, _, Start::Hangs) => None,
                (Run::App, _, start) => Some(start != Start::Crashes),
            }
        }

        fn end(&mut self, _run: Run) {
            self.ended += 1;
        }

        fn free(&mut self) -> bool {
            !self.held
        }

        fn rest(&mut self) {}
    }

    fn attempt() -> Attempt {
        Attempt {
            version: VERSION.to_owned(),
            at: 0,
            landed: false,
            settled: false,
            undone: None,
        }
    }

    #[test]
    fn a_new_version_that_settles_stays() {
        let mut bench = Bench::new(Install::Good, Start::Settles);
        assert_eq!(bench.tend(), Outcome::Settled);
        assert_eq!(bench.starts, [b"new"]);
        assert_eq!(std::fs::read(bench.app()).unwrap(), b"new");
        assert!(Attempt::read(&bench.job().home).unwrap().at > 0);
    }

    #[test]
    fn every_failed_install_brings_the_earlier_version_back() {
        for install in [
            Install::FailsBefore,
            Install::FailsAfter,
            Install::LosesTheProgram,
            Install::Missing,
            Install::Hangs,
        ] {
            let mut bench = Bench::new(install, Start::Settles);
            assert_eq!(bench.tend(), Outcome::Undone, "{install:?}");
            assert!(bench.is_back(), "{install:?}");
            assert_eq!(bench.starts.len(), 1, "{install:?}");
            assert_eq!(bench.ended, usize::from(install == Install::Hangs));
        }
    }

    #[test]
    fn every_failed_start_brings_the_earlier_version_back() {
        for start in [
            Start::Crashes,
            Start::QuitsClean,
            Start::Unstartable,
            Start::Hangs,
        ] {
            let mut bench = Bench::new(Install::Good, start);
            assert_eq!(bench.tend(), Outcome::Undone, "{start:?}");
            assert!(bench.is_back(), "{start:?}");
            assert_eq!(bench.starts, [b"new", b"old"], "{start:?}");
            assert_eq!(bench.ended, usize::from(start == Start::Hangs));
        }
    }

    #[test]
    fn a_new_version_the_listener_quit_or_already_runs_stays() {
        for start in [Start::QuitByHand, Start::HandsOver] {
            let mut bench = Bench::new(Install::Good, start);
            assert_eq!(bench.tend(), Outcome::Settled, "{start:?}");
            assert_eq!(bench.starts, [b"new"], "{start:?}");
        }
    }

    #[test]
    fn a_running_program_is_never_replaced() {
        let mut bench = Bench::new(Install::Good, Start::Settles);
        bench.held = true;
        assert_eq!(bench.tend(), Outcome::Left);
        assert!(bench.starts.is_empty());
        assert_eq!(std::fs::read(bench.app()).unwrap(), b"old");
    }

    #[test]
    fn a_version_without_build_notes_comes_back_without_them() {
        let bench = Bench::new(Install::Good, Start::Settles);
        std::fs::remove_file(bench.build()).unwrap();
        keep(&bench.app(), &bench.job().kept).unwrap();
        std::fs::write(bench.app(), b"new").unwrap();
        std::fs::write(bench.build(), b"new build").unwrap();
        put_back(&bench.job().kept, &bench.app()).unwrap();
        assert_eq!(std::fs::read(bench.app()).unwrap(), b"old");
        assert!(!bench.build().exists());
    }

    #[test]
    fn a_version_that_cannot_be_kept_leaves_nothing_behind() {
        let root = tempfile::tempdir().unwrap();
        let kept = root.path().join("guard");
        assert!(keep(&root.path().join("gone.exe"), &kept).is_err());
        assert!(!kept.exists());
    }

    #[test]
    fn only_a_full_order_is_followed() {
        let root = tempfile::tempdir().unwrap();
        let keeper = root.path().join("guard").join(KEEPER);
        let order = |words: &[&str]| job(words.iter().map(OsString::from), &keeper);
        assert_eq!(order(&["x", "song.mp3", "b", "c", "d"]), None);
        assert_eq!(order(&["x", TEND, "app", "setup"]), None);
        let job = order(&["x", TEND, "app", "setup", VERSION]).unwrap();
        assert_eq!(job.home, root.path());
        assert_eq!(job.kept, folder(root.path()));
        assert_eq!(job.version, VERSION);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn a_file_that_is_no_program_fails_without_a_question_on_the_screen() {
        let bench = Bench::new(Install::Good, Start::Settles);
        std::fs::write(bench.app(), b"this is not a program").unwrap();
        let job = bench.job();
        assert!(windows::Real::new(&job).start().is_err());
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn a_running_program_is_not_free() {
        let system = std::env::var_os("SystemRoot").unwrap();
        let root = tempfile::tempdir().unwrap();
        let program = root.path().join("waits.exe");
        std::fs::copy(Path::new(&system).join(r"System32\ping.exe"), &program).unwrap();
        assert!(windows::free(&program));
        let mut running = std::process::Command::new(&program)
            .args(["-n", "30", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let held = !windows::free(&program);
        running.kill().unwrap();
        running.wait().unwrap();
        assert!(held);
        assert!(windows::free(&root.path().join("gone.exe")));
    }
}
