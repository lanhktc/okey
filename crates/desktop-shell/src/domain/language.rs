//! Interface language.

/// Language of every window, menu and message of OKey. Vietnamese until the user chooses,
/// whatever the language of Windows is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum UiLanguage {
    /// Tiếng Việt.
    #[default]
    Vietnamese,
    /// English.
    English,
}

impl UiLanguage {
    /// Every language, in the order shown in the settings window.
    pub const ALL: [Self; 2] = [Self::Vietnamese, Self::English];
}
