//! InputCoordinatorFactory: validates the configuration and assembles the aggregate.

use std::sync::Arc;

use typing_engine::{InputMode, MacroTable, TypingSessionFactory, validate_options};

use super::errors::{OptionsRejected, StartError};
use crate::domain::app_id::AppId;
use crate::domain::catalog::{CompatProfileCatalogFactory, RejectedProfile};
use crate::domain::chord::{Shortcut, validate_chord};
use crate::domain::coordinator::InputCoordinator;
use crate::domain::memory::AppModeMemory;
use crate::domain::options::InputOptions;
use crate::domain::profile::CompatProfile;

/// Everything desktop-shell supplies at start.
#[derive(Debug, Clone)]
pub struct StartConfig {
    /// Options.
    pub options: InputOptions,
    /// Macro table snapshot.
    pub macros: Arc<MacroTable>,
    /// User profile exceptions.
    pub user_profiles: Vec<CompatProfile>,
    /// Persisted per-application memory, oldest first.
    pub mode_memory: Vec<(AppId, InputMode)>,
    /// Shortcuts of OKey utilities (must not collide with the toggle chord).
    pub utility_shortcuts: Vec<Shortcut>,
}

impl Default for StartConfig {
    fn default() -> Self {
        Self {
            options: InputOptions::default(),
            macros: Arc::new(MacroTable::empty()),
            user_profiles: Vec::new(),
            mode_memory: Vec::new(),
            utility_shortcuts: Vec::new(),
        }
    }
}

/// Builds `InputCoordinator`s.
#[derive(Debug, Clone, Copy, Default)]
pub struct InputCoordinatorFactory;

impl InputCoordinatorFactory {
    /// Validates options: toggle chord and engine options.
    ///
    /// # Errors
    ///
    /// Returns the first [`OptionsRejected`] reason.
    pub fn validate_options(
        options: &InputOptions,
        utility_shortcuts: &[Shortcut],
    ) -> Result<(), OptionsRejected> {
        validate_chord(options.toggle_chord, utility_shortcuts).map_err(OptionsRejected::Chord)?;
        validate_options(&options.typing_with_mode(options.initial_mode))?;
        Ok(())
    }

    /// Validates the configuration and assembles the coordinator in the initial mode, with
    /// status `supported` and an empty chord state. Invalid user profiles are left out and
    /// returned.
    ///
    /// # Errors
    ///
    /// Returns a [`StartError`] when options or built-in profiles are invalid.
    pub fn create(
        config: StartConfig,
        builtin: &[CompatProfile],
    ) -> Result<(InputCoordinator, Vec<RejectedProfile>), StartError> {
        Self::validate_options(&config.options, &config.utility_shortcuts)?;
        let (catalog, rejected) =
            CompatProfileCatalogFactory::build(builtin, config.user_profiles)?;
        let typing = config.options.typing_with_mode(config.options.initial_mode);
        let session = TypingSessionFactory::create(typing, config.macros)?;
        let memory = AppModeMemory::from_snapshot(config.mode_memory);
        Ok((
            InputCoordinator::new(session, config.options, Arc::new(catalog), memory),
            rejected,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::catalog::CatalogError;
    use crate::infrastructure::product_profiles::builtin_profiles;

    #[test]
    fn invalid_engine_options_and_builtin_defects_are_refused() {
        let mut options = InputOptions::default();
        options.typing.macros = false;
        options.typing.macros_in_english = true;
        let config = StartConfig {
            options,
            ..StartConfig::default()
        };
        assert!(matches!(
            InputCoordinatorFactory::create(config, &builtin_profiles()),
            Err(StartError::Options(OptionsRejected::Typing(_)))
        ));
        assert!(matches!(
            InputCoordinatorFactory::create(StartConfig::default(), &[]),
            Err(StartError::Catalog(CatalogError::DefaultCount(0)))
        ));
        let (c, rejected) =
            InputCoordinatorFactory::create(StartConfig::default(), &builtin_profiles()).unwrap();
        assert!(rejected.is_empty());
        assert_eq!(c.mode(), InputMode::Vietnamese);
        assert!(format!("{c:?}").contains("InputCoordinator"));
        assert_eq!(c.options(), &InputOptions::default());
    }
}
