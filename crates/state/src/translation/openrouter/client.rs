use std::mem::DropGuard;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context as _, Result};
use futures::FutureExt as _;
use futures::future::BoxFuture;
use reqwest::header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE, HeaderMap, USER_AGENT};
use reqwest::redirect::Policy;
use reqwest::{RequestBuilder, Response, StatusCode, Url};
use serde_json::Value;
use tokio::task::AbortHandle;
use tokio::time::{Instant, timeout, timeout_at};

use super::answer::{Draft, Told};
use super::key::ApiKey;
use super::models::{Catalogue, Target};
use super::parts::Parts;
use super::request::{Order, body};
use super::stream::{Event, Events, stops_when_left};
use crate::Io;
use crate::updates::AGENT;

const BASE: &str = "https://openrouter.ai/api/v1/";
#[cfg(debug_assertions)]
const BASE_VARIABLE: &str = "TAFLA_OPENROUTER";
const CONNECT_PATIENCE: Duration = Duration::from_secs(15);
const LOOKUP_PATIENCE: Duration = Duration::from_secs(20);
const ANSWER_PATIENCE: Duration = Duration::from_secs(75);
const ARRIVAL_PATIENCE: Duration = Duration::from_secs(20);
const WHOLE_PATIENCE: Duration = Duration::from_secs(5 * 60);
const GREETING_LASTS: Duration = Duration::from_secs(60);
const EVENTS: &str = "text/event-stream";
const JSON: &str = "application/json";
const MOST_ANSWER: usize = 1024 * 1024;
const MOST_STREAM: usize = 16 * 1024 * 1024;
const MOST_CATALOGUE: usize = 16 * 1024 * 1024;
const LONGEST_REST: Duration = Duration::from_secs(36 * 60 * 60);
const DAY: u64 = 24 * 60 * 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TranslatorTrouble {
    WrongKey,
    NoCredits,
    Limit,
    Busy,
    Slow,
    Offline,
    Refused,
    Privacy,
    Muddled,
    Gone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::translation) struct Setback {
    pub(in crate::translation) trouble: TranslatorTrouble,
    pub(in crate::translation) rest: Option<Duration>,
}

#[derive(Debug, PartialEq, Eq)]
pub(in crate::translation) struct Reply {
    pub(in crate::translation) told: Told,
    pub(in crate::translation) setback: Option<Setback>,
}

pub(super) trait Exchange: Send + Sync {
    fn check(&self, key: ApiKey) -> BoxFuture<'static, Result<(), Setback>>;

    fn catalogue(&self) -> BoxFuture<'static, Result<Catalogue>>;

    fn translate(
        &self,
        key: ApiKey,
        order: Order,
        target: Target,
    ) -> BoxFuture<'static, Result<Reply, Setback>>;

    fn greet(&self) {}
}

enum Ending {
    Whole,
    Cut(Setback),
    Failed(Setback),
}

#[derive(Default)]
struct Hearing {
    provider: Option<String>,
    said: bool,
    withheld: bool,
    finished: bool,
}

#[derive(Clone)]
pub(super) struct Client {
    http: Option<reqwest::Client>,
    base: Url,
    io: Io,
    patience: Duration,
    arrivals: Duration,
    greeted: Arc<Mutex<Option<Instant>>>,
}

impl From<TranslatorTrouble> for Setback {
    fn from(trouble: TranslatorTrouble) -> Self {
        Self {
            trouble,
            rest: None,
        }
    }
}

impl Client {
    pub(super) fn standard(io: Io) -> Self {
        Self::over(base(), ANSWER_PATIENCE, io)
    }

    fn over(base: Url, patience: Duration, io: Io) -> Self {
        let http = music::tls::preconfigure(reqwest::Client::builder())
            .redirect(Policy::none())
            .https_only(base.scheme() == "https")
            .connect_timeout(CONNECT_PATIENCE)
            .build()
            .inspect_err(|error| log::warn!("translation: cannot set up a connection: {error}"))
            .ok();
        Self {
            http,
            base,
            io,
            patience,
            arrivals: ARRIVAL_PATIENCE,
            greeted: Arc::default(),
        }
    }

