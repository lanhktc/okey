//! Errors of the application layer. None carries typed characters.

use typing_engine::OptionsError;

use crate::domain::catalog::CatalogError;
use crate::domain::chord::ChordRejection;

/// Options refused by validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum OptionsRejected {
    /// The toggle chord is invalid.
    #[error("toggle chord refused: {0:?}")]
    Chord(ChordRejection),
    /// The typing-engine options are invalid.
    #[error("typing options refused: {0}")]
    Typing(#[from] OptionsError),
}

/// The input service was stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the input service is stopped")]
pub struct ServiceStopped;

/// Error of an `InputService` call.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ServiceError {
    /// Refused by validation; nothing was applied.
    #[error(transparent)]
    Rejected(#[from] OptionsRejected),
    /// The service is stopped.
    #[error(transparent)]
    Stopped(#[from] ServiceStopped),
    /// The built-in profiles are invalid (product defect).
    #[error(transparent)]
    Catalog(#[from] CatalogError),
}

/// Error of starting the input integration.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StartError {
    /// Options refused.
    #[error(transparent)]
    Options(#[from] OptionsRejected),
    /// Built-in profiles invalid.
    #[error(transparent)]
    Catalog(#[from] CatalogError),
    /// The keyboard hook could not be installed (keys keep reaching applications).
    #[error("the keyboard hook could not be installed")]
    HookUnavailable,
    /// A worker thread could not be started.
    #[error("an input worker thread could not be started")]
    ThreadUnavailable,
}

impl From<OptionsError> for StartError {
    fn from(e: OptionsError) -> Self {
        StartError::Options(OptionsRejected::Typing(e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_option_errors_convert_and_display() {
        let e: StartError = OptionsError::EnglishMacrosRequireMacros.into();
        assert_eq!(
            e,
            StartError::Options(OptionsRejected::Typing(
                OptionsError::EnglishMacrosRequireMacros
            ))
        );
        for msg in [
            e.to_string(),
            StartError::HookUnavailable.to_string(),
            StartError::ThreadUnavailable.to_string(),
            OptionsRejected::Chord(ChordRejection::NoModifier).to_string(),
            ServiceStopped.to_string(),
        ] {
            assert!(!msg.is_empty());
        }
    }
}
