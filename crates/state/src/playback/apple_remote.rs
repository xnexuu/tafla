use std::time::Duration;

use futures::future::{Either, select};
use gpui::{Context, Task};
use windows::Foundation::Uri;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::System::{
    LaunchQuerySupportStatus, LaunchQuerySupportType, Launcher, LauncherOptions,
};
use windows::core::{HSTRING, Result};

use super::Playback;
use crate::{Outcome, Toasts};

const PACKAGE: &str = "AppleInc.AppleMusicWin_nzyj5cx40ttqa";
const HOME: &str = "music://music.apple.com/";
const INTERVAL: Duration = Duration::from_secs(1);
const AWAY_INTERVAL: Duration = Duration::from_secs(5);
const AWAY_AFTER: u32 = 30;
const TIMEOUT: Duration = Duration::from_secs(8);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AppleCommand {
    Previous,
    Play,
    Pause,
    Next,
}

#[derive(Default, PartialEq, Eq, Debug)]
pub struct AppleNow {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub connected: bool,
    pub unavailable: bool,
    previous: bool,
    next: bool,
    play: bool,
    pause: bool,
    toggle: bool,
}

impl AppleNow {
    pub fn allows(&self, command: AppleCommand) -> bool {
        self.connected
            && match command {
                AppleCommand::Previous => self.previous,
                AppleCommand::Next => self.next,
                AppleCommand::Play => !self.playing && (self.play || self.toggle),
                AppleCommand::Pause => self.playing && (self.pause || self.toggle),
            }
    }
}

#[derive(Default)]
pub(super) struct AppleRemote {
    now: Option<AppleNow>,
    watch: Option<Task<()>>,
    command: Option<Task<()>>,
}

fn catalog(link: &str) -> Option<String> {
    let path = link.strip_prefix("https://music.apple.com/")?;
    let mut parts = path.split('/');
    let country = parts.next()?;
    let kind = parts.next()?;
    let id = parts.next()?;
    if country.len() != 2
        || !country.bytes().all(|b| b.is_ascii_alphabetic())
        || parts.next().is_some()
        || id.is_empty()
        || id.len() > 128
    {
        return None;
    }
    let valid = match kind {
        "album" | "song" => id.bytes().all(|b| b.is_ascii_digit()),
        "playlist" => {
            id.starts_with("pl.")
                && id.len() > 3
                && id[3..]
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        }
        _ => false,
    };
    valid.then(|| format!("{HOME}{path}"))
}

fn rest(missed: u32, playing: bool) -> Duration {
    match playing || missed < AWAY_AFTER {
        true => INTERVAL,
        false => AWAY_INTERVAL,
    }
}

fn is_apple(id: &str) -> bool {
    id.split_once('!').is_some_and(|(family, app)| {
        family.eq_ignore_ascii_case(PACKAGE) && app.eq_ignore_ascii_case("App")
    })
}

async fn supports(uri: &Uri) -> Result<bool> {
    Ok(Launcher::QueryUriSupportWithPackageFamilyNameAsync(
        uri,
        LaunchQuerySupportType::Uri,
        &HSTRING::from(PACKAGE),
    )?
    .await?
        == LaunchQuerySupportStatus::Available)
}

async fn launch(address: &str) -> Result<bool> {
    let uri = Uri::CreateUri(&HSTRING::from(address))?;
    if !supports(&uri).await? {
        return Ok(false);
    }
    let options = LauncherOptions::new()?;
    options.SetTargetApplicationPackageFamilyName(&HSTRING::from(PACKAGE))?;
    Launcher::LaunchUriWithOptionsAsync(&uri, &options)?.await
}

fn session(manager: &Manager) -> Result<Option<Session>> {
    let mut found = None;
    for session in manager.GetSessions()? {
        if !session
            .SourceAppUserModelId()
            .is_ok_and(|id| is_apple(&id.to_string_lossy()))
        {
            continue;
        }
        if let Ok(info) = session.GetPlaybackInfo() {
            match info.PlaybackStatus()? {
                Status::Closed => continue,
                Status::Playing => return Ok(Some(session)),
                _ => found = Some(session),
            }
        }
    }
    Ok(found)
}

