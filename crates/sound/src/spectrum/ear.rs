use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::Thread;
use std::time::Duration;

use super::Loudness;
use super::loudness::sessions::Meters;
use crate::takeover::Takeover;

const WHILE_HEARD: Duration = Duration::from_secs(1);
const WHILE_SILENT: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    Heard,
    Silent,
    Muted,
}

pub struct Ear {
    state: Arc<State>,
    thread: Thread,
}

#[derive(Default)]
struct State {
    attending: AtomicBool,
    over: AtomicBool,
}

impl Ear {
    pub fn open(
        loudness: Loudness,
        takeover: Option<Takeover>,
        tell: impl Fn(Sound) + Send + 'static,
    ) -> Option<Self> {
        let state = Arc::new(State::default());
        let followed = state.clone();
        let spawned = std::thread::Builder::new()
            .name("ear".to_owned())
            .spawn(move || listen(&followed, &loudness, takeover.as_ref(), tell));
        match spawned {
            Ok(listener) => Some(Self {
                state,
                thread: listener.thread().clone(),
            }),
            Err(error) => {
                log::error!("ear: cannot spawn its thread: {error}");
                None
            }
        }
    }

    pub fn attend(&self, on: bool) {
        if self.state.attending.swap(on, Ordering::Relaxed) != on {
            self.thread.unpark();
        }
    }
}

impl Drop for Ear {
    fn drop(&mut self) {
        self.state.over.store(true, Ordering::Relaxed);
        self.thread.unpark();
    }
}

fn listen(
    state: &State,
    loudness: &Loudness,
    takeover: Option<&Takeover>,
    tell: impl Fn(Sound) + Send + 'static,
) {
    let mut meters = match Meters::open() {
        Ok(meters) => meters,
        Err(error) => return log::warn!("ear: cannot hear the player: {error}"),
    };
    while !state.over.load(Ordering::Relaxed) {
        if !state.attending.load(Ordering::Relaxed) {
            std::thread::park();
            continue;
        }
        let metered = loudness
            .process()
            .and_then(|process| meters.listen(process));
        let sound = both(metered, takeover.and_then(Takeover::hears));
        if let Some(sound) = sound {
            tell(sound);
        }
        std::thread::park_timeout(match sound {
            Some(Sound::Silent) => WHILE_SILENT,
            _ => WHILE_HEARD,
        });
    }
}

fn both(metered: Option<Sound>, captured: Option<bool>) -> Option<Sound> {
    match captured {
        Some(true) => Some(Sound::Heard),
        _ => metered,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captured_sound_outweighs_a_meter_that_reads_nothing() {
        for metered in [None, Some(Sound::Silent), Some(Sound::Muted)] {
            assert_eq!(both(metered, Some(true)), Some(Sound::Heard));
            assert_eq!(both(metered, Some(false)), metered);
            assert_eq!(both(metered, None), metered);
        }
        assert_eq!(both(Some(Sound::Heard), Some(false)), Some(Sound::Heard));
    }

    #[test]
    fn nothing_is_told_before_a_player_runs() {
        let (_spectrum, loudness) = super::super::Spectrum::of_loudness(1.);
        let (told, heard) = std::sync::mpsc::channel();
        let ear = Ear::open(loudness, None, move |sound| {
            told.send(sound).ok();
        })
        .unwrap();
        ear.attend(true);
        assert!(heard.recv_timeout(Duration::from_millis(300)).is_err());
        drop(ear);
        assert_eq!(
            heard.recv_timeout(Duration::from_secs(5)),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected)
        );
    }
}