    fn request(&self, post: bool, path: &str) -> Result<RequestBuilder, Setback> {
        let http = self.http.as_ref().ok_or(TranslatorTrouble::Offline)?;
        let url = self
            .base
            .join(path)
            .map_err(|_| TranslatorTrouble::Offline)?;
        let request = match post {
            true => http.post(url),
            false => http.get(url),
        };
        Ok(request.header(USER_AGENT, AGENT))
    }

    async fn ask(
        &self,
        key: &ApiKey,
        target: &Target,
        draft: &mut Draft<'_>,
        only: &[usize],
        parts: &Parts,
    ) -> Ending {
        draft.begin();
        parts.tell(|part| part.stops = None);
        let asked = self.asked(key, target, draft, only, parts).await;
        draft.end();
        show(draft, parts);
        asked.unwrap_or_else(Ending::Failed)
    }

    async fn asked(
        &self,
        key: &ApiKey,
        target: &Target,
        draft: &mut Draft<'_>,
        only: &[usize],
        parts: &Parts,
    ) -> Result<Ending, Setback> {
        let header = key.header().ok_or(TranslatorTrouble::WrongKey)?;
        let request = self
            .request(true, "chat/completions")?
            .header(ACCEPT, format!("{EVENTS}, {JSON}"))
            .header(AUTHORIZATION, header)
            .json(&body(draft.order(), target, draft.sent(), only));
        let started = Instant::now();
        let first = started + self.patience;
        let late = |_| Setback::from(TranslatorTrouble::Slow);
        let answer = timeout_at(first, request.send()).await.map_err(late)?;
        let mut answer = answer.map_err(|error| failed(&error))?;
        let (status, headers) = (answer.status(), answer.headers().clone());
        let kind = headers
            .get(CONTENT_TYPE)
            .and_then(|kind| kind.to_str().ok());
        let streamed = kind.is_some_and(|kind| kind.starts_with(EVENTS));
        if status != StatusCode::OK || !streamed {
            let body = timeout_at(first, collected(&mut answer, MOST_ANSWER));
            let body = body.await.map_err(late)??;
            let told = serde_json::from_slice::<Value>(&body);
            if status != StatusCode::OK {
                let told = told.unwrap_or_default();
                return Err(setback(status.as_u16(), &headers, &told));
            }
            let mut events = Events::default();
            let heard = match told {
                Ok(told) => vec![Event::Told(told)],
                Err(_) => events.push(&body).into_iter().chain(events.end()).collect(),
            };
            let mut hearing = Hearing::default();
            for event in heard {
                if let Event::Told(told) = event {
                    hearing.hear(&told, &headers, draft)?;
                }
            }
            parts.tell(|part| part.stops = Some(false));
            return hearing.end();
        }
        let mut hearing = Hearing::default();
        let mut events = Events::default();
        let mut read = 0;
        let mut last = started;
        loop {
            let limit = match draft.answered() {
                true => last + self.arrivals,
                false => first,
            };
            let chunk = timeout_at(limit.min(started + WHOLE_PATIENCE), answer.chunk()).await;
            let chunk = match chunk {
                Ok(Ok(chunk)) => chunk,
                Ok(Err(error)) => return Ok(Ending::Cut(failed(&error))),
                Err(_) => return Ok(Ending::Cut(TranslatorTrouble::Slow.into())),
            };
            let ended = chunk.is_none();
            let heard = match &chunk {
                Some(chunk) => events.push(chunk),
                None => events.end().into_iter().collect(),
            };
            read += chunk.map_or(0, |chunk| chunk.len());
            let mut changed = false;
            for event in heard {
                match event {
                    Event::Done => return hearing.end(),
                    Event::Torn => return Ok(Ending::Cut(TranslatorTrouble::Busy.into())),
                    Event::Told(told) => {
                        let (arrived, new) = hearing.hear(&told, &headers, draft)?;
                        changed |= new;
                        if arrived {
                            last = Instant::now();
                        }
                    }
                }
            }
            let stops = hearing.provider.as_deref().map(stops_when_left);
            if changed || parts.listen().borrow().stops != stops {
                parts.tell(|part| part.stops = stops);
                show(draft, parts);
            }
            match () {
                () if draft.full() => return hearing.end(),
                () if ended && hearing.finished => return hearing.end(),
                () if ended => return Ok(Ending::Cut(TranslatorTrouble::Busy.into())),
                () if read > MOST_STREAM => {
                    return Ok(Ending::Cut(TranslatorTrouble::Muddled.into()));
                }
                () => {}
            }
        }
    }

