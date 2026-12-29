//! One running copy per login session: a named lock, and a message without content to the copy
//! that holds it.

use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, FindWindowW, GetWindowThreadProcessId, PostMessageW,
};

use super::host::{HOST_CLASS, WM_OKEY_SHOW};
use super::wide;
use crate::application::launch::{ATTEMPT_PAUSE_MS, InstanceGate};

/// Same name for installed and portable copies: only one may handle keys.
const LOCK_NAME: &str = r"Local\okey-single-instance";

/// Held while the previous version watches the new one.
const WATCH_NAME: &str = r"Local\okey-update-watch";

/// [`InstanceGate`] on a named mutex; dropping it releases the lock.
pub struct NamedMutexGate {
    name: Vec<u16>,
    window_class: Vec<u16>,
    held: HANDLE,
}

impl NamedMutexGate {
    /// The gate of the product.
    pub(super) fn product() -> Self {
        Self::new(LOCK_NAME, HOST_CLASS)
    }

    /// The lock that keeps a third copy away during an update.
    pub(super) fn watching() -> Self {
        Self::new(WATCH_NAME, HOST_CLASS)
    }

    /// A gate with its own lock name and window class (tests).
    pub fn new(name: &str, window_class: &str) -> Self {
        Self {
            name: wide(name),
            window_class: wide(window_class),
            held: null_mut(),
        }
    }
}

impl InstanceGate for NamedMutexGate {
    fn acquire(&mut self) -> bool {
        if !self.held.is_null() {
            return true;
        }
        // SAFETY: NUL-terminated name that outlives the call; default security attributes.
        // `GetLastError` is read right after, before any other call.
        let (handle, existed) = unsafe {
            let handle = CreateMutexW(null(), 0, self.name.as_ptr());
            (handle, GetLastError() == ERROR_ALREADY_EXISTS)
        };
        if handle.is_null() {
            return false;
        }
        if existed {
            // SAFETY: opened above, closed once. The lock lives as long as the other copy's
            // handle.
            unsafe { CloseHandle(handle) };
            return false;
        }
        self.held = handle;
        true
    }

    fn release(&mut self) {
        let held = std::mem::replace(&mut self.held, null_mut());
        if !held.is_null() {
            // SAFETY: created by `acquire`, closed once: nothing holds it any more.
            unsafe { CloseHandle(held) };
        }
    }

    fn signal_running(&mut self) -> bool {
        // SAFETY: NUL-terminated class name that outlives the call.
        let window = unsafe { FindWindowW(self.window_class.as_ptr(), null()) };
        if window.is_null() {
            return false;
        }
        let mut pid = 0;
        // SAFETY: `pid` is valid for writes; the other calls take plain values. The message
        // carries nothing.
        unsafe {
            GetWindowThreadProcessId(window, &mut pid);
            AllowSetForegroundWindow(pid);
            PostMessageW(window, WM_OKEY_SHOW, 0, 0) != 0
        }
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "this copy has no window and handles no key yet"
    )]
    fn pause(&mut self) {
        std::thread::sleep(std::time::Duration::from_millis(ATTEMPT_PAUSE_MS));
    }
}

impl Drop for NamedMutexGate {
    fn drop(&mut self) {
        self.release();
    }
}
