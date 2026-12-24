use std::cmp::Reverse;
use std::io::Read as _;
use std::sync::LazyLock;

use flate2::read::GzDecoder;
use music::equalizer::{Correction, apo};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};

include!(concat!(env!("OUT_DIR"), "/headphones.rs"));

pub const LARGEST_ANSWER: usize = 4 << 10;
const REVISION: usize = 40;
const REPOSITORY: &str = "jaakkopasanen/AutoEq";
const RESULTS: &str = "results";
const SUFFIX: &str = " ParametricEQ.txt";
const ESCAPED: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');
const AUDIBLE: std::ops::RangeInclusive<f64> = 20.0..=20_000.0;
const MOST_BYTES: u64 = 4 << 20;
const GUESSES: usize = 6;
const NAMED_ALONE: [&str; 1] = ["airpods"];
const BRAND_WORDS: usize = 2;
const DASHES: [char; 3] = ['-', '\u{2013}', '\u{2014}'];
const PROFILES: [&str; 4] = [
    " Hands-Free AG Audio",
    " Hands-Free",
    " Analog Stereo",
    " Stereo",
];

static BUNDLED: LazyLock<Headphones> = LazyLock::new(|| {
    Headphones::read(PACKED).unwrap_or_else(|| {
        log::error!("headphones: the bundled list does not read");
        Headphones::default()
    })
});

#[derive(Default)]
pub struct Headphones {
    revision: String,
    models: Vec<Model>,
}

pub struct Model {
    name: String,
    key: String,
    place: String,
}

impl Headphones {
    pub fn bundled() -> &'static Self {
        &BUNDLED
    }

    pub fn models(&self) -> &[Model] {
        &self.models
    }

    pub fn find(&self, name: &str) -> Option<&Model> {
        self.models.iter().find(|model| model.name == name)
    }

    pub fn address(&self, model: &Model) -> String {
        let folder = model.place.rsplit('/').next().unwrap_or_default();
        let file = format!("{folder}{SUFFIX}");
        let path: Vec<String> = std::iter::once(RESULTS)
            .chain(model.place.split('/'))
            .chain(std::iter::once(file.as_str()))
            .map(|part| utf8_percent_encode(part, ESCAPED).to_string())
            .collect();
        format!("{REPOSITORY}/{}/{}", self.revision, path.join("/"))
    }

    pub fn search(&self, query: &str) -> Vec<&Model> {
        let words: Vec<String> = query
            .split_whitespace()
            .map(fold)
            .filter(|word| !word.is_empty())
            .collect();
        let whole = words.concat();
        let mut found: Vec<(Match, &Model)> = self
            .models
            .iter()
            .filter_map(|model| Some((Match::of(&model.key, &whole, &words)?, model)))
            .collect();
        if !whole.is_empty() {
            found.sort_by_key(|(matched, model)| (Reverse(*matched), model.key.len()));
        }
        found.into_iter().map(|(_, model)| model).collect()
    }

    pub fn guess(&self, output: &str) -> Vec<&Model> {
        let name = device(output);
        let words = name.split_whitespace().count();
        let numbered = name.chars().any(|letter| letter.is_ascii_digit());
        let whole = fold(name);
        let alone = NAMED_ALONE.contains(&whole.as_str()) || numbered && whole.len() > 3;
        if words < 2 && !alone {
            return Vec::new();
        }
        let mut fits: Vec<(Fit, &Model)> = self
            .models
            .iter()
            .filter(|model| model.key.contains(&whole))
            .filter_map(|model| Some((Fit::of(&model.name, &whole)?, model)))
            .collect();
        fits.sort_by_key(|(fit, model)| (*fit, model.key.len()));
        let revisions: Vec<&str> = fits
            .iter()
            .filter(|(fit, _)| *fit == Fit::Revision)
            .map(|(_, model)| model.key.as_str())
            .collect();
        fits.retain(|(fit, model)| {
            *fit != Fit::RevisionVariant || !revisions.iter().any(|key| model.key.starts_with(key))
        });
        let longer = fits.first().is_some_and(|(fit, _)| *fit == Fit::Longer);
        fits.into_iter()
            .filter(|(fit, _)| longer || *fit != Fit::Longer)
            .map(|(_, model)| model)
            .take(GUESSES)
            .collect()
    }

    fn read(packed: &[u8]) -> Option<Self> {
        let mut text = String::new();
        GzDecoder::new(packed)
            .take(MOST_BYTES)
            .read_to_string(&mut text)
            .ok()?;
        let mut lines = text.lines();
        let revision = lines.next()?.to_owned();
        if revision.len() != REVISION || !revision.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let models = lines
            .map(|line| {
                let (name, place) = line.split_once('\t')?;
                let parts: Vec<&str> = place.split('/').collect();
                let sound =
                    parts.len() == 3 && parts.iter().all(|part| !matches!(*part, "" | "." | ".."));
                (sound && !name.is_empty()).then(|| Model {
                    key: fold(name),
                    name: name.to_owned(),
                    place: place.to_owned(),
                })
            })
            .collect::<Option<Vec<_>>>()?;
        Some(Self { revision, models })
    }
}

