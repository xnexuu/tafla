use std::f64::consts::SQRT_2;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use music::effects::{Doses, Effect, TURNS};
use music::equalizer::{Curve, Filter, Kind, MAX_FILTERS, Preamp, Width};
use music::speed::{PITCHES, SPEEDS, Tempo};
use sha2::{Digest as _, Sha256};

const FAMILY: &str = "TAFLA";
const PREFIX: &str = "TAFLA1-";
const VERSION: u8 = 1;
const MAX_TEXT: usize = 4096;
const MAX_NAME: usize = 60;
const CHECKSUM: usize = 4;
const AUTO: u8 = 0;
const MANUAL: u8 = 1;
const KIND_BITS: u8 = 0b111;
const ENABLED_BIT: u8 = 1 << 3;
const WIDTH_SHIFT: u8 = 4;
const WIDTH_Q: u8 = 0;
const WIDTH_OCTAVES: u8 = 1;
const WIDTH_BAND: u8 = 2;
const WHOLE: f32 = 100.;
const TURN: u8 = 128;
const SPEED: u8 = 129;
const PITCH: u8 = 130;
const TENTHS: f32 = 10.;

#[derive(Clone, Debug, PartialEq)]
pub struct SoundCode {
    pub name: String,
    pub curve: Curve,
    pub effects: Vec<(Effect, f32)>,
    pub turn: Option<f32>,
    pub tempo: Option<Tempo>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadCode {
    Missing,
    Newer,
    Damaged,
}

impl SoundCode {
    pub fn new(name: &str, curve: Curve, doses: &Doses, turn: f32, tempo: Tempo) -> Self {
        let effects = Effect::ALL
            .into_iter()
            .filter_map(|effect| {
                let dose = doses[effect as usize];
                dose.on().then(|| (effect, dose.strength()))
            })
            .collect();
        Self {
            name: clean(name),
            curve,
            effects,
            turn: doses[Effect::Circling as usize].on().then(|| turn.round()),
            tempo: tempo.changes().then_some(tempo),
        }
    }

    pub fn write(&self) -> String {
        let name = clean(&self.name);
        let mut body = vec![VERSION, name.len() as u8];
        body.extend_from_slice(name.as_bytes());
        match self.curve.preamp() {
            Preamp::Auto => body.push(AUTO),
            Preamp::Manual(db) => {
                body.push(MANUAL);
                push(&mut body, db);
            }
        }
        body.push(self.curve.filters().len() as u8);
        for filter in self.curve.filters() {
            write_filter(&mut body, filter);
        }
        let tempo = self.tempo.map(|tempo| {
            let speed = (tempo.speed() * WHOLE).round() as u8;
            let pitch = (!tempo.is_tied())
                .then(|| ((tempo.own_pitch() - PITCHES.start()) * TENTHS).round() as u8);
            [Some([SPEED, speed]), pitch.map(|pitch| [PITCH, pitch])]
        });
        let tempo = tempo.into_iter().flatten().flatten();
        let extras = usize::from(self.turn.is_some()) + tempo.clone().count();
        body.push((self.effects.len() + extras) as u8);
        for (effect, strength) in &self.effects {
            body.push(number(*effect));
            body.push((strength * WHOLE).round().clamp(0., WHOLE) as u8);
        }
        if let Some(turn) = self.turn {
            body.extend_from_slice(&[TURN, turn as u8]);
        }
        body.extend(tempo.flatten());
        seal(body)
    }

    pub fn read(text: &str) -> Result<Self, BadCode> {
        if text.len() > MAX_TEXT {
            return Err(BadCode::Missing);
        }
        let mut words = text.split_whitespace().map(|word| {
            word.trim_matches(['`', '"', '\'', '<', '>', '*', '.', ',', '„', '“', '”'])
        });
        let Some(encoded) = words.clone().find_map(|word| word.strip_prefix(PREFIX)) else {
            return Err(match words.any(newer) {
                true => BadCode::Newer,
                false => BadCode::Missing,
            });
        };
        let bytes = URL_SAFE_NO_PAD
            .decode(encoded)
            .map_err(|_| BadCode::Damaged)?;
        match bytes.first() {
            Some(&VERSION) => {}
            Some(&version) if version > VERSION => return Err(BadCode::Newer),
            _ => return Err(BadCode::Damaged),
        }
        let end = bytes.len().checked_sub(CHECKSUM).ok_or(BadCode::Damaged)?;
        let (body, checksum) = bytes.split_at(end);
        if checksum != &Sha256::digest(body)[..CHECKSUM] {
            return Err(BadCode::Damaged);
        }
        Self::parse(body).ok_or(BadCode::Damaged)
    }

