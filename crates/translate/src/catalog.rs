pub const FIRST_OTHER_SCRIPT: char = '\u{370}';
const PACKS: &str = include_str!("packs.tsv");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Language {
    Albanian,
    Catalan,
    ChineseSimplified,
    ChineseTraditional,
    Czech,
    English,
    French,
    German,
    Indonesian,
    Italian,
    Japanese,
    Korean,
    Persian,
    Polish,
    Portuguese,
    Russian,
    Spanish,
    Turkish,
    Ukrainian,
    Vietnamese,
}

impl Language {
    pub const ALL: [Self; 20] = [
        Self::Albanian,
        Self::Catalan,
        Self::ChineseSimplified,
        Self::ChineseTraditional,
        Self::Czech,
        Self::English,
        Self::French,
        Self::German,
        Self::Indonesian,
        Self::Italian,
        Self::Japanese,
        Self::Korean,
        Self::Persian,
        Self::Polish,
        Self::Portuguese,
        Self::Russian,
        Self::Spanish,
        Self::Turkish,
        Self::Ukrainian,
        Self::Vietnamese,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Self::Albanian => "sq",
            Self::Catalan => "ca",
            Self::ChineseSimplified => "zh",
            Self::ChineseTraditional => "zh_hant",
            Self::Czech => "cs",
            Self::English => "en",
            Self::French => "fr",
            Self::German => "de",
            Self::Indonesian => "id",
            Self::Italian => "it",
            Self::Japanese => "ja",
            Self::Korean => "ko",
            Self::Persian => "fa",
            Self::Polish => "pl",
            Self::Portuguese => "pt",
            Self::Russian => "ru",
            Self::Spanish => "es",
            Self::Turkish => "tr",
            Self::Ukrainian => "uk",
            Self::Vietnamese => "vi",
        }
    }

    pub fn read(tag: &str) -> Option<Self> {
        let tag = tag.to_ascii_lowercase().replace('_', "-");
        let mut parts = tag.split('-');
        let base = parts.next()?;
        if base == "zh" {
            return Some(
                match parts.any(|part| matches!(part, "hant" | "tw" | "hk" | "mo")) {
                    true => Self::ChineseTraditional,
                    false => Self::ChineseSimplified,
                },
            );
        }
        Self::ALL
            .into_iter()
            .find(|language| language.code() == base)
    }

    pub fn is_chinese(self) -> bool {
        matches!(self, Self::ChineseSimplified | Self::ChineseTraditional)
    }

    pub fn is_latin(self) -> bool {
        !matches!(
            self,
            Self::Japanese | Self::Korean | Self::Persian | Self::Russian | Self::Ukrainian
        ) && !self.is_chinese()
    }

    pub fn understood_by(self, reader: Self) -> bool {
        self == reader || self.is_chinese() && reader.is_chinese()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Pair {
    pub from: Language,
    pub to: Language,
}

pub struct PackFile {
    pub name: &'static str,
    pub size: u64,
    pub hash: &'static str,
}

impl Pair {
    pub fn all() -> impl Iterator<Item = Self> {
        Language::ALL
            .into_iter()
            .flat_map(|from| Language::ALL.map(|to| Self { from, to }))
            .filter(|pair| pair.exists())
    }

    pub fn exists(self) -> bool {
        self.files().next().is_some()
    }

    pub fn folder(self) -> String {
        format!("{}-{}", self.from.code(), self.to.code())
    }

    pub fn files(self) -> impl Iterator<Item = PackFile> {
        let folder = self.folder();
        PACKS.lines().filter_map(move |line| {
            let mut parts = line.split('\t');
            if parts.next()? != folder {
                return None;
            }
            Some(PackFile {
                name: parts.next()?,
                size: parts.next()?.parse().ok()?,
                hash: parts.next()?,
            })
        })
    }
}

pub fn route(from: Language, to: Language) -> Option<Vec<Pair>> {
    if from.understood_by(to) {
        return None;
    }
    let direct = Pair { from, to };
    if direct.exists() {
        return Some(vec![direct]);
    }
    let middle = Language::English;
    let steps = vec![Pair { from, to: middle }, Pair { from: middle, to }];
    steps.iter().all(|step| step.exists()).then_some(steps)
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP: [&str; 21] = [
        "ca", "cs", "de", "en-US", "es", "fa", "fr", "id", "it", "ja", "ko", "pl", "pt-BR",
        "pt-PT", "ru", "sq", "tr", "uk", "vi", "zh-CN", "zh-TW",
    ];

    #[test]
    fn every_language_of_the_app_reaches_every_other() {
        for from in APP {
            for to in APP {
                let (from, to) = (Language::read(from).unwrap(), Language::read(to).unwrap());
                let steps = route(from, to).map_or(0, |steps| steps.len());
                let expected = match (from, to) {
                    _ if from.understood_by(to) => 0,
                    (Language::English, _) | (_, Language::English) => 1,
                    _ => 2,
                };
                assert_eq!(steps, expected, "{from:?} to {to:?}");
            }
        }
    }

    #[test]
    fn every_pack_names_a_model_and_its_vocabulary() {
        assert_eq!(Pair::all().count(), 38);
        for pair in Pair::all() {
            let mut names = pair.files().map(|file| file.name).collect::<Vec<_>>();
            names.sort_unstable();
            assert!(
                names == ["model.bin", "vocab.spm"]
                    || names == ["model.bin", "source.spm", "target.spm"],
                "{names:?}"
            );
            assert!(pair.files().all(|file| file.hash.len() == 64));
        }
    }
}
