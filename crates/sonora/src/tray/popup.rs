//! The window the tray icon opens on a right click on Windows. It draws `views::TrayMenu` and
//! lives only while it is open, so a closed one costs nothing.

use anyhow::{Context as _, Result};
use gpui::{
    AnyWindowHandle, App, AppContext as _, AsyncApp, Bounds, DisplayId, Pixels, Size, Subscription,
    TitlebarOptions, WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind,
    WindowOptions, point, size,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use state::Sonora;
use tokio::sync::mpsc::UnboundedSender;
use tray_icon::{MouseButton, MouseButtonState, TrayIconEvent};
use views::{TrayChoice, TrayMenu};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_STYLE, HWND_TOPMOST, SET_WINDOW_POS_FLAGS, SW_SHOWNA, SWP_FRAMECHANGED, SWP_NOACTIVATE,
    SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow, USER_DEFAULT_SCREEN_DPI,
    WS_POPUP,
};

use super::Event;

/// Where the tray icon was asked for its menu, in physical screen pixels: how far along the
/// taskbar, and the icon's top and bottom, which the menu stays clear of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Anchor {
    x: i32,
    top: i32,
    bottom: i32,
}

impl Anchor {
    /// The place a right click on the icon asks for a menu at, `None` for any other event. The
    /// keyboard asks with the same event and leaves the pointer elsewhere, so the icon's middle
    /// then stands in for it.
    pub fn asked(event: &TrayIconEvent) -> Option<Self> {
        let TrayIconEvent::Click {
            button: MouseButton::Right,
            button_state: MouseButtonState::Up,
            position,
            rect,
            ..
        } = event
        else {
            return None;
        };
        let (left, top) = (rect.position.x as i32, rect.position.y as i32);
        let (width, height) = (rect.size.width as i32, rect.size.height as i32);
        let (x, y) = (position.x as i32, position.y as i32);
        let over = (left..left + width).contains(&x) && (top..top + height).contains(&y);
        Some(Self {
            x: match over {
                true => x,
                false => left + width / 2,
            },
            top,
            bottom: top + height,
        })
    }
}

/// The part of a monitor the taskbar leaves free, in physical pixels, and how it scales.
#[derive(Clone, Copy)]
struct Screen {
    id: DisplayId,
    work: RECT,
    scale: f32,
}

impl Screen {
    /// The monitor the tray icon at `anchor` is on.
    fn under(anchor: Anchor) -> Result<Self> {
        let at = POINT {
            x: anchor.x,
            y: (anchor.top + anchor.bottom) / 2,
        };
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let (mut across, mut down) = (0, 0);
        // SAFETY: both calls only write to the locals they are handed, and a monitor that is
        // gone by now makes them fail.
        let monitor = unsafe {
            let monitor = MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST);
            GetMonitorInfoW(monitor, &mut info)
                .ok()
                .context("cannot read the monitor's work area")?;
            GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut across, &mut down)
                .context("cannot read the monitor's scale")?;
            monitor
        };
        Ok(Self {
            id: DisplayId::new(monitor.0 as u64),
            work: info.rcWork,
            scale: across as f32 / USER_DEFAULT_SCREEN_DPI as f32,
        })
    }
}

/// An open tray menu. Dropping it leaves the window up, so whoever holds it closes it.
pub struct Popup {
    window: AnyWindowHandle,
    /// Fits the window to its content again when a song starts or stops under it.
    _fit: Subscription,
}

impl Popup {
    /// Opens the menu by the tray icon at `anchor` and hands it the keyboard. What is chosen in
    /// it goes to `sender`. The window is laid out and drawn before it is shown, so it never
    /// comes up blank. It must not run while the app is borrowed, since Windows calls back into
    /// it as the window moves.
    pub async fn open(
        anchor: Anchor,
        sender: UnboundedSender<Event>,
        cx: &mut AsyncApp,
    ) -> Result<Self> {
        let screen = Screen::under(anchor)?;
        let opening = cx.update(|cx| {
            let bounds = placed(anchor, needed(screen, cx), margin(screen, cx), screen.work);
            cx.open_window(options(bounds, screen), move |window, cx| {
                let zoom = Sonora::global(cx).settings.read(cx).interface_scale();
                window.set_zoom(zoom, cx);
                // The panel rounds its own corners inside a clear window.
                crate::set_corner_preference(window, ui::Rounding::Square);
                cx.new(|cx| {
                    TrayMenu::new(
                        move |choice| {
                            sender.send(asked(choice)).ok();
                        },
                        window,
                        cx,
                    )
                })
            })
        });
        let window: WindowHandle<TrayMenu> = opening.await?;

        let shown = Self::show(window, anchor, screen, cx);
        if shown.is_err() {
            close(window.into(), cx);
        }
        shown
    }

