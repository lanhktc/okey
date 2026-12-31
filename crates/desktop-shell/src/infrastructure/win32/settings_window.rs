//! Draws a [`SettingsView`] with standard controls and turns what the user does back into
//! [`FieldInput`]s. Created when opened, destroyed when closed; it holds no
//! decision of its own.

use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{COLOR_3DFACE, HBRUSH};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::BST_CHECKED;
use windows_sys::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BM_GETCHECK, BN_CLICKED, BS_PUSHBUTTON, CB_GETCURSEL, CB_GETDROPPEDSTATE, CB_SETCURSEL,
    CBN_CLOSEUP, CBN_SELCHANGE, CBN_SELENDCANCEL, CW_USEDEFAULT, CreateWindowExW, DefWindowProcW,
    DestroyWindow, EN_CHANGE, GetClientRect, GetWindowRect, IDC_ARROW, IDCANCEL, IsDialogMessageW,
    IsIconic, LB_GETCURSEL, LB_SETCURSEL, LB_SETITEMHEIGHT, LBN_SELCHANGE, LBS_HASSTRINGS,
    LBS_NOINTEGRALHEIGHT, LBS_NOTIFY, LBS_OWNERDRAWFIXED, LoadCursorW, LoadIconW, MSG,
    PostMessageW, RegisterClassExW, SW_RESTORE, SW_SHOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SetForegroundWindow, SetWindowPos, ShowWindow, WM_ACTIVATE, WM_APP, WM_CLOSE, WM_COMMAND,
    WM_CTLCOLOREDIT, WM_CTLCOLORLISTBOX, WM_CTLCOLORSTATIC, WM_DPICHANGED, WM_DRAWITEM,
    WM_ERASEBKGND, WM_LBUTTONDOWN, WM_NOTIFY, WM_SETCURSOR, WM_SETFOCUS, WNDCLASSEXW, WS_CAPTION,
    WS_EX_COMPOSITED, WS_GROUP, WS_MINIMIZEBOX, WS_SYSMENU, WS_TABSTOP,
};

use super::controls::{
    Area, all_at_once, create, cursor, is_enabled, place, send, set_text, text_of, work_area,
};
use super::fields::{
    FieldControl, FieldIds, MAX_VALUES, create_field, fill, fill_list, is_put, selected,
};
use super::host;
use super::settings_layout::{Row, place_field};
use super::theme::{self, ButtonLook, FieldLook, Inside, Look, TextLook, Theme, icon};
use super::{LOGO, wide};
use crate::application::settings_form::{Control, Field, FieldId, FieldInput};
use crate::application::shell::SettingsView;

/// Window class.
const CLASS: &str = "OkeySettings";
/// Posted to itself after a control notification: the control may be destroyed while handling
/// it, which must not happen inside its own notification.
const WM_OKEY_USED: u32 = WM_APP + 1;

/// Identifier of the page list.
const ID_PAGES: usize = 10;
/// Identifier of the close button; also what Esc sends.
#[allow(
    clippy::cast_sign_loss,
    reason = "IDCANCEL is a small positive constant"
)]
const ID_CLOSE: usize = IDCANCEL as usize;
/// Identifier of the first field; field `n` has `ID_FIELDS + n`.
const ID_FIELDS: usize = 100;
/// Identifier of the first value of the first field that shows all of them; value `v` of field
/// `n` has `ID_VALUES + n * MAX_VALUES + v`.
const ID_VALUES: usize = 1000;

/// Screens a window can cross in one move.
const MAX_DPI_STEPS: u32 = 4;

// Lengths at 96 DPI.
const CLIENT: (i32, i32) = (680, 510);
const MARGIN: i32 = 10;
const GAP: i32 = 8;
const PAGES_WIDTH: i32 = 186;
const PAGE_HEIGHT: i32 = 34;
const BUTTON: i32 = 28;

// Styles of STATIC: `&` is shown as it is; the line is in the middle.
const SS_LINE: u32 = 0x0080 | 0x0200;

/// Icons of the pages, in the order of `Page::ALL`.
const PAGE_ICONS: &[char] = &[
    icon::KEYBOARD,
    icon::SWITCH,
    icon::MACROS,
    icon::SETTINGS,
    icon::WINDOWS,
    icon::PRIVACY,
];
const CLOSE: ButtonLook = ButtonLook::Action(Some(icon::CLOSE));

