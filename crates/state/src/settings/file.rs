//! How `settings.toml` lays the values out. The file keeps only what differs from the defaults,
//! grouped into commented tables, and a save edits the document already on disk rather than
//! writing a new one, so whatever the user wrote around the values stays.

use serde_json::{Map, Value as Json};
use toml_edit::{Array, ArrayOfTables, Document, DocumentMut, InlineTable, Item, Table, Value};

use super::Values;

/// The comment every settings file starts with.
pub(super) const HEADER: &str = "\
# Tafla keeps only the settings that differ from their defaults here.
# See full configuration docs: https://sonorahq.org/docs/settings
";

const EARLIER_HEADER: &str = "\
# Sonora keeps only the settings that differ from their defaults here.
# See full configuration docs: https://sonorahq.org/docs/settings
";

/// How many characters a list may take on one line before each item gets a line of its own.
const LONG_LIST: usize = 60;

const RETIRED: [&str; 1] = ["equalizer.limiter"];

/// One table of the file and the comment above it. An open table is a map whose keys are
/// whatever the user put there, such as shortcut ids, rather than fixed settings.
struct Section {
    table: &'static str,
    comment: &'static str,
    open: bool,
}

/// Every table in the order a new file lists them, one for each field of `Values`.
const SECTIONS: &[Section] = &[
    Section {
        table: "general",
        comment: "Language, the first screen and how Tafla sits on the desktop",
        open: false,
    },
    Section {
        table: "updates",
        comment: "How new releases are found and installed",
        open: false,
    },
    Section {
        table: "appearance",
        comment: "Theme, icons and the shape of the interface",
        open: false,
    },
    Section {
        table: "window",
        comment: "The window frame and its controls",
        open: false,
    },
    Section {
        table: "motion",
        comment: "Animation and frame rate",
        open: false,
    },
    Section {
        table: "player_bar",
        comment: "The player bar",
        open: false,
    },
    Section {
        table: "visualizer",
        comment: "The visualizer",
        open: false,
    },
    Section {
        table: "playback",
        comment: "How tracks play",
        open: false,
    },
    Section {
        table: "output",
        comment: "The sound device and how it is opened",
        open: false,
    },
    Section {
        table: "equalizer",
        comment: "The equalizer. Its profiles are files in the equalizer folder beside this one",
        open: false,
    },
    Section {
        table: "effects",
        comment: "The sound effects and how strong each is, from 0 to 100, with speed in percent and pitch in semitones",
        open: false,
    },
    Section {
        table: "library",
        comment: "Local folders, offline mode and the tracks kept after they play",
        open: false,
    },
    Section {
        table: "subsonic",
        comment: "What Subsonic servers are asked to send",
        open: false,
    },
    Section {
        table: "lyrics",
        comment: "Where lyrics come from and how they show",
        open: false,
    },
    Section {
        table: "spotify",
        comment: "Spotify Connect",
        open: false,
    },
    Section {
        table: "sessions",
        comment: "Tafla Sessions",
        open: false,
    },
    Section {
        table: "discord",
        comment: "The Discord status",
        open: false,
    },
    Section {
        table: "scrobbling",
        comment: "Scrobbling to Last.fm, ListenBrainz and the rest",
        open: false,
    },
    Section {
        table: "panels",
        comment: "What every slot of the title bar, the sidebar and the player bar holds",
        open: true,
    },
    Section {
        table: "layouts",
        comment: "Your own arrangements of the panels, by name",
        open: false,
    },
    Section {
        table: "keybinds",
        comment: "Keys chosen for shortcuts, by shortcut id. An empty list leaves one without a key",
        open: true,
    },
];

/// Reads a settings file. A file that does not parse, or holds a value of the wrong kind, gives
/// the line to fix.
pub(super) fn read(text: &str) -> Result<Values, usize> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let document = Document::parse(text).map_err(|error| line(text, error.span()))?;
    let root = document.as_table();
    serde_json::from_value(table_json(root)).map_err(|_| culprit(text, root))
}

