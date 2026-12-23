use std::collections::BTreeMap;

use gpui::Context;
use music::effects::{Dose, Doses, Effect, SILENT};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::AppSettings;

const WHOLE: f32 = 100.;
const STRENGTH: &str = "_strength";

#[derive(Clone, Debug)]
pub(super) struct Effects(pub(super) Doses);

#[derive(Serialize)]
#[serde(untagged)]
enum Stored {
    On(bool),
    Percent(f32),
}

impl Default for Effects {
    fn default() -> Self {
        Self(SILENT)
    }
}

impl Serialize for Effects {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(Effect::ALL.into_iter().flat_map(|effect| {
            let dose = self.0[effect as usize];
            let percent = (dose.strength() * WHOLE).round();
            [
                (effect.id().to_owned(), Stored::On(dose.on())),
                (strength_key(effect), Stored::Percent(percent)),
            ]
        }))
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
        Ok(Self(doses))
    }
}

fn strength_key(effect: Effect) -> String {
    format!("{}{STRENGTH}", effect.id())
}

impl AppSettings {
    pub fn effects(&self) -> Doses {
        self.values.effects.0
    }

    pub fn set_effects(&mut self, doses: &Doses, cx: &mut Context<Self>) {
        self.values.effects.0 = *doses;
        self.schedule_save(cx);
    }
}
