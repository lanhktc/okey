//! Draws a [`SheetView`] with standard controls: the window of the first start, the request for
//! a permission, the privacy policy. It holds no decision: check boxes are read when a button is
//! pressed.

use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{COLOR_3DFACE, HBRUSH};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::BST_CHECKED;
use windows_sys::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BM_GETCHECK, BS_AUTOCHECKBOX, BS_DEFPUSHBUTTON, BS_PUSHBUTTON, CW_USEDEFAULT, CreateWindowExW,
    DefWindowProcW, DestroyWindow, ES_MULTILINE, ES_READONLY, GetClientRect, GetWindowRect,
    HWND_TOP, IDC_ARROW, IDCANCEL, IDOK, IsDialogMessageW, IsIconic, LoadCursorW, LoadIconW, MSG,
    PostMessageW, RegisterClassExW, SW_RESTORE, SW_SHOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_SHOWWINDOW, SetForegroundWindow, SetWindowPos, ShowWindow, WM_ACTIVATE, WM_APP, WM_CLOSE,
    WM_COMMAND, WM_CTLCOLOREDIT, WM_CTLCOLORLISTBOX, WM_CTLCOLORSTATIC, WM_DPICHANGED,
    WM_ERASEBKGND, WM_LBUTTONDOWN, WM_NOTIFY, WM_SETCURSOR, WM_SETFOCUS, WNDCLASSEXW, WS_CAPTION,
    WS_MINIMIZEBOX, WS_SYSMENU, WS_TABSTOP, WS_VSCROLL,
};

use super::controls::{
    Area, all_at_once, create, cursor, place, send, set_check, set_text, work_area,
};
use super::theme::{self, ButtonLook, FieldLook, Inside, Look, Theme, icon};
use super::{LOGO, host, wide};
use crate::application::sheet::{SheetButton, SheetPart, SheetView};

/// Window class.
const CLASS: &str = "OkeySheet";
/// Posted to itself: the button may be destroyed while handling its press, which must not
/// happen inside its own notification.
const WM_OKEY_PRESSED: u32 = WM_APP + 1;

/// What Esc sends.
#[allow(clippy::cast_sign_loss, reason = "small positive constant")]
const ID_LEAVE: usize = IDCANCEL as usize;
/// What Enter sends when no button has the keyboard.
#[allow(clippy::cast_sign_loss, reason = "small positive constant")]
const ID_DONE: usize = IDOK as usize;
const ID_ALLOW: usize = 10;
const ID_POLICY: usize = 11;
const ID_SKIP: usize = 12;
/// First of the texts and check boxes; nothing is done when they are used.
const ID_PART: usize = 100;
/// `STATIC` that does not treat `&` as an access key mark.
const SS_NOPREFIX: u32 = 0x0080;

const BUTTON: ButtonLook = ButtonLook::Action(None);
const DOWNLOAD: ButtonLook = ButtonLook::Main(icon::DOWNLOAD);

/// Screens a window can cross in one move.
const MAX_DPI_STEPS: u32 = 4;

// Lengths at 96 DPI.
const WIDTH: i32 = 510;
const READER: (i32, i32) = (630, 500);
const MARGIN: i32 = 12;
const GAP: i32 = 8;
const LINE: i32 = 24;
const BUTTON_HEIGHT: i32 = 28;

fn id_of(button: SheetButton) -> usize {
    match button {
        SheetButton::Done => ID_DONE,
        SheetButton::Leave => ID_LEAVE,
        SheetButton::Allow => ID_ALLOW,
        SheetButton::Policy => ID_POLICY,
        SheetButton::Skip => ID_SKIP,
    }
}

/// An open sheet; dropping it destroys the window and all its controls.
pub(super) struct SheetWindow {
    window: HWND,
    parts: Vec<HWND>,
    buttons: Vec<HWND>,
    shown: SheetView,
    last_focus: Option<HWND>,
    theme: Theme,
}

fn register_class() {
    let class = wide(CLASS);
    // SAFETY: complete structure and a class name that outlive the call. Registering twice
    // only fails.
    unsafe {
        RegisterClassExW(&WNDCLASSEXW {
            cbSize: u32::try_from(size_of::<WNDCLASSEXW>()).unwrap_or(0),
            lpfnWndProc: Some(window_proc),
            hInstance: GetModuleHandleW(null()),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            // The logo; none in a test program, which gets the general one.
            hIcon: LoadIconW(GetModuleHandleW(null()), LOGO),
            #[allow(clippy::cast_sign_loss, reason = "documented form: color index + 1")]
            hbrBackground: (COLOR_3DFACE + 1) as usize as HBRUSH,
            lpszClassName: class.as_ptr(),
            ..WNDCLASSEXW::default()
        })
    };
}