impl Model {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn source(&self) -> &str {
        self.place.split('/').next().unwrap_or_default()
    }
}

pub fn correction(answer: &[u8]) -> Option<Correction> {
    if answer.len() > LARGEST_ANSWER {
        return None;
    }
    let text = std::str::from_utf8(answer).ok()?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    if !lines.next()?.starts_with("Preamp:") {
        return None;
    }
    let mut count = 0;
    for line in lines {
        line.starts_with("Filter ").then_some(())?;
        count += 1;
    }
    let parsed = apo::parse(text).ok()?;
    let filters = parsed.curve.filters();
    let sound = parsed.skipped.is_empty()
        && count > 0
        && filters.len() == count
        && filters.iter().all(|filter| {
            filter.enabled() && filter.kind().has_gain() && AUDIBLE.contains(&filter.frequency())
        });
    Correction::new(sound.then(|| filters.to_vec())?)
}

fn device(output: &str) -> &str {
    let inner = output.split_once('(').map_or(output, |(_, inner)| {
        inner.trim_end().strip_suffix(')').unwrap_or(inner)
    });
    let unnumbered = inner.trim_start_matches(|c: char| c.is_ascii_digit());
    let name = match unnumbered.len() < inner.len() {
        true => unnumbered
            .trim_start()
            .strip_prefix(DASHES)
            .unwrap_or(inner),
        false => inner,
    }
    .trim();
    PROFILES
        .iter()
        .find_map(|profile| name.strip_suffix(profile))
        .unwrap_or(name)
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Fit {
    Exact,
    Variant,
    Revision,
    RevisionVariant,
    Longer,
}

impl Fit {
    fn of(name: &str, whole: &str) -> Option<Self> {
        let words: Vec<&str> = name.split_whitespace().collect();
        let written = Self::within(&words, whole);
        let earlier = without_revision(&words)
            .and_then(|words| Self::within(&words, whole))
            .and_then(|fit| match fit {
                Self::Exact => Some(Self::Revision),
                Self::Variant => Some(Self::RevisionVariant),
                _ => None,
            });
        written.into_iter().chain(earlier).min()
    }

    fn within(words: &[&str], whole: &str) -> Option<Self> {
        (0..words.len().min(BRAND_WORDS + 1))
            .filter_map(|brand| Self::after(&words[brand..], whole))
            .min()
    }

    fn after(words: &[&str], whole: &str) -> Option<Self> {
        let mut taken = String::new();
        for (index, word) in words.iter().enumerate() {
            taken.push_str(&fold(word));
            if taken != whole {
                continue;
            }
            return Some(match words.get(index + 1) {
                None => Self::Exact,
                Some(next) if next.starts_with('(') => Self::Variant,
                Some(_) => Self::Longer,
            });
        }
        None
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Match {
    Scattered,
    Inside,
    End,
    Start,
    Exact,
}

impl Match {
    fn of(key: &str, whole: &str, words: &[String]) -> Option<Self> {
        if key == whole {
            Some(Self::Exact)
        } else if key.starts_with(whole) {
            Some(Self::Start)
        } else if key.ends_with(whole) {
            Some(Self::End)
        } else if key.contains(whole) {
            Some(Self::Inside)
        } else {
            words
                .iter()
                .all(|word| key.contains(word.as_str()))
                .then_some(Self::Scattered)
        }
    }
}

fn without_revision<'a>(words: &[&'a str]) -> Option<Vec<&'a str>> {
    let (at, length) = (1..words.len()).find_map(|at| {
        let word = words[at];
        if word.starts_with('(') {
            return None;
        }
        let word = fold(word);
        let next = words.get(at + 1).map(|next| fold(next));
        let next = next.as_deref().unwrap_or_default();
        let versioned = ["v", "mk"]
            .iter()
            .any(|mark| word.strip_prefix(mark).is_some_and(is_number));
        let paired = matches!(word.as_str(), "gen" | "mk") && is_number(next);
        let ordinal = word.starts_with(|c: char| c.is_ascii_digit())
            && ["st", "nd", "rd", "th"]
                .iter()
                .any(|end| word.ends_with(end))
            && matches!(next, "gen" | "generation");
        match () {
            () if paired || ordinal => Some((at, 2)),
            () if versioned || is_number(&word) => Some((at, 1)),
            () => None,
        }
    })?;
    Some([&words[..at], &words[at + length..]].concat())
}

