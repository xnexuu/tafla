use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Instant;

use anyhow::{Context as _, Result, ensure};
use translate::{Job, Language, Order, Pack, Pair, Priority, detect_song, route};

const USAGE: &str =
    "translate <folder with packs> <text file> <language> [threads] [low|normal] [table|plain]";

fn main() -> Result<()> {
    let arguments = std::env::args().skip(1).collect::<Vec<_>>();
    ensure!(arguments.len() >= 3, USAGE);
    let folder = PathBuf::from(&arguments[0]);
    let text = std::fs::read_to_string(&arguments[1]).context("cannot read the text")?;
    let to = Language::read(&arguments[2]).context("unknown language")?;
    let threads = arguments.get(3).map_or(Ok(1), |count| count.parse())?;
    let priority = match arguments.get(4).map(String::as_str) {
        Some("normal") => Priority::Normal,
        _ => Priority::Low,
    };
    let table = arguments.get(5).is_some_and(|kind| kind == "table");

    let lines = text.lines().map(str::to_owned).collect::<Vec<_>>();
    let start = Instant::now();
    let from = detect_song(&lines).context("cannot tell the language of the text")?;
    let detected = start.elapsed();
    let steps = route(from, to).context("the text is already in that language")?;
    for &step in &steps {
        ensure!(
            Pack::present(&folder, step),
            "there is no whole pack in {}",
            step.folder()
        );
    }

    let before = memory::now();
    let mut loading = Vec::new();
    for &step in &steps {
        let start = Instant::now();
        drop(Pack::load(&folder, step)?);
        loading.push(start.elapsed());
    }

    let (sender, receiver) = mpsc::channel();
    let start = Instant::now();
    let job = Job::start(
        Order {
            folder,
            lines: lines.clone(),
            from,
            to,
            threads,
            priority,
        },
        move |result| _ = sender.send(result),
    )?;
    let translation = receiver
        .recv()?
        .context("cannot translate")?
        .context("the translation was cancelled")?;
    let taken = start.elapsed();
    drop(job);

    for (line, translation) in lines.iter().zip(&translation) {
        let translation = translation.as_deref().unwrap_or_default();
        match table {
            true => println!("| {line} | {translation} |"),
            false => println!("{line}\n    {translation}"),
        }
    }
    let names = steps.iter().map(|step: &Pair| step.folder());
    eprintln!(
        "{from:?} -> {to:?} via {:?}; detected in {detected:.1?}; loading {loading:.1?}; song {taken:.1?} with {threads} threads at {priority:?}; memory before {:.1} MB, highest {:.1} MB, after {:.1} MB",
        names.collect::<Vec<_>>(),
        before.0,
        memory::now().1,
        memory::now().0,
    );
    Ok(())
}

#[cfg(windows)]
mod memory {
    use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows::Win32::System::Threading::GetCurrentProcess;

    pub fn now() -> (f64, f64) {
        let mut counters = PROCESS_MEMORY_COUNTERS::default();
        let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        _ = unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, size) };
        let mb = |bytes: usize| bytes as f64 / 1e6;
        (mb(counters.PagefileUsage), mb(counters.PeakPagefileUsage))
    }
}

#[cfg(not(windows))]
mod memory {
    pub fn now() -> (f64, f64) {
        (0.0, 0.0)
    }
}
