//! The keys that put the floating button and the widget away and bring them back.

use windows_input_integration::domain::chord::{ChordKey, Shortcut, ToggleChord};
use windows_input_integration::domain::keystroke::Modifiers;

/// Ctrl+Alt+H, in every application. The interface strings name it too.
///
/// AI-DLC: unit=desktop-shell story=US-desktop-shell-hide-hotkey
pub const HIDE_HOTKEY: Shortcut = Shortcut {
    modifiers: Modifiers {
        ctrl: true,
        alt: true,
        ..Modifiers::NONE
    },
    key: Some(ChordKey::Letter('H')),
};

/// Whether `chord`, which switches between Vietnamese and English, uses the same keys.
pub fn is_hide_hotkey(chord: ToggleChord) -> bool {
    chord.shortcut() == HIDE_HOTKEY
}
