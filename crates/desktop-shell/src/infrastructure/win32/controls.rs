//! A thin layer over the standard controls: creation, text, fonts, sizes. Standard controls
//! bring keyboard and screen-reader support with them.

use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows_sys::Win32::Graphics::Gdi::{
    CreateFontIndirectW, DT_CALCRECT, DT_NOPREFIX, DT_SINGLELINE, DT_WORDBREAK, DeleteObject,
    DrawTextW, GetDC, GetMonitorInfoW, GetTextFaceW, HDC, HFONT, LOGFONTW,
    MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint, RDW_ALLCHILDREN, RDW_ERASE,
    RDW_INVALIDATE, RDW_NOERASE, RDW_NOFRAME, RDW_UPDATENOW, RDW_VALIDATE, RedrawWindow, ReleaseDC,
    SelectObject,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED};
use windows_sys::Win32::UI::HiDpi::SystemParametersInfoForDpi;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, IsWindowEnabled};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BM_GETCHECK, BM_SETCHECK, CreateWindowExW, GWL_EXSTYLE, GWL_STYLE, GetClassNameW, GetCursorPos,
    GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, IsWindowVisible, NONCLIENTMETRICSW,
    SPI_GETNONCLIENTMETRICS, SW_HIDE, SW_SHOWNA, SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW,
    SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow, WM_SETFONT, WM_SETREDRAW,
    WS_CHILD, WS_EX_COMPOSITED, WS_TABSTOP, WS_VISIBLE,
};

use super::paint::for_drawing;
use super::wide;

/// Weight of bold text (`FW_BOLD`).
const BOLD: i32 = 700;
/// Longest text read from a control: a macro has at most 2,000 characters; a longer one is read
/// far enough to be refused.
const MAX_TEXT_UNITS: i32 = 8_192;

/// Position and size in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Area {
    pub(super) x: i32,
    pub(super) y: i32,
    pub(super) width: i32,
    pub(super) height: i32,
}

/// Sends a message with plain values.
pub(super) fn send(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: callers pass plain values only; texts go through `send_text`.
    unsafe { SendMessageW(window, message, wparam, lparam) }
}

/// Sends a message carrying a text.
pub(super) fn send_text(window: HWND, message: u32, text: &str) -> LRESULT {
    let text = wide(text);
    // SAFETY: NUL-terminated text that outlives the (synchronous) call.
    unsafe { SendMessageW(window, message, 0, text.as_ptr() as LPARAM) }
}

/// Creates a child control.
pub(super) fn create(parent: HWND, class: &str, text: &str, style: u32, id: usize) -> HWND {
    let (class, text) = (wide(class), wide(text));
    // SAFETY: NUL-terminated texts that outlive the call; `parent` is a window of this
    // thread; for a child window the menu parameter is its identifier.
    unsafe {
        CreateWindowExW(
            0,
            class.as_ptr(),
            text.as_ptr(),
            WS_CHILD | WS_VISIBLE | style,
            0,
            0,
            0,
            0,
            parent,
            id as _,
            GetModuleHandleW(null()),
            null(),
        )
    }
}

/// Moves a control.
pub(super) fn place(window: HWND, area: Area) {
    // SAFETY: plain values.
    unsafe {
        SetWindowPos(
            window,
            null_mut(),
            area.x,
            area.y,
            area.width,
            area.height,
            SWP_NOZORDER | SWP_NOACTIVATE,
        )
    };
}

/// Changes the controls of a window with drawing switched off, then draws everything once.
///
/// WHY: Windows draws the ground again for every control that goes away or moves, so the user
/// would see them come and go one by one.
pub(super) fn all_at_once(window: HWND, change: impl FnOnce()) {
    // SAFETY: plain value.
    let is_visible = unsafe { IsWindowVisible(window) } != 0;
    if !is_visible {
        // Switching drawing on would make the window visible.
        change();
        return;
    }
    send(window, WM_SETREDRAW, 0, 0);
    change();
    send(window, WM_SETREDRAW, 1, 0);
    let everything = RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN;
    // SAFETY: valid window of this thread.
    unsafe { RedrawWindow(window, null(), null_mut(), everything) };
}

