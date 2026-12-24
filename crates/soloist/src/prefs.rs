//! Writes the audio preferences Soloist reads at startup.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context as _, Result};

use music::{Quality, Transition, Tuning};

const CROSSFADE: &str = "audio.crossfade_v2";
const CROSSFADE_TIME: &str = "audio.crossfade.time_v2";
const CROSSFADE_MOVED: &str = "audio.crossfade_migrated_to_ps";
const AUTOMIX: &str = "audio.automix";
const NORMALISE: &str = "audio.normalize_v2";
const GAPLESS: &str = "audio.gapless_v2";
/// Quality settings and the flag that enables a separate unmetered level.
const LEVEL: &str = "audio.play_bitrate_enumeration";
const LEVEL_UNMETERED: &str = "audio.play_bitrate_non_metered_enumeration";
const LEVEL_MIGRATED: &str = "audio.play_bitrate_non_metered_migrated";

/// Updates shared and per-account settings, preserving other lines. Blocks on disk I/O.
pub(crate) fn write(data: &Path, tuning: &Tuning) -> Result<()> {
    for store in stores(data) {
        // Leave unreadable preference files untouched.
        let kept = match std::fs::read_to_string(&store) {
            Ok(kept) => kept,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(error) => {
                return Err(error).with_context(|| format!("cannot read {}", store.display()));
            }
        };
        let folder = store.parent().context("the settings store has no folder")?;
        std::fs::create_dir_all(folder)
            .with_context(|| format!("cannot create {}", folder.display()))?;
        let mut part = tempfile::NamedTempFile::new_in(folder)
            .with_context(|| format!("cannot stage {}", store.display()))?;
        part.write_all(merged(&kept, tuning).as_bytes())
            .with_context(|| format!("cannot write {}", store.display()))?;
        part.persist(&store)
            .map_err(std::io::Error::from)
            .with_context(|| format!("cannot replace {}", store.display()))?;
    }
    Ok(())
}

fn merged(kept: &str, tuning: &Tuning) -> String {
    let level = level(tuning.ask.quality).to_string();
    let fade = tuning.transition.fade();
    let faded_before = kept.lines().any(|line| line == format!("{CROSSFADE}=true"));
    let mut ours = vec![
        (CROSSFADE, fade.is_some().to_string()),
        (NORMALISE, tuning.normalisation.to_string()),
        (GAPLESS, tuning.gapless.to_string()),
        (LEVEL, level.clone()),
        (LEVEL_UNMETERED, level),
        (LEVEL_MIGRATED, "true".to_owned()),
        (AUTOMIX, tuning.transition.mixes().to_string()),
    ];
    if let Some(fade) = fade {
        ours.push((CROSSFADE_TIME, milliseconds(fade).to_string()));
    }
    if fade.is_some() || faded_before {
        ours.push((CROSSFADE_MOVED, "false".to_owned()));
    }
    let managed = |key: &str| key == CROSSFADE_TIME || ours.iter().any(|(ours, _)| *ours == key);
    let mut lines: Vec<String> = kept
        .lines()
        .filter(|line| !managed(line.split('=').next().unwrap_or_default()))
        .map(str::to_owned)
        .collect();
    lines.extend(ours.iter().map(|(key, value)| format!("{key}={value}")));
    lines.join("\n") + "\n"
}

fn milliseconds(fade: Duration) -> u64 {
    let (least, most) = Transition::SECONDS;
    fade.as_secs().clamp(least.into(), most.into()) * 1_000
}

/// Shared and per-account preference files.
fn stores(data: &Path) -> Vec<PathBuf> {
    let settings = data.join("settings");
    let mut stores = vec![settings.join("prefs")];
    if let Ok(users) = std::fs::read_dir(settings.join("Users")) {
        stores.extend(
            users
                .flatten()
                .map(|user| user.path())
                .filter(|user| user.is_dir())
                .map(|user| user.join("prefs")),
        );
    }
    stores
}

/// Maps quality to the Soloist preference values.
fn level(quality: Quality) -> u8 {
    match quality.within(super::QUALITIES) {
        Quality::HiRes | Quality::Lossless => 5,
        Quality::High => 4,
        Quality::Normal => 3,
        Quality::Low => 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ACCOUNT: &str = "storage.size=512\naudio.crossfade_migrated_to_ps=true\n";

    fn tuning(transition: Transition) -> Tuning {
        Tuning {
            transition,
            gapless: true,
            ..Tuning::default()
        }
    }

    fn value<'a>(prefs: &'a str, key: &str) -> Vec<&'a str> {
        prefs
            .lines()
            .filter_map(|line| line.strip_prefix(key)?.strip_prefix('='))
            .collect()
    }

    #[test]
    fn a_crossfade_is_written_in_milliseconds_and_moved_to_the_account_again() {
        let prefs = merged(
            ACCOUNT,
            &tuning(Transition::Crossfade(Duration::from_secs(7))),
        );
        assert_eq!(value(&prefs, CROSSFADE), ["true"]);
        assert_eq!(value(&prefs, CROSSFADE_TIME), ["7000"]);
        assert_eq!(value(&prefs, CROSSFADE_MOVED), ["false"]);
        assert_eq!(value(&prefs, AUTOMIX), ["false"]);
        assert_eq!(value(&prefs, "storage.size"), ["512"]);
    }

    #[test]
    fn a_dj_mix_turns_on_automix_and_keeps_the_fade() {
        let prefs = merged(ACCOUNT, &tuning(Transition::Mix(Duration::from_secs(5))));
        assert_eq!(value(&prefs, AUTOMIX), ["true"]);
        assert_eq!(value(&prefs, CROSSFADE), ["true"]);
        assert_eq!(value(&prefs, CROSSFADE_TIME), ["5000"]);
    }

    #[test]
    fn turning_it_off_is_carried_over_once_and_never_before() {
        let never = merged(ACCOUNT, &tuning(Transition::Off));
        assert_eq!(value(&never, CROSSFADE), ["false"]);
        assert_eq!(value(&never, CROSSFADE_MOVED), ["true"]);
        assert!(value(&never, CROSSFADE_TIME).is_empty());

        let on = merged(
            ACCOUNT,
            &tuning(Transition::Crossfade(Duration::from_secs(3))),
        );
        let taken = on.replace(
            "audio.crossfade_migrated_to_ps=false",
            "audio.crossfade_migrated_to_ps=true",
        );
        let off = merged(&taken, &tuning(Transition::Off));
        assert_eq!(value(&off, CROSSFADE), ["false"]);
        assert_eq!(value(&off, CROSSFADE_MOVED), ["false"]);
        assert!(value(&off, CROSSFADE_TIME).is_empty());
    }
}
