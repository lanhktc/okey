//! The window that converts text. It runs in a process of its own (`okey.exe` started by
//! `opener`): no hook, no tray icon, no file but the one that says the language of the interface. The text is in this process only and goes with it.
//!
//! What it shows is decided by `application::text_tools`; this file only draws it and reports
//! what the user did.

use std::cell::{Cell, RefCell};
use std::ptr::{null, null_mut, slice_from_raw_parts};

use text_tools::MAX_CHARS;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{COLOR_3DFACE, HBRUSH};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Accessibility::NotifyWinEvent;
use windows_sys::Win32::UI::Controls::{
    BST_CHECKED, EM_REPLACESEL, EM_SETLIMITTEXT, EM_SETSEL, EM_SETWORDBREAKPROC, WB_ISDELIMITER,
    WB_LEFT,
};
use windows_sys::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows_sys::Win32::UI::Input::Ime::ImmDisableIME;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetFocus, GetKeyState, SetFocus, VK_CONTROL, VK_ESCAPE, VK_MENU, VK_RETURN, VK_SHIFT, VK_TAB,
};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BM_CLICK, BM_GETCHECK, BS_AUTOCHECKBOX, BS_AUTORADIOBUTTON, BS_PUSHBUTTON, BS_PUSHLIKE,
    CW_USEDEFAULT, ChangeWindowMessageFilterEx, CreateWindowExW, DefWindowProcW, DestroyWindow,
    DispatchMessageW, EN_CHANGE, ES_AUTOVSCROLL, ES_MULTILINE, ES_READONLY, ES_WANTRETURN,
    EVENT_SYSTEM_ALERT, GetClientRect, GetDlgItem, GetMessageW, GetNextDlgTabItem, GetWindowRect,
    GetWindowTextLengthW, GetWindowTextW, IDC_ARROW, IsDialogMessageW, IsIconic, IsZoomed,
    LoadCursorW, LoadIconW, MSG, MSGFLT_ALLOW, OBJID_CLIENT, PostMessageW, PostQuitMessage,
    RegisterClassExW, SIZE_MINIMIZED, SW_RESTORE, SW_SHOW, SetForegroundWindow, SetWindowTextW,
    ShowWindow, TranslateMessage, WM_ACTIVATE, WM_APP, WM_COMMAND, WM_CTLCOLORSTATIC, WM_DESTROY,
    WM_DPICHANGED, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_NOTIFY, WM_PASTE, WM_SETFOCUS,
    WM_SIZE, WNDCLASSEXW, WS_CLIPCHILDREN, WS_GROUP, WS_OVERLAPPEDWINDOW, WS_TABSTOP, WS_VSCROLL,
};

use super::controls::{
    Area, create, cursor, enable, place, send, set_check, set_text, text_of, work_area,
};
use super::group_box::create_group;
use super::host::WM_OKEY_SHOW;
use super::instance::NamedMutexGate;
use super::theme::{self, ButtonLook, FieldLook, Inside, Look, TextLook, Theme, icon};
use super::{LOGO, clipboard, data_dir, is_portable, system, tell, wide};
use crate::application::launch::{Launch, decide_launch};
use crate::application::text::TextKey;
use crate::application::text_tools::{
    ClipboardProblem, TextToolsForm, TextToolsInput, TextToolsLabels,
};
use crate::domain::language::UiLanguage;
use crate::infrastructure::storage::file_ops::DiskOps;
use crate::infrastructure::storage::file_store::FileStore;

/// Argument that makes `okey.exe` this window and nothing else: no hook, no icon, no file
/// written. It carries no text.
pub(super) const ARGUMENT: &str = "--convert-text";
/// Window class; a second start finds the open window by it.
const CLASS: &str = "OkeyTextTools";
/// Held while the window is open: there is only one.
const LOCK_NAME: &str = r"Local\okey-text-tools";
/// Posted to itself: the source text is another one.
const WM_OKEY_CHANGED: u32 = WM_APP + 1;
/// Posted to itself: a button was pressed. Not handled inside its own notification.
const WM_OKEY_USED: u32 = WM_APP + 2;