/// Whether Windows draws a window with everything in it into memory first, and shows only the
/// result. What is on the screen stays there: only what waits to be drawn is drawn.
///
/// WHY: switching it on makes Windows draw the whole window again: the user would see everything
/// disappear and come back control by control.
pub(super) fn draw_as_a_whole(window: HWND, on: bool) {
    let bit = WS_EX_COMPOSITED as isize;
    let waiting = RDW_UPDATENOW | RDW_ALLCHILDREN;
    let nothing_else = RDW_VALIDATE | RDW_NOERASE | RDW_NOFRAME | RDW_ALLCHILDREN;
    // SAFETY: window of this thread; only this bit of its style changes.
    unsafe {
        RedrawWindow(window, null(), null_mut(), waiting);
        let style = GetWindowLongPtrW(window, GWL_EXSTYLE);
        let style = if on { style | bit } else { style & !bit };
        SetWindowLongPtrW(window, GWL_EXSTYLE, style);
        RedrawWindow(window, null(), null_mut(), nothing_else);
    }
}

/// Asks Windows for round corners of a window without a title. `false`: this Windows (10) has
/// none, the window stays as it is.
pub(super) fn round_corners(window: HWND) -> bool {
    let wanted = DWMWCP_ROUND;
    let size = u32::try_from(size_of_val(&wanted)).unwrap_or(0);
    let attribute = u32::try_from(DWMWA_WINDOW_CORNER_PREFERENCE).unwrap_or(0);
    // SAFETY: `wanted` is read during the call and has the size given.
    let result =
        unsafe { DwmSetWindowAttribute(window, attribute, (&raw const wanted).cast(), size) };
    result == 0
}

/// Checks a box or chooses a value, or the opposite.
pub(super) fn set_check(window: HWND, on: bool) {
    let state = if on { BST_CHECKED } else { BST_UNCHECKED };
    send(window, BM_SETCHECK, state as usize, 0);
}

/// Whether a box is checked.
pub(super) fn is_checked(window: HWND) -> bool {
    u32::try_from(send(window, BM_GETCHECK, 0, 0)) == Ok(BST_CHECKED)
}

/// Shows or hides a control. A hidden one is switched off as well: its access key would still
/// press it.
pub(super) fn show(window: HWND, shown: bool) {
    enable(window, shown);
    // SAFETY: plain values.
    unsafe { ShowWindow(window, if shown { SW_SHOWNA } else { SW_HIDE }) };
}

/// Whether the Tab key stops at a control.
pub(super) fn make_tab_stop(window: HWND, on: bool) {
    let bit = WS_TABSTOP as isize;
    // SAFETY: control of this thread; only this bit of its style changes.
    unsafe {
        let style = GetWindowLongPtrW(window, GWL_STYLE);
        let wanted = if on { style | bit } else { style & !bit };
        if wanted != style {
            SetWindowLongPtrW(window, GWL_STYLE, wanted);
        }
    }
}

/// Enables or disables a control.
pub(super) fn enable(window: HWND, enabled: bool) {
    // SAFETY: plain values.
    unsafe { EnableWindow(window, i32::from(enabled)) };
}

/// Class of a window.
pub(super) fn class_name(window: HWND) -> String {
    let mut buffer = [0_u16; 128];
    // SAFETY: `buffer` is valid for its length.
    let read = unsafe { GetClassNameW(window, buffer.as_mut_ptr(), 128) };
    let units = usize::try_from(read).unwrap_or(0);
    String::from_utf16_lossy(buffer.get(..units).unwrap_or(&[]))
}

/// Whether a control can be used.
pub(super) fn is_enabled(window: HWND) -> bool {
    // SAFETY: plain value.
    unsafe { IsWindowEnabled(window) != 0 }
}

