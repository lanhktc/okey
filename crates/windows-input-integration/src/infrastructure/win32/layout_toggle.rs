//! Windows keyboard-layout switching hotkeys (read-only) → warning when the toggle chord
//! collides with them.

use std::ptr::null_mut;

use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayoutList;

use crate::domain::chord::{LayoutHotkey, ToggleChord, conflicts_with_layout_hotkeys};

/// Meaning of a `Keyboard Layout\Toggle` value.
pub fn parse_hotkey(value: &str) -> LayoutHotkey {
    match value.trim() {
        "1" => LayoutHotkey::AltShift,
        "2" => LayoutHotkey::CtrlShift,
        "3" | "" => LayoutHotkey::None,
        _ => LayoutHotkey::Other,
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn read_toggle_value(name: &str) -> Option<String> {
    let subkey = wide("Keyboard Layout\\Toggle");
    let value = wide(name);
    let mut buf = [0_u16; 16];
    let mut bytes = u32::try_from(size_of_val(&buf)).ok()?;
    // SAFETY: strings are NUL-terminated; `buf` is valid for `bytes` bytes.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            buf.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if status != 0 {
        return None;
    }
    let units = usize::try_from(bytes / 2).ok()?;
    let text = String::from_utf16_lossy(buf.get(..units)?);
    Some(text.trim_end_matches('\0').to_owned())
}

/// Whether the toggle chord collides with the Windows layout-switching hotkeys on this
/// machine (shown by desktop-shell before saving).
pub fn layout_toggle_conflict(chord: ToggleChord) -> bool {
    let hotkeys: Vec<LayoutHotkey> = ["Hotkey", "Language Hotkey", "Layout Hotkey"]
        .iter()
        .filter_map(|n| read_toggle_value(n))
        .map(|v| parse_hotkey(&v))
        .collect();
    // SAFETY: size query with a null buffer of length 0.
    let layouts = unsafe { GetKeyboardLayoutList(0, null_mut()) };
    conflicts_with_layout_hotkeys(chord, &hotkeys, usize::try_from(layouts).unwrap_or(0))
}
