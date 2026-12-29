//! `TypingSessionFactory` and option validation.

use std::sync::Arc;

use crate::application::errors::OptionsError;
use crate::domain::macros::MacroTable;
use crate::domain::options::{InputMethod, TypingOptions};
use crate::domain::rules::RuleSet;
use crate::domain::session::TypingSession;
use crate::infrastructure::catalog;
use crate::infrastructure::vietnamese::VIETNAMESE;

/// Checks the factory invariants of [`TypingOptions`] (used by desktop-shell before saving).
///
/// # Errors
///
/// [`OptionsError::EnglishMacrosRequireMacros`] when macros in English mode are enabled
/// while macros are disabled.
pub fn validate_options(options: &TypingOptions) -> Result<(), OptionsError> {
    if options.macros_in_english && !options.macros {
        return Err(OptionsError::EnglishMacrosRequireMacros);
    }
    Ok(())
}

/// Input methods offered by this release (for the settings UI).
pub fn available_input_methods() -> &'static [InputMethod] {
    catalog::AVAILABLE
}

/// Creates typing sessions.
#[derive(Debug, Clone, Copy, Default)]
pub struct TypingSessionFactory;

impl TypingSessionFactory {
    /// Creates an empty session using the catalog rule set of `options.input_method`.
    ///
    /// # Errors
    ///
    /// Returns an [`OptionsError`] when the options are invalid.
    pub fn create(
        options: TypingOptions,
        macros: Arc<MacroTable>,
    ) -> Result<TypingSession, OptionsError> {
        Self::create_with_rule_set(options, catalog::rule_set(options.input_method), macros)
    }

    /// Creates an empty session with an explicit rule set.
    ///
    /// # Errors
    ///
    /// Returns an [`OptionsError`] when the options are invalid or the rule set does not
    /// match the input method.
    pub fn create_with_rule_set(
        options: TypingOptions,
        rules: &'static RuleSet,
        macros: Arc<MacroTable>,
    ) -> Result<TypingSession, OptionsError> {
        check(&options, rules)?;
        Ok(TypingSession::new(options, rules, &VIETNAMESE, macros))
    }
}

impl TypingSession {
    /// Replaces the options. The composing word is dropped without editing and the new
    /// options apply from the next word.
    ///
    /// # Errors
    ///
    /// Returns an [`OptionsError`] (and keeps the current options) when the options are
    /// invalid.
    pub fn set_options(&mut self, options: TypingOptions) -> Result<(), OptionsError> {
        let rules = catalog::rule_set(options.input_method);
        check(&options, rules)?;
        self.apply_options(options, rules);
        Ok(())
    }
}

fn check(options: &TypingOptions, rules: &RuleSet) -> Result<(), OptionsError> {
    validate_options(options)?;
    if rules.method != options.input_method {
        return Err(OptionsError::RuleSetMismatch {
            expected: options.input_method,
            found: rules.method,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_macros_require_macros() {
        let options = TypingOptions {
            macros_in_english: true,
            ..TypingOptions::default()
        };
        assert_eq!(
            validate_options(&options),
            Err(OptionsError::EnglishMacrosRequireMacros)
        );
        let ok = TypingOptions {
            macros: true,
            ..options
        };
        assert_eq!(validate_options(&ok), Ok(()));
    }

    #[test]
    fn rule_set_must_match_the_input_method() {
        let vni = catalog::rule_set(InputMethod::Vni);
        let err = TypingSessionFactory::create_with_rule_set(
            TypingOptions::default(),
            vni,
            Arc::default(),
        )
        .unwrap_err();
        assert_eq!(
            err,
            OptionsError::RuleSetMismatch {
                expected: InputMethod::Telex,
                found: InputMethod::Vni
            }
        );
        assert!(err.to_string().contains("does not match"));
    }

    #[test]
    fn creates_empty_session() {
        let session =
            TypingSessionFactory::create(TypingOptions::default(), Arc::default()).unwrap();
        assert_eq!(session.composing_len(), 0);
        assert_eq!(session.options(), &TypingOptions::default());
        assert_eq!(
            available_input_methods(),
            &[InputMethod::Telex, InputMethod::Vni]
        );
    }

    #[test]
    fn invalid_options_are_rejected_and_kept() {
        let mut session =
            TypingSessionFactory::create(TypingOptions::default(), Arc::default()).unwrap();
        let bad = TypingOptions {
            macros_in_english: true,
            ..TypingOptions::default()
        };
        assert!(session.set_options(bad).is_err());
        assert_eq!(session.options(), &TypingOptions::default());
        let vni = TypingOptions {
            input_method: InputMethod::Vni,
            ..TypingOptions::default()
        };
        assert!(session.set_options(vni).is_ok());
        assert_eq!(session.options().input_method, InputMethod::Vni);
    }
}