    fn parse(body: &[u8]) -> Option<Self> {
        let mut reader = Reader(body);
        reader.byte()?;
        let length = reader.byte()?;
        let name = std::str::from_utf8(reader.take(usize::from(length))?).ok()?;
        let preamp = match reader.byte()? {
            AUTO => Preamp::Auto,
            MANUAL => Preamp::Manual(reader.number()?),
            _ => return None,
        };
        let count = usize::from(reader.byte()?);
        if count > MAX_FILTERS {
            return None;
        }
        let filters = (0..count)
            .map(|_| reader.filter())
            .collect::<Option<Vec<_>>>()?;
        let mut effects: Vec<(Effect, f32)> = Vec::new();
        let mut turn = None;
        let (mut speed, mut pitch) = (None, None);
        for _ in 0..reader.byte()? {
            let id = reader.byte()?;
            let percent = f32::from(reader.byte()?);
            if id == TURN {
                turn = TURNS.contains(&percent).then_some(percent);
                turn?;
                continue;
            }
            if id == SPEED {
                speed = Some(percent / WHOLE).filter(|speed| SPEEDS.contains(speed));
                speed?;
                continue;
            }
            if id == PITCH {
                pitch = Some(percent / TENTHS + PITCHES.start())
                    .filter(|pitch| PITCHES.contains(pitch));
                pitch?;
                continue;
            }
            let Some(effect) = Effect::ALL.into_iter().find(|effect| number(*effect) == id) else {
                continue;
            };
            if percent > WHOLE || effects.iter().any(|(held, _)| *held == effect) {
                return None;
            }
            effects.push((effect, percent / WHOLE));
        }
        reader.0.is_empty().then_some(())?;
        Some(Self {
            name: clean(name),
            curve: Curve::new(preamp, filters).ok()?,
            effects,
            turn,
            tempo: speed
                .map(|speed| Tempo::apart(speed, pitch.unwrap_or_default()).tie(pitch.is_none())),
        })
    }
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(taken)
    }

    fn byte(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }

    fn number(&mut self) -> Option<f64> {
        let short = f32::from_le_bytes(self.take(4)?.try_into().ok()?);
        short
            .to_string()
            .parse::<f64>()
            .ok()
            .filter(|value| value.is_finite())
    }

    fn filter(&mut self) -> Option<Filter> {
        let flags = self.byte()?;
        let kind = kind(flags & KIND_BITS)?;
        let frequency = self.number()?;
        let gain = match kind.has_gain() {
            true => self.number()?,
            false => 0.,
        };
        let width = match flags >> WIDTH_SHIFT {
            WIDTH_Q => Width::Q(self.number()?),
            WIDTH_OCTAVES => Width::Octaves(self.number()?),
            WIDTH_BAND => Width::Q(SQRT_2),
            _ => return None,
        };
        Filter::new(kind, frequency, gain, width, flags & ENABLED_BIT != 0).ok()
    }
}

fn write_filter(body: &mut Vec<u8>, filter: &Filter) {
    let (width, value) = match filter.width() {
        Width::Q(q) if q == SQRT_2 => (WIDTH_BAND, None),
        Width::Q(q) => (WIDTH_Q, Some(q)),
        Width::Octaves(octaves) => (WIDTH_OCTAVES, Some(octaves)),
    };
    let enabled = match filter.enabled() {
        true => ENABLED_BIT,
        false => 0,
    };
    body.push(kind_number(filter.kind()) | enabled | width << WIDTH_SHIFT);
    push(body, filter.frequency());
    if filter.kind().has_gain() {
        push(body, filter.gain());
    }
    if let Some(value) = value {
        push(body, value);
    }
}

fn push(body: &mut Vec<u8>, value: f64) {
    body.extend_from_slice(&(value as f32).to_le_bytes());
}

fn seal(mut body: Vec<u8>) -> String {
    let digest = Sha256::digest(&body);
    body.extend_from_slice(&digest[..CHECKSUM]);
    format!("{PREFIX}{}", URL_SAFE_NO_PAD.encode(body))
}

fn newer(word: &str) -> bool {
    word.strip_prefix(FAMILY)
        .and_then(|rest| rest.split_once('-'))
        .is_some_and(|(version, _)| {
            !version.is_empty() && version.bytes().all(|byte| byte.is_ascii_digit())
        })
}

fn number(effect: Effect) -> u8 {
    match effect {
        Effect::Circling => 1,
        Effect::Reverb => 2,
        Effect::NextDoor => 3,
        Effect::LoFi => 4,
        Effect::Subwoofer => 5,
        Effect::NightMode => 6,
        Effect::Karaoke => 7,
        Effect::Pump => 8,
    }
}

