//! The icon in the notification area, its menu and its notifications.

use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_INFO, NIIF_NOSOUND,
    NIIF_RESPECT_QUIET_TIME, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION, NOTIFYICON_VERSION_4,
    NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CheckMenuRadioItem, CreatePopupMenu, DestroyMenu, HMENU, MF_BYCOMMAND, MF_CHECKED,
    MF_POPUP, MF_SEPARATOR, MF_STRING, PostMessageW, SM_CXSMICON, SetForegroundWindow,
    TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, WM_NULL,
};

use super::icon::Icon;
use super::wide;
use crate::application::menu::{Mark, MenuCommand, MenuEntry};
use crate::application::shell::TrayView;

/// Identifier of the only icon.
const ICON_ID: u32 = 1;

/// Copies `text` into a fixed field, cut to fit, NUL-terminated.
fn copy_text(field: &mut [u16], text: &str) {
    let room = field.len().saturating_sub(1);
    let mut used = 0;
    let fitting = text
        .chars()
        .take_while(|c| {
            used += c.len_utf16();
            used <= room
        })
        .collect::<String>();
    for (slot, unit) in field
        .iter_mut()
        .zip(fitting.encode_utf16().chain(std::iter::repeat(0)))
    {
        *slot = unit;
    }
}

/// `Shell_NotifyIconW`, replaceable in tests.
pub(super) type NotifyIcon = fn(u32, &NOTIFYICONDATAW) -> bool;

/// The notification area of Windows.
pub(super) fn notification_area(message: u32, data: &NOTIFYICONDATAW) -> bool {
    // SAFETY: `data` is a complete structure with `cbSize` set, read during the call.
    unsafe { Shell_NotifyIconW(message, data) != 0 }
}

/// The tray icon of a window.
pub(super) struct Tray {
    window: HWND,
    message: u32,
    send: NotifyIcon,
    /// Notifications waiting for the icon to appear.
    waiting: Vec<(String, String, u32)>,
    added: bool,
    shown: Option<(TrayView, u32)>,
    icon: Option<Icon>,
}

impl Tray {
    /// An icon sending `message` to `window`.
    pub(super) fn new(window: HWND, message: u32, send: NotifyIcon) -> Self {
        Self {
            window,
            message,
            send,
            waiting: Vec::new(),
            added: false,
            shown: None,
            icon: None,
        }
    }

    /// Whether the icon is there. At sign-in Explorer may not be ready to take it yet.
    pub(super) fn is_added(&self) -> bool {
        self.added
    }

    fn data(&self) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: u32::try_from(size_of::<NOTIFYICONDATAW>()).unwrap_or(0),
            hWnd: self.window,
            uID: ICON_ID,
            ..NOTIFYICONDATAW::default()
        }
    }

    /// Shows `view`, only talking to Windows when something changed.
    pub(super) fn show(&mut self, view: TrayView) {
        // SAFETY: plain values; an invalid window yields 0, handled below.
        let size =
            unsafe { GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForWindow(self.window).max(96)) };
        let size = u32::try_from(size).unwrap_or(16).max(16);
        if self
            .shown
            .as_ref()
            .is_some_and(|(v, s)| *v == view && *s == size)
            && self.added
        {
            return;
        }
        let icon = Icon::draw(view.icon, size);
        self.shown = Some((view, size));
        // The previous icon is destroyed only after Windows got the new one.
        let _previous = std::mem::replace(&mut self.icon, icon);
        self.publish();
    }

    fn publish(&mut self) {
        let Some((view, _)) = &self.shown else {
            return;
        };
        let mut data = self.data();
        data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
        data.uCallbackMessage = self.message;
        data.hIcon = self.icon.as_ref().map_or(null_mut(), Icon::handle);
        copy_text(&mut data.szTip, &view.tooltip);
        if self.added && (self.send)(NIM_MODIFY, &data) {
            return;
        }
        // WHY: adding fails when the icon is still there ("TaskbarCreated" is also sent when the
        // screen scale changes); changing it is then what is needed.
        self.added = (self.send)(NIM_ADD, &data) || (self.send)(NIM_MODIFY, &data);
        if self.added {
            data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            (self.send)(NIM_SETVERSION, &data);
            for (title, message, more) in std::mem::take(&mut self.waiting) {
                self.show_message(&title, &message, more);
            }
        }
    }

    /// Explorer restarted: the icon is gone and must be added again.
    pub(super) fn add_again(&mut self) {
        self.added = false;
        self.publish();
    }

    /// Shows a notification; it never takes the focus and respects quiet hours.
    pub(super) fn notify(&mut self, title: &str, message: &str) {
        self.show_message(title, message, 0);
    }

    /// The same without the sound of Windows: the caller plays one.
    pub(super) fn notify_quietly(&mut self, title: &str, message: &str) {
        self.show_message(title, message, NIIF_NOSOUND);
    }

    fn show_message(&mut self, title: &str, message: &str, more: u32) {
        if !self.added {
            self.waiting
                .push((title.to_owned(), message.to_owned(), more));
            return;
        }
        let mut data = self.data();
        data.uFlags = NIF_INFO;
        data.dwInfoFlags = NIIF_INFO | NIIF_RESPECT_QUIET_TIME | more;
        copy_text(&mut data.szInfoTitle, title);
        copy_text(&mut data.szInfo, message);
        (self.send)(NIM_MODIFY, &data);
    }

    /// Removes the icon.
    pub(super) fn remove(&mut self) {
        if std::mem::take(&mut self.added) {
            (self.send)(NIM_DELETE, &self.data());
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.remove();
    }
}