    async fn whole(&self, key: &ApiKey, order: &Order, target: &Target) -> Result<Reply, Setback> {
        let mut draft = Draft::new(order);
        let parts = &order.parts;
        let missing = draft.missing().len();
        let wanted = draft.wanted();
        parts.tell(|part| part.of = wanted.len());
        let helped = |draft: &Draft| draft.missing().len() < missing;
        let router = Target::router();
        let mut target = target;
        let mut first = self.ask(key, target, &mut draft, &wanted, parts).await;
        let gone = |first: &Ending| matches!(first, Ending::Failed(failed) if failed.trouble == TranslatorTrouble::Gone);
        if gone(&first)
            && target.swaps
            && !target.routed()
            && !helped(&draft)
            && !order.gate.is_shut()
            && order.tries.take()
        {
            target = &router;
            first = self.ask(key, target, &mut draft, &wanted, parts).await;
        }
        if gone(&first) && target.routed() {
            first = Ending::Failed(TranslatorTrouble::Busy.into());
        }
        let mut setback = match first {
            Ending::Whole => None,
            Ending::Cut(cut) if helped(&draft) => Some(cut),
            Ending::Failed(failed) if helped(&draft) => {
                let setback = Some(failed);
                let told = draft.told();
                return Ok(Reply { told, setback });
            }
            Ending::Cut(failed) | Ending::Failed(failed) => return Err(failed),
        };
        let left = draft.wanted();
        if !left.is_empty() && !order.gate.is_shut() && order.tries.take() {
            let second = self.ask(key, target, &mut draft, &left, parts).await;
            if let Ending::Cut(failed) | Ending::Failed(failed) = second
                && !draft.missing().is_empty()
            {
                setback = Some(failed);
            }
        }
        let helped = helped(&draft);
        match draft.finish().filter(|_| helped) {
            Some(told) => Ok(Reply { told, setback }),
            None => Err(setback.unwrap_or_else(|| TranslatorTrouble::Muddled.into())),
        }
    }

    async fn greeted(&self) {
        let now = Instant::now();
        {
            let mut greeted = self.greeted.lock().unwrap_or_else(PoisonError::into_inner);
            if greeted.is_some_and(|at| now - at < GREETING_LASTS) {
                return;
            }
            *greeted = Some(now);
        }
        let Some(http) = &self.http else {
            return;
        };
        let Ok(url) = self.base.join("models") else {
            return;
        };
        let greeting = http.head(url).header(USER_AGENT, AGENT).send();
        timeout(CONNECT_PATIENCE, greeting).await.ok();
    }

    async fn checked(&self, key: &ApiKey) -> Result<(), Setback> {
        let header = key.header().ok_or(TranslatorTrouble::WrongKey)?;
        let request = self
            .request(false, "key")?
            .header(ACCEPT, JSON)
            .header(AUTHORIZATION, header);
        let (status, headers, body) = answered(request, LOOKUP_PATIENCE, MOST_ANSWER).await?;
        let told = serde_json::from_slice::<Value>(&body).unwrap_or_default();
        match status {
            StatusCode::OK if !told["data"].is_object() => Err(TranslatorTrouble::Busy.into()),
            StatusCode::OK if told["data"]["is_management_key"] == true => {
                Err(TranslatorTrouble::WrongKey.into())
            }
            StatusCode::OK => Ok(()),
            StatusCode::FORBIDDEN => Err(TranslatorTrouble::WrongKey.into()),
            status => Err(setback(status.as_u16(), &headers, &told)),
        }
    }

