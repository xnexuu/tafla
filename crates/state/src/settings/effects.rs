use std::collections::BTreeMap;

use gpui::Context;
use music::effects::{Dose, Doses, Effect, SILENT, TURN, TURNS};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::AppSettings;

const WHOLE: f32 = 100.;
const STRENGTH: &str = "_strength";
const CIRCLING_TURN: &str = "circling_turn";

#[derive(Clone, Debug)]
pub(super) struct Effects(pub(super) Doses, pub(super) f32);

#[derive(Serialize)]
#[serde(untagged)]
enum Stored {
    On(bool),
    Number(f32),
}

impl Default for Effects {
    fn default() -> Self {
        Self(SILENT, TURN)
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
        serializer.collect_map(doses.chain([(CIRCLING_TURN.to_owned(), Stored::Number(turn))]))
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
        Ok(Self(doses, turn.clamp(*TURNS.start(), *TURNS.end())))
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

    pub fn set_effects(&mut self, doses: &Doses, turn: f32, cx: &mut Context<Self>) {
        self.values.effects = Effects(*doses, turn);
        self.schedule_save(cx);
    }
}
