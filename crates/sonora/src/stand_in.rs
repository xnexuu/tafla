use std::ffi::c_void;

use anyhow::{Context as _, Result};
use gpui::{App, Global};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_POPUP,
};
use windows::core::w;

struct StandIn(HWND);

impl Global for StandIn {}

impl StandIn {
    fn new() -> Result<Self> {
        unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!("Tafla"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                None,
                None,
            )
        }
        .map(Self)
        .context("cannot create a hidden window")
    }
}

impl Drop for StandIn {
    fn drop(&mut self) {
        if let Err(error) = unsafe { DestroyWindow(self.0) } {
            log::warn!("window: cannot close the hidden window: {error}");
        }
    }
}

pub fn open(cx: &mut App) -> Option<*mut c_void> {
    match StandIn::new() {
        Ok(window) => {
            let handle = window.0.0;
            cx.set_global(window);
            Some(handle)
        }
        Err(error) => {
            log::warn!("window: cannot give the media keys a window: {error:#}");
            None
        }
    }
}

pub fn close(cx: &mut App) {
    if cx.has_global::<StandIn>() {
        cx.remove_global::<StandIn>();
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::UI::WindowsAndMessaging::{
        GA_PARENT, GetAncestor, GetDesktopWindow, IsWindow, IsWindowVisible,
    };

    use super::*;

    #[test]
    fn the_media_controls_get_a_top_level_window_that_never_shows() {
        let window = StandIn::new().expect("a hidden window");
        let handle = window.0;
        unsafe {
            assert_eq!(GetAncestor(handle, GA_PARENT), GetDesktopWindow());
            assert!(!IsWindowVisible(handle).as_bool());
            drop(window);
            assert!(!IsWindow(Some(handle)).as_bool());
        }
    }
}
