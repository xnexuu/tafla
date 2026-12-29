use std::cmp::Reverse;

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub(super) const ROUTER: &str = "openrouter/free";
const SITE: &str = "https://openrouter.ai/";
const FREE: &str = ":free";
const BATCH: &str = ":batch";
const LATEST: &str = "-latest";
const LONGEST_ID: usize = 128;
const LEAST_CONTEXT: u64 = 32_000;
const LEAST_ANSWER: u64 = 16_000;
const FREE_MODELS: usize = 3;
const OFFERED: usize = 3;
const CHEAP_MOST: f64 = 0.005;
const STRONG_MOST: f64 = 0.1;
const SONG_ASKED: f64 = 2_000.;
const SONG_TOLD: f64 = 1_500.;
const SONG_THOUGHT: f64 = 1_000.;
const EFFORTS: [&str; 6] = ["minimal", "low", "medium", "high", "xhigh", "max"];
const CHEAP: [&str; 6] = [
    "~anthropic/claude-haiku-latest",
    "~openai/gpt-luna-latest",
    "~deepseek/deepseek-flash-latest",
    "~z-ai/glm-flash-latest",
    "~google/gemini-flash-latest",
    "~openai/gpt-mini-latest",
];
const STRONG: [&str; 5] = [
    "~anthropic/claude-sonnet-latest",
    "~openai/gpt-sol-latest",
    "~google/gemini-pro-latest",
    "~anthropic/claude-opus-latest",
    "~x-ai/grok-latest",
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ModelChoice {
    #[default]
    Free,
    Model(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Shape {
    Schema,
    Json,
    Free,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Thinking {
    Never,
    Off,
    Least(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Model {
    id: String,
    name: String,
    prompt: f64,
    completion: f64,
    context: u64,
    answer: Option<u64>,
    shape: Shape,
    thinking: Thinking,
    rank: u32,
    made: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct Catalogue {
    models: Vec<Model>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModelOffer {
    pub choice: ModelChoice,
    pub name: String,
    pub cost: f64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Target {
    pub(super) models: Vec<String>,
    pub(super) shape: Shape,
    pub(super) thinking: Thinking,
    pub(super) most: Option<u64>,
    pub(super) swaps: bool,
}

#[derive(Deserialize)]
struct Wire {
    id: String,
    name: String,
    #[serde(default)]
    created: i64,
    #[serde(default)]
    context_length: Option<u64>,
    #[serde(default)]
    architecture: WireMedia,
    pricing: WirePrice,
    #[serde(default)]
    top_provider: Option<WireLimit>,
    #[serde(default)]
    supported_parameters: Option<Vec<String>>,
    #[serde(default)]
    reasoning: Option<WireThinking>,
    #[serde(default)]
    alias_target: Option<WireAlias>,
    #[serde(default)]
    benchmarks: Value,
}

#[derive(Default, Deserialize)]
struct WireMedia {
    #[serde(default)]
    output_modalities: Vec<String>,
}

#[derive(Deserialize)]
struct WirePrice {
    prompt: Value,
    completion: Value,
}

#[derive(Deserialize)]
struct WireLimit {
    max_completion_tokens: Option<u64>,
}

#[derive(Deserialize)]
struct WireThinking {
    #[serde(default)]
    mandatory: bool,
    #[serde(default)]
    supported_efforts: Option<Vec<String>>,
}

#[derive(Deserialize)]
struct WireAlias {
    slug: String,
    name: String,
}

impl ModelChoice {
    pub fn read(text: &str) -> Option<Self> {
        let text = text.trim();
        let id = text.strip_prefix(SITE).unwrap_or(text);
        if id.is_empty() || id == ROUTER {
            return Some(Self::Free);
        }
        let plain = |letter: char| letter.is_ascii_alphanumeric() || "-_.:/~@".contains(letter);
        let named = id
            .split_once('/')
            .is_some_and(|(maker, model)| !maker.is_empty() && !model.is_empty());
        (named && id.len() <= LONGEST_ID && id.chars().all(plain))
            .then(|| Self::Model(id.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        match self {
            Self::Free => "",
            Self::Model(id) => id,
        }
    }

    fn is_free(&self) -> bool {
        match self {
            Self::Free => true,
            Self::Model(id) => id.ends_with(FREE),
        }
    }

    pub(in crate::translation) fn mark(&self) -> &str {
        match self {
            Self::Free => "free",
            Self::Model(id) => id,
        }
    }
}

impl Model {
    fn cost(&self) -> f64 {
        let thought = match &self.thinking {
            Thinking::Least(effort) if effort != "none" => SONG_THOUGHT,
            _ => 0.,
        };
        self.prompt * SONG_ASKED + self.completion * (SONG_TOLD + thought)
    }

    fn fits(&self) -> bool {
        self.shape == Shape::Schema
            && self.context >= LEAST_CONTEXT
            && self.answer.is_none_or(|most| most >= LEAST_ANSWER)
    }
}

impl Catalogue {
    pub(super) fn read(body: &[u8]) -> Option<Self> {
        let body = serde_json::from_slice::<Value>(body).ok()?;
        let told = body.get("data")?.as_array()?;
        let mut wires = told
            .iter()
            .filter_map(|model| Wire::deserialize(model).ok())
            .filter(|wire| !wire.id.ends_with(BATCH))
            .collect::<Vec<_>>();
        let ranks = wires
            .iter()
            .filter_map(|wire| Some((wire.id.clone(), ranked(&wire.benchmarks)?)))
            .collect::<std::collections::HashMap<_, _>>();
        let models = wires
            .drain(..)
            .filter_map(|wire| {
                let sibling = match &wire.alias_target {
                    Some(target) => target.slug.as_str(),
                    None => base(&wire.id),
                };
                let rank = ranks.get(&wire.id).or_else(|| ranks.get(sibling)).copied();
                wire.model(rank.unwrap_or_default())
            })
            .collect::<Vec<_>>();
        (!models.is_empty()).then_some(Self { models })
    }

    fn find(&self, id: &str) -> Option<&Model> {
        self.models.iter().find(|model| model.id == id)
    }

    pub(super) fn offer(&self, id: &str) -> Option<ModelOffer> {
        let model = self.find(id).or_else(|| self.find(base(id)))?;
        Some(ModelOffer {
            choice: ModelChoice::Model(id.to_owned()),
            name: model.name.clone(),
            cost: model.cost(),
        })
    }

    pub(super) fn costs_nothing(&self, choice: &ModelChoice) -> bool {
        let listed = self.find(choice.as_str());
        choice.is_free() || listed.is_some_and(|model| model.cost() == 0.)
    }

    pub(super) fn offers(&self) -> Vec<ModelOffer> {
        let mut offers = self.tier(&CHEAP, 0., CHEAP_MOST);
        offers.extend(self.tier(&STRONG, CHEAP_MOST, STRONG_MOST));
        offers
    }

    fn tier(&self, wanted: &[&str], over: f64, most: f64) -> Vec<ModelOffer> {
        let fits = |model: &&Model| {
            let cost = model.cost();
            model.fits() && cost > over && cost <= most
        };
        let mut chosen = wanted
            .iter()
            .filter_map(|id| self.find(id))
            .filter(fits)
            .take(OFFERED)
            .collect::<Vec<_>>();
        if chosen.len() < OFFERED {
            let mut others = self
                .models
                .iter()
                .filter(|model| model.id.ends_with(LATEST))
                .filter(fits)
                .filter(|model| !chosen.iter().any(|one| one.name == model.name))
                .collect::<Vec<_>>();
            others.sort_by_key(|model| Reverse(model.rank));
            others.dedup_by(|one, other| one.name == other.name);
            chosen.extend(others.into_iter().take(OFFERED - chosen.len()));
        }
        chosen.sort_by(|one, other| one.cost().total_cmp(&other.cost()));
        chosen
            .into_iter()
            .filter_map(|model| self.offer(&model.id))
            .collect()
    }

    fn free(&self) -> Vec<&Model> {
        let mut free = self
            .models
            .iter()
            .filter(|model| model.id.ends_with(FREE) && !model.id.starts_with('~'))
            .filter(|model| model.fits() && model.prompt == 0. && model.completion == 0.)
            .collect::<Vec<_>>();
        free.sort_by_key(|model| Reverse((model.rank, model.made)));
        free.truncate(FREE_MODELS);
        free
    }

    pub(super) fn target(&self, choice: &ModelChoice) -> Target {
        let ModelChoice::Model(id) = choice else {
            let free = self.free();
            if free.is_empty() {
                return Target::router();
            }
            let least = |model: &&Model| matches!(&model.thinking, Thinking::Least(effort) if effort != "none");
            return Target {
                models: free.iter().map(|model| model.id.clone()).collect(),
                shape: Shape::Schema,
                thinking: match free.iter().any(least) {
                    true => Thinking::Least("low".to_owned()),
                    false => Thinking::Off,
                },
                most: free.iter().filter_map(|model| model.answer).min(),
                swaps: true,
            };
        };
        match self.find(id).or_else(|| self.find(base(id))) {
            Some(model) => Target {
                models: vec![id.clone()],
                shape: model.shape,
                thinking: model.thinking.clone(),
                most: model.answer,
                swaps: false,
            },
            None => Target {
                models: vec![id.clone()],
                swaps: false,
                ..Target::router()
            },
        }
    }
}

impl Target {
    pub(super) fn router() -> Self {
        Self {
            models: vec![ROUTER.to_owned()],
            shape: Shape::Schema,
            thinking: Thinking::Least("low".to_owned()),
            most: None,
            swaps: true,
        }
    }

    pub(super) fn routed(&self) -> bool {
        self.models.iter().any(|model| model == ROUTER)
    }
}

impl Wire {
    fn model(self, rank: u32) -> Option<Model> {
        let writes = self
            .architecture
            .output_modalities
            .iter()
            .any(|kind| kind == "text");
        let (prompt, completion) = (
            price(&self.pricing.prompt)?,
            price(&self.pricing.completion)?,
        );
        if !writes || prompt < 0. || completion < 0. {
            return None;
        }
        let taken = self.supported_parameters.unwrap_or_default();
        let takes = |name: &str| taken.iter().any(|one| one == name);
        let shape = match (takes("structured_outputs"), takes("response_format")) {
            (true, _) => Shape::Schema,
            (false, true) => Shape::Json,
            (false, false) => Shape::Free,
        };
        let name = self.alias_target.map_or(self.name, |target| target.name);
        Some(Model {
            thinking: self.reasoning.map_or(Thinking::Never, WireThinking::least),
            name: name
                .split_once(": ")
                .map_or(name.as_str(), |(_, model)| model)
                .to_owned(),
            id: self.id,
            prompt,
            completion,
            context: self.context_length.unwrap_or_default(),
            answer: self
                .top_provider
                .and_then(|limit| limit.max_completion_tokens),
            shape,
            rank,
            made: self.created,
        })
    }
}

impl WireThinking {
    fn least(self) -> Thinking {
        let efforts = self.supported_efforts.unwrap_or_default();
        let takes = |effort: &str| efforts.iter().any(|one| one == effort);
        match self.mandatory {
            false if takes("none") => Thinking::Least("none".to_owned()),
            false => Thinking::Off,
            true => {
                let least = EFFORTS.into_iter().find(|effort| takes(effort));
                Thinking::Least(least.unwrap_or("low").to_owned())
            }
        }
    }
}

fn base(id: &str) -> &str {
    id.split_once(':').map_or(id, |(base, _)| base)
}

fn price(told: &Value) -> Option<f64> {
    match told {
        Value::String(text) => text.parse().ok(),
        told => told.as_f64(),
    }
    .filter(|price: &f64| price.is_finite())
}

fn ranked(benchmarks: &Value) -> Option<u32> {
    let index = benchmarks
        .get("artificial_analysis")?
        .get("intelligence_index")?
        .as_f64()?;
    Some((index * 10.) as u32)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn model(id: &str, prompt: &str, completion: &str, rank: u32) -> Value {
        json!({
            "id": id,
            "name": format!("Maker: {id}"),
            "created": 5,
            "context_length": 200_000,
            "architecture": { "output_modalities": ["text"] },
            "pricing": { "prompt": prompt, "completion": completion },
            "top_provider": { "max_completion_tokens": 64_000 },
            "supported_parameters": ["structured_outputs", "response_format"],
            "benchmarks": { "artificial_analysis": { "intelligence_index": rank } },
        })
    }

    fn with(mut model: Value, name: &str, value: Value) -> Value {
        model[name] = value;
        model
    }

    fn catalogue(models: Vec<Value>) -> Catalogue {
        Catalogue::read(json!({ "data": models }).to_string().as_bytes()).unwrap()
    }

    fn ids(offers: &[ModelOffer]) -> Vec<&str> {
        offers.iter().map(|offer| offer.choice.as_str()).collect()
    }

    #[test]
    fn a_typed_model_is_read_and_anything_else_is_not() {
        let model = |id: &str| Some(ModelChoice::Model(id.to_owned()));
        assert_eq!(
            ModelChoice::read(" maker/model-1.5 "),
            model("maker/model-1.5")
        );
        assert_eq!(
            ModelChoice::read("https://openrouter.ai/maker/model:free"),
            model("maker/model:free")
        );
        for free in ["", "openrouter/free"] {
            assert_eq!(ModelChoice::read(free), Some(ModelChoice::Free));
        }
        for wrong in ["model", "maker/", "/model", "maker/mo del", "maker/<b>"] {
            assert_eq!(ModelChoice::read(wrong), None, "{wrong}");
        }
        assert_eq!(ModelChoice::read(&format!("a/{}", "b".repeat(200))), None);
    }

    #[test]
    fn the_offer_follows_prices_and_drops_what_is_gone() {
        let haiku = model(
            "~anthropic/claude-haiku-latest",
            "0.0000001",
            "0.0000005",
            34,
        );
        let sonnet = model("~anthropic/claude-sonnet-latest", "0.000002", "0.00001", 59);
        let risen = model("~openai/gpt-luna-latest", "0.001", "0.001", 90);
        let blunt = with(
            model("~z-ai/glm-flash-latest", "0.0000001", "0.0000005", 90),
            "supported_parameters",
            json!([]),
        );
        let newcomer = model("~new/shiny-latest", "0.0000001", "0.0000002", 20);
        let pinned = model("new/pinned", "0.0000001", "0.0000002", 99);
        let all = vec![sonnet, haiku, risen, blunt, newcomer, pinned];
        let offers = catalogue(all).offers();
        assert_eq!(
            ids(&offers),
            [
                "~new/shiny-latest",
                "~anthropic/claude-haiku-latest",
                "~anthropic/claude-sonnet-latest"
            ]
        );
        assert!((offers[1].cost - 0.000_95).abs() < 1e-9);
    }

    #[test]
    fn a_name_that_moves_on_shows_the_model_it_stands_for() {
        let latest = with(
            model("~maker/big-latest", "0.000002", "0.00001", 0),
            "alias_target",
            json!({ "slug": "maker/big-7", "name": "Maker: Big 7" }),
        );
        let latest = with(latest, "benchmarks", json!({}));
        let list = catalogue(vec![
            latest,
            model("maker/big-7", "0.000002", "0.00001", 50),
        ]);
        assert_eq!(list.offer("~maker/big-latest").unwrap().name, "Big 7");
        assert_eq!(list.find("~maker/big-latest").unwrap().rank, 500);
    }

    #[test]
    fn free_means_free_models_only_the_best_first() {
        let small = with(
            model("tiny/one:free", "0", "0", 90),
            "top_provider",
            json!({ "max_completion_tokens": 8_192 }),
        );
        let paid = model("good/two", "0.000001", "0.000001", 40);
        let good = with(model("good/two:free", "0", "0", 0), "benchmarks", json!({}));
        let trap = model("trap/three:free", "0.01", "0.01", 99);
        let fair = model("fair/four:free", "0", "0", 10);
        let list = catalogue(vec![small, paid, fair, trap, good]);
        let target = list.target(&ModelChoice::Free);
        assert_eq!(target.models, ["good/two:free", "fair/four:free"]);
        assert!(target.swaps && !target.routed());
        assert_eq!(
            Catalogue::default().target(&ModelChoice::Free),
            Target::router()
        );
    }

    #[test]
    fn free_models_think_only_when_one_of_them_must() {
        let thinking = |mandatory: bool| {
            let free = |id: &str, mandatory: bool| {
                let reasoning = json!({ "mandatory": mandatory, "supported_efforts": ["none"] });
                with(model(id, "0", "0", 1), "reasoning", reasoning)
            };
            let list = catalogue(vec![free("a/b:free", false), free("a/c:free", mandatory)]);
            list.target(&ModelChoice::Free).thinking
        };
        assert_eq!(thinking(false), Thinking::Off);
        assert_eq!(thinking(true), Thinking::Least("low".to_owned()));
    }

    #[test]
    fn what_costs_nothing_is_known_by_its_price() {
        let list = catalogue(vec![model("a/b", "0", "0", 1), model("a/c", "1", "1", 1)]);
        let nothing = |id: &str| list.costs_nothing(&ModelChoice::read(id).unwrap());
        assert!(nothing("") && nothing("a/b") && nothing("a/c:free"));
        assert!(!nothing("a/c") && !nothing("a/unlisted"));
    }

    #[test]
    fn a_model_that_must_think_thinks_as_little_as_it_can() {
        let thinking = |reasoning: Value| {
            let model = with(model("a/b", "1", "1", 1), "reasoning", reasoning);
            let list = catalogue(vec![model]);
            list.target(&ModelChoice::Model("a/b".to_owned())).thinking
        };
        let least = |effort: &str| Thinking::Least(effort.to_owned());
        let efforts = json!(["max", "high", "low", "minimal"]);
        assert_eq!(
            thinking(json!({ "mandatory": true, "supported_efforts": efforts })),
            least("minimal")
        );
        assert_eq!(thinking(json!({ "mandatory": true })), least("low"));
        assert_eq!(
            thinking(json!({ "mandatory": false, "supported_efforts": ["high", "none"] })),
            least("none")
        );
        assert_eq!(thinking(json!({ "mandatory": false })), Thinking::Off);
        assert_eq!(thinking(Value::Null), Thinking::Never);
    }

    #[test]
    fn a_chosen_model_is_asked_for_whatever_the_list_says() {
        let list = catalogue(vec![
            model("a/b:free", "0", "0", 1),
            with(
                model("a/c", "1", "1", 1),
                "supported_parameters",
                Value::Null,
            ),
        ]);
        for id in ["a/b:free", "a/c", "a/unlisted", "@preset/mine"] {
            let target = list.target(&ModelChoice::Model(id.to_owned()));
            assert_eq!((target.models, target.swaps), (vec![id.to_owned()], false));
        }
        assert_eq!(list.offer("a/c").unwrap().name, "a/c");
    }

    #[test]
    fn what_is_not_a_list_is_no_list() {
        for body in [
            "",
            "<html>",
            "{}",
            r#"{"data":[]}"#,
            r#"{"data":[{"id":7}]}"#,
        ] {
            assert!(Catalogue::read(body.as_bytes()).is_none(), "{body}");
        }
    }
}