    /// Turns the hidden window into a bare one over everything else, puts it in place and brings
    /// it up.
    fn show(
        window: WindowHandle<TrayMenu>,
        anchor: Anchor,
        screen: Screen,
        cx: &mut AsyncApp,
    ) -> Result<Self> {
        let (handle, menu) = window.update(cx, |_, window, cx| (raw(window), cx.entity()))?;
        let handle = handle.context("the tray menu has no window handle")?;
        let bounds =
            cx.update(|cx| placed(anchor, needed(screen, cx), margin(screen, cx), screen.work));
        // SAFETY: the handle belongs to the window opened above, on this thread. A window with a
        // caption would come with the system's own shadow, border and opening animation.
        unsafe { SetWindowLongPtrW(handle, GWL_STYLE, WS_POPUP.0 as isize) };
        // Crossing onto a monitor of another scale resizes the window for it, so the second
        // call is the one that settles the size.
        fit(handle, bounds, SWP_FRAMECHANGED)?;
        fit(handle, bounds, SET_WINDOW_POS_FLAGS(0))?;
        // SAFETY: the same live window. Being shown makes gpui draw it, so its first picture is
        // the menu. The answer only says whether it was visible before.
        let _ = unsafe { ShowWindow(handle, SW_SHOWNA) };
        // Nothing moves here unless Windows held the change of scale back until now.
        fit(handle, bounds, SET_WINDOW_POS_FLAGS(0))?;
        // SAFETY: the same live window. Windows lets the owner of a clicked tray icon take the
        // foreground. Without it the menu would hear neither keys nor a click elsewhere, so
        // gpui asks again its own, more insistent way.
        if !unsafe { SetForegroundWindow(handle) }.as_bool() {
            window.update(cx, |_, window, _| window.activate_window())?;
        }

        let mut last = bounds;
        let _fit = cx.update(|cx| {
            cx.observe(&menu, move |_, cx| {
                let bounds = placed(anchor, needed(screen, cx), margin(screen, cx), screen.work);
                if std::mem::replace(&mut last, bounds) == bounds {
                    return;
                }
                // Moving a window calls back into the app, which is borrowed here.
                cx.spawn(async move |_| {
                    if let Err(error) = fit(handle, bounds, SET_WINDOW_POS_FLAGS(0)) {
                        log::warn!("tray: cannot fit the menu to its content: {error:#}");
                    }
                })
                .detach();
            })
        });
        Ok(Self {
            window: window.into(),
            _fit,
        })
    }

    /// Closes the menu, if it has not closed itself by now.
    pub fn close(self, cx: &mut AsyncApp) {
        close(self.window, cx);
    }
}

fn close(window: AnyWindowHandle, cx: &mut AsyncApp) {
    window
        .update(cx, |_, window, _| window.remove_window())
        .ok();
}

/// What the tray does about a choice made in the menu.
fn asked(choice: TrayChoice) -> Event {
    match choice {
        TrayChoice::Show => Event::Show,
        TrayChoice::Song => Event::Song,
        TrayChoice::Settings => Event::Settings,
        TrayChoice::Quit => Event::Quit,
    }
}

