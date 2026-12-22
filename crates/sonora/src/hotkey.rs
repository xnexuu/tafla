//! The system-wide shortcut that brings the window forward with the quick search open.
//!
//! Windows hands a hot key to the thread that registered it, as a message in that thread's queue,
//! so each key gets a small thread of its own that registers it, waits for presses and lets go of
//! it when told to quit. The key comes from Settings, Shortcuts, and there is none until the
//! listener sets one.

use std::sync::mpsc as answer;
use std::thread::{self, JoinHandle};

use gpui::{App, Global, Keystroke, Modifiers, OperatingSystem, Task};
use input::{SUMMON, SystemKey};
use state::{Outcome, Sonora, Toasts};
use tokio::sync::mpsc::{self, UnboundedSender};
use views::Root;
use windows_sys::Win32::Foundation::{ERROR_HOTKEY_ALREADY_REGISTERED, GetLastError};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey,
    UnregisterHotKey, VK_DELETE, VK_DOWN, VK_END, VK_F1, VK_HOME, VK_INSERT, VK_LEFT, VK_NEXT,
    VK_PRIOR, VK_RETURN, VK_RIGHT, VK_SPACE, VK_TAB, VK_UP, VkKeyScanW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetMessageW, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, WM_HOTKEY, WM_QUIT,
};

/// The id the key is registered under, which only has to be unique within its thread.
const ID: i32 = 1;
/// How many function keys Windows knows.
const FUNCTION_KEYS: u16 = 24;

/// The key held now and the task that answers its presses.
struct Installed {
    /// The key settings asked for last, whether or not Windows gave it.
    wanted: Option<String>,
    held: Option<Held>,
    presses: UnboundedSender<()>,
    _answering: Task<()>,
}

impl Global for Installed {}

/// Registers the key settings hold and follows them from then on.
pub fn install(cx: &mut App) {
    let (presses, mut pressed) = mpsc::unbounded_channel();
    let answering = cx.spawn(async move |cx| {
        while pressed.recv().await.is_some() {
            cx.update(crate::raise_window).await;
            cx.update(open_search);
        }
    });
    cx.set_global(Installed {
        wanted: None,
        held: None,
        presses,
        _answering: answering,
    });

    follow(cx);
    let settings = Sonora::global(cx).settings.clone();
    cx.observe(&settings, |_, cx| follow(cx)).detach();
}

/// Opens the quick search in the main window.
fn open_search(cx: &mut App) {
    let root = crate::main_window(cx).and_then(|window| window.downcast::<Root>());
    if let Some(root) = root {
        root.update(cx, |root, window, cx| root.summon_search(window, cx))
            .ok();
    }
}

/// Swaps the held key for the one settings name now, and says so when Windows does not give it.
fn follow(cx: &mut App) {
    let wanted = input::shown(SUMMON, Sonora::global(cx).settings.read(cx).keybinds());
    let installed = cx.global_mut::<Installed>();
    if installed.wanted == wanted {
        return;
    }
    installed.wanted = wanted.clone();
    // the old key goes first, so a key set again right after is free
    installed.held = None;
    let status = match wanted.as_deref().map(|key| hold(key, &installed.presses)) {
        None => SystemKey::Off,
        Some(Ok(held)) => {
            installed.held = Some(held);
            SystemKey::Heard
        }
        Some(Err(refusal)) => refusal,
    };
    cx.set_global(status);
    match status {
        SystemKey::Taken => Toasts::show(Outcome::Failed, "toast-system-key-taken", cx),
        SystemKey::Refused => Toasts::show(Outcome::Failed, "toast-system-key-refused", cx),
        SystemKey::Off | SystemKey::Heard => {}
    }
    cx.refresh_windows();
}

/// Registers the key `spelled` spells, or says why Windows does not give it.
fn hold(spelled: &str, presses: &UnboundedSender<()>) -> Result<Held, SystemKey> {
    let combination = input::shortcut(SUMMON)
        .filter(|shortcut| shortcut.accepts(spelled))
        .and_then(|_| Keystroke::parse_with_os(spelled, OperatingSystem::Windows).ok())
        .and_then(|key| Some((modifiers(&key.modifiers), virtual_key(&key.key)?)));
    let Some((modifiers, key)) = combination else {
        log::warn!("hotkey: {spelled} is not a key Windows can listen for");
        return Err(SystemKey::Refused);
    };
    Held::new(modifiers, key, presses.clone())
}

/// A key Windows listens for, for as long as this lives.
struct Held {
    thread: u32,
    listening: Option<JoinHandle<()>>,
}

impl Held {
    fn new(
        modifiers: HOT_KEY_MODIFIERS,
        key: u16,
        presses: UnboundedSender<()>,
    ) -> Result<Self, SystemKey> {
        let (answer, answered) = answer::sync_channel(1);
        let listening = thread::Builder::new()
            .name("hotkey".to_owned())
            .spawn(move || {
                let registered = register(modifiers, key);
                let listens = registered.is_ok();
                if answer.send(registered).is_ok() && listens {
                    listen(&presses);
                }
                if listens {
                    // SAFETY: this thread registered `ID` with no window.
                    unsafe { UnregisterHotKey(std::ptr::null_mut(), ID) };
                }
            })
            .map_err(|error| {
                log::warn!("hotkey: cannot start listening: {error:#}");
                SystemKey::Refused
            })?;
        let thread = answered.recv().unwrap_or(Err(SystemKey::Refused))?;
        Ok(Self {
            thread,
            listening: Some(listening),
        })
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        // SAFETY: the thread made its queue before it answered with its id, and it runs until
        // this message ends it.
        let told = unsafe { PostThreadMessageW(self.thread, WM_QUIT, 0, 0) } != 0;
        if let Some(listening) = self.listening.take().filter(|_| told) {
            listening.join().ok();
        }
    }
}

