//! Published-language input types: key input, input signal, field context.
//!
//! These types carry keystroke content, so their `Debug` output never shows it.

use std::fmt;

/// A printable character typed by the user, already translated by the integration layer.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct KeyInput(char);

impl KeyInput {
    /// Builds a key input; returns `None` for control characters, which the integration
    /// layer must translate into [`InputSignal::Backspace`], [`InputSignal::WordBoundary`] or
    /// [`InputSignal::Reset`] instead.
    pub fn new(c: char) -> Option<Self> {
        if c.is_control() { None } else { Some(Self(c)) }
    }

    /// The typed character.
    pub fn char(self) -> char {
        self.0
    }

    /// Whether the character is an uppercase letter.
    pub fn is_upper(self) -> bool {
        self.0.is_uppercase()
    }
}

impl fmt::Debug for KeyInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("KeyInput(..)")
    }
}

/// Why the composing word is dropped without editing (closed set).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResetReason {
    /// Focus moved to another window or field.
    WindowChanged,
    /// The caret moved (arrow keys, Home/End…).
    CaretMoved,
    /// A mouse click.
    MouseClick,
    /// Vietnamese / English mode switched.
    ModeChanged,
    /// Options changed.
    OptionsChanged,
}

/// One input signal (tín hiệu vào).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum InputSignal {
    /// A printable character. Boundary characters (space, punctuation) are treated as
    /// [`InputSignal::WordBoundary`].
    Char(KeyInput),
    /// Backspace.
    Backspace,
    /// A character that ends the word (space, Enter `\n`, Tab `\t`, punctuation).
    WordBoundary(char),
    /// Drop the composing word without editing.
    Reset(ResetReason),
}

impl fmt::Debug for InputSignal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InputSignal::Char(_) => f.write_str("Char(..)"),
            InputSignal::Backspace => f.write_str("Backspace"),
            InputSignal::WordBoundary(_) => f.write_str("WordBoundary(..)"),
            InputSignal::Reset(reason) => write!(f, "Reset({reason:?})"),
        }
    }
}

/// Context of the focused input field, provided by the integration layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum FieldContext {
    /// Ordinary field.
    #[default]
    Normal,
    /// Password field: every signal passes through and nothing is buffered.
    Password,
    /// Application excluded from auto-capitalization.
    CapitalizationExcluded,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_characters_are_not_key_inputs() {
        assert!(KeyInput::new('\n').is_none());
        assert!(KeyInput::new('\u{8}').is_none());
        let key = KeyInput::new('Á').unwrap();
        assert_eq!(key.char(), 'Á');
        assert!(key.is_upper());
    }

    #[test]
    fn debug_never_shows_typed_content() {
        let key = KeyInput::new('q').unwrap();
        assert_eq!(format!("{key:?}"), "KeyInput(..)");
        assert_eq!(format!("{:?}", InputSignal::Char(key)), "Char(..)");
        assert_eq!(
            format!("{:?}", InputSignal::WordBoundary('!')),
            "WordBoundary(..)"
        );
        assert_eq!(format!("{:?}", InputSignal::Backspace), "Backspace");
        assert_eq!(
            format!("{:?}", InputSignal::Reset(ResetReason::CaretMoved)),
            "Reset(CaretMoved)"
        );
    }
}
