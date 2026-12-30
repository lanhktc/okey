//! A group box that is not drawn: screen readers read its name out as what the values inside
//! belong to; everybody else sees the label above them.
//!
//! WHY a class of its own, derived from the standard button: the standard group box paints
//! itself also when its text or state changes, right into its parent, so that neither an empty
//! region nor a handler of the parent keeps it off the screen.

use std::cell::Cell;
use std::ptr::null;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BS_GROUPBOX, CS_PARENTDC, CallWindowProcW, DefWindowProcW, GWL_EXSTYLE, GetClassInfoExW,
    RegisterClassExW, SetWindowLongPtrW, WM_CREATE, WM_DESTROY, WM_ERASEBKGND, WM_GETDLGCODE,
    WM_GETOBJECT, WM_NCCREATE, WM_NCDESTROY, WM_NCHITTEST, WNDCLASSEXW, WNDPROC, WS_EX_TRANSPARENT,
    WS_GROUP,
};

use super::controls::{create, set_text};
use super::wide;
use crate::application::settings_form::plain;

/// Window class.
const CLASS: &str = "OkeyGroup";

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
        info.style &= !CS_PARENTDC;
        info.lpfnWndProc = Some(window_proc);
        info.hInstance = GetModuleHandleW(null());
        info.lpszClassName = class.as_ptr();
        RegisterClassExW(&info);
    }
}

/// Creates a group; its name comes from a label with an access key.
pub(super) fn create_group(window: HWND, label: &str) -> HWND {
    register_class();
    #[allow(clippy::cast_sign_loss, reason = "style bits")]
    let style = BS_GROUPBOX as u32 | WS_GROUP;
    let group = create(window, CLASS, &plain(label), style, 0);
    // WHY: a window that leaves out its controls when it draws its ground would leave out what
    // the group covers between the values too, and nobody would draw that.
    // SAFETY: valid control of this thread; only its style changes.
    unsafe { SetWindowLongPtrW(group, GWL_EXSTYLE, WS_EX_TRANSPARENT as isize) };
    group
}

/// Changes the name of a group. The access key stays with the label.
pub(super) fn name_group(group: HWND, label: &str) {
    set_text(group, &plain(label));
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        // What makes it a group box: its life, what it tells the keyboard, the mouse and screen
        // readers. The standard button sees nothing else, so it never paints.
        WM_NCCREATE | WM_CREATE | WM_DESTROY | WM_NCDESTROY | WM_GETDLGCODE | WM_GETOBJECT
        | WM_NCHITTEST => {
            // SAFETY: the procedure of the class this one is derived from, with the same
            // arguments.
            unsafe { CallWindowProcW(STANDARD.get(), window, message, wparam, lparam) }
        }
        // Nothing to erase: what lies below stays.
        WM_ERASEBKGND => 1,
        // SAFETY: default handling with the arguments received.
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}

#[cfg(test)]
mod tests {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DLGC_STATIC, DestroyWindow, HTTRANSPARENT, RealGetWindowClassW, WS_POPUP,
    };

    use super::*;
    use crate::infrastructure::win32::controls::{send, text_of};

    #[test]
    fn it_is_still_a_group_box_for_everybody_who_asks() {
        // A hidden window to hold it.
        let class = wide("STATIC");
        // SAFETY: NUL-terminated name; the window is destroyed below, with its child.
        let parent = unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::CreateWindowExW(
                0,
                class.as_ptr(),
                null(),
                WS_POPUP,
                0,
                0,
                10,
                10,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                GetModuleHandleW(null()),
                null(),
            )
        };
        let group = create_group(parent, "&Kiểu gõ:");
        assert_eq!(text_of(group), "Kiểu gõ:");
        name_group(group, "&Typing method:");
        assert_eq!(text_of(group), "Typing method:");
        // Screen readers go by the standard class behind it, the keyboard by this answer.
        let mut real = [0_u16; 16];
        // SAFETY: `real` is valid for 16 units.
        let units = unsafe { RealGetWindowClassW(group, real.as_mut_ptr(), 16) };
        let name = String::from_utf16_lossy(&real[..units as usize]);
        assert_eq!(name, "Button");
        let code = send(group, WM_GETDLGCODE, 0, 0);
        assert_ne!(code & isize::try_from(DLGC_STATIC).unwrap(), 0);
        let hit = send(group, WM_NCHITTEST, 0, 0);
        assert_eq!(hit, isize::try_from(HTTRANSPARENT).unwrap());
        // SAFETY: created above.
        unsafe { DestroyWindow(parent) };
    }
}