/// A native menu; destroyed with its submenus on drop.
struct Menu(HMENU);

impl Drop for Menu {
    fn drop(&mut self) {
        // SAFETY: created by `build`, not attached to a parent menu, destroyed once.
        unsafe { DestroyMenu(self.0) };
    }
}

/// Builds the native menu; entry `n` (counting from 1) stands for `commands[n - 1]`.
fn build(entries: &[MenuEntry], commands: &mut Vec<MenuCommand>) -> Option<Menu> {
    // SAFETY: no arguments; null is handled.
    let handle = unsafe { CreatePopupMenu() };
    if handle.is_null() {
        return None;
    }
    let menu = Menu(handle);
    for entry in entries {
        match entry {
            MenuEntry::Separator => {
                // SAFETY: valid menu; a separator has no text.
                unsafe { AppendMenuW(menu.0, MF_SEPARATOR, 0, null()) };
            }
            MenuEntry::Submenu { label, entries } => {
                let submenu = build(entries, commands)?;
                let label = wide(label);
                // SAFETY: valid menus and a NUL-terminated label that outlives the call.
                let ok = unsafe {
                    AppendMenuW(
                        menu.0,
                        MF_POPUP | MF_STRING,
                        submenu.0 as usize,
                        label.as_ptr(),
                    )
                };
                if ok != 0 {
                    // Now owned by the parent menu.
                    std::mem::forget(submenu);
                }
            }
            MenuEntry::Item {
                label,
                mark,
                command,
            } => {
                commands.push(*command);
                let id = u32::try_from(commands.len()).ok()?;
                let checked = matches!(mark, Mark::Check(true) | Mark::Radio(true));
                let flags = MF_STRING | if checked { MF_CHECKED } else { 0 };
                let label = wide(label);
                // SAFETY: valid menu and a NUL-terminated label that outlives the call.
                unsafe {
                    AppendMenuW(menu.0, flags, id as usize, label.as_ptr());
                    if *mark == Mark::Radio(true) {
                        CheckMenuRadioItem(menu.0, id, id, id, MF_BYCOMMAND);
                    }
                }
            }
        }
    }
    Some(menu)
}

/// Shows `entries` at a screen position and waits for a choice. Input events keep being
/// handled meanwhile. The caller must not hold the host state.
pub(super) fn choose_from_menu(
    window: HWND,
    (x, y): (i32, i32),
    entries: &[MenuEntry],
) -> Option<MenuCommand> {
    let mut commands = Vec::new();
    let menu = build(entries, &mut commands)?;
    // SAFETY: valid menu and window of this thread. The window must be in the foreground for
    // the menu to close when the user clicks elsewhere; the empty message afterwards is the
    // documented companion of that call.
    let id = unsafe {
        SetForegroundWindow(window);
        let id = TrackPopupMenu(
            menu.0,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
            x,
            y,
            0,
            window,
            null(),
        );
        PostMessageW(window, WM_NULL, 0, 0);
        id
    };
    let index = usize::try_from(id).ok()?.checked_sub(1)?;
    commands.get(index).copied()
}