const ID_FROM: usize = 20;
const ID_TO: usize = 30;
const ID_SOURCE: usize = 40;
const ID_RESULT: usize = 41;
const ID_PASTE: usize = 42;
const ID_REMOVE_MARKS: usize = 43;
const ID_UPPER: usize = 44;
const ID_LOWER: usize = 45;
const ID_COPY: usize = 46;

/// Screens a window can cross in one move.
const MAX_DPI_STEPS: u32 = 4;
/// `STATIC` that does not treat `&` as an access key mark.
const SS_NOPREFIX: u32 = 0x0080;
/// `STATIC` that ends at its right edge.
const SS_RIGHT: u32 = 0x0002;
const STYLE: u32 = WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN;

// Lengths at 96 DPI.
const SIZE: (i32, i32) = (740, 490);
const MARGIN: i32 = 10;
const GAP: i32 = 6;
/// Between the source and the result.
const BETWEEN: i32 = 12;
const NAME: i32 = 18;
const LINE: i32 = 28;
/// The least height of the two texts.
const MIN_TEXT: i32 = 60;
/// Room for three lines.
const MESSAGE: i32 = 54;

const PASTE: ButtonLook = ButtonLook::Action(Some(icon::PASTE));
const COPY: ButtonLook = ButtonLook::Action(Some(icon::COPY));

thread_local! {
    static WINDOW: RefCell<Option<TextToolsWindow>> = const { RefCell::new(None) };
    /// [`WM_OKEY_CHANGED`] is on its way: many changes are looked at once.
    static IS_CHANGED: Cell<bool> = const { Cell::new(false) };
    /// The last change came from the clipboard.
    static IS_PASTED: Cell<bool> = const { Cell::new(false) };
}

/// Look of value `index` of three side by side.
fn value_look(index: usize) -> ButtonLook {
    ButtonLook::Choice {
        first: index == 0,
        last: index == 2,
    }
}

/// One of the two choices of a character set.
struct Charsets {
    group: HWND,
    name: HWND,
    values: [HWND; 3],
}

