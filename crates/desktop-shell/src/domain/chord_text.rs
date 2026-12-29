//! Text form of a toggle chord: `ctrl+shift`, `alt+z`, `ctrl+alt+f9` (settings file) and
//! `Ctrl + Shift` (display). Which chords are acceptable is decided by
//! `windows-input-integration`.

use windows_input_integration::domain::chord::{ChordKey, Shortcut, ToggleChord};
use windows_input_integration::domain::keystroke::Modifiers;

/// Highest function key a chord may use.
const MAX_FUNCTION_KEY: u8 = 24;

/// The ready-made chord with the same keys, or a custom one.
pub fn chord_from_shortcut(shortcut: Shortcut) -> ToggleChord {
    [ToggleChord::CtrlShift, ToggleChord::AltZ]
        .into_iter()
        .find(|c| c.shortcut() == shortcut)
        .unwrap_or(ToggleChord::Custom(shortcut))
}

fn key_name(key: ChordKey) -> String {
    match key {
        ChordKey::Letter(c) => c.to_string(),
        ChordKey::Function(n) => format!("F{n}"),
    }
}

fn parts(shortcut: Shortcut) -> Vec<String> {
    let m = shortcut.modifiers;
    [
        (m.ctrl, "Ctrl"),
        (m.alt, "Alt"),
        (m.shift, "Shift"),
        (m.win, "Win"),
    ]
    .into_iter()
    .filter(|(held, _)| *held)
    .map(|(_, name)| name.to_owned())
    .chain(shortcut.key.map(key_name))
    .collect()
}

/// Label shown to the user, the same in every language: `Ctrl + Shift`.
pub fn chord_label(chord: ToggleChord) -> String {
    parts(chord.shortcut()).join(" + ")
}

/// Form stored in the settings file: `ctrl+shift`.
pub fn chord_to_text(chord: ToggleChord) -> String {
    parts(chord.shortcut()).join("+").to_ascii_lowercase()
}

/// Reads the stored form; `None` when it is not a chord (unknown word, two keys, empty).
pub fn chord_from_text(text: &str) -> Option<ToggleChord> {
    let mut modifiers = Modifiers::NONE;
    let mut key = None;
    for part in text.split('+') {
        let part = part.trim().to_ascii_lowercase();
        match part.as_str() {
            "ctrl" => modifiers.ctrl = true,
            "alt" => modifiers.alt = true,
            "shift" => modifiers.shift = true,
            "win" => modifiers.win = true,
            _ if key.is_some() => return None,
            _ => key = Some(key_from_text(&part)?),
        }
    }
    Some(chord_from_shortcut(Shortcut { modifiers, key }))
}

fn key_from_text(part: &str) -> Option<ChordKey> {
    let mut chars = part.chars();
    let first = chars.next()?;
    if chars.as_str().is_empty() {
        return ChordKey::letter(first);
    }
    let n = part.strip_prefix('f')?.parse::<u8>().ok()?;
    (1..=MAX_FUNCTION_KEY)
        .contains(&n)
        .then_some(ChordKey::Function(n))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_text_round_trips_and_ready_made_chords_are_recognized() {
        for (text, label) in [
            ("ctrl+shift", "Ctrl + Shift"),
            ("alt+z", "Alt + Z"),
            ("ctrl+alt+f9", "Ctrl + Alt + F9"),
            ("ctrl+shift+k", "Ctrl + Shift + K"),
        ] {
            let chord = chord_from_text(text).unwrap();
            assert_eq!(chord_to_text(chord), text);
            assert_eq!(chord_label(chord), label);
        }
        assert_eq!(
            chord_from_text(" Shift + CTRL "),
            Some(ToggleChord::CtrlShift)
        );
        assert_eq!(chord_from_text("z+alt"), Some(ToggleChord::AltZ));
        assert!(matches!(
            chord_from_text("win+z"),
            Some(ToggleChord::Custom(_))
        ));
    }

    #[test]
    fn text_that_is_not_a_chord_is_refused() {
        for text in [
            "", "ctrl+", "ctrl+a+b", "ctrl+f0", "ctrl+f25", "ctrl+đ", "hyper+x", "ctrl+7",
        ] {
            assert_eq!(chord_from_text(text), None, "{text}");
        }
    }
}