fn kind_number(kind: Kind) -> u8 {
    match kind {
        Kind::Peak => 0,
        Kind::LowShelf => 1,
        Kind::HighShelf => 2,
        Kind::LowPass => 3,
        Kind::HighPass => 4,
        Kind::Notch => 5,
        Kind::BandPass => 6,
        Kind::AllPass => 7,
    }
}

fn kind(number: u8) -> Option<Kind> {
    Kind::ALL
        .into_iter()
        .find(|kind| kind_number(*kind) == number)
}

fn clean(name: &str) -> String {
    let visible: String = name.chars().filter(|letter| !hidden(*letter)).collect();
    let capped: String = visible.trim().chars().take(MAX_NAME).collect();
    capped.trim_end().to_owned()
}

fn hidden(letter: char) -> bool {
    letter.is_control()
        || matches!(
            letter,
            '\u{61c}'
                | '\u{200b}'
                | '\u{200e}'
                | '\u{200f}'
                | '\u{2028}'..='\u{202e}'
                | '\u{2060}'..='\u{2069}'
                | '\u{feff}'
        )
}

#[cfg(test)]
mod tests {
    use music::effects::{Dose, SILENT};

    use super::*;

    const EXAMPLE: &str = "TAFLA1-AQlOb2NueSBiYXMBAACQwAIoAAB6QgAAkEAoAAD6RQAAAMABAiM5rYcI";

    fn band(frequency: f64, gain: f64) -> Filter {
        Filter::new(Kind::Peak, frequency, gain, Width::Q(SQRT_2), true).unwrap()
    }

    fn example() -> SoundCode {
        let mut doses = SILENT;
        doses[Effect::Reverb as usize] = Dose::new(true, 0.35);
        let filters = vec![band(62.5, 4.5), band(8_000., -2.)];
        let curve = Curve::new(Preamp::Manual(-4.5), filters).unwrap();
        SoundCode::new("Nocny bas", curve, &doses, 8., Tempo::USUAL)
    }

    fn body(name: &[u8], rest: &[u8]) -> Vec<u8> {
        let mut body = vec![VERSION, name.len() as u8];
        body.extend_from_slice(name);
        body.extend_from_slice(rest);
        body
    }

    fn one_filter(flags: u8, numbers: &[f32]) -> Vec<u8> {
        let mut rest = vec![AUTO, 1, flags];
        for number in numbers {
            rest.extend_from_slice(&number.to_le_bytes());
        }
        rest.push(0);
        body(b"x", &rest)
    }

    #[test]
    fn a_known_sound_keeps_its_code() {
        assert_eq!(example().write(), EXAMPLE);
        assert_eq!(SoundCode::read(EXAMPLE), Ok(example()));
    }

    #[test]
    fn every_kind_and_width_round_trips() {
        let mut filters: Vec<_> = Kind::ALL
            .into_iter()
            .map(|kind| Filter::new(kind, 31.25, 3.2, Width::Q(0.7), true).unwrap())
            .collect();
        filters.push(Filter::new(Kind::Peak, 24_000., -24., Width::Octaves(0.01), false).unwrap());
        filters.resize(MAX_FILTERS, band(1_000., 0.5));
        let mut doses = SILENT;
        for effect in Effect::ALL {
            doses[effect as usize] = Dose::new(true, effect.usual_strength());
        }
        let curve = Curve::new(Preamp::Auto, filters).unwrap();
        let sound = SoundCode::new("Żółta łódź 🎧", curve, &doses, 5., Tempo::apart(1.13, -4.7));
        assert_eq!(sound.turn, Some(5.));
        assert_eq!(SoundCode::read(&sound.write()), Ok(sound));
    }

    #[test]
    fn a_code_is_found_inside_a_chat_message() {
        for before in [
            "masz, spróbuj:",
            "TAFLA:",
            "TAFLA",
            "TAFLA-3",
            "TAFLA2-abcd",
        ] {
            let message = format!("{before} `{EXAMPLE}`\n");
            assert_eq!(SoundCode::read(&message), Ok(example()), "{before}");
        }
        assert_eq!(SoundCode::read("TAFLA: TAFLA2-abcd"), Err(BadCode::Newer));
    }

