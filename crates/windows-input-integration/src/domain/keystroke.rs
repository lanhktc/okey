//! `KeyStroke` — a key event after the anti-corruption layer (no OS key codes).

use std::fmt;

use typing_engine::KeyInput;

/// Whether the key went down or up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyDirection {
    /// Pressed (including auto-repeat).
    Down,
    /// Released.
    Up,
}

/// A modifier key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ModifierKey {
    /// Ctrl (left or right).
    Ctrl,
    /// Shift (left or right).
    Shift,
    /// Alt (left or right).
    Alt,
    /// Windows key.
    Win,
}

/// Set of modifier keys currently held.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Modifiers {
    /// Ctrl held.
    pub ctrl: bool,
    /// Shift held.
    pub shift: bool,
    /// Alt held.
    pub alt: bool,
    /// Windows key held.
    pub win: bool,
}

impl Modifiers {
    /// No modifier.
    pub const NONE: Self = Self {
        ctrl: false,
        shift: false,
        alt: false,
        win: false,
    };

    /// Whether no modifier is held.
    pub fn is_empty(self) -> bool {
        self == Self::NONE
    }

    /// Whether Ctrl, Alt or Win is held (an application shortcut).
    pub fn has_command_modifier(self) -> bool {
        self.ctrl || self.alt || self.win
    }

    /// Whether the given modifier is held.
    pub fn contains(self, key: ModifierKey) -> bool {
        match key {
            ModifierKey::Ctrl => self.ctrl,
            ModifierKey::Shift => self.shift,
            ModifierKey::Alt => self.alt,
            ModifierKey::Win => self.win,
        }
    }

    /// Copy with the given modifier set or cleared.
    #[must_use]
    pub fn with(self, key: ModifierKey, held: bool) -> Self {
        let mut out = self;
        match key {
            ModifierKey::Ctrl => out.ctrl = held,
            ModifierKey::Shift => out.shift = held,
            ModifierKey::Alt => out.alt = held,
            ModifierKey::Win => out.win = held,
        }
        out
    }

    /// Number of modifiers held.
    pub fn count(self) -> usize {
        [self.ctrl, self.shift, self.alt, self.win]
            .iter()
            .filter(|held| **held)
            .count()
    }
}

/// A key that moves the caret or edits around it without typing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NavKey {
    /// Left arrow.
    Left,
    /// Right arrow.
    Right,
    /// Up arrow.
    Up,
    /// Down arrow.
    Down,
    /// Home.
    Home,
    /// End.
    End,
    /// Page Up.
    PageUp,
    /// Page Down.
    PageDown,
    /// Delete (forward delete).
    Delete,
    /// Escape.
    Escape,
}

/// What kind of key it is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum KeyKind {
    /// A printable character (letter, digit, punctuation) as produced by the layout.
    Char(KeyInput),
    /// Backspace.
    Backspace,
    /// Space, Enter (`\n`) or Tab (`\t`).
    Boundary(char),
    /// Caret movement / Delete / Escape.
    Navigation(NavKey),
    /// A modifier key itself.
    Modifier(ModifierKey),
    /// Function key F1–F24.
    Function(u8),
    /// Any other key (Insert, media keys…).
    Other,
}

impl fmt::Debug for KeyKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // WHY: never print the typed character.
        match self {
            KeyKind::Char(_) => f.write_str("Char(..)"),
            KeyKind::Backspace => f.write_str("Backspace"),
            KeyKind::Boundary(_) => f.write_str("Boundary(..)"),
            KeyKind::Navigation(key) => write!(f, "Navigation({key:?})"),
            KeyKind::Modifier(key) => write!(f, "Modifier({key:?})"),
            KeyKind::Function(n) => write!(f, "Function({n})"),
            KeyKind::Other => f.write_str("Other"),
        }
    }
}

/// One key event in domain terms. The character, if any, must not outlive the processing of
/// the key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyStroke {
    /// Kind of key.
    pub kind: KeyKind,
    /// Modifiers held when the event happened (excluding the key itself when it is a modifier).
    pub modifiers: Modifiers,
    /// Down or up.
    pub direction: KeyDirection,
    /// The event was sent by OKey itself.
    pub injected_by_okey: bool,
}

impl KeyStroke {
    /// A key-down event without modifiers, not injected by OKey.
    pub fn down(kind: KeyKind) -> Self {
        Self {
            kind,
            modifiers: Modifiers::NONE,
            direction: KeyDirection::Down,
            injected_by_okey: false,
        }
    }

    /// A key-up event without modifiers, not injected by OKey.
    pub fn up(kind: KeyKind) -> Self {
        Self {
            kind,
            modifiers: Modifiers::NONE,
            direction: KeyDirection::Up,
            injected_by_okey: false,
        }
    }

    /// Copy with the given modifiers.
    #[must_use]
    pub fn with_modifiers(self, modifiers: Modifiers) -> Self {
        Self { modifiers, ..self }
    }

    /// Copy marked as injected by OKey.
    #[must_use]
    pub fn injected(self) -> Self {
        Self {
            injected_by_okey: true,
            ..self
        }
    }

    /// Whether this is a key-down event.
    pub fn is_down(&self) -> bool {
        self.direction == KeyDirection::Down
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_never_shows_the_character() {
        let key = KeyStroke::down(KeyKind::Char(KeyInput::new('q').unwrap()));
        let text = format!("{key:?}");
        assert!(!text.contains('q'), "{text}");
        assert!(format!("{:?}", KeyKind::Boundary('\t')).contains(".."));
    }

    #[test]
    fn modifiers_helpers() {
        let m = Modifiers::NONE
            .with(ModifierKey::Ctrl, true)
            .with(ModifierKey::Shift, true);
        assert!(m.contains(ModifierKey::Ctrl) && m.contains(ModifierKey::Shift));
        assert!(!m.contains(ModifierKey::Alt) && !m.contains(ModifierKey::Win));
        assert_eq!(m.count(), 2);
        assert!(m.has_command_modifier());
        assert!(
            !Modifiers::NONE
                .with(ModifierKey::Shift, true)
                .has_command_modifier()
        );
        assert!(Modifiers::NONE.is_empty());
        assert!(
            m.with(ModifierKey::Ctrl, false)
                .with(ModifierKey::Shift, false)
                .is_empty()
        );
        assert!(
            Modifiers::NONE
                .with(ModifierKey::Win, true)
                .with(ModifierKey::Alt, true)
                .has_command_modifier()
        );
    }

    #[test]
    fn constructors() {
        let k = KeyStroke::up(KeyKind::Backspace).with_modifiers(Modifiers {
            alt: true,
            ..Modifiers::NONE
        });
        assert!(!k.is_down());
        assert!(k.modifiers.alt);
        assert!(KeyStroke::down(KeyKind::Other).injected().injected_by_okey);
        for kind in [
            KeyKind::Navigation(NavKey::End),
            KeyKind::Modifier(ModifierKey::Win),
            KeyKind::Function(5),
            KeyKind::Other,
            KeyKind::Backspace,
        ] {
            assert!(!format!("{kind:?}").is_empty());
        }
    }
}