/// The keys of a settings file that hold no setting, as `table.key`, for the log to name. A
/// misspelt key is otherwise ignored without a word.
pub(super) fn unknown(text: &str) -> Vec<String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let Ok(document) = Document::parse(text) else {
        return Vec::new();
    };
    let Ok(default) = json(&Values::default()) else {
        return Vec::new();
    };
    let mut unknown = Vec::new();
    for (key, item) in document.as_table().iter() {
        let section = SECTIONS.iter().find(|section| section.table == key);
        match (section, item.as_table_like()) {
            (None, _) => unknown.push(key.to_owned()),
            (Some(section), Some(table)) if !section.open => unknown.extend(
                table
                    .iter()
                    .filter(|(inner, _)| default[key].get(inner).is_none())
                    .map(|(inner, _)| format!("{key}.{inner}"))
                    .filter(|key| !RETIRED.contains(&key.as_str())),
            ),
            (Some(_), _) => {}
        }
    }
    unknown
}

/// The file for `values`, written over `previous`, the text last read or written. A value set
/// back to its default leaves the file and a table left empty goes with it. Whatever still reads
/// as it did stays where it is with its comments, even a default the user wrote out. Values that
/// cannot be written, such as a path that is not UTF-8, leave the file as it is.
pub(super) fn write(values: &Values, previous: &str) -> serde_json::Result<String> {
    let now = json(values)?;
    let default = json(&Values::default())?;
    let previous = previous.strip_prefix('\u{feff}').unwrap_or(previous);
    let body = previous
        .strip_prefix(HEADER)
        .or_else(|| previous.strip_prefix(EARLIER_HEADER))
        .unwrap_or(previous);
    let mut document = body.parse::<DocumentMut>().unwrap_or_default();

    for (position, section) in SECTIONS.iter().enumerate() {
        let now = &now[section.table];
        let defaults = &default[section.table];
        let wanted = wanted(now, defaults);
        let root = document.as_table_mut();
        if let Some(item) = root.get_mut(section.table)
            && item.is_inline_table()
            && let Ok(table) = std::mem::take(item).into_table()
        {
            *item = Item::Table(table);
        }
        let held = root.get(section.table).is_some_and(Item::is_table);
        if wanted.is_empty() && !held {
            root.remove(section.table);
            continue;
        }
        if !held {
            let mut table = Table::new();
            table
                .decor_mut()
                .set_prefix(format!("\n# {}\n", section.comment));
            root.insert(section.table, Item::Table(table));
        }
        let Some(table) = root.get_mut(section.table).and_then(Item::as_table_mut) else {
            continue;
        };
        let changed: Vec<&str> = wanted.iter().map(|(key, _)| key.as_str()).collect();
        let owned = |key: &str| section.open || defaults.get(key).is_some();
        prune(table, now, &owned, &changed);
        for (key, item) in wanted {
            match table.get_mut(&key) {
                Some(held) => merge(held, item, &now[&key]),
                None => _ = table.insert(&key, item),
            }
        }
        if table.is_empty() {
            root.remove(section.table);
            continue;
        }
        place(table, position as isize);
    }

    let body = document.to_string();
    let body = body.trim_start_matches('\n');
    Ok(match body.trim().is_empty() {
        true => HEADER.to_owned(),
        false => format!("{HEADER}\n{body}"),
    })
}

/// `values` as the JSON object serde writes. It goes through text so an `f32` keeps its short
/// form rather than widening to a long `f64`.
pub(super) fn json(values: &impl serde::Serialize) -> serde_json::Result<Json> {
    serde_json::from_slice(&serde_json::to_vec(values)?)
}

/// The keys a table should hold and their items: what of `now` differs from `default`.
fn wanted(now: &Json, default: &Json) -> Vec<(String, Item)> {
    match sparse(now, default) {
        Some(Json::Object(fields)) => fields
            .iter()
            .filter_map(|(key, value)| Some((key.clone(), item(value)?)))
            .collect(),
        _ => Vec::new(),
    }
}