    async fn listed(&self) -> Result<Catalogue> {
        let request = self.request(false, "models").ok();
        let request = request.context("there is no connection to use")?;
        let request = request.header(ACCEPT, JSON);
        let (status, _, body) = answered(request, LOOKUP_PATIENCE, MOST_CATALOGUE)
            .await
            .ok()
            .context("the list did not come")?;
        anyhow::ensure!(status == StatusCode::OK, "the server answered {status}");
        tokio::task::spawn_blocking(move || Catalogue::read(&body))
            .await?
            .context("the list cannot be read")
    }

    fn run<T: Send + 'static>(
        &self,
        work: impl Future<Output = T> + Send + 'static,
    ) -> impl Future<Output = Option<T>> + Send + 'static {
        let running = self.io.spawn(work);
        let abandon = DropGuard::new(running.abort_handle(), |handle: AbortHandle| handle.abort());
        async move {
            let _abandon = abandon;
            running.await.ok()
        }
    }
}

impl Exchange for Client {
    fn check(&self, key: ApiKey) -> BoxFuture<'static, Result<(), Setback>> {
        let client = self.clone();
        let checking = self.run(async move { client.checked(&key).await });
        async move {
            checking
                .await
                .unwrap_or_else(|| Err(TranslatorTrouble::Busy.into()))
        }
        .boxed()
    }

    fn catalogue(&self) -> BoxFuture<'static, Result<Catalogue>> {
        let client = self.clone();
        let listing = self.run(async move { client.listed().await });
        async move { listing.await.context("the list was given up")? }.boxed()
    }

    fn translate(
        &self,
        key: ApiKey,
        order: Order,
        target: Target,
    ) -> BoxFuture<'static, Result<Reply, Setback>> {
        let client = self.clone();
        let working = self.run(async move { client.whole(&key, &order, &target).await });
        async move {
            working
                .await
                .unwrap_or_else(|| Err(TranslatorTrouble::Busy.into()))
        }
        .boxed()
    }

    fn greet(&self) {
        let client = self.clone();
        self.io.spawn(async move { client.greeted().await });
    }
}

impl Hearing {
    fn hear(
        &mut self,
        told: &Value,
        headers: &HeaderMap,
        draft: &mut Draft<'_>,
    ) -> Result<(bool, bool), Setback> {
        if let Some(provider) = told["provider"].as_str() {
            self.provider = Some(provider.to_owned());
        }
        let choice = &told["choices"][0];
        for failed in [told, choice] {
            if let Some(error) = failed.get("error").filter(|error| !error.is_null()) {
                return Err(setback(code(&error["code"]), headers, failed));
            }
        }
        if choice["finish_reason"] == "error" {
            return Err(TranslatorTrouble::Busy.into());
        }
        self.finished |= choice["finish_reason"].is_string();
        self.withheld |= choice["finish_reason"] == "content_filter";
        let mut heard = (false, false);
        for message in [&choice["delta"], &choice["message"]] {
            self.withheld |= message["refusal"].is_string();
            let content = message["content"].as_str().unwrap_or_default();
            if !content.is_empty() {
                self.said |= !content.trim().is_empty();
                heard = (true, heard.1 | draft.push(content));
            }
        }
        Ok(heard)
    }

    fn end(self) -> Result<Ending, Setback> {
        match !self.said && self.withheld {
            true => Err(TranslatorTrouble::Refused.into()),
            false => Ok(Ending::Whole),
        }
    }
}

fn show(draft: &Draft<'_>, parts: &Parts) {
    let (told, left) = (draft.told(), draft.wanted().len());
    parts.tell(|part| {
        part.told = Some(told);
        part.left = left;
    });
}

fn code(told: &Value) -> u16 {
    let number = match told {
        Value::String(text) => text.trim().parse().ok(),
        told => told.as_u64(),
    };
    number
        .and_then(|code| u16::try_from(code).ok())
        .unwrap_or_default()
}

