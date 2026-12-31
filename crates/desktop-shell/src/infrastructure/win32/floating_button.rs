//! The floating button: a small layered window that never takes the keyboard. It is painted only when its state changes.
//!
//! The window class is derived from the standard `BUTTON`, so screen readers recognize a
//! button without OKey loading COM; mouse input and painting are OKey's own.

use std::cell::Cell;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::COLORREF;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    DT_CENTER, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, EnumDisplayMonitors, GetMonitorInfoW, HDC,
    HMONITOR, MONITORINFO,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BM_CLICK, CS_DBLCLKS, CallWindowProcW, CreateWindowExW, DestroyWindow, GetClassInfoExW,
    GetWindowRect, HWND_TOPMOST, IDC_HAND, LoadCursorW, MA_NOACTIVATE, MONITORINFOF_PRIMARY,
    RegisterClassExW, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
    SetWindowPos, ShowWindow, WM_CAPTURECHANGED, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEACTIVATE, WM_MOUSEMOVE, WNDCLASSEXW, WNDPROC, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows_sys::core::BOOL;

use super::carry::{self, Release};
use super::controls::{Font, cursor, set_text, text_width};
use super::layered::{drawn_on_black, show_picture};
use super::paint::{Colors, Panel, draw_text, panel, rgb, style_now};
use super::{host, wide};
use crate::application::shell::ButtonView;
use crate::domain::floating::{ButtonPlace, LABEL_HEIGHT, Screen, place_labelled};
use crate::domain::tray::{TrayGlyph, TypingLabel};
use crate::domain::ui_style::UiStyle;
use crate::infrastructure::icon_raster::rasterize_button;

/// Window class.
const CLASS: &str = "OkeyButton";

/// Screens with a mark for the main one.
type Found = Vec<(bool, Screen)>;

/// The screens Windows has now: the main one, then the others in its order.
pub(super) fn screens() -> Vec<Screen> {
    unsafe extern "system" fn add(
        monitor: HMONITOR,
        _dc: HDC,
        _area: *mut RECT,
        list: LPARAM,
    ) -> BOOL {
        let mut info = MONITORINFO {
            cbSize: u32::try_from(size_of::<MONITORINFO>()).unwrap_or(0),
            ..MONITORINFO::default()
        };
        let (mut dpi, mut unused) = (96, 96);
        // SAFETY: the structures are valid for writes; `list` is the vector passed below,
        // alive and not aliased while `EnumDisplayMonitors` runs.
        unsafe {
            if GetMonitorInfoW(monitor, &mut info) != 0 {
                GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut unused);
                let work = info.rcWork;
                let screen = Screen {
                    left: work.left,
                    top: work.top,
                    right: work.right,
                    bottom: work.bottom,
                    dpi,
                };
                let is_main = info.dwFlags & MONITORINFOF_PRIMARY != 0;
                (*(list as *mut Found)).push((is_main, screen));
            }
        }
        1
    }
    let mut list: Found = Vec::new();
    // SAFETY: the callback only uses `list` during this call.
    unsafe { EnumDisplayMonitors(null_mut(), null(), Some(add), (&raw mut list) as LPARAM) };
    // Windows does not promise that the main screen comes first; the default place is on it.
    list.sort_by_key(|(is_main, _)| !is_main);
    list.into_iter().map(|(_, screen)| screen).collect()
}

thread_local! {
    /// Window procedure of the standard button.
    static STANDARD: Cell<WNDPROC> = const { Cell::new(None) };
}

/// The button window; destroyed on drop.
pub(super) struct FloatingButton {
    window: HWND,
    /// Tests keep every window invisible.
    may_appear: bool,
    /// What is on the screen, and the look it was painted in.
    shown: Option<(ButtonView, ButtonPlace, UiStyle)>,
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
        if GetClassInfoExW(null_mut(), standard.as_ptr(), &mut info) == 0 {
            return;
        }
        STANDARD.set(info.lpfnWndProc);
        // WHY: with double clicks, the second click would go to the standard button, which
        // takes the keyboard. Two single clicks open and collapse the widget.
        info.style &= !CS_DBLCLKS;
        info.lpfnWndProc = Some(window_proc);
        info.hInstance = GetModuleHandleW(null());
        info.hCursor = LoadCursorW(null_mut(), IDC_HAND);
        info.lpszClassName = class.as_ptr();
        RegisterClassExW(&info);
    }
}

