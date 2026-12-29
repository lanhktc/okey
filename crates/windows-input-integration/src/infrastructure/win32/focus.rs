//! Fast focus read for the input thread (microseconds: no UI Automation, no other process
//! opened) and the window-class hint.

use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GUITHREADINFO, GWL_STYLE, GetClassNameW, GetForegroundWindow, GetGUIThreadInfo,
    GetWindowLongPtrW, GetWindowThreadProcessId,
};

use crate::domain::context::{FocusHint, FocusSnapshot, FocusTarget, ProcessKey, Surface};

/// `ES_PASSWORD` edit-control style.
const ES_PASSWORD: isize = 0x0020;

/// Where the keyboard goes, from a single read of the foreground window: asking twice could
/// mix the process of one window with the kind of another.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Focused {
    /// Foreground top-level window.
    pub(crate) foreground: HWND,
    /// Focused window in it (falls back to the foreground window).
    pub(crate) focus: HWND,
    /// Process of the application: the owner of the foreground window, or for a Store
    /// application the one inside the frame.
    pub(crate) pid: u32,
    /// Process owning the focused window. Another one than `pid` when an application embeds a
    /// web page.
    pub(crate) field_pid: u32,
}

/// Frame Windows draws around every Store application. It belongs to one shared process.
const STORE_FRAME: &str = "ApplicationFrameWindow";

/// Process of the application the user works in.
/// The frame is only looked at when the two processes differ. `content` is the process of the
/// application's own window inside the frame (0: not there); the focused window comes second,
/// because it may belong to a web page embedded in the application.
fn application_pid(
    frame: u32,
    field: u32,
    frame_class: impl FnOnce() -> String,
    content: impl FnOnce() -> u32,
) -> u32 {
    if field == 0 || field == frame || frame_class() != STORE_FRAME {
        return frame;
    }
    match content() {
        0 => field,
        content => content,
    }
}

/// Class of an application's own window inside a Store frame, NUL-terminated.
const STORE_CONTENT: &str = "Windows.UI.Core.CoreWindow\0";

/// Process of the application's own window inside `frame`; 0 when there is none.
fn content_pid(frame: HWND) -> u32 {
    let class: Vec<u16> = STORE_CONTENT.encode_utf16().collect();
    let mut pid = 0_u32;
    // SAFETY: the class name is NUL-terminated and outlives the call; `pid` is valid for
    // writes; a window that is not there only yields 0.
    unsafe {
        let content = FindWindowExW(frame, null_mut(), class.as_ptr(), null());
        GetWindowThreadProcessId(content, &mut pid);
    }
    pid
}

/// Sign-in dialog of Windows on the normal desktop (measured 2026-12-25: the focus stays on
/// the dialog itself, UI Automation does not name the field).
const SIGN_IN_DIALOG: &str = "Credential Dialog Xaml Host";

/// Hint for a focused window: XAML surfaces inside a Store frame may hold password fields, and
/// the sign-in dialog is one as a whole.
fn hint_in_frame(hint: FocusHint, frame_class: &str) -> FocusHint {
    match hint {
        _ if frame_class == SIGN_IN_DIALOG => FocusHint::SignInDialog,
        FocusHint::Xaml if frame_class == STORE_FRAME => FocusHint::StoreApp,
        other => other,
    }
}

impl Focused {
    /// Hint from the window classes.
    pub(crate) fn hint(&self) -> FocusHint {
        let hint = classify(&class_name(self.focus), style(self.focus));
        hint_in_frame(hint, &class_name(self.foreground))
    }

    /// Whether the foreground window can own a mode.
    pub(crate) fn surface(&self) -> Surface {
        // SAFETY: no arguments.
        let own = unsafe { GetCurrentProcessId() };
        surface_of(&class_name(self.foreground), self.pid == own)
    }
}

/// The focused window and its process.
pub(crate) fn focused_window() -> Option<Focused> {
    // SAFETY: no arguments.
    let foreground = unsafe { GetForegroundWindow() };
    if foreground.is_null() {
        return None;
    }
    let mut pid = 0_u32;
    // SAFETY: `pid` is valid for writes; a stale handle only yields 0.
    let thread = unsafe { GetWindowThreadProcessId(foreground, &mut pid) };
    let mut gui = GUITHREADINFO {
        cbSize: u32::try_from(size_of::<GUITHREADINFO>()).unwrap_or(0),
        ..GUITHREADINFO::default()
    };
    // SAFETY: `gui` is valid for writes and `cbSize` is set.
    let ok = unsafe { GetGUIThreadInfo(thread, &mut gui) } != 0;
    let focus = if ok && !gui.hwndFocus.is_null() {
        gui.hwndFocus
    } else {
        foreground
    };
    let mut field_pid = 0_u32;
    // SAFETY: as above.
    unsafe { GetWindowThreadProcessId(focus, &mut field_pid) };
    Some(Focused {
        foreground,
        focus,
        pid: application_pid(
            pid,
            field_pid,
            || class_name(foreground),
            || content_pid(foreground),
        ),
        field_pid,
    })
}

/// Top-level window classes of the taskbar and of the tray overflow: Windows 11
/// (`TopLevelWindowForOverflowXamlIsland`) and Windows 10 (`NotifyIconOverflowWindow`).
const TASKBAR_CLASSES: &[&str] = &[
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "TopLevelWindowForOverflowXamlIsland",
    "NotifyIconOverflowWindow",
];