fn controls(session: &Session) -> Result<AppleNow> {
    let info = session.GetPlaybackInfo()?;
    let buttons = info.Controls()?;
    Ok(AppleNow {
        connected: true,
        playing: info.PlaybackStatus()? == Status::Playing,
        previous: buttons.IsPreviousEnabled()?,
        next: buttons.IsNextEnabled()?,
        play: buttons.IsPlayEnabled()?,
        pause: buttons.IsPauseEnabled()?,
        toggle: buttons.IsPlayPauseToggleEnabled()?,
        ..Default::default()
    })
}

async fn read(manager: &mut Option<Manager>) -> Result<AppleNow> {
    let manager = match manager {
        Some(existing) => existing,
        None => manager.insert(Manager::RequestAsync()?.await?),
    };
    let Some(session) = session(manager)? else {
        return Ok(AppleNow::default());
    };
    let mut now = controls(&session)?;
    if let Ok(properties) = session.TryGetMediaPropertiesAsync()?.await {
        now.title = properties.Title().unwrap_or_default().to_string_lossy();
        now.artist = properties.Artist().unwrap_or_default().to_string_lossy();
    }
    Ok(now)
}

async fn send(command: AppleCommand) -> Result<bool> {
    let Some(session) = session(&Manager::RequestAsync()?.await?)? else {
        return Ok(false);
    };
    let now = controls(&session)?;
    if !now.allows(command) {
        return Ok(false);
    }
    match command {
        AppleCommand::Previous => session.TrySkipPreviousAsync()?,
        AppleCommand::Next => session.TrySkipNextAsync()?,
        AppleCommand::Play if now.play => session.TryPlayAsync()?,
        AppleCommand::Pause if now.pause => session.TryPauseAsync()?,
        _ => session.TryTogglePlayPauseAsync()?,
    }
    .await
}

impl Playback {
    pub fn apple_link(link: &str) -> bool {
        catalog(link).is_some()
    }

    pub fn apple_now(&self) -> Option<&AppleNow> {
        self.apple.now.as_ref()
    }

    pub fn disconnect_apple(&mut self, cx: &mut Context<Self>) {
        self.apple = AppleRemote::default();
        cx.notify();
    }

    pub(super) fn quiet_apple(&mut self, cx: &mut Context<Self>) {
        if !self
            .apple_now()
            .is_some_and(|now| now.allows(AppleCommand::Pause))
        {
            return;
        }
        self.apple.command = None;
        self.apple_command(AppleCommand::Pause, cx);
    }

    pub fn open_apple(&mut self, link: Option<String>, cx: &mut Context<Self>) {
        let address = match link {
            Some(url) => {
                let Some(address) = catalog(&url) else {
                    return;
                };
                address
            }
            None => HOME.to_owned(),
        };
        self.apple.watch = Some(cx.spawn(async move |this, cx| {
            let timeout = cx.background_executor().timer(TIMEOUT);
            let opened = matches!(
                select(Box::pin(launch(&address)), timeout).await,
                Either::Left((Ok(true), _))
            );
            if this
                .update(cx, |this, cx| {
                    if !opened {
                        Toasts::show(Outcome::Failed, "toast-apple-open-failed", cx);
                        return;
                    }
                    this.apple.now.get_or_insert_default();
                    cx.notify();
                })
                .is_err()
            {
                return;
            }
            let mut manager = None;
            if !opened
                && !this
                    .read_with(cx, |this, _| this.apple.now.is_some())
                    .unwrap_or(false)
            {
                return;
            }
            let mut missed = 0u32;
            loop {
                let timeout = cx.background_executor().timer(TIMEOUT);
                let result = match select(Box::pin(read(&mut manager)), timeout).await {
                    Either::Left((Ok(now), _)) => Some(now),
                    _ => None,
                };
                let now = result.unwrap_or_else(|| {
                    manager = None;
                    AppleNow {
                        unavailable: true,
                        ..Default::default()
                    }
                });
                missed = match now.connected {
                    true => 0,
                    false => missed.saturating_add(1),
                };
                let Ok(playing) = this.update(cx, |this, cx| {
                    let started =
                        now.playing && !this.apple_now().is_some_and(|before| before.playing);
                    if started && this.wants_playing() && this.steered(cx).is_none() {
                        this.pause(cx);
                    }
                    if this.apple.now.as_ref() != Some(&now) {
                        this.apple.now = Some(now);
                        cx.notify();
                    }
                    this.wants_playing()
                }) else {
                    break;
                };
                cx.background_executor().timer(rest(missed, playing)).await;
            }
        }));
    }