/// Registers the key on the calling thread and answers the thread's id.
fn register(modifiers: HOT_KEY_MODIFIERS, key: u16) -> Result<u32, SystemKey> {
    // SAFETY: `message` outlives the call, and peeking makes the queue that messages posted to
    // this thread need. The key goes to this thread since it names no window.
    unsafe {
        let mut message: MSG = std::mem::zeroed();
        PeekMessageW(&mut message, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
        if RegisterHotKey(
            std::ptr::null_mut(),
            ID,
            modifiers | MOD_NOREPEAT,
            u32::from(key),
        ) != 0
        {
            return Ok(GetCurrentThreadId());
        }
        let error = GetLastError();
        log::warn!("hotkey: Windows did not register the key, error {error}");
        Err(match error {
            ERROR_HOTKEY_ALREADY_REGISTERED => SystemKey::Taken,
            _ => SystemKey::Refused,
        })
    }
}

/// Passes presses on until the thread is told to quit.
fn listen(presses: &UnboundedSender<()>) {
    // SAFETY: `message` outlives every call that fills it.
    unsafe {
        let mut message: MSG = std::mem::zeroed();
        // zero is the quit message and a negative answer an error, and either ends the wait
        while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {
            if message.message == WM_HOTKEY && presses.send(()).is_err() {
                return;
            }
        }
    }
}

/// The modifiers of a keystroke as Windows takes them for a hot key.
fn modifiers(held: &Modifiers) -> HOT_KEY_MODIFIERS {
    [
        (held.control, MOD_CONTROL),
        (held.alt, MOD_ALT),
        (held.shift, MOD_SHIFT),
        (held.platform, MOD_WIN),
    ]
    .into_iter()
    .filter(|(held, _)| *held)
    .fold(0, |all, (_, modifier)| all | modifier)
}

/// The virtual key a keystroke names, or `None` for one no hot key can use. A key that types a
/// character is looked up in the keyboard layout, since where it sits differs between them.
fn virtual_key(key: &str) -> Option<u16> {
    let named = match key {
        "space" => VK_SPACE,
        "enter" => VK_RETURN,
        "tab" => VK_TAB,
        "insert" => VK_INSERT,
        "delete" => VK_DELETE,
        "home" => VK_HOME,
        "end" => VK_END,
        "pageup" => VK_PRIOR,
        "pagedown" => VK_NEXT,
        "left" => VK_LEFT,
        "right" => VK_RIGHT,
        "up" => VK_UP,
        "down" => VK_DOWN,
        _ => 0,
    };
    if named != 0 {
        return Some(named);
    }
    let mut typed = key.encode_utf16();
    if let (Some(unit), None) = (typed.next(), typed.next()) {
        // Windows names letters and digits by their capital, whatever the layout puts there
        if let Some(plain) = u8::try_from(unit).ok().filter(u8::is_ascii_alphanumeric) {
            return Some(u16::from(plain.to_ascii_uppercase()));
        }
        // SAFETY: the call only reads the layout of the calling thread.
        let scanned = unsafe { VkKeyScanW(unit) };
        // the low byte is the key and the high one the modifiers it types with, both set when
        // no key types the character
        return (scanned != -1).then_some(scanned as u16 & 0xff);
    }
    let number: u16 = key.strip_prefix('f')?.parse().ok()?;
    (1..=FUNCTION_KEYS)
        .contains(&number)
        .then(|| VK_F1 + number - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_keystroke_becomes_the_key_and_modifiers_windows_takes() {
        let read = |spelled: &str| {
            let key =
                Keystroke::parse_with_os(spelled, OperatingSystem::Windows).expect("a keystroke");
            (modifiers(&key.modifiers), virtual_key(&key.key))
        };
        assert_eq!(
            read("ctrl-shift-k"),
            (MOD_CONTROL | MOD_SHIFT, Some(u16::from(b'K')))
        );
        assert_eq!(read("alt-space"), (MOD_ALT, Some(VK_SPACE)));
        assert_eq!(read("ctrl-f12"), (MOD_CONTROL, Some(VK_F1 + 11)));
        assert_eq!(read("ctrl-7"), (MOD_CONTROL, Some(u16::from(b'7'))));
        assert_eq!(read("ctrl-f25").1, None);
        assert_eq!(read("ctrl-escape").1, None);
    }

    /// Ignored since it asks the desktop for a key, which a session without one has none to give.
    #[test]
    #[ignore = "registers a key with Windows for a moment"]
    fn a_key_in_use_is_reported_taken_and_free_again_once_let_go() {
        let (presses, _pressed) = mpsc::unbounded_channel();
        let ask = || {
            Held::new(
                MOD_CONTROL | MOD_ALT | MOD_SHIFT,
                VK_F1 + 22,
                presses.clone(),
            )
        };
        let held = ask().expect("nothing else uses Ctrl+Alt+Shift+F23");
        assert_eq!(ask().err(), Some(SystemKey::Taken));
        drop(held);
        assert!(ask().is_ok());
    }
}
