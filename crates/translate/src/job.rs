use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use anyhow::{Context as _, Result, anyhow};

use crate::catalog::{FIRST_OTHER_SCRIPT, Language, Pair, route};
use crate::detect;
use crate::lines::sung;
use crate::pack::Pack;
use crate::slang::Glossary;
use crate::thread::Priority;
use crate::wording;

const MOST_THREADS: usize = 8;
const COPIED_WORDS: usize = 4;

#[derive(Clone, Debug)]
pub struct Order {
    pub folder: PathBuf,
    pub lines: Vec<String>,
    pub from: Language,
    pub to: Language,
    pub threads: usize,
    pub priority: Priority,
}

pub type Translation = Vec<Option<String>>;

pub struct Job {
    cancelled: Arc<AtomicBool>,
}

impl Job {
    pub fn start(
        order: Order,
        done: impl FnOnce(Result<Option<Translation>>) + Send + 'static,
    ) -> Result<Self> {
        let cancelled = Arc::new(AtomicBool::new(false));
        let flag = cancelled.clone();
        std::thread::Builder::new()
            .name("translate".to_owned())
            .spawn(move || {
                order.priority.apply();
                let result = catch_unwind(AssertUnwindSafe(|| order.run(&flag)))
                    .unwrap_or_else(|_| Err(anyhow!("the translation broke off")));
                done(result);
            })
            .context("cannot start a thread for the translation")?;
        Ok(Self { cancelled })
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        self.cancel();
    }
}

struct Text {
    language: Language,
    now: String,
    changed: bool,
}

impl Order {
    pub fn run(&self, cancelled: &AtomicBool) -> Result<Option<Translation>> {
        let mut places = HashMap::new();
        let mut texts = Vec::new();
        let owners = self
            .lines
            .iter()
            .map(|line| {
                let line = line.trim();
                if !sung(line) {
                    return None;
                }
                Some(*places.entry(line).or_insert_with(|| {
                    texts.push(Text {
                        language: detect::line(line, self.from, &[Language::English, self.to]),
                        now: line.to_owned(),
                        changed: false,
                    });
                    texts.len() - 1
                }))
            })
            .collect::<Vec<_>>();

        for step in route(self.from, self.to).unwrap_or_default() {
            if !self.step(step, &mut texts, cancelled)? {
                return Ok(None);
            }
        }

        Ok(Some(
            owners
                .into_iter()
                .zip(&self.lines)
                .map(|(owner, line)| {
                    let text = &texts[owner?];
                    let shown = tidy(line, &text.now);
                    (text.changed && text.language == self.to && !same(&shown, line))
                        .then_some(shown)
                })
                .collect(),
        ))
    }

    fn step(&self, step: Pair, texts: &mut [Text], cancelled: &AtomicBool) -> Result<bool> {
        let waiting = texts
            .iter()
            .enumerate()
            .filter(|(_, text)| text.language == step.from)
            .map(|(at, _)| at)
            .collect::<Vec<_>>();
        if waiting.is_empty() {
            return Ok(!cancelled.load(Ordering::Relaxed));
        }
        let pack = Pack::load(Path::new(&self.folder), step)?;
        let reader = Reader::new(
            &pack,
            step,
            waiting.iter().map(|&at| texts[at].now.as_str()),
        );
        let next = AtomicUsize::new(0);
        let found = Mutex::new(Vec::with_capacity(waiting.len()));
        let work = || {
            while let Some(&at) = waiting.get(next.fetch_add(1, Ordering::Relaxed)) {
                if cancelled.load(Ordering::Relaxed) {
                    break;
                }
                let text = reader.translate(&texts[at].now, cancelled);
                found
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push((at, text));
            }
        };
        let more = self.threads.clamp(1, MOST_THREADS).min(waiting.len()) - 1;
        std::thread::scope(|scope| {
            for _ in 0..more {
                scope.spawn(|| {
                    self.priority.apply();
                    work();
                });
            }
            work();
        });
        if cancelled.load(Ordering::Relaxed) {
            return Ok(false);
        }
        for (at, text) in found.into_inner().unwrap_or_else(PoisonError::into_inner) {
            if let Some(now) = text {
                texts[at] = Text {
                    language: step.to,
                    now,
                    changed: true,
                };
            }
        }
        Ok(true)
    }
}

fn same(left: &str, right: &str) -> bool {
    let letters = |text: &str| {
        text.chars()
            .filter(|letter| letter.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect::<String>()
    };
    letters(left) == letters(right)
}

struct Reader<'a> {
    pack: &'a Pack,
    step: Pair,
    glossary: Option<&'static Glossary>,
    slangy: bool,
}