/// Whether a foreground window can own a mode, from its top-level class.
pub fn surface_of(class: &str, own_process: bool) -> Surface {
    // WHY: by window class, not by `explorer.exe` — File Explorer windows are the same process
    // and people do type in them.
    if own_process || TASKBAR_CLASSES.contains(&class) {
        Surface::TaskbarOrSelf
    } else {
        Surface::Application
    }
}

/// Win32 class name of a window (a structural property, never content).
pub(crate) fn class_name(hwnd: HWND) -> String {
    let mut buf = [0_u16; 128];
    let len = i32::try_from(buf.len()).unwrap_or(0);
    // SAFETY: `buf` is valid for `len` UTF-16 units.
    let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), len) };
    let n = usize::try_from(n).unwrap_or(0);
    String::from_utf16_lossy(buf.get(..n).unwrap_or(&[]))
}

/// Window style bits.
pub(crate) fn style(hwnd: HWND) -> isize {
    // SAFETY: reading a window long; a stale handle yields 0.
    unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) }
}

/// The hint for a window class and style.
pub fn classify(class: &str, style: isize) -> FocusHint {
    // WHY: standard, RichEdit, WinForms (`WindowsForms10.EDIT.*`), Delphi (`TEdit`) and
    // similar edit controls all honour ES_PASSWORD.
    if class.to_ascii_lowercase().contains("edit") {
        return FocusHint::Win32Edit {
            password: style & ES_PASSWORD != 0,
        };
    }
    match class {
        "Chrome_WidgetWin_1" => FocusHint::ChromiumUi,
        "Chrome_RenderWidgetHostHWND" => FocusHint::ChromiumContent,
        "MozillaWindowClass" => FocusHint::Gecko,
        "Windows.UI.Core.CoreWindow" | "Windows.UI.Input.InputSite.WindowClass" => FocusHint::Xaml,
        _ => FocusHint::Other,
    }
}

/// Reads the focus on every key, re-reading the class only when the focused window changes.
#[derive(Debug)]
pub(crate) struct FocusReader {
    last: HWND,
    /// The hint also depends on the frame around the focused window.
    frame: HWND,
    snapshot: Option<FocusSnapshot>,
}

impl Default for FocusReader {
    fn default() -> Self {
        Self {
            last: null_mut(),
            frame: null_mut(),
            snapshot: None,
        }
    }
}

impl FocusReader {
    /// The current focus, if any window has it.
    pub(crate) fn read(&mut self) -> Option<FocusSnapshot> {
        let focused = focused_window()?;
        let (hwnd, pid) = (focused.focus, focused.pid);
        if hwnd == self.last
            && focused.foreground == self.frame
            && let Some(s) = self.snapshot.filter(|s| s.process.0 == pid)
        {
            return Some(s);
        }
        let snapshot = FocusSnapshot {
            target: FocusTarget(hwnd as usize as u64),
            process: ProcessKey(pid),
            hint: focused.hint(),
            surface: focused.surface(),
        };
        self.last = hwnd;
        self.frame = focused.foreground;
        self.snapshot = Some(snapshot);
        Some(snapshot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_store_application_is_the_process_inside_its_frame() {
        let store = || STORE_FRAME.to_owned();
        let other = || "Outlook".to_owned();
        assert_eq!(application_pid(1, 2, store, || 2), 2, "Settings");
        assert_eq!(application_pid(1, 2, store, || 0), 2, "Sticky Notes");
        assert_eq!(application_pid(1, 3, store, || 2), 2, "web page inside");
        assert_eq!(application_pid(1, 2, other, || 2), 1, "embeds a web page");
        assert_eq!(application_pid(1, 0, store, || 2), 1, "the window is gone");
        assert_eq!(application_pid(1, 1, || panic!("not needed"), || 2), 1);
        let hint = |hint, frame| hint_in_frame(hint, frame);
        assert_eq!(hint(FocusHint::Xaml, STORE_FRAME), FocusHint::StoreApp);
        assert_eq!(hint(FocusHint::Xaml, "Outlook"), FocusHint::Xaml);
        assert_eq!(hint(FocusHint::Other, STORE_FRAME), FocusHint::Other);
        for focused in [FocusHint::Other, FocusHint::Xaml] {
            assert_eq!(hint(focused, SIGN_IN_DIALOG), FocusHint::SignInDialog);
        }
    }

    #[test]
    fn a_window_without_an_application_inside_has_no_content_process() {
        assert_eq!(content_pid(1 as HWND), 0, "not a window");
    }

    #[test]
    fn reading_the_current_focus_is_read_only_and_cached() {
        // Whatever window has focus on this desktop (none on a headless runner).
        let mut reader = FocusReader::default();
        let first = reader.read();
        let second = reader.read();
        if let (Some(a), Some(b)) = (first, second) {
            assert_eq!(a.process, b.process);
        }
        if let Some(Focused { focus: hwnd, .. }) = focused_window() {
            let _class_len = class_name(hwnd).len();
            let _style = style(hwnd);
        }
        assert_eq!(class_name(null_mut()), "");
    }
}