impl FloatingButton {
    /// Creates the button, hidden.
    pub(super) fn new(may_appear: bool) -> Option<Self> {
        register_class();
        let class = wide(CLASS);
        // SAFETY: NUL-terminated name that outlives the call; class registered above.
        let window = unsafe {
            CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
                class.as_ptr(),
                null(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            )
        };
        (!window.is_null()).then_some(Self {
            window,
            may_appear,
            shown: None,
        })
    }

    pub(super) fn handle(&self) -> HWND {
        self.window
    }

    /// Area of the button on the screen, while it shows.
    pub(super) fn area(&self) -> Option<RECT> {
        let visible = self.shown.as_ref().is_some_and(|(v, ..)| v.visible);
        let mut rect = RECT::default();
        // SAFETY: `rect` is valid for writes; valid window.
        (visible && unsafe { GetWindowRect(self.window, &mut rect) } != 0).then_some(rect)
    }

    /// Shows `view`; does nothing when nothing changed. Never activates the button.
    pub(super) fn show(&mut self, view: ButtonView) {
        // While the user drags it, the place under the cursor wins.
        let dragging = carry::is_dragging();
        let Some(place) = place_labelled(view.position, &screens(), view.label.is_some()) else {
            return;
        };
        let style = style_now();
        let old = self.shown.as_ref();
        // Dropped outside a screen, the button has the same place to go back to as before: the
        // real position counts, not the remembered one.
        let at_place = dragging || corner(self.window) == (place.x, place.y);
        if at_place && old.is_some_and(|(v, p, s)| *v == view && *p == place && *s == style) {
            return;
        }
        let repaint = old.is_none_or(|(v, p, s)| {
            *s != style
                || v.glyph != view.glyph
                || v.label != view.label
                || (p.side, p.dpi) != (place.side, place.dpi)
        });
        let was_visible = old.is_some_and(|(v, ..)| v.visible);
        set_text(self.window, &view.name);
        if repaint {
            let size = (place.side, place.height());
            show_picture(
                self.window,
                &picture(view.glyph, view.label, place, style),
                size,
            );
        }
        // SAFETY: valid window of this thread; every call keeps it from being activated.
        unsafe {
            if !dragging {
                let flags = SWP_NOACTIVATE | SWP_NOSIZE;
                // Coming back: above windows that became topmost meanwhile.
                let order = if view.visible && !was_visible {
                    flags
                } else {
                    flags | SWP_NOZORDER
                };
                SetWindowPos(self.window, HWND_TOPMOST, place.x, place.y, 0, 0, order);
            }
            if view.visible != was_visible {
                let command = if view.visible && self.may_appear {
                    SW_SHOWNOACTIVATE
                } else {
                    SW_HIDE
                };
                ShowWindow(self.window, command);
            }
        }
        self.shown = Some((view, place, style));
    }
}

impl Drop for FloatingButton {
    fn drop(&mut self) {
        // SAFETY: created by `new` on this thread, destroyed once.
        unsafe { DestroyWindow(self.window) };
    }
}

/// The button with its label: `side` pixels wide, [`ButtonPlace::height`] high, with
/// premultiplied alpha.
fn picture(
    glyph: TrayGlyph,
    label: Option<TypingLabel>,
    place: ButtonPlace,
    style: UiStyle,
) -> Vec<u32> {
    let size = u32::try_from(place.side).unwrap_or(0);
    let mut pixels = rasterize_button(glyph, size, style);
    if let Some(label) = label {
        let (width, height) = (place.side, place.height());
        pixels.resize(usize::try_from(width * height).unwrap_or(0), 0);
        for (under, over) in pixels.iter_mut().zip(label_pixels(label, place, style)) {
            *under = put_over(*under, over);
        }
    }
    pixels
}

/// `over` on `under`, both with premultiplied alpha.
fn put_over(under: u32, over: u32) -> u32 {
    let through = 255 - (over >> 24);
    [24, 16, 8, 0]
        .into_iter()
        .map(|shift| {
            let part = |pixel: u32| (pixel >> shift) & 0xFF;
            (part(over) + (part(under) * through + 127) / 255).min(255) << shift
        })
        .sum()
}

