use std::cell::RefCell;
use std::collections::HashMap;
use std::mem::DropGuard;
use std::time::Instant;

use anyhow::{Context as _, Result};
use gpui::{App, Context, Task};
use logic::headphones::{self, Headphones, LARGEST_ANSWER, Model};
use music::equalizer::Correction;
use music::output::{self, OutputId};
use reqwest::StatusCode;
use reqwest::header::{ACCEPT, USER_AGENT};
use reqwest::redirect::Policy;
use serde::{Deserialize, Serialize};
use tokio::task::AbortHandle;

use super::Equalizer;
use crate::settings::{read_correction, write_correction};
use crate::updates::{AGENT, LOOKUP_TIMEOUT};
use crate::{Io, join};

const HOST: &str = "https://raw.githubusercontent.com";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Worn {
    pub output: OutputId,
    pub model: String,
    #[serde(default)]
    pub source: String,
    #[serde(default = "on")]
    pub on: bool,
    #[serde(
        rename = "filters",
        serialize_with = "write_correction",
        deserialize_with = "read_correction"
    )]
    pub correction: Correction,
}

fn on() -> bool {
    true
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fetch {
    Loading,
    Offline,
    Unreachable,
    Unusable,
}

struct Pick {
    model: &'static Model,
    state: Fetch,
    _request: Option<Task<()>>,
}

type Suggested = Option<(String, Vec<&'static Model>)>;

pub(super) struct Headset {
    host: String,
    http: Option<reqwest::Client>,
    picks: HashMap<String, Pick>,
    suggested: RefCell<Suggested>,
}

impl Default for Headset {
    fn default() -> Self {
        Self {
            host: HOST.to_owned(),
            http: None,
            picks: HashMap::new(),
            suggested: RefCell::default(),
        }
    }
}

impl Equalizer {
    pub fn output(&self) -> Option<&OutputId> {
        self.output.as_ref()
    }

    pub fn headphones(&self, cx: &App) -> Option<Worn> {
        let output = output::plain(&self.output.as_ref()?.id);
        self.settings
            .read(cx)
            .equalizer_headphones_on(output)
            .cloned()
    }

    pub fn picking(&self) -> Option<(&'static Model, Fetch)> {
        let output = output::plain(&self.output.as_ref()?.id);
        let pick = self.headset.picks.get(output)?;
        Some((pick.model, pick.state))
    }

    pub fn suggested(&self, cx: &App) -> Vec<&'static Model> {
        let Some(output) = &self.output else {
            return Vec::new();
        };
        let id = output::plain(&output.id);
        let settings = self.settings.read(cx);
        if settings.equalizer_headphones_on(id).is_some()
            || settings.equalizer_suggestion_dismissed(id)
            || self.headset.picks.contains_key(id)
        {
            return Vec::new();
        }
        let mut suggested = self.headset.suggested.borrow_mut();
        match &*suggested {
            Some((name, found)) if *name == output.name => found.clone(),
            _ => {
                let found = Headphones::bundled().guess(&output.name);
                *suggested = Some((output.name.clone(), found.clone()));
                found
            }
        }
    }

    pub fn dismiss_suggestion(&mut self, cx: &mut Context<Self>) {
        let Some(output) = &self.output else {
            return;
        };
        let id = output::plain(&output.id).to_owned();
        self.settings.update(cx, |settings, cx| {
            settings.dismiss_equalizer_suggestion(&id, cx)
        });
        cx.notify();
    }

    pub fn wear(&mut self, model: &'static Model, cx: &mut Context<Self>) {
        let Some(output) = &self.output else {
            return;
        };
        let output = OutputId {
            id: output::plain(&output.id).to_owned(),
            name: output.name.clone(),
        };
        let stored = self
            .settings
            .read(cx)
            .equalizer_headphones()
            .iter()
            .find(|worn| worn.model == model.name())
            .cloned();
        if let Some(stored) = stored {
            self.headset.picks.remove(&output.id);
            self.put_on(
                Worn {
                    output,
                    on: true,
                    ..stored
                },
                cx,
            );
            return;
        }
        let (state, request) = match self.settings.read(cx).offline_mode() {
            true => (Fetch::Offline, None),
            false => (
                Fetch::Loading,
                Some(self.request(output.clone(), model, cx)),
            ),
        };
        self.headset.picks.insert(
            output.id,
            Pick {
                model,
                state,
                _request: request,
            },
        );
        cx.notify();
    }

    pub fn retry_headphones(&mut self, cx: &mut Context<Self>) {
        if let Some((model, state)) = self.picking()
            && state != Fetch::Loading
        {
            self.wear(model, cx);
        }
    }

    pub fn cancel_headphones(&mut self, cx: &mut Context<Self>) {
        let Some(output) = &self.output else {
            return;
        };
        if self
            .headset
            .picks
            .remove(output::plain(&output.id))
            .is_some()
        {
            cx.notify();
        }
    }

    pub fn set_corrected(&mut self, on: bool, cx: &mut Context<Self>) {
        if let Some(worn) = self.headphones(cx) {
            self.put_on(Worn { on, ..worn }, cx);
        }
    }

    pub fn take_off_headphones(&mut self, cx: &mut Context<Self>) {
        let Some(worn) = self.headphones(cx) else {
            return;
        };
        self.headset.picks.remove(&worn.output.id);
        self.settings.update(cx, |settings, cx| {
            settings.remove_equalizer_headphones(&worn.output.id, cx)
        });
        self.fit(cx);
        cx.notify();
    }

    fn request(
        &mut self,
        output: OutputId,
        model: &'static Model,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        let http = self.headset.http.clone().or_else(client);
        self.headset.http.clone_from(&http);
        let address = Headphones::bundled().address(model);
        let url = format!("{}/{address}", self.headset.host);
        let io = cx.global::<Io>().clone();
        cx.spawn(async move |this, cx| {
            let request = io.spawn(async move { download(http, &url).await });
            let _abandon =
                DropGuard::new(request.abort_handle(), |handle: AbortHandle| handle.abort());
            let answer = join(request).await;
            this.update(cx, |this, cx| this.fetched(output, model, answer, cx))
                .ok();
        })
    }

    fn fetched(
        &mut self,
        output: OutputId,
        model: &'static Model,
        answer: Result<Option<Vec<u8>>>,
        cx: &mut Context<Self>,
    ) {
        let read = match answer {
            Ok(body) => body
                .and_then(|body| headphones::correction(&body))
                .ok_or(Fetch::Unusable),
            Err(error) => {
                log::warn!("equalizer: cannot fetch a headphone correction: {error:#}");
                Err(Fetch::Unreachable)
            }
        };
        match read {
            Ok(correction) => {
                self.headset.picks.remove(&output.id);
                let worn = Worn {
                    output,
                    model: model.name().to_owned(),
                    source: model.source().to_owned(),
                    on: true,
                    correction,
                };
                self.put_on(worn, cx);
            }
            Err(state) => {
                if let Some(pick) = self.headset.picks.get_mut(&output.id) {
                    pick.state = state;
                }
                cx.notify();
            }
        }
    }

    fn put_on(&mut self, worn: Worn, cx: &mut Context<Self>) {
        let heard = worn.on
            && self
                .output
                .as_ref()
                .is_some_and(|output| output::plain(&output.id) == worn.output.id);
        self.settings.update(cx, |settings, cx| {
            settings.set_equalizer_headphones(worn, cx)
        });
        self.fit(cx);
        match heard && !self.enabled() {
            true => self.set_enabled(true, cx),
            false => cx.notify(),
        }
    }

    pub(super) fn fit(&mut self, cx: &App) {
        let correction = self
            .headphones(cx)
            .filter(|worn| worn.on)
            .map(|worn| worn.correction);
        if correction.as_ref() == self.writer.correction() {
            return;
        }
        self.writer.set_correction(correction);
        self.overload.settle(Instant::now());
    }
}

fn client() -> Option<reqwest::Client> {
    music::tls::preconfigure(reqwest::Client::builder())
        .redirect(Policy::none())
        .build()
        .inspect_err(|error| log::warn!("equalizer: cannot set up a connection: {error}"))
        .ok()
}

async fn download(http: Option<reqwest::Client>, url: &str) -> Result<Option<Vec<u8>>> {
    let mut response = http
        .context("there is no connection to use")?
        .get(url)
        .header(USER_AGENT, AGENT)
        .header(ACCEPT, "text/plain")
        .timeout(LOOKUP_TIMEOUT)
        .send()
        .await
        .context("cannot reach the server")?;
    let status = response.status();
    anyhow::ensure!(status == StatusCode::OK, "the server answered {status}");
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.context("the answer broke off")? {
        if body.len() + chunk.len() > LARGEST_ANSWER {
            return Ok(None);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(Some(body))
}

#[cfg(test)]
mod tests;
