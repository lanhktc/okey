//! Learns from the taskbar that an application covers the whole screen, also when no other
//! window came to the front (F11 in a browser).

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Shell::{ABM_NEW, ABM_REMOVE, APPBARDATA, SHAppBarMessage};

/// Registration with the taskbar. It reserves no room on the screen; it only gets told.
/// Removed on drop.
pub(super) struct FullScreenWatch {
    window: HWND,
}

fn send(message: u32, window: HWND, callback: u32) -> bool {
    let mut data = APPBARDATA {
        cbSize: u32::try_from(size_of::<APPBARDATA>()).unwrap_or(0),
        hWnd: window,
        uCallbackMessage: callback,
        ..APPBARDATA::default()
    };
    // SAFETY: complete structure with `cbSize` set, valid during the call.
    unsafe { SHAppBarMessage(message, &mut data) != 0 }
}

impl FullScreenWatch {
    /// Asks the taskbar to post `callback` to `window`. Also called again after Explorer
    /// restarted: it forgot the registration.
    pub(super) fn start(window: HWND, callback: u32) -> Option<Self> {
        send(ABM_NEW, window, callback).then_some(Self { window })
    }
}

impl Drop for FullScreenWatch {
    fn drop(&mut self) {
        send(ABM_REMOVE, self.window, 0);
    }
}
