//! Typed errors of the factories (the signal-processing API never fails).

use crate::domain::options::InputMethod;

/// Invalid typing options or rule set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum OptionsError {
    /// "Macros in English mode" is on while macros are off.
    #[error("macros in English mode require macros to be enabled")]
    EnglishMacrosRequireMacros,
    /// The rule set does not implement the input method of the options.
    #[error("rule set for {found:?} does not match input method {expected:?}")]
    RuleSetMismatch {
        /// Input method of the options.
        expected: InputMethod,
        /// Input method of the rule set.
        found: InputMethod,
    },
}

/// Why a raw macro entry was rejected (no entry content is reported).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, thiserror::Error)]
pub enum MacroRejection {
    /// The key is empty.
    #[error("macro key is empty")]
    EmptyKey,
    /// The key contains whitespace.
    #[error("macro key contains whitespace")]
    KeyContainsWhitespace,
    /// The key contains a word-boundary character, so it could never match a whole word.
    #[error("macro key contains a word-boundary character")]
    KeyContainsBoundary,
    /// The key is longer than a composing word can be.
    #[error("macro key is too long")]
    KeyTooLong,
    /// The expansion is empty.
    #[error("macro expansion is empty")]
    EmptyExpansion,
}
