use std::mem::DropGuard;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context as _, Result};
use futures::FutureExt as _;
use futures::future::BoxFuture;
use reqwest::header::{ACCEPT, AUTHORIZATION, HeaderMap, USER_AGENT};
use reqwest::redirect::Policy;
use reqwest::{RequestBuilder, StatusCode, Url};
use serde_json::Value;
use tokio::task::AbortHandle;

use super::answer::{Draft, Told};
use super::key::ApiKey;
use super::models::{Catalogue, Target};
use super::request::{Order, body};
use crate::Io;
use crate::updates::AGENT;

const BASE: &str = "https://openrouter.ai/api/v1/";
#[cfg(debug_assertions)]
const BASE_VARIABLE: &str = "TAFLA_OPENROUTER";
const CONNECT_PATIENCE: Duration = Duration::from_secs(15);
const LOOKUP_PATIENCE: Duration = Duration::from_secs(20);
const ANSWER_PATIENCE: Duration = Duration::from_secs(75);
const MOST_ANSWER: usize = 1024 * 1024;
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
}

#[derive(Clone)]
pub(super) struct Client {
    http: Option<reqwest::Client>,
    base: Url,
    io: Io,
    patience: Duration,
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
        Ok(request
            .header(USER_AGENT, AGENT)
            .header(ACCEPT, "application/json"))
    }

    async fn ask(
        &self,
        key: &ApiKey,
        order: &Order,
        target: &Target,
        sent: &[usize],
        only: &[usize],
    ) -> Result<String, Setback> {
        let header = key.header().ok_or(TranslatorTrouble::WrongKey)?;
        let request = self
            .request(true, "chat/completions")?
            .header(AUTHORIZATION, header)
            .json(&body(order, target, sent, only));
        let (status, headers, body) = answered(request, self.patience, MOST_ANSWER).await?;
        let told = serde_json::from_slice::<Value>(&body).unwrap_or_default();
        if status != StatusCode::OK {
            return Err(setback(status.as_u16(), &headers, &told));
        }
        let choice = &told["choices"][0];
        for failed in [&told, choice] {
            if let Some(error) = failed.get("error").filter(|error| !error.is_null()) {
                let code = error["code"].as_u64().unwrap_or_default();
                let code = u16::try_from(code).unwrap_or_default();
                return Err(setback(code, &headers, failed));
            }
        }
        let content = choice["message"]["content"].as_str().unwrap_or_default();
        let withheld =
            choice["finish_reason"] == "content_filter" || choice["message"]["refusal"].is_string();
        match content.trim().is_empty() && withheld {
            true => Err(TranslatorTrouble::Refused.into()),
            false => Ok(content.to_owned()),
        }
    }

    async fn whole(&self, key: &ApiKey, order: &Order, target: &Target) -> Result<Reply, Setback> {
        let mut draft = Draft::new(order);
        let sent = draft.sent().to_vec();
        let wanted = draft.missing();
        let router = Target::router();
        let mut target = target;
        let first = match self.ask(key, order, target, &sent, &wanted).await {
            Err(failed)
                if failed.trouble == TranslatorTrouble::Gone
                    && target.swaps
                    && !target.routed()
                    && !order.gate.is_shut() =>
            {
                target = &router;
                self.ask(key, order, target, &sent, &wanted).await
            }
            first => first,
        };
        let first = first.map_err(|failed| match failed.trouble {
            TranslatorTrouble::Gone if target.routed() => TranslatorTrouble::Busy.into(),
            _ => failed,
        })?;
        draft.take(&first);
        let mut left = draft.missing();
        let mut after = None;
        if !left.is_empty() && !order.gate.is_shut() {
            match self.ask(key, order, target, &sent, &left).await {
                Ok(second) => draft.take(&second),
                Err(failed) => after = Some(failed),
            }
            left = draft.missing();
        }
        let helped = left.len() < wanted.len();
        match draft.finish().filter(|_| helped) {
            Some(told) => Ok(Reply {
                told,
                setback: after,
            }),
            None => Err(after.unwrap_or_else(|| TranslatorTrouble::Muddled.into())),
        }
    }

    async fn checked(&self, key: &ApiKey) -> Result<(), Setback> {
        let header = key.header().ok_or(TranslatorTrouble::WrongKey)?;
        let request = self.request(false, "key")?.header(AUTHORIZATION, header);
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
        let mut body = Vec::new();
        while let Some(chunk) = answer.chunk().await.map_err(|error| failed(&error))? {
            if body.len() + chunk.len() > most {
                return Err(TranslatorTrouble::Muddled.into());
            }
            body.extend_from_slice(&chunk);
        }
        Ok((status, headers, body))
    };
    tokio::time::timeout(patience, answer)
        .await
        .unwrap_or_else(|_| Err(TranslatorTrouble::Slow.into()))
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