/// The label alone, on a transparent picture of the size of the button with its label.
fn label_pixels(label: TypingLabel, place: ButtonPlace, style: UiStyle) -> Vec<u32> {
    let white = rgb(0xFF, 0xFF, 0xFF);
    // Each stands out from the blue disc and from any window: one color is its edge, the other
    // its surface.
    let own = Colors::of_style(style);
    let (surface, edge, ink) = match (style, label.is_warning) {
        (UiStyle::Standard, true) => (rgb(0xC2, 0x4A, 0x00), white, white),
        (UiStyle::Standard, false) => (white, own.accent, own.accent),
        (UiStyle::Pencil, true) => (own.sunday, own.paper, own.paper),
        (UiStyle::Pencil, false) => (own.paper, own.accent, own.accent),
    };
    let size = (place.side, place.height());
    let shape = Cell::new(RECT::default());
    let draw = |dc, colors: (COLORREF, COLORREF)| {
        let look = Panel {
            fill: colors.0,
            border: colors.1,
            around: 0,
            thickness: length(1, place.dpi),
            radius: length(LABEL_HEIGHT, place.dpi) / 2,
            round: (true, true),
        };
        panel(dc, shape.get(), look);
    };
    let colors = drawn_on_black(size, |dc| {
        let (font, width) = label_font(dc, label.text, place);
        let left = (place.side - width) / 2;
        shape.set(RECT {
            left,
            top: place.height() - length(LABEL_HEIGHT, place.dpi),
            right: left + width,
            bottom: place.height(),
        });
        draw(dc, (surface, edge));
        let format = DT_SINGLELINE | DT_CENTER | DT_VCENTER | DT_NOPREFIX;
        draw_text(dc, label.text, shape.get(), (font.handle(), ink), format);
    });
    // The same shape in white on black is its alpha; the colors are premultiplied already,
    // because its smooth corners are mixed with black.
    let alpha = drawn_on_black(size, |dc| draw(dc, (white, white)));
    colors
        .into_iter()
        .zip(alpha)
        .map(|(color, alpha)| (alpha & 0xFF) << 24 | color & 0x00FF_FFFF)
        .collect()
}

/// The largest font with which the label is not wider than the button, and the width of the
/// label. The font lives only while the label is painted.
fn label_font(dc: HDC, text: &str, place: ButtonPlace) -> (Font, i32) {
    let margins = 2 * length(4, place.dpi);
    let mut percent = 92;
    loop {
        let font = Font::bold(place.dpi, percent);
        let width = text_width(dc, font.handle(), text) + margins;
        if width <= place.side || percent <= 40 {
            return (font, width.min(place.side));
        }
        percent -= 4;
    }
}

/// `at_96` in pixels at `dpi`, at least one.
fn length(at_96: i32, dpi: u32) -> i32 {
    (at_96 * i32::try_from(dpi).unwrap_or(96) / 96).max(1)
}

fn corner(window: HWND) -> (i32, i32) {
    let mut rect = RECT::default();
    // SAFETY: `rect` is valid for writes.
    unsafe { GetWindowRect(window, &mut rect) };
    (rect.left, rect.top)
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        // What screen readers send to press a button; the standard one would take the keyboard.
        BM_CLICK => {
            host::button_clicked();
            return 0;
        }
        WM_MOUSEACTIVATE => {
            return isize::try_from(MA_NOACTIVATE).unwrap_or(3);
        }
        // The second kind should not come at all; it must never reach the standard button.
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            carry::press(window, cursor());
            return 0;
        }
        WM_MOUSEMOVE => {
            carry::moves(cursor());
            return 0;
        }
        WM_LBUTTONUP => {
            if carry::release(cursor()) == Release::Click {
                host::button_clicked();
            }
            return 0;
        }
        WM_CAPTURECHANGED => {
            carry::lost(cursor());
            return 0;
        }
        _ => {}
    }
    // SAFETY: the procedure of the class this one is derived from, with the same arguments.
    unsafe { CallWindowProcW(STANDARD.get(), window, message, wparam, lparam) }
}

#[cfg(test)]
#[path = "floating_button_tests.rs"]
mod tests;
