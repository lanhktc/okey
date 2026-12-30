//! Keys that Windows reports to OKey whatever application the user is in. Windows tells OKey
//! about these keys only, and says when another program has them.

use windows_input_integration::domain::chord::{ChordKey, Shortcut};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey,
    UnregisterHotKey, VK_F1,
};

/// Number of the only one in its window.
const ID: i32 = 1;

/// Keys held for a window, which gets `WM_HOTKEY`. Given back on drop.
pub(super) struct Hotkey {
    window: HWND,
}

impl Hotkey {
    /// Asks Windows for `shortcut`. `None`: another program has it.
    pub(super) fn hold(window: HWND, shortcut: Shortcut) -> Option<Self> {
        let (modifiers, key) = keys_of(shortcut)?;
        // Holding the keys down counts once: otherwise everything would come and go.
        // SAFETY: valid window of this thread and plain values.
        let is_held = unsafe { RegisterHotKey(window, ID, modifiers | MOD_NOREPEAT, key) } != 0;
        is_held.then_some(Self { window })
    }
}

impl Drop for Hotkey {
    fn drop(&mut self) {
        // SAFETY: registered by `hold` on this thread. A window that is gone lost it already.
        unsafe { UnregisterHotKey(self.window, ID) };
    }
}

/// What Windows calls these keys. `None` without a key besides the modifiers.
fn keys_of(shortcut: Shortcut) -> Option<(HOT_KEY_MODIFIERS, u32)> {
    let m = shortcut.modifiers;
    let modifiers = [
        (m.ctrl, MOD_CONTROL),
        (m.alt, MOD_ALT),
        (m.shift, MOD_SHIFT),
        (m.win, MOD_WIN),
    ];
    let modifiers = modifiers
        .into_iter()
        .filter(|(is_held, _)| *is_held)
        .fold(0, |all, (_, bit)| all | bit);
    let key = match shortcut.key? {
        // The code of a letter key is its capital letter.
        ChordKey::Letter(letter) => u32::from(letter),
        ChordKey::Function(number) => u32::from(VK_F1) + u32::from(number).checked_sub(1)?,
    };
    Some((modifiers, key))
}

#[cfg(test)]
mod tests {
    use std::ptr::null_mut;

    use windows_input_integration::domain::keystroke::Modifiers;

    use super::*;
    use crate::domain::hide_hotkey::HIDE_HOTKEY;

    #[test]
    fn windows_is_asked_for_the_right_keys() {
        assert_eq!(keys_of(HIDE_HOTKEY), Some((MOD_CONTROL | MOD_ALT, 0x48)));
        let all = Modifiers {
            ctrl: true,
            alt: true,
            shift: true,
            win: true,
        };
        let with = |key| Shortcut {
            modifiers: all,
            key,
        };
        let bits = MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_WIN;
        assert_eq!(
            keys_of(with(Some(ChordKey::Function(24)))),
            Some((bits, 0x87))
        );
        assert_eq!(keys_of(with(Some(ChordKey::Function(0)))), None);
        assert_eq!(keys_of(with(None)), None);
    }

    #[test]
    #[allow(clippy::disallowed_methods, reason = "the keys belong to a thread")]
    fn keys_in_use_are_refused_until_they_are_given_back() {
        // Keys that no keyboard has, for the thread instead of a window: whoever uses this
        // computer notices nothing.
        let odd = Shortcut {
            modifiers: Modifiers {
                shift: true,
                ..HIDE_HOTKEY.modifiers
            },
            key: Some(ChordKey::Function(24)),
        };
        let first = Hotkey::hold(null_mut(), odd);
        assert!(first.is_some());
        let other = std::thread::spawn(move || Hotkey::hold(null_mut(), odd).is_some());
        assert!(!other.join().unwrap(), "taken");
        drop(first);
        let other = std::thread::spawn(move || Hotkey::hold(null_mut(), odd).is_some());
        assert!(other.join().unwrap(), "free again");
    }
}