/// Text of a control.
pub(super) fn text_of(window: HWND) -> String {
    // SAFETY: plain value.
    let length = unsafe { GetWindowTextLengthW(window) }.clamp(0, MAX_TEXT_UNITS);
    let mut buffer = vec![0_u16; usize::try_from(length).unwrap_or(0) + 1];
    // SAFETY: `buffer` is valid for `length` + 1 units.
    let read = unsafe { GetWindowTextW(window, buffer.as_mut_ptr(), length + 1) };
    buffer.truncate(usize::try_from(read).unwrap_or(0));
    String::from_utf16_lossy(&buffer)
}

/// Changes the text of a window or control, if it is another one.
pub(super) fn set_text(window: HWND, text: &str) {
    if text_of(window) != text {
        let text = wide(text);
        // SAFETY: NUL-terminated text that outlives the call.
        unsafe { SetWindowTextW(window, text.as_ptr()) };
    }
}

/// The mouse pointer on the virtual desktop.
pub(super) fn cursor() -> POINT {
    let mut point = POINT::default();
    // SAFETY: `point` is valid for writes.
    unsafe { GetCursorPos(&mut point) };
    point
}

/// Work area (without the taskbar) of the screen nearest to `point`.
pub(super) fn work_area(point: POINT) -> RECT {
    let mut info = MONITORINFO {
        cbSize: u32::try_from(size_of::<MONITORINFO>()).unwrap_or(0),
        ..MONITORINFO::default()
    };
    // SAFETY: `info` is valid for writes and `cbSize` is set; MonitorFromPoint always returns
    // a screen with this flag.
    unsafe { GetMonitorInfoW(MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST), &mut info) };
    info.rcWork
}

/// Fonts of Windows with nothing but icons: Windows 11, then Windows 10.
const ICON_FONTS: [&str; 2] = ["Segoe Fluent Icons", "Segoe MDL2 Assets"];

/// A font of Windows at one DPI, deleted on drop.
pub(super) struct Font {
    handle: HFONT,
    dpi: u32,
}

/// `length` at 96 DPI, in pixels at `dpi`.
fn scaled(length: i32, dpi: u32) -> i32 {
    length * i32::try_from(dpi).unwrap_or(96) / 96
}

/// The message font of Windows at `dpi`.
fn message_font(dpi: u32) -> LOGFONTW {
    let size = u32::try_from(size_of::<NONCLIENTMETRICSW>()).unwrap_or(0);
    let mut metrics = NONCLIENTMETRICSW {
        cbSize: size,
        ..NONCLIENTMETRICSW::default()
    };
    // SAFETY: `metrics` is valid for writes with `cbSize` set. On failure it stays zeroed,
    // which selects the default font.
    unsafe {
        SystemParametersInfoForDpi(
            SPI_GETNONCLIENTMETRICS,
            size,
            (&raw mut metrics).cast(),
            0,
            dpi,
        )
    };
    metrics.lfMessageFont
}

impl Font {
    /// The message font.
    pub(super) fn new(dpi: u32) -> Self {
        Self::of(&message_font(dpi), dpi)
    }

    /// The message font in bold, `percent` of its size.
    pub(super) fn bold(dpi: u32, percent: i32) -> Self {
        let mut font = message_font(dpi);
        font.lfWeight = BOLD;
        font.lfHeight = font.lfHeight * percent / 100;
        Self::of(&font, dpi)
    }

    /// The message font, `percent` of its size.
    pub(super) fn small(dpi: u32, percent: i32) -> Self {
        let mut font = message_font(dpi);
        font.lfHeight = font.lfHeight * percent / 100;
        Self::of(&font, dpi)
    }

    /// The icon font of this Windows with icons of `side` pixels (at 96 DPI); `None` when it
    /// has none.
    pub(super) fn icons(dpi: u32, side: i32) -> Option<Self> {
        ICON_FONTS
            .into_iter()
            .find_map(|name| Self::named(name, dpi, side))
    }

