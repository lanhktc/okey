//! Input-mode sources and the priority rule between them.

use typing_engine::InputMode;

/// Why the current mode is in effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModeSource {
    /// The user pressed the toggle chord.
    UserToggle,
    /// The user used the tray icon.
    Tray,
    /// Remembered for this application.
    PerAppMemory,
    /// Switched to English for a full-screen game.
    FullscreenAuto,
    /// The base mode: the user's last own choice, or the initial mode.
    Default,
}

impl ModeSource {
    /// Whether the user chose this mode themselves (desktop-shell persists such modes as the
    /// next initial mode).
    pub fn is_user_choice(self) -> bool {
        matches!(self, ModeSource::UserToggle | ModeSource::Tray)
    }
}

/// Inputs of [`resolve_mode`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModeInputs {
    /// The user changed the mode in the current application (cleared when leaving it).
    pub user_choice_here: Option<(InputMode, ModeSource)>,
    /// A full-screen game has focus and automatic English applies.
    pub fullscreen_game: bool,
    /// Mode remembered for the current application (only when the feature is on).
    pub remembered: Option<InputMode>,
    /// Base mode.
    pub base: InputMode,
}

/// user choice in this application > full-screen game > per-application
/// memory > base mode.
pub fn resolve_mode(inputs: ModeInputs) -> (InputMode, ModeSource) {
    if let Some(choice) = inputs.user_choice_here {
        return choice;
    }
    if inputs.fullscreen_game {
        return (InputMode::English, ModeSource::FullscreenAuto);
    }
    if let Some(mode) = inputs.remembered {
        return (mode, ModeSource::PerAppMemory);
    }
    (inputs.base, ModeSource::Default)
}

/// The other mode.
pub fn flip(mode: InputMode) -> InputMode {
    match mode {
        InputMode::Vietnamese => InputMode::English,
        InputMode::English => InputMode::Vietnamese,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: ModeInputs = ModeInputs {
        user_choice_here: None,
        fullscreen_game: false,
        remembered: None,
        base: InputMode::Vietnamese,
    };

    #[test]
    fn priority_order() {
        assert_eq!(
            resolve_mode(BASE),
            (InputMode::Vietnamese, ModeSource::Default)
        );
        let remembered = ModeInputs {
            remembered: Some(InputMode::English),
            ..BASE
        };
        assert_eq!(
            resolve_mode(remembered),
            (InputMode::English, ModeSource::PerAppMemory)
        );
        let game = ModeInputs {
            fullscreen_game: true,
            remembered: Some(InputMode::Vietnamese),
            ..BASE
        };
        assert_eq!(
            resolve_mode(game),
            (InputMode::English, ModeSource::FullscreenAuto)
        );
        let user = ModeInputs {
            user_choice_here: Some((InputMode::Vietnamese, ModeSource::UserToggle)),
            ..game
        };
        assert_eq!(
            resolve_mode(user),
            (InputMode::Vietnamese, ModeSource::UserToggle)
        );
    }

    #[test]
    fn user_choice_sources_and_flip() {
        assert!(ModeSource::UserToggle.is_user_choice());
        assert!(ModeSource::Tray.is_user_choice());
        assert!(!ModeSource::FullscreenAuto.is_user_choice());
        assert!(!ModeSource::PerAppMemory.is_user_choice());
        assert!(!ModeSource::Default.is_user_choice());
        assert_eq!(flip(InputMode::English), InputMode::Vietnamese);
        assert_eq!(flip(InputMode::Vietnamese), InputMode::English);
    }
}
