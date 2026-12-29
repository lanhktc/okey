//! Message boxes of Windows: for a question, a last word, and what goes wrong before there is
//! a window.

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    IDYES, MB_DEFBUTTON2, MB_ICONINFORMATION, MB_ICONQUESTION, MB_ICONWARNING, MB_OK,
    MB_SETFOREGROUND, MB_YESNO, MessageBoxW,
};

use super::wide;
use crate::application::text::{TextKey, text};
use crate::domain::language::UiLanguage;

/// Buttons of a message box.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Buttons {
    /// Something is wrong.
    Ok,
    /// Something is finished.
    Done,
    YesNo,
}

/// Shows a message box and waits; `true` for OK or Yes.
pub(super) fn message_box(owner: HWND, message: &str, buttons: Buttons) -> bool {
    let (message, title) = (
        wide(message),
        wide(text(TextKey::AppName, UiLanguage::English)),
    );
    let style = match buttons {
        Buttons::Ok => MB_OK | MB_ICONWARNING,
        Buttons::Done => MB_OK | MB_ICONINFORMATION,
        Buttons::YesNo => MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
    };
    // SAFETY: NUL-terminated texts that outlive the call; `owner` is null or a window of this
    // thread.
    let answer = unsafe {
        MessageBoxW(
            owner,
            message.as_ptr(),
            title.as_ptr(),
            style | MB_SETFOREGROUND,
        )
    };
    buttons != Buttons::YesNo || answer == IDYES
}