struct TextToolsWindow {
    window: HWND,
    form: TextToolsForm,
    from: Charsets,
    to: Charsets,
    source_name: HWND,
    source: HWND,
    paste: HWND,
    remove_marks: HWND,
    upper: HWND,
    lower: HWND,
    result_name: HWND,
    result: HWND,
    copy: HWND,
    message: HWND,
    note: HWND,
    version: HWND,
    labels: TextToolsLabels,
    last_focus: HWND,
    /// `false` in tests: the window never appears.
    shows: bool,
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

/// The whole text of a box, however long.
fn long_text_of(window: HWND) -> String {
    // SAFETY: plain value.
    let length = unsafe { GetWindowTextLengthW(window) }.max(0);
    let mut buffer = vec![0_u16; usize::try_from(length).unwrap_or(0) + 1];
    // SAFETY: `buffer` is valid for `length` + 1 units.
    let read = unsafe { GetWindowTextW(window, buffer.as_mut_ptr(), length + 1) };
    buffer.truncate(usize::try_from(read).unwrap_or(0));
    String::from_utf16_lossy(&buffer)
}

/// `text` with the line ends of Windows: a box shows no others.
fn with_windows_line_ends(text: &str) -> String {
    text.replace("\r\n", "\n").replace(['\r', '\n'], "\r\n")
}

impl TextToolsWindow {
    /// Creates the window, hidden, in the middle of the screen with the mouse.
    #[allow(clippy::cast_sign_loss, reason = "style bits")]
    fn open(language: UiLanguage, version: &str) -> Option<Self> {
        register_class();
        let labels = TextToolsLabels::new(language, version);
        let (class, title) = (wide(CLASS), wide(labels.title));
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
        // SAFETY: valid window. Lets a second start reach a window that runs as administrator:
        // only this message, and it carries nothing.
        unsafe { ChangeWindowMessageFilterEx(window, WM_OKEY_SHOW, MSGFLT_ALLOW, null_mut()) };
        let work = work_area(cursor());
        // Move to that screen first: the DPI of the window is the one of its screen.
        place(
            window,
            Area {
                x: work.left,
                y: work.top,
                ..Area::default()
            },
        );
        // SAFETY: valid window.
        let theme = Theme::new(window, unsafe { GetDpiForWindow(window) }.max(96));
        let name = |text, look| {
            let name = create(window, "STATIC", text, 0, 0);
            theme.dress(name, Look::Text(look));
            name
        };
        let charsets = |label, first_id: usize| {
            let group = create_group(window, label);
            let name = name(label, TextLook::Quiet);
            let mut index = 0;
            let values = labels.charsets.each_ref().map(|text| {
                let group = if index == 0 { WS_GROUP } else { 0 };
                let style = (BS_AUTORADIOBUTTON | BS_PUSHLIKE) as u32 | WS_TABSTOP | group;
                let value = create(window, "BUTTON", text, style, first_id + index);
                theme.dress(value, Look::Button(value_look(index)));
                index += 1;
                value
            });
            Charsets {
                group,
                name,
                values,
            }
        };
        let text_box = |id, more: i32| {
            let style = WS_TABSTOP | WS_GROUP | WS_VSCROLL;
            let style = style | (ES_MULTILINE | ES_AUTOVSCROLL | more) as u32;
            create(window, "EDIT", "", style, id)
        };
        let button = |text, id, look, kind: i32| {
            let style = WS_TABSTOP | WS_GROUP | kind as u32;
            let button = create(window, "BUTTON", text, style, id);
            theme.dress(button, Look::Button(look));
            button
        };
        let switch = |text, id| {
            let alone = ButtonLook::Choice {
                first: true,
                last: true,
            };
            button(text, id, alone, BS_AUTOCHECKBOX | BS_PUSHLIKE)
        };
        // In Tab order; a name stands before what it names, for screen readers.
        let from = charsets(labels.from, ID_FROM);
        let to = charsets(labels.to, ID_TO);
        let source_name = name(labels.source, TextLook::Quiet);
        let source = text_box(ID_SOURCE, ES_WANTRETURN);
        let paste = button(labels.paste, ID_PASTE, PASTE, BS_PUSHBUTTON);
        let remove_marks = switch(labels.remove_marks, ID_REMOVE_MARKS);
        let upper = switch(labels.upper, ID_UPPER);
        let lower = switch(labels.lower, ID_LOWER);
        let result_name = name(labels.result, TextLook::Quiet);
        let result = text_box(ID_RESULT, ES_READONLY);
        let copy = button(labels.copy, ID_COPY, COPY, BS_PUSHBUTTON);
        let message = create(window, "STATIC", "", SS_NOPREFIX, 0);
        let note = create(window, "STATIC", labels.note, SS_NOPREFIX, 0);
        theme.dress(note, Look::Text(TextLook::Quiet));
        let version = create(window, "STATIC", &labels.version, SS_NOPREFIX | SS_RIGHT, 0);
        theme.dress(version, Look::Text(TextLook::Quiet));
        // No limit of the box: it would cut a text without a word. OKey refuses one that is too
        // long as a whole.
        send(source, EM_SETLIMITTEXT, 0, 0);
        let word_break = word_break as *const () as LPARAM;
        for text_box in [source, result] {
            send(text_box, EM_SETWORDBREAKPROC, 0, word_break);
        }
        // SAFETY: control of this thread; the procedure lives as long as the program.
        unsafe { SetWindowSubclass(source, Some(source_proc), 0, 0) };
        let mut this = Self {
            window,
            form: TextToolsForm::new(language),
            from,
            to,
            source_name,
            source,
            paste,
            remove_marks,
            upper,
            lower,
            result_name,
            result,
            copy,
            message,
            note,
            version,
            labels,
            last_focus: source,
            shows: false,
            theme,
        };
        this.apply_font();
        this.show(true);
        this.center(work);
        Some(this)
    }

