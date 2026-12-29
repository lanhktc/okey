//! The menu of a shortcut in the widget.

use std::ptr::null;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, MF_STRING, TPM_NONOTIFY, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, TrackPopupMenu,
};

use super::wide;
use crate::application::widget::ItemAction;
use crate::domain::launcher::ShortcutId;

/// Menu of a shortcut.
pub(super) struct ItemMenu {
    pub(super) id: ShortcutId,
    /// On the shortcut: where it opens from the keyboard.
    pub(super) place: (i32, i32),
    pub(super) entries: Vec<(ItemAction, &'static str)>,
}

/// Shows the menu of a shortcut at a screen position and waits for a choice. The caller must
/// not hold the host.
pub(super) fn choose_action(
    window: HWND,
    (x, y): (i32, i32),
    entries: &[(ItemAction, &'static str)],
) -> Option<ItemAction> {
    // SAFETY: the menu is created, used and destroyed here, on the thread of `window`; the
    // labels are NUL-terminated and outlive the calls that read them.
    let chosen = unsafe {
        let menu = CreatePopupMenu();
        for (i, (_, label)) in entries.iter().enumerate() {
            let label = wide(label);
            AppendMenuW(menu, MF_STRING, i + 1, label.as_ptr());
        }
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
        let chosen = TrackPopupMenu(menu, flags, x, y, 0, window, null());
        DestroyMenu(menu);
        chosen
    };
    let index = usize::try_from(chosen).ok()?.checked_sub(1)?;
    entries.get(index).map(|(action, _)| *action)
}
