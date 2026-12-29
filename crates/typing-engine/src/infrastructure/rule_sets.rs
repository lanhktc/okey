//! Telex and VNI rule tables.
//!
//! Source: the public Telex/VNI conventions. Assumption: no `[` / `]`
//! mapping; a standalone `w` (also at the start of a word) gives `ư`.

use crate::domain::letter::{Mark, Tone};
use crate::domain::options::InputMethod;
use crate::domain::rules::{Action, KeyRule, RuleSet};

const CIRCUMFLEX_A: Action = Action::AddMark {
    mark: Mark::Circumflex,
    targets: b"a",
};
const CIRCUMFLEX_E: Action = Action::AddMark {
    mark: Mark::Circumflex,
    targets: b"e",
};
const CIRCUMFLEX_O: Action = Action::AddMark {
    mark: Mark::Circumflex,
    targets: b"o",
};
const CIRCUMFLEX_ANY: Action = Action::AddMark {
    mark: Mark::Circumflex,
    targets: b"aeo",
};
const HORN: Action = Action::AddMark {
    mark: Mark::Horn,
    targets: b"ou",
};
const BREVE: Action = Action::AddMark {
    mark: Mark::Breve,
    targets: b"a",
};
const STROKE: Action = Action::AddMark {
    mark: Mark::Stroke,
    targets: b"d",
};

/// Telex.
pub(crate) const TELEX: RuleSet = RuleSet {
    method: InputMethod::Telex,
    keys: &[
        KeyRule {
            key: b's',
            actions: &[Action::SetTone(Tone::Acute)],
        },
        KeyRule {
            key: b'f',
            actions: &[Action::SetTone(Tone::Grave)],
        },
        KeyRule {
            key: b'r',
            actions: &[Action::SetTone(Tone::Hook)],
        },
        KeyRule {
            key: b'x',
            actions: &[Action::SetTone(Tone::Tilde)],
        },
        KeyRule {
            key: b'j',
            actions: &[Action::SetTone(Tone::Dot)],
        },
        KeyRule {
            key: b'z',
            actions: &[Action::RemoveTone],
        },
        KeyRule {
            key: b'a',
            actions: &[CIRCUMFLEX_A],
        },
        KeyRule {
            key: b'e',
            actions: &[CIRCUMFLEX_E],
        },
        KeyRule {
            key: b'o',
            actions: &[CIRCUMFLEX_O],
        },
        KeyRule {
            key: b'w',
            actions: &[
                HORN,
                BREVE,
                Action::InsertLetter {
                    base: b'u',
                    mark: Mark::Horn,
                },
            ],
        },
        KeyRule {
            key: b'd',
            actions: &[STROKE],
        },
    ],
};

/// VNI.
pub(crate) const VNI: RuleSet = RuleSet {
    method: InputMethod::Vni,
    keys: &[
        KeyRule {
            key: b'1',
            actions: &[Action::SetTone(Tone::Acute)],
        },
        KeyRule {
            key: b'2',
            actions: &[Action::SetTone(Tone::Grave)],
        },
        KeyRule {
            key: b'3',
            actions: &[Action::SetTone(Tone::Hook)],
        },
        KeyRule {
            key: b'4',
            actions: &[Action::SetTone(Tone::Tilde)],
        },
        KeyRule {
            key: b'5',
            actions: &[Action::SetTone(Tone::Dot)],
        },
        KeyRule {
            key: b'0',
            actions: &[Action::RemoveTone],
        },
        KeyRule {
            key: b'6',
            actions: &[CIRCUMFLEX_ANY],
        },
        KeyRule {
            key: b'7',
            actions: &[HORN],
        },
        KeyRule {
            key: b'8',
            actions: &[BREVE],
        },
        KeyRule {
            key: b'9',
            actions: &[STROKE],
        },
    ],
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Table consistency (RuleSetFactory checks, run at test time).
    fn check(rules: &RuleSet) {
        for (i, rule) in rules.keys.iter().enumerate() {
            assert!(rule.key.is_ascii_lowercase() || rule.key.is_ascii_digit());
            assert!(
                !rule.actions.is_empty(),
                "key {} has no action",
                rule.key as char
            );
            assert!(
                rules
                    .keys
                    .iter()
                    .skip(i + 1)
                    .all(|other| other.key != rule.key),
                "duplicate key {}",
                rule.key as char
            );
            for (j, action) in rule.actions.iter().enumerate() {
                assert!(!rule.actions[j + 1..].contains(action), "duplicate action");
                if let Action::AddMark { mark, targets } = action {
                    assert!(!targets.is_empty());
                    assert!(
                        targets.iter().all(|&t| mark.fits(t)),
                        "mark does not fit target"
                    );
                }
                if let Action::InsertLetter { base, mark } = action {
                    assert!(mark.fits(*base));
                }
            }
        }
    }

    #[test]
    fn telex_table_is_consistent() {
        check(&TELEX);
        assert_eq!(TELEX.method, InputMethod::Telex);
    }

    #[test]
    fn vni_table_is_consistent() {
        check(&VNI);
        assert_eq!(VNI.method, InputMethod::Vni);
    }
}