    fn center(&mut self, work: RECT) {
        let s = |length| self.theme.font.scale(length);
        let mut rect = RECT {
            right: s(SIZE.0),
            bottom: s(SIZE.1),
            ..RECT::default()
        };
        // SAFETY: `rect` is valid for reads and writes.
        unsafe { AdjustWindowRectExForDpi(&mut rect, STYLE, 0, 0, self.theme.font.dpi()) };
        let (room_x, room_y) = (work.right - work.left, work.bottom - work.top);
        let width = (rect.right - rect.left).min(room_x);
        let height = (rect.bottom - rect.top).min(room_y);
        place(
            self.window,
            Area {
                x: work.left + (room_x - width) / 2,
                y: work.top + (room_y - height) / 2,
                width,
                height,
            },
        );
        self.layout();
    }

    /// Everything the keyboard can be on or that shows text.
    fn controls(&self) -> impl Iterator<Item = HWND> {
        let names = [self.from.name, self.to.name];
        let values = self.from.values.into_iter().chain(self.to.values);
        names.into_iter().chain(values).chain([
            self.source_name,
            self.source,
            self.paste,
            self.remove_marks,
            self.upper,
            self.lower,
            self.result_name,
            self.result,
            self.copy,
            self.message,
            self.note,
            self.version,
        ])
    }

    fn apply_font(&self) {
        self.controls().for_each(|w| self.theme.font.apply(w));
    }

    /// Shows the state of the form; `is_converted`: the result may be another one.
    fn show(&self, is_converted: bool) {
        let view = self.form.view();
        for (charsets, chosen) in [(&self.from, view.from), (&self.to, view.to)] {
            for (i, value) in charsets.values.iter().enumerate() {
                set_check(*value, i == chosen);
            }
        }
        for (button, on) in [
            (self.remove_marks, view.remove_marks),
            (self.upper, view.upper),
            (self.lower, view.lower),
        ] {
            set_check(button, on);
        }
        if is_converted {
            let text = wide(view.result);
            // SAFETY: NUL-terminated text that outlives the call.
            unsafe { SetWindowTextW(self.result, text.as_ptr()) };
        }
        enable(self.copy, view.can_copy);
        if text_of(self.message) != view.message {
            set_text(self.message, &view.message);
            // For screen readers: nobody moves the keyboard to a message.
            // SAFETY: plain values.
            unsafe { NotifyWinEvent(EVENT_SYSTEM_ALERT, self.message, OBJID_CLIENT, 0) };
        }
    }

    fn used(&mut self, input: TextToolsInput) {
        let is_converted = !matches!(
            input,
            TextToolsInput::NotPasted(_) | TextToolsInput::Copied(_)
        );
        self.form.used(input);
        self.show(is_converted);
    }

    /// The source text is another one.
    fn source_changed(&mut self, pasted: bool) {
        let text = long_text_of(self.source);
        self.used(if pasted {
            TextToolsInput::Pasted(text)
        } else {
            TextToolsInput::Edited(text)
        });
    }

    /// A button was pressed.
    fn pressed(&mut self, id: usize) {
        let is_on = |w| u32::try_from(send(w, BM_GETCHECK, 0, 0)) == Ok(BST_CHECKED);
        let input = match id {
            ID_REMOVE_MARKS => TextToolsInput::RemoveMarks(is_on(self.remove_marks)),
            ID_UPPER => TextToolsInput::Upper(is_on(self.upper)),
            ID_LOWER => TextToolsInput::Lower(is_on(self.lower)),
            ID_COPY => {
                let result = self.form.view().result;
                TextToolsInput::Copied(clipboard::write(self.window, result))
            }
            ID_FROM..ID_TO => TextToolsInput::From(id - ID_FROM),
            ID_TO..ID_SOURCE => TextToolsInput::To(id - ID_TO),
            _ => return,
        };
        self.used(input);
    }