/// What of `now` differs from `default`. Objects with the same keys keep only the keys that
/// differ, so one changed field of a nested setting is all the file shows.
fn sparse(now: &Json, default: &Json) -> Option<Json> {
    if now == default {
        return None;
    }
    match (now, default) {
        (Json::Object(now), Json::Object(default))
            if default.keys().all(|key| now.contains_key(key)) =>
        {
            let changed: Map<String, Json> = now
                .iter()
                .filter_map(|(key, value)| {
                    let value = sparse(value, default.get(key).unwrap_or(&Json::Null))?;
                    Some((key.clone(), value))
                })
                .collect();
            Some(Json::Object(changed))
        }
        _ => Some(now.clone()),
    }
}

/// Replaces `held` with `new`, the changed part of `now`, keeping the comments around a value
/// and the keys of a table that still read as `now` does, and leaving a value that already reads
/// the same untouched.
fn merge(held: &mut Item, new: Item, now: &Json) {
    if same(&item_json(held), &item_json(&new)) {
        return;
    }
    match (held, new) {
        (Item::Table(held), Item::Table(new)) => {
            let changed: Vec<&str> = new.iter().map(|(key, _)| key).collect();
            prune(held, now, &|_| true, &changed);
            for (key, item) in new {
                match held.get_mut(&key) {
                    Some(inner) => merge(inner, item, &now[&key]),
                    None => _ = held.insert(&key, item),
                }
            }
        }
        (Item::Value(held), Item::Value(mut new)) => {
            *new.decor_mut() = held.decor().clone();
            *held = new;
        }
        (held, new) => *held = new,
    }
}

/// Removes the keys of `table` that `owned` claims and that no longer read as `now`, apart from
/// those in `changed`, which a merge rewrites. A table under such a key loses only its stale
/// keys, and goes once none are left.
fn prune(table: &mut Table, now: &Json, owned: &dyn Fn(&str) -> bool, changed: &[&str]) {
    let keys: Vec<String> = table.iter().map(|(key, _)| key.to_owned()).collect();
    for key in keys {
        if !owned(&key) || changed.contains(&key.as_str()) {
            continue;
        }
        let stale = match &mut table[key.as_str()] {
            Item::Table(inner) => {
                prune(inner, &now[&key], &|_| true, &[]);
                inner.is_empty()
            }
            item => !agrees(&item_json(item), &now[&key]),
        };
        if stale {
            table.remove(&key);
        }
    }
}

/// Whether what the file holds still reads as `now`. A table the file spells out only in part
/// agrees when each key it does hold agrees.
fn agrees(held: &Json, now: &Json) -> bool {
    match (held, now) {
        (Json::Object(held), Json::Object(now)) => held
            .iter()
            .all(|(key, value)| agrees(value, now.get(key).unwrap_or(&Json::Null))),
        _ => same(held, now),
    }
}

/// Whether two values are equal, taking a whole number the user wrote, such as `font_size = 14`,
/// as the same as the float a setting holds.
fn same(left: &Json, right: &Json) -> bool {
    match (left, right) {
        (Json::Number(left), Json::Number(right)) => left.as_f64() == right.as_f64(),
        (Json::Array(left), Json::Array(right)) => {
            left.len() == right.len()
                && left
                    .iter()
                    .zip(right)
                    .all(|(left, right)| same(left, right))
        }
        (Json::Object(left), Json::Object(right)) => {
            left.len() == right.len()
                && left
                    .iter()
                    .all(|(key, value)| right.get(key).is_some_and(|other| same(value, other)))
        }
        _ => left == right,
    }
}

/// Puts `table` and every table nested in it at `position`, so the file lists sections in the
/// order of `SECTIONS` and a nested table right under its parent.
fn place(table: &mut Table, position: isize) {
    table.set_position(Some(position));
    for (_, item) in table.iter_mut() {
        match item {
            Item::Table(inner) => place(inner, position),
            Item::ArrayOfTables(tables) => {
                for inner in tables.iter_mut() {
                    place(inner, position);
                }
            }
            _ => {}
        }
    }
}

