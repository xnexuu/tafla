use std::ffi::c_void;

use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute,
};
use windows_sys::Win32::Graphics::Gdi::{GetWindowRgnBox, RGN_ERROR};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GW_HWNDPREV, GWL_EXSTYLE, GetLayeredWindowAttributes, GetWindow, GetWindowLongPtrW, IsIconic,
    IsWindowVisible, LWA_ALPHA, LWA_COLORKEY, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
};

const OVERLAY: u32 = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;

type Handle = *mut c_void;

#[derive(Clone, Copy)]
struct Pane {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    solid: bool,
}

impl Pane {
    fn hides(self, under: Self) -> bool {
        self.solid
            && self.left <= under.left
            && self.top <= under.top
            && self.right >= under.right
            && self.bottom >= under.bottom
    }
}

pub fn covered(window: &Window) -> bool {
    let Some(RawWindowHandle::Win32(handle)) = HasWindowHandle::window_handle(window)
        .ok()
        .map(|handle| handle.as_raw())
    else {
        return false;
    };
    let ours = handle.hwnd.get() as Handle;
    let Some(under) = pane(ours) else {
        return false;
    };
    let above = |handle: Handle| {
        let next = unsafe { GetWindow(handle, GW_HWNDPREV) };
        (!next.is_null()).then_some(next)
    };
    std::iter::successors(above(ours), |handle| above(*handle))
        .filter_map(pane)
        .any(|over| over.hides(under))
}

fn pane(handle: Handle) -> Option<Pane> {
    let shown = unsafe { IsWindowVisible(handle) != 0 && IsIconic(handle) == 0 };
    if !shown || attribute::<u32>(handle, DWMWA_CLOAKED as u32)? != 0 {
        return None;
    }
    let bounds = attribute::<RECT>(handle, DWMWA_EXTENDED_FRAME_BOUNDS as u32)?;
    let style = unsafe { GetWindowLongPtrW(handle, GWL_EXSTYLE) } as u32;
    let mut shape = RECT::default();
    let whole = unsafe { GetWindowRgnBox(handle, &mut shape) } == RGN_ERROR;
    Some(Pane {
        left: bounds.left,
        top: bounds.top,
        right: bounds.right,
        bottom: bounds.bottom,
        solid: whole && solid(style, || layer(handle)),
    })
}

fn solid(style: u32, layer: impl FnOnce() -> Option<(u32, u8)>) -> bool {
    let has = |wanted: u32| style & wanted != 0;
    if has(WS_EX_TRANSPARENT) || (has(WS_EX_NOREDIRECTIONBITMAP) && has(OVERLAY)) {
        return false;
    }
    !has(WS_EX_LAYERED)
        || layer().is_some_and(|(flags, alpha)| {
            flags & LWA_COLORKEY == 0 && (flags & LWA_ALPHA == 0 || alpha == u8::MAX)
        })
}

fn layer(handle: Handle) -> Option<(u32, u8)> {
    let (mut key, mut alpha, mut flags) = (0, 0, 0);
    let read = unsafe { GetLayeredWindowAttributes(handle, &mut key, &mut alpha, &mut flags) };
    (read != 0).then_some((flags, alpha))
}

fn attribute<T: Default>(handle: Handle, which: u32) -> Option<T> {
    let mut value = T::default();
    let read = unsafe {
        DwmGetWindowAttribute(
            handle,
            which,
            (&raw mut value).cast(),
            std::mem::size_of::<T>() as u32,
        )
    };
    (read >= 0).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    const UNDER: Pane = Pane {
        left: 0,
        top: 0,
        right: 2560,
        bottom: 1400,
        solid: true,
    };

    #[test]
    fn only_a_solid_window_over_every_edge_hides_what_is_under_it() {
        let over = Pane {
            bottom: 1440,
            ..UNDER
        };
        assert!(UNDER.hides(UNDER));
        assert!(over.hides(UNDER));
        assert!(!Pane { left: 1, ..over }.hides(UNDER));
        assert!(
            !Pane {
                right: 2559,
                ..over
            }
            .hides(UNDER)
        );
        assert!(
            !Pane {
                solid: false,
                ..over
            }
            .hides(UNDER)
        );
    }

    #[test]
    fn a_browser_is_solid_and_an_overlay_is_not() {
        let opaque = || Some((LWA_ALPHA, 255));
        assert!(solid(0x0028_0100, opaque));
        assert!(solid(0x0024_0100, || None));
        assert!(solid(0x0004_0110, || None));
        assert!(!solid(0x0028_0100, || Some((LWA_ALPHA, 200))));
        assert!(!solid(0x0028_0100, || Some((LWA_COLORKEY, 255))));
        assert!(!solid(0x0008_0100, || None));
        assert!(!solid(0x0808_00a0, opaque));
        assert!(!solid(0x0020_0088, opaque));
    }
}