/// What the user did in the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Used {
    Page(usize),
    Field(FieldId, FieldInput),
    Close,
}

/// See [`SettingsWindow::drafts`].
enum Draft {
    Text(String),
    Entry(usize),
}

/// The open settings window; dropping it destroys the window and all its controls.
pub(super) struct SettingsWindow {
    window: HWND,
    pages_label: HWND,
    pages: HWND,
    close: HWND,
    version: HWND,
    /// Where the keyboard was when the window was left.
    last_focus: Option<HWND>,
    fields: Vec<FieldControl>,
    shown: Option<SettingsView>,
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

impl SettingsWindow {
    /// Creates the window, hidden, with the content of `view`.
    pub(super) fn open(view: SettingsView) -> Option<Self> {
        register_class();
        let (class, title) = (wide(CLASS), wide(view.title));
        let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        // SAFETY: NUL-terminated texts that outlive the call; class registered above.
        let window = unsafe {
            CreateWindowExW(
                // Another page appears as a whole, not control by control.
                WS_EX_COMPOSITED,
                class.as_ptr(),
                title.as_ptr(),
                style,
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
        place(
            window,
            Area {
                x: work.left,
                y: work.top,
                width: 0,
                height: 0,
            },
        );
        // SAFETY: valid window.
        let dpi = unsafe { GetDpiForWindow(window) }.max(96);
        let theme = Theme::new(window, dpi);
        let font = &theme.font;
        let mut rect = RECT {
            right: font.scale(CLIENT.0),
            bottom: font.scale(CLIENT.1),
            ..RECT::default()
        };
        // SAFETY: `rect` is valid for reads and writes.
        unsafe { AdjustWindowRectExForDpi(&mut rect, style, 0, 0, dpi) };
        let (room_x, room_y) = (work.right - work.left, work.bottom - work.top);
        let width = (rect.right - rect.left).min(room_x);
        let height = (rect.bottom - rect.top).min(room_y);
        place(
            window,
            Area {
                x: work.left + (room_x - width) / 2,
                y: work.top + (room_y - height) / 2,
                width,
                height,
            },
        );
        // Not visible (no size): it names the list for screen readers.
        let pages_label = create(window, "STATIC", view.pages_label, 0, 0);
        #[allow(clippy::cast_sign_loss, reason = "style bits")]
        let pages = create(
            window,
            "LISTBOX",
            "",
            WS_TABSTOP
                | WS_GROUP
                | (LBS_NOTIFY | LBS_NOINTEGRALHEIGHT | LBS_OWNERDRAWFIXED | LBS_HASSTRINGS) as u32,
            ID_PAGES,
        );
        theme.dress(pages, Look::Pages(PAGE_ICONS));
        #[allow(clippy::cast_sign_loss, reason = "style bits")]
        let close = create(
            window,
            "BUTTON",
            view.close,
            WS_TABSTOP | BS_PUSHBUTTON as u32,
            ID_CLOSE,
        );
        theme.dress(close, Look::Button(CLOSE));
        let version = create(window, "STATIC", &view.version, SS_LINE, 0);
        theme.dress(version, Look::Text(TextLook::Quiet));
        let mut this = Self {
            window,
            pages_label,
            pages,
            close,
            version,
            last_focus: None,
            fields: Vec::new(),
            shown: None,
            theme,
        };
        this.show(view);
        Some(this)
    }

    pub(super) fn handle(&self) -> HWND {
        self.window
    }

    /// The user chose another look.
    pub(super) fn style_changed(&self) {
        self.theme.redraw_all();
    }

    /// Makes the window visible, in front, with the keyboard focus.
    pub(super) fn raise(&self) {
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

    /// The window is being left: remembers the field the keyboard is in.
    pub(super) fn remember_focus(&mut self) {
        // SAFETY: no arguments.
        let focus = unsafe { GetFocus() };
        if self.stops().any(|w| w == focus) {
            self.last_focus = Some(focus);
        }
    }

    /// Puts the keyboard back where it was, or on the page list.
    pub(super) fn restore_focus(&self) {
        // Of several values, the one in effect: it may be another one by now.
        let now = |w: HWND| {
            let field = self.fields.iter().find(|c| c.values().any(|v| v == w));
            field.map_or(w, FieldControl::stop)
        };
        let usable = |w: &HWND| self.stops().any(|s| s == *w) && is_enabled(*w);
        let target = self.last_focus.map(now).filter(usable);
        let target = target.unwrap_or(self.pages);
        // SAFETY: valid window of this thread.
        unsafe { SetFocus(target) };
    }

    /// Everything the keyboard can be on, in Tab order.
    fn stops(&self) -> impl Iterator<Item = HWND> {
        let fields = self.fields.iter().map(FieldControl::stop);
        std::iter::once(self.pages)
            .chain(fields)
            .chain(std::iter::once(self.close))
    }

    /// WHY: disabling the control that has the keyboard leaves the whole window without it —
    /// Tab, Esc and access keys then do nothing. Moves on to the next usable field.
    fn leave_disabled(&self, focused: HWND) {
        if is_enabled(focused) {
            return;
        }
        let next = self
            .stops()
            .zip(self.can_stop())
            .skip_while(|(w, _)| *w != focused)
            .find(|(w, can)| *can && is_enabled(*w))
            .map_or(self.pages, |(w, _)| w);
        // SAFETY: valid window of this thread.
        unsafe { SetFocus(next) };
    }

    /// For each of [`Self::stops`]: whether it takes the keyboard at all (plain text does not).
    fn can_stop(&self) -> impl Iterator<Item = bool> {
        let fields = self.shown.iter().flat_map(|v| &v.fields);
        std::iter::once(true)
            .chain(fields.map(|f| !matches!(f.control, Control::Note { .. })))
            .chain(std::iter::once(true))
    }

    /// Lets Tab, arrows, access keys, Enter and Esc work; `true` when the message was used.
    pub(super) fn is_dialog_message(window: HWND, message: &MSG) -> bool {
        // SAFETY: valid message; a stale window only yields false.
        unsafe { IsDialogMessageW(window, message) != 0 }
    }

    /// Shows `view`: updates the controls, or rebuilds them when the fields are other ones.
    pub(super) fn show(&mut self, view: SettingsView) {
        if self.shown.as_ref() == Some(&view) {
            return;
        }
        let same_fields = self
            .shown
            .as_ref()
            .is_some_and(|old| skeleton(old) == skeleton(&view));
        set_text(self.window, view.title);
        set_text(self.close, view.close);
        set_text(self.pages_label, view.pages_label);
        if self.shown.as_ref().map(|s| &s.pages) != Some(&view.pages) {
            fill_list(self.pages, &view.pages, Some(view.page));
        } else {
            send(self.pages, LB_SETCURSEL, view.page, 0);
        }
        // SAFETY: no arguments.
        let focused = unsafe { GetFocus() };
        let was_here = self.stops().any(|w| w == focused);
        let mut now = focused;
        if same_fields {
            self.update(&view);
            self.shown = Some(view);
            self.layout();
        } else {
            all_at_once(self.window, || {
                now = self.rebuild(&view);
                self.shown = Some(view);
                self.layout();
            });
        }
        if was_here {
            self.leave_disabled(now);
        }
    }

    fn update(&self, view: &SettingsView) {
        let old = self.shown.iter().flat_map(|s| &s.fields);
        let taken = self.shown.as_ref().is_some_and(|old| name_taken(old, view));
        for ((control, old), new) in self.fields.iter().zip(old).zip(&view.fields) {
            if old != new {
                fill(control, new);
            }
            if let Control::Edit { put, .. } = &new.control
                && is_put(old, new)
            {
                set_text(control.main, &put.text);
            }
            // The name was taken into the list: ready for the next one.
            let is_name = [FieldId::GameExceptionName, FieldId::NoCapitalizeName];
            if is_name.contains(&new.id) && taken {
                set_text(control.main, "");
            }
        }
    }

    /// What the user typed or picked but did not submit: survives a rebuild.
    fn drafts(&self) -> Vec<(FieldId, Draft)> {
        let fields = self.shown.iter().flat_map(|v| &v.fields);
        self.fields
            .iter()
            .zip(fields)
            .filter_map(|(control, field)| {
                let draft = match field.control {
                    Control::Edit { .. } => Draft::Text(text_of(control.main)),
                    Control::List { .. } => Draft::Entry(selected(control.main, LB_GETCURSEL)?),
                    _ => return None,
                };
                Some((field.id, draft))
            })
            .collect()
    }

    /// Replaces every field; returns the control that has the keyboard afterwards.
    fn rebuild(&mut self, view: &SettingsView) -> HWND {
        let focused = self.focused_field();
        let remembered = self.last_focus.and_then(|w| self.field_of(w));
        let drafts = self.drafts();
        for control in self.fields.drain(..) {
            for window in control.group.into_iter().chain(control.all()) {
                self.theme.undress(window);
                // SAFETY: child windows created by this window, destroyed once.
                unsafe { DestroyWindow(window) };
            }
        }
        self.fields = view
            .fields
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let ids = FieldIds {
                    main: ID_FIELDS + i,
                    values: ID_VALUES + i * MAX_VALUES,
                };
                let before = i.checked_sub(1).and_then(|b| view.fields.get(b));
                let starts_group = before.is_some_and(Field::shows_all_options);
                create_field(self.window, f, ids, &self.theme, starts_group)
            })
            .collect();
        // WHY: Tab follows the creation order; the close button comes after the new fields.
        // SAFETY: valid windows; only the order changes.
        unsafe {
            SetWindowPos(
                self.close,
                self.fields
                    .last()
                    .and_then(|f| f.values().last())
                    .unwrap_or(self.pages),
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
            );
        }
        self.apply_font();
        let control_of = |id| {
            let index = view.fields.iter().position(|f| f.id == id)?;
            self.fields.get(index).map(FieldControl::stop)
        };
        let taken = self.shown.as_ref().is_some_and(|old| name_taken(old, view));
        for (id, draft) in drafts {
            // The name went into the list, or OKey put another text into the box.
            let find = |v: &SettingsView| v.fields.iter().find(|f| f.id == id).cloned();
            let old = self.shown.as_ref().and_then(find);
            let both = old.zip(find(view));
            let is_new = both.as_ref().is_some_and(|(o, n)| is_put(o, n));
            let is_changed = both.is_none_or(|(o, n)| o.control != n.control);
            if (taken || is_new) && matches!(draft, Draft::Text(_)) {
                continue;
            }
            match (control_of(id), draft) {
                (Some(window), Draft::Text(text)) => set_text(window, &text),
                // Another entry may be there now; only the user picks in a live list.
                (Some(_), Draft::Entry(_)) if id.is_live() && is_changed => {}
                (Some(window), Draft::Entry(index)) => {
                    send(window, LB_SETCURSEL, index, 0);
                }
                (None, _) => {}
            }
        }
        // The keyboard is in another window of OKey: it comes back to the same field.
        let last_focus = remembered.and_then(control_of).or(self.last_focus);
        let target = focused.and_then(control_of).unwrap_or(self.pages);
        if focused.is_some() {
            // SAFETY: valid window of this thread.
            unsafe { SetFocus(target) };
        }
        self.last_focus = last_focus;
        target
    }

    /// The field that has the keyboard focus.
    fn focused_field(&self) -> Option<FieldId> {
        // SAFETY: no arguments.
        self.field_of(unsafe { GetFocus() })
    }

    /// The field a control belongs to.
    fn field_of(&self, window: HWND) -> Option<FieldId> {
        let has = |c: &FieldControl| c.values().any(|w| w == window);
        let index = self.fields.iter().position(has)?;
        Some(self.shown.as_ref()?.fields.get(index)?.id)
    }

    fn apply_font(&self) {
        let fields = self.fields.iter().flat_map(FieldControl::all);
        for window in fields.chain([self.pages, self.close, self.version]) {
            self.theme.font.apply(window);
        }
        let height = isize::try_from(self.theme.font.scale(PAGE_HEIGHT)).unwrap_or(0);
        send(self.pages, LB_SETITEMHEIGHT, 0, height);
    }

    /// The window moved to a screen with another DPI: same place, size and font to scale.
    pub(super) fn dpi_changed(&mut self) {
        // Resizing can move the window to yet another screen; the message about that comes
        // while this one is being handled, so it is checked here.
        for _ in 0..MAX_DPI_STEPS {
            // SAFETY: valid window.
            let dpi = unsafe { GetDpiForWindow(self.window) };
            if dpi == self.theme.font.dpi() {
                break;
            }
            self.use_dpi(dpi);
        }
    }

    fn use_dpi(&mut self, dpi: u32) {
        let mut rect = RECT::default();
        // SAFETY: `rect` is valid for writes; valid window.
        unsafe { GetWindowRect(self.window, &mut rect) };
        let old = self.theme.font.dpi();
        if dpi == 0 || dpi == old {
            return;
        }
        let scaled = |length: i32| {
            let new = i64::from(length) * i64::from(dpi) / i64::from(old.max(1));
            i32::try_from(new).unwrap_or(length)
        };
        // The old font is deleted only after no control uses it.
        let _old = self.theme.use_dpi(dpi);
        self.apply_font();
        place(
            self.window,
            Area {
                x: rect.left,
                y: rect.top,
                width: scaled(rect.right - rect.left),
                height: scaled(rect.bottom - rect.top),
            },
        );
        self.layout();
    }

    fn layout(&self) {
        let mut client = RECT::default();
        // SAFETY: `client` is valid for writes.
        unsafe { GetClientRect(self.window, &mut client) };
        let s = |length| self.theme.font.scale(length);
        let (margin, gap) = (s(MARGIN), s(GAP));
        let button_top = client.bottom - margin - s(BUTTON);
        self.theme.place_field(
            self.pages,
            Area {
                x: margin,
                y: margin,
                width: s(PAGES_WIDTH),
                height: button_top - gap - margin,
            },
            FieldLook::Card,
            Inside::List,
        );
        let version = Area {
            x: margin + s(4),
            y: button_top,
            width: s(PAGES_WIDTH - 4),
            height: s(BUTTON),
        };
        place(self.version, version);
        let close = self.shown.as_ref().map_or("", |v| v.close);
        let close_width = self.theme.width(close, CLOSE);
        self.theme.place_button(
            self.close,
            Area {
                x: client.right - margin - close_width,
                y: button_top,
                width: close_width,
                height: s(BUTTON),
            },
        );
        let left = 2 * margin + s(PAGES_WIDTH);
        let mut row = Row {
            left,
            right: client.right - margin,
            x: left,
            top: margin,
            next: margin,
            raise: 0,
        };
        let fields = self.shown.iter().flat_map(|v| &v.fields);
        for (control, field) in self.fields.iter().zip(fields) {
            place_field(&self.theme, control, field, &mut row);
        }
    }

    /// Translates a control notification; `None` when it changes nothing.
    pub(super) fn used(&self, id: usize, code: u32) -> Option<Used> {
        if id == ID_CLOSE {
            return Some(Used::Close);
        }
        if id == ID_PAGES {
            return (code == LBN_SELCHANGE)
                .then(|| selected(self.pages, LB_GETCURSEL))
                .flatten()
                .map(Used::Page);
        }
        if let Some(value) = id.checked_sub(ID_VALUES) {
            let field = self.shown.as_ref()?.fields.get(value / MAX_VALUES)?;
            let input = FieldInput::Selected(value % MAX_VALUES);
            return (code == BN_CLICKED).then_some(Used::Field(field.id, input));
        }
        let index = id.checked_sub(ID_FIELDS)?;
        let control = self.fields.get(index)?;
        let fields = &self.shown.as_ref()?.fields;
        let field = fields.get(index)?;
        let input = match &field.control {
            // The list was left without a choice (Esc, a click elsewhere): undo the browsing.
            Control::Choice { selected, .. } if code == CBN_SELENDCANCEL => {
                send(control.main, CB_SETCURSEL, *selected, 0);
                return None;
            }
            // While the list is open the arrows only browse; the choice counts on closing it.
            Control::Choice { .. }
                if code == CBN_CLOSEUP
                    || (code == CBN_SELCHANGE
                        && send(control.main, CB_GETDROPPEDSTATE, 0, 0) == 0) =>
            {
                FieldInput::Selected(selected(control.main, CB_GETCURSEL)?)
            }
            Control::Check { .. } if code == BN_CLICKED => {
                let state = send(control.main, BM_GETCHECK, 0, 0);
                FieldInput::Toggled(u32::try_from(state) == Ok(BST_CHECKED))
            }
            Control::Edit { .. } if code == EN_CHANGE && field.id.is_live() => {
                FieldInput::Typed(text_of(control.main))
            }
            Control::List { .. } if code == LBN_SELCHANGE && field.id.is_live() => {
                FieldInput::Selected(selected(control.main, LB_GETCURSEL)?)
            }
            Control::Button { .. } if code == BN_CLICKED => {
                let on = field.id.acts_on();
                let source = fields
                    .iter()
                    .position(|f| Some(f.id) == on)
                    .and_then(|i| self.fields.get(i))
                    .map(|c| c.main);
                FieldInput::Pressed {
                    list_index: source.and_then(|w| selected(w, LB_GETCURSEL)),
                    text: source.map(text_of).unwrap_or_default(),
                }
            }
            _ => return None,
        };
        Some(Used::Field(field.id, input))
    }
}

impl Drop for SettingsWindow {
    fn drop(&mut self) {
        // SAFETY: created by `open` on this thread, destroyed once; children go with it, and
        // the font is deleted afterwards.
        unsafe { DestroyWindow(self.window) };
    }
}

/// Whether a list of applications changed between two views.
fn name_taken(old: &SettingsView, new: &SettingsView) -> bool {
    let list = |v: &SettingsView, id| {
        let field = v.fields.iter().find(|f| f.id == id);
        field.map(|f| f.control.clone())
    };
    [FieldId::GameExceptions, FieldId::NoCapitalizeApps]
        .into_iter()
        .any(|id| list(old, id) != list(new, id))
}

/// Everything about a view that needs other controls when it changes.
fn skeleton(view: &SettingsView) -> Vec<(FieldId, u8, &str, bool)> {
    view.fields
        .iter()
        .map(|f| {
            let (kind, label) = match &f.control {
                Control::Choice { label, .. } => (0, *label),
                Control::Check { label, .. } => (1, *label),
                Control::List { label, .. } => (2, *label),
                Control::Button { label } => (3, *label),
                Control::Edit { label, .. } => (4, *label),
                Control::ReadOnly { label, .. } => (5, *label),
                Control::Note { .. } => (6, ""),
            };
            (f.id, kind, label, f.inline)
        })
        .collect()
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
        WM_SETCURSOR if theme::sets_cursor(window, wparam) => 1,
        WM_NOTIFY => theme::paints(window, lparam).unwrap_or(0),
        WM_DRAWITEM => LRESULT::from(theme::draws_item(window, lparam)),
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => theme::colors_field(window, wparam)
            // SAFETY: default handling with the arguments received.
            .unwrap_or_else(|| unsafe { DefWindowProcW(window, message, wparam, lparam) }),
        WM_CTLCOLORSTATIC => theme::colors_text(window, wparam, lparam)
            // SAFETY: default handling with the arguments received.
            .unwrap_or_else(|| unsafe { DefWindowProcW(window, message, wparam, lparam) }),
        WM_COMMAND => {
            // SAFETY: plain values; `lparam` (the control) is not used.
            unsafe { PostMessageW(window, WM_OKEY_USED, wparam, 0) };
            0
        }
        WM_OKEY_USED => {
            host::settings_used(wparam & 0xFFFF, ((wparam >> 16) & 0xFFFF) as u32);
            0
        }
        WM_CLOSE => {
            host::settings_used(ID_CLOSE, 0);
            0
        }
        WM_ACTIVATE => {
            if wparam & 0xFFFF == 0 {
                host::settings_focus(false);
            }
            // SAFETY: default handling with the arguments received.
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
        WM_SETFOCUS => {
            host::settings_focus(true);
            0
        }
        WM_DPICHANGED => {
            // WHY: the rectangle Windows suggests comes as a pointer, which another program
            // could forge; OKey computes its own size instead.
            host::settings_dpi_changed();
            0
        }
        // SAFETY: default handling with the arguments received.
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}

#[cfg(test)]
#[path = "settings_window_tests.rs"]
mod tests;
