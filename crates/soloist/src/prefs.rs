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
const CARRIED: &str = "tafla-crossfade";
const NO_FADE: &str = "off";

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
        let record = folder.join(CARRIED);
        let carried = std::fs::read_to_string(&record).ok();
        let mut part = tempfile::NamedTempFile::new_in(folder)
            .with_context(|| format!("cannot stage {}", store.display()))?;
        part.write_all(merged(&kept, tuning, carried.as_deref()).as_bytes())
            .with_context(|| format!("cannot write {}", store.display()))?;
        part.persist(&store)
            .map_err(std::io::Error::from)
            .with_context(|| format!("cannot replace {}", store.display()))?;
        let carries = carries(tuning.transition);
        if carried.as_ref() != Some(&carries) {
            std::fs::write(&record, carries)
                .with_context(|| format!("cannot write {}", record.display()))?;
        }
    }
    Ok(())
}

fn carries(transition: Transition) -> String {
    transition
        .fade()
        .map_or_else(|| NO_FADE.to_owned(), |fade| milliseconds(fade).to_string())
}

fn holds(kept: &str, key: &str, value: &str) -> bool {
    kept.lines()
        .any(|line| line.split_once('=') == Some((key, value)))
}

fn merged(kept: &str, tuning: &Tuning, carried: Option<&str>) -> String {
    let level = level(tuning.ask.quality).to_string();
    let fade = tuning.transition.fade();
    let carries = carries(tuning.transition);
    let changed = match carried {
        Some(carried) => carried != carries,
        None => {
            fade.is_some()
                && !(holds(kept, CROSSFADE, "true") && holds(kept, CROSSFADE_TIME, &carries))
        }
    };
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
    if changed {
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
    fn a_crossfade_is_written_in_milliseconds_and_moved_to_the_account() {
        let prefs = merged(
            ACCOUNT,
            &tuning(Transition::Crossfade(Duration::from_secs(7))),
            None,
        );
        assert_eq!(value(&prefs, CROSSFADE), ["true"]);
        assert_eq!(value(&prefs, CROSSFADE_TIME), ["7000"]);
        assert_eq!(value(&prefs, CROSSFADE_MOVED), ["false"]);
        assert_eq!(value(&prefs, AUTOMIX), ["false"]);
        assert_eq!(value(&prefs, "storage.size"), ["512"]);
    }

    #[test]
    fn a_dj_mix_turns_on_automix_and_keeps_the_fade() {
        let prefs = merged(
            ACCOUNT,
            &tuning(Transition::Mix(Duration::from_secs(5))),
            None,
        );
        assert_eq!(value(&prefs, AUTOMIX), ["true"]);
        assert_eq!(value(&prefs, CROSSFADE), ["true"]);
        assert_eq!(value(&prefs, CROSSFADE_TIME), ["5000"]);
    }

    #[test]
    fn only_a_changed_fade_is_carried_over_to_the_account() {
        let secs = Duration::from_secs;
        let data = tempfile::tempdir().unwrap();
        let user = data.path().join("settings/Users/someone");
        std::fs::create_dir_all(&user).unwrap();
        let store = user.join("prefs");
        let account = |fades: bool| {
            format!("{CROSSFADE}={fades}\n{CROSSFADE_TIME}=8000\n{CROSSFADE_MOVED}=true\n")
        };
        for (step, fades, transition, carried) in [
            ("off before", true, Transition::Off, false),
            ("still off", true, Transition::Off, false),
            ("picked", true, Transition::Crossfade(secs(6)), true),
            ("started again", true, Transition::Crossfade(secs(6)), false),
            (
                "turned off in Spotify",
                false,
                Transition::Crossfade(secs(6)),
                false,
            ),
            ("as long a mix", false, Transition::Mix(secs(6)), false),
            ("longer", false, Transition::Mix(secs(9)), true),
            ("turned off", true, Transition::Off, true),
            ("left off", true, Transition::Off, false),
        ] {
            std::fs::write(&store, account(fades)).unwrap();
            write(data.path(), &tuning(transition)).unwrap();
            let prefs = std::fs::read_to_string(&store).unwrap();
            let moved = match carried {
                true => "false",
                false => "true",
            };
            assert_eq!(value(&prefs, CROSSFADE_MOVED), [moved], "{step}");
            let fades = transition.fade().is_some().to_string();
            assert_eq!(value(&prefs, CROSSFADE), [fades], "{step}");
        }
    }

    #[test]
    fn a_fade_an_earlier_version_carried_over_is_not_carried_again() {
        let kept = format!("{CROSSFADE}=true\n{CROSSFADE_TIME}=6000\n{CROSSFADE_MOVED}=true\n");
        for (seconds, moved) in [(6, "true"), (7, "false")] {
            let fade = Transition::Crossfade(Duration::from_secs(seconds));
            let prefs = merged(&kept, &tuning(fade), None);
            assert_eq!(value(&prefs, CROSSFADE_MOVED), [moved]);
        }
    }

    #[test]
    fn a_fade_not_taken_up_yet_stays_marked() {
        let fade = tuning(Transition::Crossfade(Duration::from_secs(6)));
        let written = merged(ACCOUNT, &fade, None);
        let again = merged(&written, &fade, Some("6000"));
        assert_eq!(value(&again, CROSSFADE_MOVED), ["false"]);
    }
}