impl<'a> Reader<'a> {
    fn new<'b>(pack: &'a Pack, step: Pair, lines: impl Iterator<Item = &'b str>) -> Self {
        let mut reader = Self {
            pack,
            step,
            glossary: Glossary::of(step.from),
            slangy: false,
        };
        if let Some(glossary) = reader.glossary {
            let lines = lines.map(|line| reader.spelled(line)).collect::<Vec<_>>();
            reader.slangy = glossary.slangy(lines.iter().map(String::as_str));
        }
        reader
    }

    fn spelled(&self, line: &str) -> String {
        wording::spelled(line, self.step.from, |word| self.pack.knows(word))
    }

    fn translate(&self, line: &str, cancelled: &AtomicBool) -> Option<String> {
        let mut out = String::new();
        for part in wording::parts(line) {
            if !part.sung {
                out.push_str(&part.text);
                continue;
            }
            let text = self.part(&part.text, cancelled)?;
            let goes_on = part.text.starts_with(char::is_lowercase)
                || part.text.starts_with("I ")
                || part.text.starts_with("I'");
            match !out.is_empty() && goes_on {
                true => out.push_str(&wording::small(&text, self.step.to)),
                false => out.push_str(&text),
            }
        }
        Some(out)
    }

    fn part(&self, text: &str, cancelled: &AtomicBool) -> Option<String> {
        if wording::shouted(text) {
            let calm = wording::calm(text);
            return Some(wording::shout(&self.part(&calm, cancelled)?, self.step.to));
        }
        if let Some((unit, gaps)) = wording::repeated(text) {
            let unit = tidy(unit, &self.plain(unit, cancelled)?);
            return Some(wording::repeat(&unit, &gaps, self.step.to));
        }
        self.plain(text, cancelled)
    }

    fn plain(&self, text: &str, cancelled: &AtomicBool) -> Option<String> {
        let mut line = self.spelled(text);
        if let Some(glossary) = self.glossary {
            line = glossary.plain(&line, self.slangy);
        }
        let translation = self.pack.translate(&line, cancelled)?;
        Some(without_copy(&line, translation, self.step.to))
    }
}

fn without_copy(line: &str, translation: String, to: Language) -> String {
    if to.is_latin() {
        return translation;
    }
    let Some(own) = translation.find(|letter: char| letter >= FIRST_OTHER_SCRIPT) else {
        return translation;
    };
    let (copy, rest) = translation.split_at(own);
    let copied = line.trim_end_matches(|letter: char| !letter.is_alphanumeric());
    let words = copy
        .split_whitespace()
        .filter(|word| word.contains(char::is_alphabetic));
    if !copy.starts_with(copied) && words.count() < COPIED_WORDS {
        return translation;
    }
    match rest.matches('(').count() < rest.matches(')').count() {
        true => rest.replacen(')', "", 1),
        false => rest.to_owned(),
    }
}

fn tidy(line: &str, translation: &str) -> String {
    let quotes = [
        '"', '\u{201c}', '\u{201d}', '\u{201e}', '«', '»', '「', '」',
    ];
    let mut shown = translation.to_owned();
    if !line.contains(quotes) {
        shown.retain(|letter| !quotes.contains(&letter));
    }
    for (open, close) in [('\u{bf}', '?'), ('\u{a1}', '!')] {
        if !shown.contains(close) {
            shown.retain(|letter| letter != open);
        }
    }
    if line.trim_end().ends_with(char::is_alphanumeric) {
        shown.truncate(shown.trim_end_matches(['.', '。', ',', ' ']).len());
    }
    shown
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    fn order(lines: &[&str], to: Language) -> Order {
        Order {
            folder: std::env::temp_dir().join("no-packs-live-here"),
            lines: lines.iter().map(|&line| line.to_owned()).collect(),
            from: Language::Polish,
            to,
            threads: 4,
            priority: Priority::Normal,
        }
    }

    #[test]
    fn a_translation_ends_as_its_line_does() {
        assert_eq!(
            tidy("이 밤이 끝나기 전에", "Zanim noc się skończy."),
            "Zanim noc się skończy"
        );
        assert_eq!(
            tidy("Mama mówiła: synu", "Mom said, \"Son"),
            "Mom said, Son"
        );
        assert_eq!(tidy("Koniec.", "The end."), "The end.");
        assert_eq!(tidy("You broke", "\u{bf}Te rompiste"), "Te rompiste");
        assert_eq!(tidy("\"Tak\" mówi", "\"Yes\" he says"), "\"Yes\" he says");
    }

    #[test]
    fn a_repeated_line_is_cut_off_its_translation() {
        let cut = |line: &str, text: &str| without_copy(line, text.to_owned(), Language::Korean);
        assert_eq!(cut("Leave it on", "Leave it on (켜 두세요.)"), "켜 두세요.");
        assert_eq!(cut("I hear it.", "I hear it 난 들어"), "난 들어");
        assert_eq!(cut("I never said it", "I have never said it 난"), "난");
        assert_eq!(cut("Madrid", "Madrid"), "Madrid");
        assert_eq!(cut("Play the DJ", "DJ 틀어"), "DJ 틀어");
    }

    #[test]
    fn nothing_to_translate_needs_no_pack() {
        let off = AtomicBool::new(false);
        let quiet = order(&["", "♪", "(yeah, yeah)"], Language::German);
        assert_eq!(quiet.run(&off).unwrap(), Some(vec![None; 3]));
        let same = order(&["Wracam do domu nad ranem"], Language::Polish);
        assert_eq!(same.run(&off).unwrap(), Some(vec![None]));
        assert_eq!(quiet.run(&AtomicBool::new(true)).unwrap(), None);
    }

    #[test]
    fn a_missing_pack_is_an_error_and_not_a_crash() {
        let (sender, receiver) = mpsc::channel();
        let order = order(&["Wracam do domu nad ranem"], Language::German);
        let job = Job::start(order, move |result| sender.send(result).unwrap()).unwrap();
        assert!(receiver.recv().unwrap().is_err());
        drop(job);
    }
}