fn base() -> Url {
    #[cfg(debug_assertions)]
    if let Some(base) = std::env::var(BASE_VARIABLE)
        .ok()
        .and_then(|base| Url::parse(&base).ok())
    {
        return base;
    }
    Url::parse(BASE).expect("a constant address")
}

async fn answered(
    request: RequestBuilder,
    patience: Duration,
    most: usize,
) -> Result<(StatusCode, HeaderMap, Vec<u8>), Setback> {
    let answer = async {
        let mut answer = request.send().await.map_err(|error| failed(&error))?;
        let (status, headers) = (answer.status(), answer.headers().clone());
        let body = collected(&mut answer, most).await?;
        Ok((status, headers, body))
    };
    timeout(patience, answer)
        .await
        .unwrap_or_else(|_| Err(TranslatorTrouble::Slow.into()))
}

async fn collected(answer: &mut Response, most: usize) -> Result<Vec<u8>, Setback> {
    let mut body = Vec::new();
    while let Some(chunk) = answer.chunk().await.map_err(|error| failed(&error))? {
        if body.len() + chunk.len() > most {
            return Err(TranslatorTrouble::Muddled.into());
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

fn failed(error: &reqwest::Error) -> Setback {
    let trouble = match (error.is_connect(), error.is_timeout()) {
        (true, _) => TranslatorTrouble::Offline,
        (false, true) => TranslatorTrouble::Slow,
        (false, false) => TranslatorTrouble::Busy,
    };
    trouble.into()
}

fn setback(code: u16, headers: &HeaderMap, told: &Value) -> Setback {
    let error = &told["error"];
    let about = &error["metadata"];
    let source = about["limit_source"].as_str().unwrap_or_default();
    let message = error["message"].as_str().unwrap_or_default().to_lowercase();
    let after = headers
        .get("retry-after")
        .and_then(|after| after.to_str().ok()?.trim().parse().ok())
        .map(Duration::from_secs);
    let kept = about["headers"]["X-RateLimit-Reset"].as_str();
    let reset = headers
        .get("x-ratelimit-reset")
        .and_then(|reset| reset.to_str().ok())
        .or(kept)
        .and_then(|reset| reset.trim().parse().ok())
        .and_then(|reset| until(Duration::from_millis(reset)));
    let renewed = about["resets_at"]
        .as_str()
        .and_then(|at| at.parse::<jiff::Timestamp>().ok())
        .and_then(|at| u64::try_from(at.as_second()).ok())
        .and_then(|at| until(Duration::from_secs(at)));
    let daily = message.contains("per-day") || message.contains("per day");
    let next_day = daily.then(|| Duration::from_secs(DAY - since_1970().as_secs() % DAY));
    let private = message.contains("data policy") || message.contains("privacy");
    let unknown = [
        "valid model",
        "model not found",
        "does not exist",
        "no longer available",
        "no endpoints found for ",
    ]
    .iter()
    .any(|sign| message.contains(sign));
    let trouble = match code {
        401 => TranslatorTrouble::WrongKey,
        402 if source == "openrouter_in_flight_budget" => TranslatorTrouble::Busy,
        402 => TranslatorTrouble::NoCredits,
        403 if source.ends_with("budget") || source.ends_with("key_limit") => {
            TranslatorTrouble::NoCredits
        }
        404 if private => TranslatorTrouble::Privacy,
        400 | 404 if unknown => TranslatorTrouble::Gone,
        400 | 403 | 413 | 422 => TranslatorTrouble::Refused,
        429 if daily || reset.is_some() || !source.is_empty() => TranslatorTrouble::Limit,
        408 | 504 => TranslatorTrouble::Slow,
        _ => TranslatorTrouble::Busy,
    };
    log::warn!("translation: OpenRouter answered {code}, taken for {trouble:?}");
    Setback {
        trouble,
        rest: after
            .or(reset)
            .or(renewed)
            .or(next_day)
            .map(|rest| rest.min(LONGEST_REST)),
    }
}

fn until(moment: Duration) -> Option<Duration> {
    moment.checked_sub(since_1970())
}

fn since_1970() -> Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