const STYLE: u32 = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;

fn create_part(window: HWND, part: &SheetPart, id: usize) -> HWND {
    match part {
        SheetPart::Text(text) => create(window, "STATIC", text, SS_NOPREFIX, id),
        #[allow(clippy::cast_sign_loss, reason = "style bits")]
        SheetPart::Check { label, on } => {
            let style = WS_TABSTOP | BS_AUTOCHECKBOX as u32;
            let check = create(window, "BUTTON", label, style, id);
            set_check(check, *on);
            check
        }
        #[allow(clippy::cast_sign_loss, reason = "style bits")]
        SheetPart::Reader(text) => {
            let style = WS_TABSTOP | WS_VSCROLL | (ES_MULTILINE | ES_READONLY) as u32;
            create(window, "EDIT", text, style, id)
        }
    }
}

/// The button that starts with the keyboard when there is nothing to check or read. Not
/// "Allow": a key still held down from the previous window must not allow anything.
fn is_first(button: SheetButton) -> bool {
    button == SheetButton::Leave
}

impl SheetWindow {
    /// Creates the window, hidden.
    pub(super) fn open(view: SheetView) -> Option<Self> {
        register_class();
        let (class, title) = (wide(CLASS), wide(view.title));
        // SAFETY: NUL-terminated texts that outlive the call; class registered above.
        let window = unsafe {
            CreateWindowExW(
                0,
                class.as_ptr(),
                title.as_ptr(),
                STYLE,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                0,
                0,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            )
        };
        if window.is_null() {
            return None;
        }
        let work = work_area(cursor());
        // Move to that screen first: the DPI of the window is the one of its screen.
        let corner = Area {
            x: work.left,
            y: work.top,
            ..Area::default()
        };
        place(window, corner);
        // SAFETY: valid window.
        let dpi = unsafe { GetDpiForWindow(window) }.max(96);
        let mut this = Self {
            window,
            parts: Vec::new(),
            buttons: Vec::new(),
            shown: view,
            last_focus: None,
            theme: Theme::new(window, dpi),
        };
        this.build();
        this.fit(true);
        Some(this)
    }

    pub(super) fn handle(&self) -> HWND {
        self.window
    }

    /// The user chose another look.
    pub(super) fn style_changed(&self) {
        self.theme.redraw_all();
    }

    /// Creates the controls in Tab order.
    fn build(&mut self) {
        let old = self.parts.drain(..).chain(self.buttons.drain(..));
        for control in old {
            self.theme.undress(control);
            // SAFETY: child windows created by this window, destroyed once.
            unsafe { DestroyWindow(control) };
        }
        let parts = self.shown.parts.iter();
        self.parts = parts
            .zip(ID_PART..)
            .map(|(p, id)| create_part(self.window, p, id))
            .collect();
        let buttons = self.shown.buttons.iter();
        self.buttons = buttons
            .map(|(button, label)| {
                let look = if is_first(*button) && self.first_part().is_none() {
                    BS_DEFPUSHBUTTON
                } else {
                    BS_PUSHBUTTON
                };
                #[allow(clippy::cast_sign_loss, reason = "style bits")]
                let style = WS_TABSTOP | look as u32;
                create(self.window, "BUTTON", label, style, id_of(*button))
            })
            .collect();
        for check in self.check_boxes() {
            self.theme.dress(check, Look::Button(ButtonLook::Check));
        }
        for (i, button) in self.buttons.iter().enumerate() {
            self.theme.dress(*button, Look::Button(self.button_look(i)));
        }
        self.apply_font();
    }

    /// All alike, so that OKey does not push the user towards one of the answers; except where
    /// the user asked for a new version and there is one.
    fn button_look(&self, index: usize) -> ButtonLook {
        if self.shown.offers_update && index == 0 {
            DOWNLOAD
        } else {
            BUTTON
        }
    }

    fn apply_font(&self) {
        for control in self.parts.iter().chain(&self.buttons) {
            self.theme.font.apply(*control);
        }
    }

    /// The first part the keyboard can be on.
    fn first_part(&self) -> Option<HWND> {
        let parts = self.parts.iter().zip(&self.shown.parts);
        let mut usable = parts.filter(|(_, p)| !matches!(p, SheetPart::Text(_)));
        usable.next().map(|(w, _)| *w)
    }

    /// Makes the window visible; `in_front`: with the keyboard.
    pub(super) fn raise(&self, in_front: bool) {
        if !in_front {
            let flags = SWP_SHOWWINDOW | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE;
            // SAFETY: valid window of this thread.
            unsafe { SetWindowPos(self.window, HWND_TOP, 0, 0, 0, 0, flags) };
            return;
        }
        // SAFETY: valid window of this thread.
        unsafe {
            let command = if IsIconic(self.window) != 0 {
                SW_RESTORE
            } else {
                SW_SHOW
            };
            ShowWindow(self.window, command);
            SetForegroundWindow(self.window);
        }
        self.restore_focus();
    }

