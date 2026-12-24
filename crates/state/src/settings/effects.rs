use std::collections::BTreeMap;

use gpui::Context;
use music::effects::{Dose, Doses, Effect, SILENT, TURN, TURNS};
use music::speed::Tempo;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::AppSettings;

const WHOLE: f32 = 100.;
const STRENGTH: &str = "_strength";
const CIRCLING_TURN: &str = "circling_turn";
const SPEED: &str = "speed";
const PITCH: &str = "pitch";
const PITCH_TIED: &str = "pitch_follows_speed";
const LENT: &str = "reverb_before_slowed";
const LENT_STRENGTH: &str = "reverb_before_slowed_strength";
const LENT_ON: &str = "on";
const LENT_OFF: &str = "off";
const LENT_NONE: &str = "none";

#[derive(Clone, Debug)]
pub(super) struct Effects(
    pub(super) Doses,
    pub(super) f32,
    pub(super) Tempo,
    pub(super) Option<Dose>,
);

#[derive(Serialize)]
#[serde(untagged)]
enum Stored {
    On(bool),
    Number(f32),
    Word(&'static str),
}

impl Default for Effects {
    fn default() -> Self {
        Self(SILENT, TURN, Tempo::USUAL, None)
    }
}

impl Serialize for Effects {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let turn = (self.1 * 10.).round() / 10.;
        let doses = Effect::ALL.into_iter().flat_map(|effect| {
            let dose = self.0[effect as usize];
            let percent = (dose.strength() * WHOLE).round();
            [
                (effect.id().to_owned(), Stored::On(dose.on())),
                (strength_key(effect), Stored::Number(percent)),
            ]
        });
        let rounded = |value: f32, parts: f32| (value * parts).round() / parts;
        let tempo = self.2;
        let lent = match self.3 {
            Some(dose) if dose.on() => LENT_ON,
            Some(_) => LENT_OFF,
            None => LENT_NONE,
        };
        let lent_strength = self.3.map_or(0., Dose::strength);
        serializer.collect_map(doses.chain([
            (CIRCLING_TURN.to_owned(), Stored::Number(turn)),
            (
                SPEED.to_owned(),
                Stored::Number(rounded(tempo.speed() * WHOLE, 1.)),
            ),
            (
                PITCH.to_owned(),
                Stored::Number(rounded(tempo.own_pitch(), 10.)),
            ),
            (PITCH_TIED.to_owned(), Stored::On(tempo.is_tied())),
            (LENT.to_owned(), Stored::Word(lent)),
            (
                LENT_STRENGTH.to_owned(),
                Stored::Number(rounded(lent_strength * WHOLE, 1.)),
            ),
        ]))
    }
}

impl<'de> Deserialize<'de> for Effects {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut stored = BTreeMap::<String, serde_json::Value>::deserialize(deserializer)?;
        let mut doses = SILENT;
        for effect in Effect::ALL {
            let dose = &mut doses[effect as usize];
            let on = match stored.remove(effect.id()) {
                Some(on) => serde_json::from_value(on).map_err(D::Error::custom)?,
                None => dose.on(),
            };
            let strength = match stored.remove(&strength_key(effect)) {
                Some(percent) => {
                    serde_json::from_value::<f32>(percent).map_err(D::Error::custom)? / WHOLE
                }
                None => dose.strength(),
            };
            *dose = Dose::new(on, strength);
        }
        let turn = match stored.remove(CIRCLING_TURN) {
            Some(turn) => serde_json::from_value::<f32>(turn).map_err(D::Error::custom)?,
            None => TURN,
        };
        let usual = Tempo::USUAL;
        let tied = match stored.remove(PITCH_TIED) {
            Some(tied) => serde_json::from_value(tied).map_err(D::Error::custom)?,
            None => usual.is_tied(),
        };
        let lent = match stored.remove(LENT) {
            Some(lent) => serde_json::from_value::<String>(lent).map_err(D::Error::custom)?,
            None => LENT_NONE.to_owned(),
        };
        let mut number = |key: &str, usual: f32| match stored.remove(key) {
            Some(value) => serde_json::from_value::<f32>(value).map_err(D::Error::custom),
            None => Ok(usual),
        };
        let speed = number(SPEED, usual.speed() * WHOLE)? / WHOLE;
        let pitch = number(PITCH, usual.own_pitch())?;
        let strength = number(LENT_STRENGTH, 0.)? / WHOLE;
        let lent = match lent.as_str() {
            LENT_ON => Some(Dose::new(true, strength)),
            LENT_OFF => Some(Dose::new(false, strength)),
            _ => None,
        };
        Ok(Self(
            doses,
            turn.clamp(*TURNS.start(), *TURNS.end()),
            Tempo::apart(speed, pitch).tie(tied),
            lent,
        ))
    }
}

fn strength_key(effect: Effect) -> String {
    format!("{}{STRENGTH}", effect.id())
}

impl AppSettings {
    pub fn effects(&self) -> Doses {
        self.values.effects.0
    }

    pub fn circling_turn(&self) -> f32 {
        self.values.effects.1
    }

    pub fn tempo(&self) -> Tempo {
        self.values.effects.2
    }

    pub(crate) fn lent_reverb(&self) -> Option<Dose> {
        self.values.effects.3
    }

    pub(crate) fn set_effects(
        &mut self,
        doses: &Doses,
        turn: f32,
        tempo: Tempo,
        lent: Option<Dose>,
        cx: &mut Context<Self>,
    ) {
        self.values.effects = Effects(*doses, turn, tempo, lent);
        self.schedule_save(cx);
    }
}