fn is_number(word: &str) -> bool {
    matches!(
        word,
        "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "ii" | "iii" | "iv"
    )
}

fn fold(text: &str) -> String {
    deunicode::deunicode(text)
        .chars()
        .filter(|letter| letter.is_ascii_alphanumeric() || *letter == '+')
        .map(|letter| letter.to_ascii_lowercase())
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::io::Write as _;

    use flate2::Compression;
    use flate2::write::GzEncoder;
    use music::equalizer::{Filter, Kind, Width};
    use percent_encoding::percent_decode_str;

    use super::*;

    const SAMPLE: &str = "Preamp: -3.0 dB
Filter 1: ON LSC Fc 100 Hz Gain 3.0 dB Q 0.70
Filter 2: ON PK Fc 1000 Hz Gain -2.0 dB Q 1.00
Filter 3: ON HSC Fc 8000 Hz Gain 1.0 dB Q 0.70
";

    fn packed(text: &str) -> Vec<u8> {
        let mut packer = GzEncoder::new(Vec::new(), Compression::default());
        packer.write_all(text.as_bytes()).unwrap();
        packer.finish().unwrap()
    }

    fn listed(names: &[&str]) -> Headphones {
        let lines: String = names
            .iter()
            .map(|name| format!("{name}\tlab/rig/{name}\n"))
            .collect();
        Headphones::read(&packed(&format!("{}\n{lines}", "a".repeat(REVISION)))).unwrap()
    }

    fn names(found: &[&Model]) -> Vec<String> {
        found.iter().map(|model| model.name.clone()).collect()
    }

    #[test]
    fn every_listed_model_reads_and_its_address_leads_back_to_its_file() {
        let headphones = Headphones::read(PACKED).expect("the bundled list reads");
        assert!(headphones.models().len() > 5_000);
        let mut keys = HashSet::new();
        for model in headphones.models() {
            let name = model.name();
            assert!(!name.trim().is_empty() && name.trim() == name, "{name:?}");
            assert!(!name.chars().any(char::is_control), "{name:?}");
            assert!(keys.insert(&model.key), "{name} is there twice");
            assert!(!model.source().is_empty(), "{name}");
            let address = headphones.address(model);
            assert!(
                address
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-._~%/".contains(&b)),
                "{address}"
            );
            let parts: Vec<String> = address
                .split('/')
                .map(|part| percent_decode_str(part).decode_utf8().unwrap().into_owned())
                .collect();
            let folder = model.place.rsplit('/').next().unwrap();
            assert_eq!(parts.len(), 8, "{address}");
            assert_eq!(parts[..2].join("/"), REPOSITORY);
            assert_eq!(parts[2], headphones.revision);
            assert_eq!(parts[3], RESULTS);
            assert_eq!(parts[4..7].join("/"), model.place);
            assert_eq!(parts[7], format!("{folder}{SUFFIX}"));
        }
    }

    #[test]
    fn awkward_names_are_escaped() {
        let headphones = listed(&["A + B & C #1 (x) [y] ü 100%?"]);
        let address = headphones.address(&headphones.models()[0]);
        assert!(
            address.ends_with(
                "/A%20%2B%20B%20%26%20C%20%231%20%28x%29%20%5By%5D%20%C3%BC%20100%25%3F%20ParametricEQ.txt"
            ),
            "{address}"
        );
    }

    #[test]
    fn a_damaged_list_reads_as_nothing() {
        assert!(Headphones::read(b"").is_none());
        assert!(Headphones::read(&PACKED[..PACKED.len() / 2]).is_none());
        let revision = "a".repeat(REVISION);
        for line in [
            "no tab",
            "name\tlab/rig",
            "name\tlab/../model",
            "\tlab/rig/model",
        ] {
            let text = format!("{revision}\n{line}\n");
            assert!(Headphones::read(&packed(&text)).is_none(), "{line}");
        }
        assert!(Headphones::read(&packed("main\n")).is_none());
    }

    #[test]
    fn a_published_correction_is_read_as_written() {
        let read = correction(SAMPLE.as_bytes()).unwrap();
        let filter = |kind, hertz, gain, q| Filter::new(kind, hertz, gain, Width::Q(q), true);
        assert_eq!(
            read.filters(),
            [
                filter(Kind::LowShelf, 100., 3., 0.7).unwrap(),
                filter(Kind::Peak, 1_000., -2., 1.).unwrap(),
                filter(Kind::HighShelf, 8_000., 1., 0.7).unwrap(),
            ]
        );
        let windows = format!("\u{feff}{}", SAMPLE.replace('\n', "\r\n"));
        assert_eq!(correction(windows.as_bytes()), Some(read));
    }

    #[test]
    fn anything_else_is_refused() {
        let line = "Filter 1: ON PK Fc 100 Hz Gain 1.0 dB Q 1.00";
        let many: String = (0..11).map(|_| format!("{line}\n")).collect();
        let broken = [
            String::new(),
            "404: Not Found".to_owned(),
            "<html><body>Sign in to the network</body></html>".to_owned(),
            "Preamp: -1 dB\n".to_owned(),
            format!("{line}\n"),
            format!("Preamp: -1 dB\n{many}"),
            format!("Preamp: -90 dB\n{line}\n"),
            format!("Preamp: -1 dB\n{line}\nsomething else\n"),
            format!("Preamp: -1 dB\n{}\n", line.replace("100 Hz", "5 Hz")),
            format!("Preamp: -1 dB\n{}\n", line.replace("100 Hz", "23000 Hz")),
            format!("Preamp: -1 dB\n{}\n", line.replace("1.0 dB", "90 dB")),
            format!("Preamp: -1 dB\n{}\n", line.replace("1.00", "900")),
            format!("Preamp: -1 dB\n{}\n", line.replace("ON PK", "OFF PK")),
            format!("Preamp: -1 dB\n{}\n", line.replace("PK", "NO")),
            format!("Preamp: -1 dB\n{line}\nFilter 2: ON None\n"),
            format!("{SAMPLE}{}", "\n".repeat(LARGEST_ANSWER)),
        ];
        for answer in broken {
            assert_eq!(correction(answer.as_bytes()), None, "{answer:?}");
        }
        assert_eq!(correction(b"Preamp: -1 dB\nFilter \xff"), None);
    }

    #[test]
    fn a_search_forgives_spaces_case_and_accents() {
        let headphones = Headphones::bundled();
        let first = |query: &str| names(&headphones.search(query)).into_iter().next();
        for (query, name) in [
            ("nova 5", "SteelSeries Arctis Nova 5"),
            ("  STEELSERIES   nova5 ", "SteelSeries Arctis Nova 5"),
            ("hd650", "Sennheiser HD 650"),
            ("sennheiser hd 650", "Sennheiser HD 650"),
            ("wh-1000xm4", "Sony WH-1000XM4"),
            ("erlkonig 2", "Vision Ears Erlkönig 2"),
        ] {
            assert_eq!(first(query).as_deref(), Some(name), "{query}");
        }
        assert!(headphones.search("no such headphones").is_empty());
        assert_eq!(headphones.search("  ").len(), headphones.models().len());
    }

    #[test]
    fn an_output_names_its_own_model_and_no_neighbour() {
        let headphones = Headphones::bundled();
        for (output, expected) in [
            (
                "Słuchawki (2 \u{2014} SteelSeries Arctis Nova 5)",
                "SteelSeries Arctis Nova 5",
            ),
            (
                "Headphones (3- SteelSeries Arctis Nova 5)",
                "SteelSeries Arctis Nova 5",
            ),
            ("Słuchawki (Arctis Nova 5)", "SteelSeries Arctis Nova 5"),
            ("Headphones (3- WH-1000XM5)", "Sony WH-1000XM5"),
            (
                "Headset (HyperX Cloud II Wireless)",
                "HyperX Cloud II Wireless",
            ),
            (
                "Headset (WH-1000XM5 Hands-Free AG Audio)",
                "Sony WH-1000XM5",
            ),
        ] {
            assert_eq!(names(&headphones.guess(output)), [expected], "{output}");
        }
        let neighbours = listed(&[
            "SteelSeries Arctis Nova 5X",
            "SteelSeries Arctis Nova 7",
            "SteelSeries Arctis Nova Pro",
            "SteelSeries Arctis Nova 5",
        ]);
        let found = neighbours.guess("Słuchawki (2 \u{2014} SteelSeries Arctis Nova 5)");
        assert_eq!(names(&found), ["SteelSeries Arctis Nova 5"]);
    }

    #[test]
    fn a_name_that_fits_several_variants_offers_each() {
        let headphones = Headphones::bundled();
        let mut found = names(&headphones.guess("Headphones (WH-1000XM4)"));
        assert_eq!(found.remove(0), "Sony WH-1000XM4");
        found.sort();
        assert_eq!(
            found,
            ["Sony WH-1000XM4 (ANC Off)", "Sony WH-1000XM4 (ANC on)"]
        );
        let mut found = names(&headphones.guess("Headphones (Arctis 7)"));
        found.sort();
        assert_eq!(
            found,
            [
                "SteelSeries Arctis 7 2019 Edition",
                "SteelSeries Arctis 7 Wireless 2017"
            ]
        );
    }

    #[test]
    fn a_name_without_a_generation_offers_every_one_it_could_be() {
        let headphones = Headphones::bundled();
        for (output, expected) in [
            (
                "Słuchawki (AirPods Pro)",
                &["Apple AirPods Pro", "Apple Airpods Pro 2"][..],
            ),
            (
                "Headphones (AirPods)",
                &[
                    "Apple AirPods (1st generation)",
                    "Apple AirPods (2nd generation)",
                    "Apple AirPods (3rd generation)",
                    "Apple AirPods 2",
                    "Apple AirPods 3",
                    "Apple AirPods 4",
                ],
            ),
            (
                "Headphones (QuietComfort Earbuds)",
                &["Bose QuietComfort Earbuds", "Bose QuietComfort Earbuds II"],
            ),
        ] {
            let mut found = names(&headphones.guess(output));
            found.sort();
            assert_eq!(found, expected, "{output}");
        }
        let marked = listed(&[
            "Acme Air (2nd generation)",
            "Acme Air Gen 2",
            "Acme Air 3rd Generation",
            "Acme Air Mk2",
            "Acme Air MK II",
            "Acme Air V2",
            "Acme Air III (ANC on)",
            "Acme Air Max",
            "Acme Air 2X",
        ]);
        let found = names(&marked.guess("Headphones (Acme Air)"));
        assert_eq!(found.len(), GUESSES);
        assert!(
            found
                .iter()
                .all(|name| !name.ends_with("Max") && !name.ends_with("2X"))
        );
        let few = listed(&[
            "Acme Air",
            "Acme Air 2 LE",
            "Acme Air Gen 2",
            "Acme Air Max",
        ]);
        assert_eq!(
            names(&few.guess("Headphones (Acme Air)")),
            ["Acme Air", "Acme Air Gen 2"]
        );
    }

    #[test]
    fn a_name_with_its_number_is_not_widened_to_a_sibling() {
        let headphones = listed(&[
            "SteelSeries Arctis Nova 5",
            "SteelSeries Arctis Nova 5X",
            "SteelSeries Arctis Nova 7",
            "Sony WH-1000XM5",
            "Sony WH-1000XM6",
            "Sony WH-1000XM5S",
            "HyperX Cloud II Wireless",
            "HyperX Cloud III Wireless",
            "HyperX Cloud Wireless",
        ]);
        for (output, expected) in [
            ("Headset (Arctis Nova 5)", "SteelSeries Arctis Nova 5"),
            ("Headphones (3- WH-1000XM5)", "Sony WH-1000XM5"),
            (
                "Headset (HyperX Cloud II Wireless)",
                "HyperX Cloud II Wireless",
            ),
        ] {
            assert_eq!(names(&headphones.guess(output)), [expected], "{output}");
        }
    }

    #[test]
    fn speakers_screens_and_virtual_devices_name_nothing() {
        let headphones = Headphones::bundled();
        for output in [
            "Głośniki (Realtek(R) Audio)",
            "27G1G4 (NVIDIA High Definition Audio)",
            "SteelSeries Sonar - Media (SteelSeries Sonar Virtual Audio Device)",
            "Speakers (NVIDIA Broadcast)",
            "Speakers (High Definition Audio Device)",
            "Headphones",
            "",
        ] {
            assert_eq!(names(&headphones.guess(output)), [""; 0], "{output}");
        }
    }
}