    /// The window is being left: remembers where the keyboard is.
    pub(super) fn remember_focus(&mut self) {
        // SAFETY: no arguments.
        let focus = unsafe { GetFocus() };
        if self.parts.iter().chain(&self.buttons).any(|w| *w == focus) {
            self.last_focus = Some(focus);
        }
    }

    /// Puts the keyboard back where it was, or where it starts.
    pub(super) fn restore_focus(&self) {
        let buttons = self.shown.buttons.iter().zip(&self.buttons);
        let first_button = buttons
            .filter(|((button, _), _)| is_first(*button))
            .map(|(_, w)| *w)
            .next();
        let here = self.last_focus.or(self.first_part()).or(first_button);
        // SAFETY: control of this window.
        unsafe { SetFocus(here.unwrap_or(null_mut())) };
    }

    /// Lets Tab, access keys, Enter and Esc work; `true` when the message was used.
    pub(super) fn is_dialog_message(window: HWND, message: &MSG) -> bool {
        // SAFETY: valid message; a stale window only yields false.
        unsafe { IsDialogMessageW(window, message) != 0 }
    }

    /// Shows another content, or nothing when it is the same: what the user checked stays.
    pub(super) fn show(&mut self, view: SheetView) {
        if self.shown == view {
            return;
        }
        set_text(self.window, view.title);
        let checks = self.checks();
        self.shown = view;
        self.last_focus = None;
        all_at_once(self.window, || {
            self.build();
            // Another language, not another question: what the user checked stays.
            let boxes: Vec<_> = self.check_boxes().collect();
            if boxes.len() == checks.len() {
                for (window, on) in boxes.into_iter().zip(checks) {
                    set_check(window, on);
                }
            }
            self.fit(false);
        });
    }

    /// The window moved to a screen with another DPI.
    pub(super) fn dpi_changed(&mut self) {
        // Resizing can move the window to yet another screen; the message about that comes
        // while this one is being handled, so it is checked here.
        for _ in 0..MAX_DPI_STEPS {
            // SAFETY: valid window.
            let dpi = unsafe { GetDpiForWindow(self.window) };
            if dpi == 0 || dpi == self.theme.font.dpi() {
                break;
            }
            self.use_dpi(dpi);
        }
    }

    fn use_dpi(&mut self, dpi: u32) {
        // The old font is deleted only after no control uses it.
        let _old = self.theme.use_dpi(dpi);
        self.apply_font();
        self.fit(false);
    }

    fn has_reader(&self) -> bool {
        let mut parts = self.shown.parts.iter();
        parts.any(|p| matches!(p, SheetPart::Reader(_)))
    }

    /// Sizes the window to its content; `center`: also puts it in the middle of the screen.
    fn fit(&self, center: bool) {
        let s = |length| self.theme.font.scale(length);
        let (width, height) = if self.has_reader() {
            (s(READER.0), s(READER.1))
        } else {
            let buttons = s(BUTTON_HEIGHT) + 2 * s(MARGIN);
            (s(WIDTH), self.place_parts(s(WIDTH), None) + buttons)
        };
        let mut rect = RECT {
            right: width,
            bottom: height,
            ..RECT::default()
        };
        // SAFETY: `rect` is valid for reads and writes.
        unsafe { AdjustWindowRectExForDpi(&mut rect, STYLE, 0, 0, self.theme.font.dpi()) };
        let work = work_area(cursor());
        let (room_x, room_y) = (work.right - work.left, work.bottom - work.top);
        let width = (rect.right - rect.left).min(room_x);
        let height = (rect.bottom - rect.top).min(room_y);
        let (x, y) = if center {
            let (x, y) = ((room_x - width) / 2, (room_y - height) / 2);
            (work.left + x, work.top + y)
        } else {
            let mut now = RECT::default();
            // SAFETY: `now` is valid for writes; valid window.
            unsafe { GetWindowRect(self.window, &mut now) };
            (now.left, now.top)
        };
        let area = Area {
            x,
            y,
            width,
            height,
        };
        place(self.window, area);
        self.layout();
    }