    /// Icon fonts installed here.
    #[cfg(test)]
    pub(super) fn installed_icon_fonts() -> impl Iterator<Item = &'static str> {
        let is_there = |name: &&str| Self::named(name, 96, 16).is_some();
        ICON_FONTS.into_iter().filter(is_there)
    }

    /// A font by its name, or `None` when it is not installed.
    pub(super) fn named(name: &str, dpi: u32, side: i32) -> Option<Self> {
        let mut wanted = LOGFONTW {
            lfHeight: -scaled(side, dpi),
            ..LOGFONTW::default()
        };
        // The last unit stays 0.
        let room = wanted.lfFaceName.len() - 1;
        let units = name.encode_utf16();
        for (slot, unit) in wanted.lfFaceName.iter_mut().take(room).zip(units) {
            *slot = unit;
        }
        let font = Self::of(&wanted, dpi);
        (font.face() == name).then_some(font)
    }

    fn of(font: &LOGFONTW, dpi: u32) -> Self {
        // SAFETY: complete description, read during the call.
        let handle = unsafe { CreateFontIndirectW(font) };
        Self { handle, dpi }
    }

    /// Name of the font Windows really took: a missing one is silently replaced.
    fn face(&self) -> String {
        let mut name = [0_u16; 64];
        // SAFETY: the device context of the screen is released with its previous font; `name`
        // is valid for its length.
        let units = unsafe {
            let dc = GetDC(null_mut());
            let previous = SelectObject(dc, self.handle);
            let units = GetTextFaceW(dc, 64, name.as_mut_ptr());
            SelectObject(dc, previous);
            ReleaseDC(null_mut(), dc);
            units
        };
        // With the terminator.
        let length = usize::try_from(units).unwrap_or(0).saturating_sub(1);
        String::from_utf16_lossy(name.get(..length).unwrap_or(&[]))
    }

    pub(super) fn handle(&self) -> HFONT {
        self.handle
    }

    pub(super) fn dpi(&self) -> u32 {
        self.dpi
    }

    /// Pixels for a length given at 96 DPI.
    pub(super) fn scale(&self, length: i32) -> i32 {
        scaled(length, self.dpi)
    }

    /// Gives a control this font.
    pub(super) fn apply(&self, window: HWND) {
        send(window, WM_SETFONT, self.handle as WPARAM, 1);
    }

    fn measure(&self, window: HWND, text: &str, width: i32, flags: u32) -> (i32, i32) {
        let (mut text, length) = for_drawing(text);
        let mut rect = RECT {
            right: width,
            ..RECT::default()
        };
        // SAFETY: the device context is released after use with its previous font selected
        // again; `text` is valid for its length and only measured.
        unsafe {
            let dc = GetDC(window);
            let previous = SelectObject(dc, self.handle);
            DrawTextW(
                dc,
                text.as_mut_ptr(),
                length,
                &mut rect,
                DT_CALCRECT | flags,
            );
            SelectObject(dc, previous);
            ReleaseDC(window, dc);
        }
        (rect.right - rect.left, rect.bottom - rect.top)
    }

    /// Size of a one-line label (access-key mark not counted).
    pub(super) fn label_size(&self, window: HWND, text: &str) -> (i32, i32) {
        self.measure(window, text, 0, DT_SINGLELINE)
    }

    /// Height of a text wrapped at `width`.
    pub(super) fn wrapped_height(&self, window: HWND, text: &str, width: i32) -> i32 {
        self.measure(window, text, width, DT_WORDBREAK | DT_NOPREFIX)
            .1
    }
}

/// Width of a one-line label in the font given (access-key mark not counted).
pub(super) fn text_width(dc: HDC, font: HFONT, text: &str) -> i32 {
    let (mut text, length) = for_drawing(text);
    let mut rect = RECT::default();
    // SAFETY: `text` is valid for its length and only measured; the previous font is selected
    // again.
    unsafe {
        let previous = SelectObject(dc, font);
        DrawTextW(
            dc,
            text.as_mut_ptr(),
            length,
            &mut rect,
            DT_CALCRECT | DT_SINGLELINE,
        );
        SelectObject(dc, previous);
    }
    rect.right - rect.left
}

impl Drop for Font {
    fn drop(&mut self) {
        // SAFETY: created by `new`; controls using it were given another font or destroyed.
        unsafe { DeleteObject(self.handle) };
    }
}