    /// Room everything needs at least.
    fn least_room(&self) -> (i32, i32) {
        let s = |length| self.theme.font.scale(length);
        let l = &self.labels;
        let charsets = l.charsets.iter().enumerate();
        let charsets: i32 = charsets
            .map(|(i, text)| self.theme.width(text, value_look(i)))
            .sum();
        let buttons = [
            (l.paste, PASTE),
            (l.remove_marks, value_look(0)),
            (l.upper, value_look(0)),
            (l.lower, value_look(0)),
            (l.copy, COPY),
        ];
        let buttons = buttons.map(|(text, look)| self.theme.width(text, look));
        let buttons: i32 = buttons.iter().sum();
        let widest = (2 * charsets + s(BETWEEN)).max(buttons + s(2 * BETWEEN + 2 * GAP));
        let lines = 3 * NAME + 2 * LINE + MESSAGE + MIN_TEXT;
        (widest + s(2 * MARGIN), s(lines + 5 * GAP + MARGIN))
    }

    fn layout(&self) {
        let mut client = RECT::default();
        // SAFETY: `client` is valid for writes.
        unsafe { GetClientRect(self.window, &mut client) };
        let s = |length| self.theme.font.scale(length);
        // Made smaller than this, the window shows a part; nothing lies on anything else.
        let (least_width, least_height) = self.least_room();
        let (width, height) = (
            client.right.max(least_width),
            client.bottom.max(least_height),
        );
        let (left, right) = (s(MARGIN), width - s(MARGIN));
        let column = ((right - left - s(BETWEEN)) / 2).max(0);
        let second = left + column + s(BETWEEN);
        let line = |window, x, y, width: i32, height| {
            let area = Area {
                x,
                y,
                width: width.max(0),
                height,
            };
            place(window, area);
        };
        let mut y = s(GAP);
        for (charsets, x) in [(&self.from, left), (&self.to, second)] {
            line(charsets.name, x, y, column, s(NAME) - s(1));
            let mut end = x;
            for (i, (value, text)) in charsets
                .values
                .iter()
                .zip(&self.labels.charsets)
                .enumerate()
            {
                let width = self.theme.width(text, value_look(i));
                let area = Area {
                    x: end,
                    y: y + s(NAME),
                    width,
                    height: s(LINE),
                };
                self.theme.place_button(*value, area, value_look(i));
                end += width;
            }
            let area = Area {
                x,
                y,
                width: end - x,
                height: s(NAME + LINE),
            };
            // Exactly: children are left out when this window draws its ground, and nobody would
            // draw what the group covers beyond its name and its values.
            place(charsets.group, area);
        }
        y += s(NAME + LINE + GAP);
        line(self.source_name, left, y, column, s(NAME));
        line(self.result_name, second, y, column, s(NAME));
        y += s(NAME);

        let note = height - s(MARGIN) - s(NAME);
        let message = note - s(MESSAGE);
        let buttons = message - s(GAP) - s(LINE);
        let texts = (buttons - s(GAP) - y).max(0);
        for (text, x, look) in [
            (self.source, left, FieldLook::Input),
            (self.result, second, FieldLook::ReadOnly),
        ] {
            let area = Area {
                x,
                y,
                width: column,
                height: texts,
            };
            self.theme.place_field(text, area, look, Inside::Text);
        }
        line(self.message, left, message, right - left, s(MESSAGE));
        let version = self.theme.text_width(&self.labels.version) + s(4);
        line(self.note, left, note, right - left - version, s(NAME));
        line(self.version, right - version, note, version, s(NAME));

        let l = &self.labels;
        let alone = ButtonLook::Choice {
            first: true,
            last: true,
        };
        let place_button = |button, x, width, look| {
            let area = Area {
                x,
                y: buttons,
                width,
                height: s(LINE),
            };
            self.theme.place_button(button, area, look);
        };
        let mut x = left;
        for (button, text, look) in [
            (self.paste, l.paste, PASTE),
            (self.remove_marks, l.remove_marks, alone),
            (self.upper, l.upper, alone),
            (self.lower, l.lower, alone),
        ] {
            let width = self.theme.width(text, look);
            place_button(button, x, width, look);
            // What changes letters belongs together.
            x += width
                + if button == self.paste {
                    s(BETWEEN)
                } else {
                    s(GAP)
                };
        }
        let width = self.theme.width(l.copy, COPY);
        place_button(self.copy, right - width, width, COPY);
    }