    fn layout(&self) {
        let mut client = RECT::default();
        // SAFETY: `client` is valid for writes.
        unsafe { GetClientRect(self.window, &mut client) };
        let s = |length| self.theme.font.scale(length);
        let height = s(BUTTON_HEIGHT);
        let top = client.bottom - s(MARGIN) - height;
        self.place_parts(client.right, Some(top - s(MARGIN)));
        let mut x = s(MARGIN);
        let buttons = self.buttons.iter().zip(&self.shown.buttons);
        for (i, (window, (_, label))) in buttons.enumerate() {
            let width = self.theme.width(label, self.button_look(i));
            let area = Area {
                x,
                y: top,
                width,
                height,
            };
            self.theme.place_button(*window, area);
            x += width + s(GAP);
        }
    }

    /// Puts texts and check boxes below each other; returns where they end. A text to scroll
    /// ends at `bottom`.
    fn place_parts(&self, client_width: i32, bottom: Option<i32>) -> i32 {
        let s = |length| self.theme.font.scale(length);
        let (x, width) = (s(MARGIN), client_width - 2 * s(MARGIN));
        let mut y = s(MARGIN);
        for (window, part) in self.parts.iter().zip(&self.shown.parts) {
            let height = match part {
                SheetPart::Text(text) => self.theme.font.wrapped_height(self.window, text, width),
                SheetPart::Check { .. } => s(LINE),
                SheetPart::Reader(_) => bottom.map_or(0, |b| b - y),
            };
            let area = Area {
                x,
                y,
                width,
                height,
            };
            if matches!(part, SheetPart::Reader(_)) {
                let look = FieldLook::ReadOnly;
                self.theme.place_field(*window, area, look, Inside::Text);
            } else {
                place(*window, area);
            }
            y += height;
            // The description belongs to the check box above it.
            y += if matches!(part, SheetPart::Check { .. }) {
                s(2)
            } else {
                s(GAP)
            };
        }
        y - s(GAP)
    }

    /// The button with this identifier, and what is checked now.
    pub(super) fn pressed(&self, id: usize) -> Option<(SheetButton, Vec<bool>)> {
        let mut buttons = self.shown.buttons.iter();
        let (button, _) = buttons.find(|(b, _)| id_of(*b) == id)?;
        Some((*button, self.checks()))
    }

    fn check_boxes(&self) -> impl Iterator<Item = HWND> {
        let parts = self.parts.iter().zip(&self.shown.parts);
        let checks = parts.filter(|(_, p)| matches!(p, SheetPart::Check { .. }));
        checks.map(|(w, _)| *w)
    }

    fn checks(&self) -> Vec<bool> {
        let is_on = |w| u32::try_from(send(w, BM_GETCHECK, 0, 0)) == Ok(BST_CHECKED);
        self.check_boxes().map(is_on).collect()
    }
}

impl Drop for SheetWindow {
    fn drop(&mut self) {
        // SAFETY: created by `open` on this thread, destroyed once; children go with it, and
        // the font is deleted afterwards.
        unsafe { DestroyWindow(self.window) };
    }
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_ERASEBKGND if theme::draws_ground(window, wparam) => 1,
        WM_LBUTTONDOWN if theme::frame_clicked(window, lparam) => 0,
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => theme::colors_field(window, wparam)
            // SAFETY: default handling with the arguments received.
            .unwrap_or_else(|| unsafe { DefWindowProcW(window, message, wparam, lparam) }),
        WM_CTLCOLORSTATIC => theme::colors_text(window, wparam, lparam)
            // SAFETY: default handling with the arguments received.
            .unwrap_or_else(|| unsafe { DefWindowProcW(window, message, wparam, lparam) }),
        WM_SETCURSOR if theme::sets_cursor(window, wparam) => 1,
        WM_NOTIFY => theme::paints(window, lparam).unwrap_or(0),
        WM_COMMAND => {
            // Only presses (notification 0) mean something.
            if (wparam >> 16) & 0xFFFF == 0 {
                // SAFETY: plain values.
                unsafe { PostMessageW(window, WM_OKEY_PRESSED, wparam & 0xFFFF, 0) };
            }
            0
        }
        WM_OKEY_PRESSED => {
            host::sheet_pressed(window, wparam);
            0
        }
        WM_CLOSE => {
            host::sheet_pressed(window, ID_LEAVE);
            0
        }
        WM_ACTIVATE => {
            if wparam & 0xFFFF == 0 {
                host::with_sheet(window, SheetWindow::remember_focus);
            }
            // SAFETY: default handling with the arguments received.
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
        WM_SETFOCUS => {
            host::with_sheet(window, |s| s.restore_focus());
            0
        }
        WM_DPICHANGED => {
            // WHY: the rectangle Windows suggests comes as a pointer, which another program
            // could forge; OKey computes its own size instead.
            host::with_sheet(window, SheetWindow::dpi_changed);
            0
        }
        // SAFETY: default handling with the arguments received.
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}

#[cfg(test)]
#[path = "sheet_window_tests.rs"]
mod tests;
