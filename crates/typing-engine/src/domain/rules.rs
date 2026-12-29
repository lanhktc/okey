//! Rule sets of the input methods (Telex, VNI) — the `RuleSet` value object.

use crate::domain::letter::{Mark, Tone};
use crate::domain::options::InputMethod;

/// What a transform key does to the syllable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Put this tone on the syllable.
    SetTone(Tone),
    /// Remove the tone of the syllable.
    RemoveTone,
    /// Add a diacritic to a letter whose base is in `targets`.
    AddMark {
        /// Diacritic to add.
        mark: Mark,
        /// ASCII lowercase bases the diacritic may land on.
        targets: &'static [u8],
    },
    /// Insert a standalone letter (Telex `w` → `ư`).
    InsertLetter {
        /// ASCII lowercase base of the letter.
        base: u8,
        /// Diacritic of the letter.
        mark: Mark,
    },
}

/// Actions bound to one key, in priority order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyRule {
    /// ASCII lowercase key.
    pub key: u8,
    /// Actions, highest priority first.
    pub actions: &'static [Action],
}

/// Mapping of keys to actions for one input method (immutable value object).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuleSet {
    /// Input method this rule set implements.
    pub method: InputMethod,
    /// Key bindings.
    pub keys: &'static [KeyRule],
}

impl RuleSet {
    /// Actions bound to an ASCII lowercase key, empty when the key is a plain letter.
    pub fn actions_for(&self, key: u8) -> &'static [Action] {
        self.keys
            .iter()
            .find(|rule| rule.key == key)
            .map_or(&[], |rule| rule.actions)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: RuleSet = RuleSet {
        method: InputMethod::Telex,
        keys: &[KeyRule {
            key: b's',
            actions: &[Action::SetTone(Tone::Acute)],
        }],
    };

    #[test]
    fn actions_for_known_key() {
        assert_eq!(RULES.actions_for(b's'), &[Action::SetTone(Tone::Acute)]);
    }

    #[test]
    fn unknown_key_has_no_action() {
        assert!(RULES.actions_for(b'b').is_empty());
    }
}
