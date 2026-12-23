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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Anchor {
    x: i32,
    top: i32,
    bottom: i32,
}

impl Anchor {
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

#[derive(Clone, Copy)]
struct Screen {
    id: DisplayId,
    work: RECT,
    scale: f32,
}

impl Screen {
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

pub struct Popup {
    window: AnyWindowHandle,
    _fit: Subscription,
}

impl Popup {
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
        unsafe { SetWindowLongPtrW(handle, GWL_STYLE, WS_POPUP.0 as isize) };
        fit(handle, bounds, SWP_FRAMECHANGED)?;
        fit(handle, bounds, SET_WINDOW_POS_FLAGS(0))?;
        let _ = unsafe { ShowWindow(handle, SW_SHOWNA) };
        fit(handle, bounds, SET_WINDOW_POS_FLAGS(0))?;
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

    pub fn close(self, cx: &mut AsyncApp) {
        close(self.window, cx);
    }
}

fn close(window: AnyWindowHandle, cx: &mut AsyncApp) {
    window
        .update(cx, |_, window, _| window.remove_window())
        .ok();
}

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
        kind: WindowKind::PopUp,
        titlebar: Some(TitlebarOptions {
            title: Some("Tafla".into()),
            appears_transparent: true,
            ..Default::default()
        }),
        window_background: WindowBackgroundAppearance::Transparent,
        show: false,
        focus: false,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        ..Default::default()
    }
}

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

fn fit(handle: HWND, bounds: RECT, flags: SET_WINDOW_POS_FLAGS) -> Result<()> {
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