    pub fn apple_command(&mut self, command: AppleCommand, cx: &mut Context<Self>) {
        if self.apple.command.is_some() || !self.apple_now().is_some_and(|now| now.allows(command))
        {
            return;
        }
        self.apple.command = Some(cx.spawn(async move |this, cx| {
            let timeout = cx.background_executor().timer(TIMEOUT);
            let accepted = matches!(
                select(Box::pin(send(command)), timeout).await,
                Either::Left((Ok(true), _))
            );
            this.update(cx, |this, cx| {
                this.apple.command = None;
                if !accepted {
                    Toasts::show(Outcome::Failed, "toast-apple-command-failed", cx);
                }
                cx.notify();
            })
            .ok();
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hands_off_catalog_links_only() {
        for path in ["pl/song/101", "us/album/252", "gb/playlist/pl.a1b2-3"] {
            assert_eq!(
                catalog(&format!("https://music.apple.com/{path}")),
                Some(format!("{HOME}{path}"))
            );
        }
        for link in [
            "https://music.apple.com.evil/pl/song/5",
            "https://music.apple.com/pl/song/i.10",
            "https://music.apple.com/pl/song/1?next=x",
            "https://music.apple.com/pl/song/../1",
            "https://music.apple.com/pl/playlist/pl.%2F",
            "https://music.apple.com/pl/album/",
            "https://music.apple.com/pl/artist/1",
            "file:///x",
        ] {
            assert!(catalog(link).is_none(), "{link}");
        }
    }

    #[test]
    fn ignores_other_players_and_helpers() {
        assert!(is_apple(&format!("{PACKAGE}!App")));
        for id in [
            "Tafla",
            "AppleMusic.exe",
            "Browser!App",
            "AppleInc.AppleMusicWin_nzyj5cx40ttqa!SharedHelper",
            "OtherAppleInc.AppleMusicWin_nzyj5cx40ttqa!App",
        ] {
            assert!(!is_apple(id));
        }
    }

    #[test]
    fn a_closed_app_is_looked_for_less_often_only_while_nothing_plays_here() {
        assert_eq!(rest(AWAY_AFTER - 1, false), INTERVAL);
        assert_eq!(rest(AWAY_AFTER, false), AWAY_INTERVAL);
        assert_eq!(rest(AWAY_AFTER, true), INTERVAL);
    }

    #[test]
    fn stale_pause_does_not_toggle_a_paused_song_back_on() {
        let mut now = AppleNow {
            toggle: true,
            ..Default::default()
        };
        assert!(!now.allows(AppleCommand::Play));
        now.connected = true;
        assert!(now.allows(AppleCommand::Play));
        assert!(!now.allows(AppleCommand::Pause));
        assert!(!now.allows(AppleCommand::Next));
        now.playing = true;
        assert!(!now.allows(AppleCommand::Play));
        assert!(now.allows(AppleCommand::Pause));
    }

    #[test]
    #[ignore]
    fn installed_app_accepts_uris_without_launching() {
        use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};
        unsafe { RoInitialize(RO_INIT_MULTITHREADED).unwrap() };
        futures::executor::block_on(async {
            for path in ["", "pl/song/101", "us/album/252", "gb/playlist/pl.a1b2"] {
                let uri = Uri::CreateUri(&HSTRING::from(format!("{HOME}{path}"))).unwrap();
                assert!(supports(&uri).await.unwrap());
            }
            let manager = Manager::RequestAsync().unwrap().await.unwrap();
            let _ = session(&manager).unwrap();
        });
        unsafe { RoUninitialize() };
    }
}