/// The line of the first value that keeps the file from reading as settings, found by reading
/// each one alone.
fn culprit(text: &str, root: &Table) -> usize {
    let fails = |value: Json| serde_json::from_value::<Values>(value).is_err();
    for (key, item) in root.iter() {
        let Some(table) = item.as_table_like() else {
            if fails(serde_json::json!({ key: item_json(item) })) {
                return line(
                    text,
                    root.get_key_value(key).and_then(|(key, _)| key.span()),
                );
            }
            continue;
        };
        for (inner, value) in table.iter() {
            if fails(serde_json::json!({ key: { inner: item_json(value) } })) {
                let span = table
                    .get_key_value(inner)
                    .and_then(|(inner, _)| inner.span());
                return line(text, span);
            }
        }
    }
    1
}

/// The line `span` starts on, counting from one.
fn line(text: &str, span: Option<std::ops::Range<usize>>) -> usize {
    let start = span.map_or(0, |span| span.start.min(text.len()));
    text.as_bytes()[..start]
        .iter()
        .filter(|byte| **byte == b'\n')
        .count()
        + 1
}

/// A setting as a TOML item. An object becomes a table of its own and a list of objects an
/// array of tables, so neither crowds one line.
fn item(value: &Json) -> Option<Item> {
    match value {
        Json::Object(fields) => {
            let mut table = Table::new();
            for (key, value) in fields {
                if let Some(value) = self::value(value) {
                    table.insert(key, Item::Value(value));
                }
            }
            Some(Item::Table(table))
        }
        Json::Array(items) if !items.is_empty() && items.iter().all(Json::is_object) => {
            let mut tables = ArrayOfTables::new();
            for item in items {
                if let Some(Item::Table(table)) = self::item(item) {
                    tables.push(table);
                }
            }
            Some(Item::ArrayOfTables(tables))
        }
        Json::Array(_) => {
            let mut value = self::value(value)?;
            if let Value::Array(items) = &mut value
                && items.to_string().len() > LONG_LIST
            {
                for item in items.iter_mut() {
                    item.decor_mut().set_prefix("\n    ");
                    item.decor_mut().set_suffix("");
                }
                items.set_trailing_comma(true);
                items.set_trailing("\n");
            }
            Some(Item::Value(value))
        }
        value => self::value(value).map(Item::Value),
    }
}

/// A JSON value as a TOML one. TOML has no null, so a null is left out.
fn value(value: &Json) -> Option<Value> {
    Some(match value {
        Json::Null => return None,
        Json::Bool(flag) => Value::from(*flag),
        Json::Number(number) => match number.as_i64() {
            Some(integer) => Value::from(integer),
            None => Value::from(number.as_f64()?),
        },
        Json::String(text) => Value::from(text.as_str()),
        Json::Array(items) => Value::Array(items.iter().filter_map(self::value).collect::<Array>()),
        Json::Object(fields) => Value::InlineTable(
            fields
                .iter()
                .filter_map(|(key, value)| Some((key.clone(), self::value(value)?)))
                .collect::<InlineTable>(),
        ),
    })
}

fn item_json(item: &Item) -> Json {
    match item {
        Item::None => Json::Null,
        Item::Value(value) => value_json(value),
        Item::Table(table) => table_json(table),
        Item::ArrayOfTables(tables) => Json::Array(tables.iter().map(table_json).collect()),
    }
}

fn table_json(table: &Table) -> Json {
    Json::Object(
        table
            .iter()
            .map(|(key, item)| (key.to_owned(), item_json(item)))
            .collect(),
    )
}

