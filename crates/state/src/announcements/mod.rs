mod parse;

use std::cell::Cell;
use std::mem::DropGuard;
use std::rc::Rc;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result};
use gpui::{App, Context, Entity, Task};
use jiff::Timestamp;
use reqwest::StatusCode;
use reqwest::header::{ACCEPT, ETAG, IF_NONE_MATCH, USER_AGENT};
use tokio::task::AbortHandle;

use crate::updates::{AGENT, LOOKUP_TIMEOUT};
use crate::usage::COUNTER;
use crate::{AppSettings, Io, join, version};

use parse::Reading;
pub use parse::{Announcement, AnnouncementKind};

const ROUTE: &str = "/v1/announcement";
const SOON: Duration = Duration::from_secs(5);
const EVERY: Duration = Duration::from_secs(10 * 60);
const HASTE: Duration = Duration::from_secs(2 * 60);

type SignedIn = Rc<dyn Fn(&str, &App) -> bool>;

enum Answer {
    Unchanged,
    Replaced {
        announcement: Option<Box<Announcement>>,
        etag: Option<String>,
    },
}

pub struct Announcements {
    settings: Entity<AppSettings>,
    signed_in: SignedIn,
    account: Cell<Option<bool>>,
    http: reqwest::Client,
    io: Io,
    url: String,
    enabled: bool,
    published: Option<Announcement>,
    etag: Option<String>,
    looking: Option<Task<()>>,
    hastened: Option<Instant>,
    expiry: Option<Task<()>>,
    poll: Option<Task<()>>,
    put_off: Option<String>,
}

impl Announcements {
    pub(crate) fn new(
        settings: Entity<AppSettings>,
        signed_in: impl Fn(&str, &App) -> bool + 'static,
        io: Io,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::reading(COUNTER, settings, Rc::new(signed_in), io, cx)
    }

    fn reading(
        address: &str,
        settings: Entity<AppSettings>,
        signed_in: SignedIn,
        io: Io,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&settings, |this, settings, cx| {
            let enabled = settings.read(cx).announcements();
            if enabled != this.enabled {
                this.turn(enabled, Duration::ZERO, cx);
            }
        })
        .detach();
        let enabled = settings.read(cx).announcements();
        let mut announcements = Self {
            settings,
            signed_in,
            account: Cell::new(None),
            http: music::tls::client(),
            io,
            url: format!("{address}{ROUTE}"),
            enabled,
            published: None,
            etag: None,
            looking: None,
            hastened: None,
            expiry: None,
            poll: None,
            put_off: None,
        };
        announcements.turn(enabled, SOON, cx);
        announcements
    }

    pub fn current(&self, cx: &App) -> Option<&Announcement> {
        let announcement = self.published.as_ref()?;
        let closed = match announcement.kind {
            AnnouncementKind::Update => self.put_off.as_deref() == Some(announcement.id.as_str()),
            _ => self.settings.read(cx).announcement_closed(&announcement.id),
        };
        if closed {
            return None;
        }
        let meant = announcement.meant_for(Timestamp::now(), version(), |kind| {
            self.account.get().unwrap_or_else(|| {
                let signed_in = (self.signed_in)(kind, cx);
                self.account.set(Some(signed_in));
                signed_in
            })
        });
        meant.then_some(announcement)
    }

    pub(crate) fn recheck_account(&mut self, cx: &mut Context<Self>) {
        self.account.set(None);
        cx.notify();
    }

    pub fn close(&mut self, cx: &mut Context<Self>) {
        let Some(shown) = self.published.as_ref() else {
            return;
        };
        let id = shown.id.clone();
        match shown.kind {
            AnnouncementKind::Update => self.put_off = Some(id),
            _ => self
                .settings
                .update(cx, |settings, cx| settings.close_announcement(&id, cx)),
        }
        cx.notify();
    }

    pub fn check_now(&mut self, cx: &mut Context<Self>) {
        if !self.enabled || self.looking.is_some() {
            return;
        }
        let now = cx.background_executor().now();
        if self
            .hastened
            .is_some_and(|last| now.saturating_duration_since(last) < HASTE)
        {
            return;
        }
        self.hastened = Some(now);
        self.look(cx);
    }

    fn turn(&mut self, enabled: bool, first: Duration, cx: &mut Context<Self>) {
        self.enabled = enabled;
        self.looking = None;
        if !enabled {
            self.poll = None;
            self.expiry = None;
            self.published = None;
            self.etag = None;
            cx.notify();
            return;
        }
        self.poll = Some(cx.spawn(async move |this, cx| {
            let mut wait = first;
            loop {
                cx.background_executor().timer(wait).await;
                if this.update(cx, |this, cx| this.look(cx)).is_err() {
                    break;
                }
                wait = EVERY;
            }
        }));
    }

    fn look(&mut self, cx: &mut Context<Self>) {
        if !self.settings.read(cx).announcements() || self.looking.is_some() {
            return;
        }
        let http = self.http.clone();
        let url = self.url.clone();
        let etag = self.etag.clone();
        let io = self.io.clone();
        self.looking = Some(cx.spawn(async move |this, cx| {
            let request = io.spawn(async move { ask(&http, &url, etag.as_deref()).await });
            let _abandon =
                DropGuard::new(request.abort_handle(), |handle: AbortHandle| handle.abort());
            let answer = join(request).await;
            this.update(cx, |this, cx| this.hear(answer, cx)).ok();
        }));
    }

    fn hear(&mut self, answer: Result<Answer>, cx: &mut Context<Self>) {
        self.looking = None;
        self.account.set(None);
        match answer {
            Ok(Answer::Unchanged) => {}
            Ok(Answer::Replaced { announcement, etag }) => {
                self.etag = etag;
                self.expiry = announcement
                    .as_ref()
                    .and_then(|announcement| announcement.lasting(Timestamp::now()))
                    .map(|left| {
                        cx.spawn(async move |this, cx| {
                            cx.background_executor().timer(left).await;
                            this.update(cx, |_, cx| cx.notify()).ok();
                        })
                    });
                self.published = announcement.map(|announcement| *announcement);
            }
            Err(error) => log::debug!("announcements: {error:#}"),
        }
        cx.notify();
    }
}

async fn ask(http: &reqwest::Client, url: &str, etag: Option<&str>) -> Result<Answer> {
    let mut request = http
        .get(url)
        .header(USER_AGENT, AGENT)
        .header(ACCEPT, "application/json")
        .timeout(LOOKUP_TIMEOUT);
    if let Some(etag) = etag {
        request = request.header(IF_NONE_MATCH, etag);
    }
    let mut response = request.send().await.context("cannot reach the server")?;
    match response.status() {
        StatusCode::NOT_MODIFIED => return Ok(Answer::Unchanged),
        StatusCode::NOT_FOUND => {
            return Ok(Answer::Replaced {
                announcement: None,
                etag: None,
            });
        }
        StatusCode::OK => {}
        status => anyhow::bail!("the server answered {status}"),
    }
    let etag = response
        .headers()
        .get(ETAG)
        .and_then(|etag| etag.to_str().ok())
        .map(str::to_owned);
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.context("the answer broke off")? {
        anyhow::ensure!(
            body.len() + chunk.len() <= parse::LARGEST,
            "the announcement is too large"
        );
        body.extend_from_slice(&chunk);
    }
    let (announcement, etag) = match parse::parse(&body, Timestamp::now())? {
        Reading::Announced(announcement) => (Some(announcement), etag),
        Reading::Nothing => (None, etag),
        Reading::Refused => (None, None),
    };
    Ok(Answer::Replaced { announcement, etag })
}

#[cfg(test)]
mod tests;