#[cfg(test)]
mod tests {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetMenuItemCount, GetMenuState, MF_CHECKED as CHECKED,
    };

    use std::cell::RefCell;

    use super::*;
    use crate::application::menu::tray_menu;
    use crate::domain::language::UiLanguage;
    use crate::domain::settings::UserSettings;
    use crate::domain::tray::{TaskbarTheme, TrayGlyph, TrayIcon};
    use typing_engine::InputMode;

    #[test]
    fn long_texts_are_cut_without_splitting_a_character() {
        let mut field = [7_u16; 5];
        copy_text(&mut field, "ab😀😀");
        assert_eq!(field[..2], [97, 98]);
        assert_eq!(field[4], 0);
        assert_eq!(
            String::from_utf16(&field[..4]).unwrap(),
            "ab😀",
            "one whole emoji fits"
        );
        copy_text(&mut field, "x");
        assert_eq!(field, [120, 0, 0, 0, 0]);
    }

    #[test]
    fn the_native_menu_has_the_same_entries_and_marks() {
        let entries = tray_menu(
            &UserSettings::default(),
            true,
            InputMode::English,
            true,
            UiLanguage::Vietnamese,
        );
        let mut commands = Vec::new();
        let menu = build(&entries, &mut commands).unwrap();
        // SAFETY: valid menu built above.
        let count = unsafe { GetMenuItemCount(menu.0) };
        assert_eq!(usize::try_from(count).unwrap(), entries.len());
        let checked = |command| {
            let id = commands.iter().position(|c| *c == command).unwrap() + 1;
            // SAFETY: valid menu built above.
            let state = unsafe { GetMenuState(menu.0, id.try_into().unwrap(), MF_BYCOMMAND) };
            state & CHECKED != 0
        };
        assert!(checked(MenuCommand::SetMode(InputMode::English)));
        assert!(!checked(MenuCommand::SetMode(InputMode::Vietnamese)));
        assert!(checked(MenuCommand::SetSpellCheck(false)));
        assert!(!checked(MenuCommand::Exit));
    }

    thread_local! {
        /// What a fake Explorer was asked, and the messages it refuses.
        static EXPLORER: RefCell<(Vec<u32>, Vec<u32>)> = const { RefCell::new((Vec::new(), Vec::new())) };
    }

    fn explorer(message: u32, _data: &NOTIFYICONDATAW) -> bool {
        EXPLORER.with(|e| {
            let mut e = e.borrow_mut();
            e.0.push(message);
            !e.1.contains(&message)
        })
    }

    fn refuse(messages: &[u32]) {
        EXPLORER.with(|e| e.borrow_mut().1 = messages.to_vec());
    }

    fn asked() -> Vec<u32> {
        EXPLORER.with(|e| std::mem::take(&mut e.borrow_mut().0))
    }

    fn view(glyph: TrayGlyph) -> TrayView {
        TrayView {
            icon: TrayIcon {
                glyph,
                theme: TaskbarTheme::Dark,
            },
            tooltip: String::from("OKey"),
        }
    }

    #[test]
    fn the_icon_is_added_once_changed_when_needed_and_removed_once() {
        let mut tray = Tray::new(null_mut(), 1, explorer);
        tray.show(view(TrayGlyph::Vietnamese));
        assert_eq!(asked(), [NIM_ADD, NIM_SETVERSION]);
        tray.show(view(TrayGlyph::Vietnamese));
        assert!(asked().is_empty(), "nothing changed");
        tray.show(view(TrayGlyph::English));
        assert_eq!(asked(), [NIM_MODIFY]);
        tray.remove();
        drop(tray);
        assert_eq!(asked(), [NIM_DELETE]);
    }

    #[test]
    fn after_explorer_restarted_the_icon_is_added_again() {
        let mut tray = Tray::new(null_mut(), 1, explorer);
        tray.show(view(TrayGlyph::Vietnamese));
        asked();
        tray.add_again();
        assert_eq!(asked(), [NIM_ADD, NIM_SETVERSION]);
        // The same message without a restart (screen scale): the icon is still there.
        refuse(&[NIM_ADD]);
        tray.add_again();
        assert_eq!(asked(), [NIM_ADD, NIM_MODIFY, NIM_SETVERSION]);
        tray.show(view(TrayGlyph::English));
        assert_eq!(asked(), [NIM_MODIFY], "still follows the mode");
    }

    #[test]
    fn while_explorer_is_not_ready_the_icon_and_the_notifications_wait() {
        refuse(&[NIM_ADD, NIM_MODIFY]);
        let mut tray = Tray::new(null_mut(), 1, explorer);
        tray.show(view(TrayGlyph::Vietnamese));
        tray.notify("OKey", "message");
        assert!(!tray.is_added());
        asked();
        refuse(&[]);
        tray.show(view(TrayGlyph::Vietnamese));
        assert!(tray.is_added());
        assert_eq!(asked(), [NIM_ADD, NIM_SETVERSION, NIM_MODIFY]);
    }
}