fn options(bounds: RECT, screen: Screen) -> WindowOptions {
    let logical = |side: i32| gpui::px(side as f32 / screen.scale);
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(logical(bounds.left), logical(bounds.top)),
            size(
                logical(bounds.right - bounds.left),
                logical(bounds.bottom - bounds.top),
            ),
        ))),
        display_id: Some(screen.id),
        // A pop-up is a topmost tool window, which has no button in the taskbar.
        kind: WindowKind::PopUp,
        titlebar: Some(TitlebarOptions {
            title: Some("Tafla".into()),
            appears_transparent: true,
            ..Default::default()
        }),
        window_background: WindowBackgroundAppearance::Transparent,
        // `Popup::show` brings it up once it is in place and drawn.
        show: false,
        focus: false,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        ..Default::default()
    }
}

/// How many physical pixels the menu needs on `screen` for what it shows now.
fn needed(screen: Screen, cx: &App) -> (i32, i32) {
    let Size { width, height } = TrayMenu::size(cx);
    (physical(width, screen, cx), physical(height, screen, cx))
}

fn margin(screen: Screen, cx: &App) -> i32 {
    physical(TrayMenu::MARGIN, screen, cx)
}

fn physical(side: Pixels, screen: Screen, cx: &App) -> i32 {
    let zoom = Sonora::global(cx).settings.read(cx).interface_scale();
    (f32::from(side) * zoom * screen.scale).round() as i32
}

/// Where a window of `width` by `height` goes: over the icon with the panel, which starts
/// `margin` in, beginning at the pointer. It goes under the icon when there is no room over it,
/// as with a taskbar along the top, and always lies wholly inside `work`.
fn placed(anchor: Anchor, (width, height): (i32, i32), margin: i32, work: RECT) -> RECT {
    let width = width.min(work.right - work.left);
    let height = height.min(work.bottom - work.top);
    let over = anchor.top - height;
    let top = match over >= work.top {
        true => over,
        false => anchor.bottom,
    };
    let left = (anchor.x - margin).min(work.right - width).max(work.left);
    let top = top.min(work.bottom - height).max(work.top);
    RECT {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

/// Puts the window at `bounds` over every other window, without handing it the keyboard. Never
/// call it while the app is borrowed.
fn fit(handle: HWND, bounds: RECT, flags: SET_WINDOW_POS_FLAGS) -> Result<()> {
    // SAFETY: a handle whose window is gone makes the call fail and nothing else.
    unsafe {
        SetWindowPos(
            handle,
            Some(HWND_TOPMOST),
            bounds.left,
            bounds.top,
            bounds.right - bounds.left,
            bounds.bottom - bounds.top,
            SWP_NOACTIVATE | flags,
        )
    }
    .context("cannot place the tray menu")
}

fn raw(window: &gpui::Window) -> Option<HWND> {
    let RawWindowHandle::Win32(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw()
    else {
        return None;
    };
    Some(HWND(handle.hwnd.get() as *mut std::ffi::c_void))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (i32, i32) = (340, 400);
    const MARGIN: i32 = 20;

    fn work(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT {
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn it_stands_over_a_taskbar_along_the_bottom() {
        let anchor = Anchor {
            x: 1800,
            top: 1040,
            bottom: 1080,
        };
        let bounds = placed(anchor, SIZE, MARGIN, work(0, 0, 1920, 1032));
        assert_eq!(bounds, work(1580, 632, 1920, 1032));
    }

    #[test]
    fn it_hangs_under_a_taskbar_along_the_top() {
        let anchor = Anchor {
            x: 1000,
            top: 4,
            bottom: 44,
        };
        let bounds = placed(anchor, SIZE, MARGIN, work(0, 48, 1920, 1080));
        assert_eq!(bounds, work(980, 48, 1320, 448));
    }

    #[test]
    fn it_stays_on_a_monitor_left_of_the_primary_one() {
        let anchor = Anchor {
            x: -40,
            top: 1040,
            bottom: 1080,
        };
        let bounds = placed(anchor, SIZE, MARGIN, work(-1920, 0, 0, 1032));
        assert_eq!(bounds, work(-340, 632, 0, 1032));
    }

    #[test]
    fn it_shrinks_to_a_work_area_that_is_too_low() {
        let anchor = Anchor {
            x: 100,
            top: 310,
            bottom: 350,
        };
        let bounds = placed(anchor, SIZE, MARGIN, work(0, 0, 800, 300));
        assert_eq!(bounds, work(80, 0, 420, 300));
    }
}