    /// The window moved to a screen with another DPI, or its scale changed.
    fn dpi_changed(&mut self) {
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
        let old = i32::try_from(self.theme.font.dpi()).unwrap_or(96).max(1);
        let new = i32::try_from(dpi).unwrap_or(96);
        let mut rect = RECT::default();
        // SAFETY: `rect` is valid for writes.
        unsafe { GetWindowRect(self.window, &mut rect) };
        // The old font is deleted only after no control uses it.
        let _old = self.theme.use_dpi(dpi);
        self.apply_font();
        // As large for the eye as the user made it; maximized, Windows decides.
        // SAFETY: valid window.
        if unsafe { IsZoomed(self.window) } == 0 {
            place(
                self.window,
                Area {
                    x: rect.left,
                    y: rect.top,
                    width: (rect.right - rect.left) * new / old,
                    height: (rect.bottom - rect.top) * new / old,
                },
            );
        }
        self.layout();
    }

    /// Remembers where the keyboard is, or puts it back.
    fn activated(&mut self, active: bool) {
        // SAFETY: no arguments.
        let focus = unsafe { GetFocus() };
        if !active && self.controls().any(|w| w == focus) {
            self.last_focus = focus;
        }
    }
}

impl Drop for TextToolsWindow {
    fn drop(&mut self) {
        // SAFETY: created by `open` on this thread; children go with it, and the fonts are
        // deleted afterwards. When Windows destroyed it already, the call only fails.
        unsafe { DestroyWindow(self.window) };
    }
}

/// Runs `f` on the window; nothing happens while it is busy or gone.
fn with_window(f: impl FnOnce(&mut TextToolsWindow)) {
    let _gone = WINDOW.try_with(|cell| {
        if let Ok(mut guard) = cell.try_borrow_mut()
            && let Some(window) = guard.as_mut()
        {
            f(window);
        }
    });
}

/// Makes the window visible, in front, with the keyboard where it was.
///
/// WHY not inside [`with_window`]: Windows sends messages meanwhile that need the state, such as
/// the new size of a window that was minimized.
fn raise() {
    let mut handles = None;
    with_window(|w| handles = w.shows.then_some((w.window, w.last_focus)));
    let Some((window, focus)) = handles else {
        return;
    };
    // SAFETY: valid windows of this thread.
    unsafe {
        let command = if IsIconic(window) != 0 {
            SW_RESTORE
        } else {
            SW_SHOW
        };
        ShowWindow(window, command);
        SetForegroundWindow(window);
        SetFocus(focus);
    }
}

fn post(window: HWND, message: u32, wparam: WPARAM) {
    // SAFETY: plain values.
    unsafe { PostMessageW(window, message, wparam, 0) };
}

/// Longest way a word is followed by [`word_break`]: more than fits into a line.
const MAX_WORD: usize = 2_000;

/// Where words begin and end in the two boxes. `units`: the text the box looks at.
///
/// WHY not the procedure of Windows: in a long text without blanks (data copied by mistake) it
/// goes back to the beginning for every line, and 1 million characters keep the window busy
/// for more than half a minute.
fn word_place(units: &[u16], current: usize, code: i32) -> usize {
    let is_blank = |i: usize| {
        units
            .get(i)
            .is_none_or(|u| matches!(*u, 0x09 | 0x0A | 0x0D | 0x20))
    };
    let current = current.min(units.len());
    match code {
        WB_ISDELIMITER => usize::from(is_blank(current)),
        // The beginning of the word at or before the place.
        WB_LEFT => {
            let first = current.saturating_sub(MAX_WORD);
            let word = (first..current).rev().find(|i| !is_blank(*i));
            let word = word.unwrap_or(first);
            let blank = (first..word).rev().find(|i| is_blank(*i));
            blank.map_or(first, |b| b + 1)
        }
        // The beginning of the next one.
        _ => {
            let last = units.len().min(current + MAX_WORD);
            let blank = (current..last).find(|i| is_blank(*i)).unwrap_or(last);
            (blank..last).find(|i| !is_blank(*i)).unwrap_or(last)
        }
    }
}

/// [`word_place`] as Windows calls it.
unsafe extern "system" fn word_break(text: *mut u16, current: i32, count: i32, code: i32) -> i32 {
    let size = |n: i32| usize::try_from(n).unwrap_or(0);
    if text.is_null() {
        return 0;
    }
    // SAFETY: the box passes its own text with the number of its units, valid during the call.
    let units = unsafe { &*slice_from_raw_parts(text.cast_const(), size(count)) };
    let place = word_place(units, size(current), code);
    i32::try_from(place).unwrap_or(count)
}

/// The user pressed the button (`replace`: in place of the whole text) or Ctrl+V, or chose the
/// entry of the menu (at the cursor, as the box itself would).
fn paste(source: HWND, replace: bool) {
    pasted(source, clipboard::read(source, MAX_CHARS), replace);
}

/// Puts a text from the clipboard into the source text, or says why there is none.
fn pasted(source: HWND, text: Result<String, ClipboardProblem>, replace: bool) {
    match text {
        Ok(text) => {
            IS_PASTED.set(true);
            if replace {
                send(source, EM_SETSEL, 0, -1);
            }
            // 1: the user can undo it. The box reports the change (`EN_CHANGE`).
            let text = wide(&with_windows_line_ends(&text));
            send_units(source, EM_REPLACESEL, 1, &text);
        }
        Err(why) => with_window(|w| w.used(TextToolsInput::NotPasted(why))),
    }
}

/// Sends a message carrying a NUL-terminated text.
fn send_units(window: HWND, message: u32, wparam: WPARAM, text: &[u16]) {
    debug_assert_eq!(text.last(), Some(&0));
    send(window, message, wparam, text.as_ptr() as LPARAM);
}

/// Procedure in front of the one of the source text: OKey reads the clipboard itself, to
/// refuse a text that is too long and to know that it was pasted.
unsafe extern "system" fn source_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    if message == WM_PASTE {
        paste(window, false);
        return 0;
    }
    // SAFETY: the next procedure with the arguments received.
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

/// Whether Enter presses this control.
fn is_push_button(window: HWND, control: HWND) -> bool {
    [ID_PASTE, ID_COPY].into_iter().any(|id| {
        // SAFETY: plain values.
        control == unsafe { GetDlgItem(window, i32::try_from(id).unwrap_or(0)) }
    })
}

fn is_down(key: u16) -> bool {
    // SAFETY: plain value.
    (unsafe { GetKeyState(i32::from(key)) }) < 0
}

/// Keys the boxes for long texts would keep or take the wrong way.
fn translated(window: HWND, message: &MSG) -> bool {
    if message.message == WM_KEYDOWN {
        let key = u16::try_from(message.wParam).unwrap_or(0);
        let (ctrl, alt) = (is_down(VK_CONTROL), is_down(VK_MENU));
        let boxes = [ID_SOURCE, ID_RESULT];
        let is_box = boxes.iter().any(|id| {
            // SAFETY: plain values.
            message.hwnd == unsafe { GetDlgItem(window, i32::try_from(*id).unwrap_or(0)) }
        });
        match key {
            // A box would close the window, and the text would be gone.
            VK_ESCAPE => return true,
            // WHY here: Windows only does it when it moved the keyboard to the button itself.
            VK_RETURN if is_push_button(window, message.hwnd) => {
                send(message.hwnd, BM_CLICK, 0, 0);
                return true;
            }
            VK_TAB if is_box && !ctrl => {
                let back = i32::from(is_down(VK_SHIFT));
                // SAFETY: windows of this thread.
                unsafe { SetFocus(GetNextDlgTabItem(window, message.hwnd, back)) };
                return true;
            }
            // `A`: not every version of the box selects everything by itself.
            0x41 if is_box && ctrl && !alt => {
                send(message.hwnd, EM_SETSEL, 0, -1);
                return true;
            }
            _ => {}
        }
    }
    // SAFETY: valid message; a stale window only yields false.
    unsafe { IsDialogMessageW(window, message) != 0 }
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_COMMAND => {
            let (id, code) = (wparam & 0xFFFF, (wparam >> 16) & 0xFFFF);
            if id == ID_SOURCE {
                if u32::try_from(code) == Ok(EN_CHANGE) && !IS_CHANGED.replace(true) {
                    post(window, WM_OKEY_CHANGED, 0);
                }
            } else if code == 0 {
                post(window, WM_OKEY_USED, id);
            }
            return 0;
        }
        WM_OKEY_CHANGED => {
            IS_CHANGED.set(false);
            let pasted = IS_PASTED.replace(false);
            with_window(|w| w.source_changed(pasted));
            return 0;
        }
        WM_OKEY_USED => {
            if wparam == ID_PASTE {
                let mut source = null_mut();
                with_window(|w| source = w.source);
                paste(source, true);
            } else {
                with_window(|w| w.pressed(wparam));
            }
            return 0;
        }
        WM_OKEY_SHOW => {
            raise();
            return 0;
        }
        WM_ERASEBKGND if theme::draws_ground(window, wparam) => return 1,
        WM_LBUTTONDOWN if theme::frame_clicked(window, lparam) => return 0,
        WM_NOTIFY => return theme::paints(window, lparam).unwrap_or(0),
        WM_CTLCOLORSTATIC => {
            if let Some(brush) = theme::colors_text(window, wparam, lparam) {
                return brush;
            }
        }
        WM_SIZE => {
            // Minimized there is no room; the places are kept for later.
            if u32::try_from(wparam) != Ok(SIZE_MINIMIZED) {
                with_window(|w| w.layout());
            }
            return 0;
        }
        WM_ACTIVATE => with_window(|w| w.activated(wparam & 0xFFFF != 0)),
        WM_SETFOCUS => {
            let mut focus = null_mut();
            with_window(|w| focus = w.last_focus);
            // SAFETY: control of this window, or none.
            unsafe { SetFocus(focus) };
            return 0;
        }
        WM_DPICHANGED => {
            // WHY: the rectangle Windows suggests comes as a pointer, which another program
            // could forge; OKey computes its own size instead.
            with_window(TextToolsWindow::dpi_changed);
            return 0;
        }
        WM_DESTROY => {
            // SAFETY: plain value.
            unsafe { PostQuitMessage(0) };
            return 0;
        }
        _ => {}
    }
    // SAFETY: default handling with the arguments received.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

/// Shows the window until the user closes it. When one is open already, that one comes to the
/// front instead. Returns the exit code of the process.
pub(super) fn run(version: &str) -> i32 {
    let exe_dir = system::exe_dir();
    let data = data_dir(exe_dir.as_deref(), is_portable(exe_dir.as_deref()));
    let language = FileStore::new(DiskOps, data).language();
    run_with(LOCK_NAME, language, version, true)
}

/// `shows`: `false` in tests, where nothing may appear on the screen.
fn run_with(lock: &str, language: UiLanguage, version: &str, shows: bool) -> i32 {
    let mut gate = NamedMutexGate::new(lock, CLASS);
    let launch = decide_launch(&mut gate);
    if launch == Launch::Stuck {
        tell(TextKey::TextToolsNotOpened);
    }
    if launch != Launch::Run {
        return i32::from(launch == Launch::Stuck);
    }
    // Like the other windows of OKey: it types into them itself.
    // SAFETY: plain value; 0 is this thread, which has created no window yet.
    unsafe { ImmDisableIME(0) };
    let Some(mut window) = TextToolsWindow::open(language, version) else {
        return 1;
    };
    let handle = window.window;
    window.shows = shows;
    WINDOW.set(Some(window));
    raise();
    let mut message = MSG::default();
    // SAFETY: `message` is valid for writes; standard loop of this thread.
    while unsafe { GetMessageW(&mut message, null_mut(), 0, 0) } > 0 {
        if translated(handle, &message) {
            continue;
        }
        // SAFETY: standard dispatch of the message read above.
        unsafe {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    let _closed = WINDOW.take();
    0
}

#[cfg(test)]
#[path = "text_tools_window_tests.rs"]
mod tests;