fn value_json(value: &Value) -> Json {
    match value {
        Value::String(text) => Json::String(text.value().clone()),
        Value::Integer(integer) => Json::from(*integer.value()),
        Value::Float(float) => serde_json::Number::from_f64(*float.value())
            .map(Json::Number)
            .unwrap_or(Json::Null),
        Value::Boolean(flag) => Json::Bool(*flag.value()),
        Value::Datetime(datetime) => Json::String(datetime.value().to_string()),
        Value::Array(items) => Json::Array(items.iter().map(value_json).collect()),
        Value::InlineTable(fields) => Json::Object(
            fields
                .iter()
                .map(|(key, value)| (key.to_owned(), value_json(value)))
                .collect(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::layouts::Preset;
    use crate::panels::{Item, Panels, Slot};

    #[test]
    fn default_settings_write_only_the_header() {
        assert_eq!(write(&Values::default(), "").unwrap(), HEADER);
        assert_eq!(write(&Values::default(), HEADER).unwrap(), HEADER);
    }

    #[test]
    fn every_table_of_values_has_a_section() {
        let default = json(&Values::default()).unwrap();
        let tables: BTreeSet<&str> = default
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        let sections: BTreeSet<&str> = SECTIONS.iter().map(|section| section.table).collect();
        assert_eq!(tables, sections);
    }

    #[test]
    fn changed_settings_round_trip_in_their_tables() {
        let mut values = Values::default();
        values.discord.presence = true;
        values.appearance.font_size = 15.5;
        values.visualizer.screens.set(None, false);
        values
            .keybinds
            .insert("play-pause".to_owned(), vec!["space".to_owned()]);
        let text = write(&values, "").unwrap();
        assert!(text.starts_with(HEADER));
        assert!(text.contains("[discord]\npresence = true"), "{text}");
        assert!(
            text.contains("[visualizer.screens]\ncover = false"),
            "{text}"
        );
        assert!(!text.contains("lyrics"), "{text}");
        let read = read(&text).expect("written settings read back");
        assert_eq!(json(&read).unwrap(), json(&values).unwrap());
    }

    #[test]
    fn the_equalizer_for_spotify_is_off_until_it_is_chosen() {
        let mut values = Values::default();
        assert!(!values.equalizer.spotify);
        values.equalizer.spotify = true;
        let text = write(&values, "").unwrap();
        assert!(text.contains("[equalizer]\nspotify = true"), "{text}");
        assert!(read(&text).unwrap().equalizer.spotify);
    }

    #[test]
    fn effects_are_off_at_first_and_hand_edits_are_clamped() {
        use music::effects::{Dose, Effect, SILENT};

        let mut values = Values::default();
        assert_eq!(values.effects.0, SILENT);
        values.effects.0[Effect::Reverb as usize] = Dose::new(true, 0.55);
        let text = write(&values, "").unwrap();
        assert!(
            text.contains("[effects]\nreverb = true\nreverb_strength = 55"),
            "{text}"
        );
        assert_eq!(read(&text).unwrap().effects.0, values.effects.0);
        assert!(unknown(&text).is_empty());

        let edited = "[effects]\nlofi = true\nlofi_strength = 900\nnext_door_strength = -4\n";
        let doses = read(edited).unwrap().effects.0;
        assert_eq!(doses[Effect::LoFi as usize], Dose::new(true, 1.));
        assert_eq!(doses[Effect::NextDoor as usize], Dose::new(false, 0.));
        assert_eq!(read("[effects]\nlofi = 3\n").err(), Some(2));
    }

    #[test]
    fn the_speed_is_kept_and_hand_edits_are_clamped() {
        use music::speed::Tempo;

        let mut values = Values::default();
        assert_eq!(values.effects.2, Tempo::USUAL);
        for tempo in [Tempo::tied(1.25), Tempo::apart(0.83, -4.5)] {
            values.effects.2 = tempo;
            let text = write(&values, "").unwrap();
            assert_eq!(read(&text).unwrap().effects.2, tempo, "{text}");
            assert!(unknown(&text).is_empty());
        }
        let edited = "[effects]\nspeed = 900\npitch = -40\npitch_follows_speed = false\n";
        assert_eq!(read(edited).unwrap().effects.2, Tempo::apart(1.5, -6.));
        assert_eq!(read("[effects]\nspeed = true\n").err(), Some(2));
    }

    #[test]
    fn the_reverb_from_before_a_slowed_song_is_kept() {
        use music::effects::Dose;

        let mut text = String::new();
        for lent in [
            Some(Dose::new(true, 0.7)),
            Some(Dose::new(false, 0.2)),
            Some(Dose::new(false, 0.)),
            None,
        ] {
            let mut values = Values::default();
            values.effects.3 = lent;
            text = write(&values, &text).unwrap();
            assert_eq!(read(&text).unwrap().effects.3, lent, "{text}");
            assert!(unknown(&text).is_empty());
        }
        assert!(!text.contains("before_slowed"), "{text}");
    }

    #[test]
    fn the_limiter_is_on_until_it_is_turned_off() {
        assert!(Values::default().equalizer.limiter);
        let mut values = read("[equalizer]\nenabled = true\n").unwrap();
        assert!(values.equalizer.limiter);
        values.equalizer.limiter = false;
        let text = write(&values, "").unwrap();
        assert!(text.contains("limiter = false"), "{text}");
        assert!(!read(&text).unwrap().equalizer.limiter);
    }

    #[test]
    fn a_limiter_switched_off_before_it_kept_the_loudness_comes_back_on_once() {
        let old = "[equalizer]\nenabled = true\nlimiter = false\nprofile = \"Mine\"\n";
        assert!(unknown(old).is_empty());
        let mut values = read(old).unwrap();
        assert!(values.equalizer.limiter);
        assert_eq!(values.equalizer.profile, "Mine");
        let kept = write(&values, old).unwrap();
        assert!(kept.contains("\nlimiter = false\n"), "{kept}");

        values.equalizer.limiter = false;
        let off = write(&values, &kept).unwrap();
        assert!(!read(&off).unwrap().equalizer.limiter, "{off}");
        assert!(off.contains("\nlimiter = false\n"), "{off}");
        assert!(unknown(&off).is_empty());
    }

    #[test]
    fn newer_effects_come_back_and_older_files_leave_them_off() {
        use music::effects::{Dose, Effect, SILENT};

        let mut values = Values::default();
        let newer = [
            (Effect::Subwoofer, 0.25),
            (Effect::NightMode, 0.7),
            (Effect::Karaoke, 1.),
            (Effect::Pump, 0.),
        ];
        for (effect, strength) in newer {
            values.effects.0[effect as usize] = Dose::new(true, strength);
        }
        let text = write(&values, "").unwrap();
        assert_eq!(read(&text).unwrap().effects.0, values.effects.0);
        assert!(unknown(&text).is_empty());

        let edited =
            "[effects]\nnight_mode = true\nnight_mode_strength = 300\npump_strength = -9\n";
        let doses = read(edited).unwrap().effects.0;
        assert_eq!(doses[Effect::NightMode as usize], Dose::new(true, 1.));
        assert_eq!(doses[Effect::Pump as usize], Dose::new(false, 0.));

        let older = "[effects]\ncircling = true\ncircling_strength = 80\nreverb = false\nreverb_strength = 40\nnext_door = false\nnext_door_strength = 80\nlofi = true\nlofi_strength = 10\n";
        let doses = read(older).unwrap().effects.0;
        assert_eq!(doses[Effect::LoFi as usize], Dose::new(true, 0.1));
        for (effect, _) in newer {
            assert_eq!(doses[effect as usize], SILENT[effect as usize]);
        }
    }

    #[test]
    fn a_save_keeps_the_users_comments_and_drops_defaults() {
        let previous = "\
[discord]
# shown to friends
presence = true # always
show_paused = true
";
        let mut values = read(previous).unwrap();
        values.discord.show_paused = false;
        values.playback.gapless = false;
        let text = write(&values, previous).unwrap();
        assert!(
            text.contains("# shown to friends\npresence = true # always"),
            "{text}"
        );
        assert!(!text.contains("show_paused"), "{text}");
        assert!(text.contains("[playback]\ngapless = false"), "{text}");
        assert!(
            text.find("[playback]").unwrap() < text.find("[discord]").unwrap(),
            "{text}"
        );
    }

    #[test]
    fn a_default_the_user_wrote_stays_until_it_changes() {
        let previous = "\
[appearance]
# pinned on purpose
theme = \"dark\"

[lyrics.romanization]
japanese = true
";
        let mut values = read(previous).unwrap();
        values.lyrics.romanization.cyrillic = true;
        let text = write(&values, previous).unwrap();
        assert!(
            text.contains("# pinned on purpose\ntheme = \"dark\""),
            "{text}"
        );
        assert!(text.contains("japanese = true\ncyrillic = true"), "{text}");

        values.lyrics.romanization.cyrillic = false;
        let text = write(&values, &text).unwrap();
        assert!(
            text.contains("[lyrics.romanization]\njapanese = true\n"),
            "{text}"
        );
        assert!(!text.contains("cyrillic"), "{text}");

        values.appearance.theme = "light".to_owned();
        let previous = write(&values, &text).unwrap();
        values.appearance.theme = "dark".to_owned();
        let text = write(&values, &previous).unwrap();
        assert!(!text.contains("[appearance]"), "{text}");

        let previous = "[appearance]\nfont_size = 14 # mine\n\n[general]\nstartup = \"songs\"\n";
        let mut values = read(previous).unwrap();
        values.general.startup = "home".to_owned();
        let text = write(&values, previous).unwrap();
        assert!(text.contains("font_size = 14 # mine"), "{text}");

        let previous = "general = { stay_awake = true }\n";
        let values = read(previous).unwrap();
        let text = write(&values, previous).unwrap();
        assert!(text.contains("stay_awake = true"), "{text}");
    }

    #[test]
    fn stored_panels_from_before_the_layouts_come_back_unchanged() {
        let older = "\
[panels]
library = [\"songs\", \"albums\", \"separator\", \"radio\"]
offered = [\"statistics\"]
player = [\"sessions\", \"lyrics\"]
player-end = [\"mini-player-button\", \"fullscreen\"]
sidebar = [\"home\", \"settings\"]
title-center = [\"search\"]
title-end = []
title-start = [\"back\", \"forward\"]
";
        let values = read(older).unwrap();
        let stored = values.panels.clone().unwrap();
        let panels = Panels::read(&stored);
        assert_eq!(
            panels.slot(Slot::Player),
            [Item::Sessions, Item::Lyrics, Item::Transitions]
        );
        let mut gained = stored;
        for slot in ["player", "offered"] {
            gained
                .entry(slot.to_owned())
                .or_default()
                .push("transitions".to_owned());
        }
        assert_eq!(panels.stored(), gained);
        assert_eq!(
            panels.slot(Slot::Library),
            [Item::Songs, Item::Albums, Item::Separator, Item::Radio]
        );
        assert_eq!(panels.slot(Slot::TitleCenter), [Item::Search]);
        assert!(values.layouts.all().is_empty());
        let text = write(&values, older).unwrap();
        assert!(text.ends_with(older), "{text}");
        assert!(!text.contains("layouts"), "{text}");
    }

    #[test]
    fn own_layouts_round_trip_and_keep_items_of_a_newer_version() {
        let mut values = Values::default();
        values.layouts.save("Do pracy", &Preset::Minimal.panels());
        values.layouts.save("Noc", &Preset::Listening.panels());
        let text = write(&values, "").unwrap();
        assert!(unknown(&text).is_empty(), "{text}");
        let back = read(&text).unwrap();
        assert_eq!(back.layouts.all(), values.layouts.all());
        assert_eq!(
            back.layouts.find("Noc").unwrap().arrangement().panels(),
            Preset::Listening.panels()
        );

        let newer = "\
[[layouts.saved]]
name = \"Jutro\"
slots = { player = [\"teleport\", \"queue\"], ceiling = [\"lamp\"], sidebar = 7 }

[[layouts.saved]]
title = \"no name\"

[[layouts.saved]]
name = \"Pusty\"
slots = {}
";
        let mut values = read(newer).unwrap();
        let names: Vec<&str> = values.layouts.all().iter().map(|own| own.name()).collect();
        assert_eq!(names, ["Jutro", "Pusty"]);
        let panels = values.layouts.all()[0].arrangement().panels();
        assert_eq!(panels.slot(Slot::Player), [Item::Queue, Item::Transitions]);

        assert!(values.layouts.rename("Jutro", "Pojutrze"));
        let text = write(&values, newer).unwrap();
        for kept in ["Pojutrze", "teleport", "lamp"] {
            assert!(text.contains(kept), "{text}");
        }
        assert!(read("[layouts]\nsaved = \"broken\"\n").is_ok());
    }

    #[test]
    fn a_wrong_value_names_its_line() {
        assert_eq!(read("[general]\n\nstay_awake = \"yes\"\n").err(), Some(3));
        assert_eq!(read("[general\n").err(), Some(1));
    }
}
