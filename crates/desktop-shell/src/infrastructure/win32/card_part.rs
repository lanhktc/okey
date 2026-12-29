//! A button on a card for the keyboard and screen readers only: the mouse goes through it to
//! the widget, which can then be dragged there, too.
//!
//! WHY a class of its own, derived from the standard button: only the window itself can let
//! the mouse through.

use std::cell::Cell;
use std::ptr::null;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BS_PUSHBUTTON, CallWindowProcW, GetClassInfoExW, HTTRANSPARENT, RegisterClassExW, WM_NCHITTEST,
    WNDCLASSEXW, WNDPROC, WS_TABSTOP,
};

use super::controls::create;
use super::wide;

/// Window class.
const CLASS: &str = "OkeyCardPart";

thread_local! {
    /// Procedure of the standard button.
    static STANDARD: Cell<WNDPROC> = const { Cell::new(None) };
}

fn register_class() {
    let (standard, class) = (wide("BUTTON"), wide(CLASS));
    let mut info = WNDCLASSEXW {
        cbSize: u32::try_from(size_of::<WNDCLASSEXW>()).unwrap_or(0),
        ..WNDCLASSEXW::default()
    };
    // SAFETY: NUL-terminated names that outlive the calls; `info` is valid for reads and
    // writes. Deriving a class keeps its extra bytes and calls its procedure (documented
    // superclassing). Registering twice only fails.
    unsafe {
        if GetClassInfoExW(std::ptr::null_mut(), standard.as_ptr(), &mut info) == 0 {
            return;
        }
        STANDARD.set(info.lpfnWndProc);
        info.lpfnWndProc = Some(window_proc);
        info.hInstance = GetModuleHandleW(null());
        info.lpszClassName = class.as_ptr();
        RegisterClassExW(&info);
    }
}

/// Creates such a button.
pub(super) fn create_part(window: HWND, name: &str, id: usize) -> HWND {
    register_class();
    #[allow(clippy::cast_sign_loss, reason = "style bits")]
    let style = BS_PUSHBUTTON as u32 | WS_TABSTOP;
    create(window, CLASS, name, style, id)
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_NCHITTEST {
        return LRESULT::try_from(HTTRANSPARENT).unwrap_or(0);
    }
    // SAFETY: the procedure of the class this one is derived from, with the same arguments.
    unsafe { CallWindowProcW(STANDARD.get(), window, message, wparam, lparam) }
}