    #[test]
    fn cut_and_changed_codes_are_refused() {
        for length in PREFIX.len()..EXAMPLE.len() {
            assert!(SoundCode::read(&EXAMPLE[..length]).is_err(), "{length}");
        }
        for at in PREFIX.len()..EXAMPLE.len() {
            let mut changed = EXAMPLE.as_bytes().to_vec();
            changed[at] = match changed[at] {
                b'A' => b'B',
                _ => b'A',
            };
            let changed = String::from_utf8(changed).unwrap();
            assert!(SoundCode::read(&changed).is_err(), "{at}");
        }
    }

    #[test]
    fn text_without_a_code_and_huge_text_are_refused() {
        for text in ["", "Preamp: -6 dB", "TAFLA", "TAFLAX-abc"] {
            assert_eq!(SoundCode::read(text), Err(BadCode::Missing), "{text}");
        }
        let huge = format!("{PREFIX}{}", "A".repeat(1 << 20));
        assert_eq!(SoundCode::read(&huge), Err(BadCode::Missing));
        assert_eq!(SoundCode::read("TAFLA1-%%%"), Err(BadCode::Damaged));
        assert_eq!(SoundCode::read("TAFLA1-"), Err(BadCode::Damaged));
    }

    #[test]
    fn a_later_version_is_told_apart() {
        assert_eq!(SoundCode::read("TAFLA2-abcd"), Err(BadCode::Newer));
        assert_eq!(
            SoundCode::read(&seal(vec![VERSION + 1, 0, 0, 0])),
            Err(BadCode::Newer)
        );
        assert_eq!(
            SoundCode::read(&seal(vec![0, 0, 0, 0, 0])),
            Err(BadCode::Damaged)
        );
    }

    #[test]
    fn hostile_numbers_and_lengths_are_refused() {
        let peak = ENABLED_BIT;
        let hostile = [
            one_filter(peak, &[f32::NAN, 0., 1.]),
            one_filter(peak, &[1_000., f32::INFINITY, 1.]),
            one_filter(peak, &[1_000., 90., 1.]),
            one_filter(peak, &[1., 0., 1.]),
            one_filter(peak, &[1_000., 0., 0.]),
            one_filter(peak | 3 << WIDTH_SHIFT, &[1_000., 0.]),
            body(b"x", &[MANUAL, 0, 0, 0xc0, 0x7f, 0, 0]),
            body(b"x", &[2, 0, 0]),
            body(b"x", &[AUTO, MAX_FILTERS as u8 + 1, 0]),
            body(b"x", &[AUTO, 255]),
            body(b"x", &[AUTO, 0, 255]),
            body(b"x", &[AUTO, 0, 1, 2, 101]),
            body(b"x", &[AUTO, 0, 0, 7]),
            body(b"x", &[AUTO, 0, 1, TURN, 0]),
            body(b"x", &[AUTO, 0, 1, TURN, 21]),
            body(b"x", &[AUTO, 0, 1, SPEED, 49]),
            body(b"x", &[AUTO, 0, 1, SPEED, 151]),
            body(b"x", &[AUTO, 0, 1, PITCH, 121]),
            body(&[0xff, 0xfe], &[AUTO, 0, 0]),
            vec![VERSION, 200, b'x'],
        ];
        for body in hostile {
            let code = seal(body);
            assert_eq!(SoundCode::read(&code), Err(BadCode::Damaged), "{code}");
        }
    }

    #[test]
    fn a_hostile_name_is_cleaned_and_capped() {
        let name = format!(" \u{202e}a\nb\u{0}\u{2066}{} ", "c".repeat(200));
        let read = SoundCode::read(&seal(body(name.as_bytes(), &[AUTO, 0, 0]))).unwrap();
        assert_eq!(read.name, format!("ab{}", "c".repeat(MAX_NAME - 2)));
    }

    #[test]
    fn a_speed_travels_with_the_sound() {
        for tempo in [
            Tempo::tied(0.5),
            Tempo::tied(1.25),
            Tempo::apart(1., -6.),
            Tempo::apart(1.5, 0.),
        ] {
            let sound = SoundCode::new("x", example().curve, &SILENT, 8., tempo);
            let read = SoundCode::read(&sound.write()).unwrap().tempo.unwrap();
            assert_eq!(read, tempo);
        }
        assert_eq!(example().tempo, None);
    }

    #[test]
    fn an_unknown_effect_is_skipped() {
        let read = SoundCode::read(&seal(body(b"x", &[AUTO, 0, 2, 200, 255, 2, 40]))).unwrap();
        assert_eq!(read.effects, [(Effect::Reverb, 0.4)]);
    }

    #[test]
    fn effect_numbers_are_distinct() {
        let mut numbers = Effect::ALL.map(number).to_vec();
        numbers.sort_unstable();
        numbers.dedup();
        assert_eq!(numbers.len(), Effect::ALL.len());
    }
}
