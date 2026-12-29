//! Full-screen detection: a property of the foreground window itself, which has to cover its
//! whole screen.

use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONULL, MONITORINFO, MonitorFromWindow,
};
use windows_sys::Win32::UI::Shell::{QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState};
use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect;

use super::focus::{class_name, style};
use crate::domain::context::Fullscreen;

/// Shell windows that cover the screen but are not applications.
const SHELL_CLASSES: &[&str] = &["Progman", "WorkerW", "Shell_TrayWnd"];

/// `WS_CAPTION` window style (title bar): a captioned window is not a borderless full screen.
const WS_CAPTION: isize = 0x00C0_0000;

/// Whether a window with this style and rectangle is a borderless full-screen window on
/// `monitor` (a maximized captioned window covering the screen — auto-hidden taskbar,
/// secondary monitor — is not).
pub fn borderless_full_screen(
    style: isize,
    window: (i32, i32, i32, i32),
    monitor: (i32, i32, i32, i32),
) -> bool {
    style & WS_CAPTION != WS_CAPTION && covers(window, monitor)
}

/// Whether the foreground window is a full-screen application. `exclusive`: Windows says that
/// some Direct3D application owns a screen; then a title bar does not matter.
///
/// WHY `exclusive` alone is not enough: it is a state of the whole session, true for every
/// window while a game runs on another screen.
fn full_screen_window(
    exclusive: bool,
    style: isize,
    window: (i32, i32, i32, i32),
    monitor: (i32, i32, i32, i32),
) -> bool {
    borderless_full_screen(style, window, monitor) || (exclusive && covers(window, monitor))
}

/// Whether some Direct3D application runs in exclusive full screen. The state "presentation"
/// is left out on purpose: the user turns it on for all applications at once.
fn exclusive_somewhere() -> bool {
    let mut state = 0;
    // SAFETY: `state` is valid for writes.
    let known = unsafe { SHQueryUserNotificationState(&mut state) } >= 0;
    known && state == QUNS_RUNNING_D3D_FULL_SCREEN
}

/// Whether `window` covers `monitor` entirely.
pub fn covers(window: (i32, i32, i32, i32), monitor: (i32, i32, i32, i32)) -> bool {
    window.0 <= monitor.0 && window.1 <= monitor.1 && window.2 >= monitor.2 && window.3 >= monitor.3
}

fn tuple(r: RECT) -> (i32, i32, i32, i32) {
    (r.left, r.top, r.right, r.bottom)
}

/// Full-screen state of the foreground window.
pub(crate) fn fullscreen_state(foreground: HWND) -> Fullscreen {
    if foreground.is_null() {
        return Fullscreen::Unknown;
    }
    if SHELL_CLASSES.contains(&class_name(foreground).as_str()) {
        return Fullscreen::No;
    }
    let mut rect = RECT::default();
    // SAFETY: `rect` is valid for writes.
    if unsafe { GetWindowRect(foreground, &mut rect) } == 0 {
        return Fullscreen::Unknown;
    }
    // SAFETY: plain handle value.
    let monitor = unsafe { MonitorFromWindow(foreground, MONITOR_DEFAULTTONULL) };
    if monitor.is_null() {
        return Fullscreen::Unknown;
    }
    let mut info = MONITORINFO {
        cbSize: u32::try_from(size_of::<MONITORINFO>()).unwrap_or(0),
        ..MONITORINFO::default()
    };
    // SAFETY: `info` is valid for writes and `cbSize` is set.
    if unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
        return Fullscreen::Unknown;
    }
    let (window, monitor) = (tuple(rect), tuple(info.rcMonitor));
    if full_screen_window(exclusive_somewhere(), style(foreground), window, monitor) {
        Fullscreen::Yes
    } else {
        Fullscreen::No
    }
}

#[cfg(test)]
mod tests {
    use std::ptr::null_mut;

    use super::*;

    const SCREEN: (i32, i32, i32, i32) = (0, 0, 1920, 1080);

    #[test]
    fn only_the_window_itself_decides() {
        // An exclusive game elsewhere or presentation settings do not concern a window that
        // leaves part of its screen free.
        let maximized = (-8, -8, 1928, 1040);
        assert!(!full_screen_window(true, 0, maximized, SCREEN));
        assert!(!full_screen_window(false, 0, maximized, SCREEN));
        assert!(full_screen_window(false, 0, SCREEN, SCREEN));
        // A title bar means "maximized", unless Windows says a game owns the screen.
        assert!(!full_screen_window(false, WS_CAPTION, SCREEN, SCREEN));
        assert!(full_screen_window(true, WS_CAPTION, SCREEN, SCREEN));
    }

    #[test]
    fn without_a_window_nothing_is_known() {
        assert_eq!(fullscreen_state(null_mut()), Fullscreen::Unknown);
    }
}
