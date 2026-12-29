//! Placements and display language (domain model §5).
//!
//! `Placement` is a closed set of OKey windows: there is no value for the collapsed floating
//! button, the tray, notifications, popups or any window OKey opens by itself.

/// Where a sponsor slot may appear.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Placement {
    /// The expanded widget (added by modification 20261218-1453).
    Widget,
    /// The settings window.
    SettingsWindow,
    /// The about window.
    AboutWindow,
    /// A utility window (no window uses it in the first release).
    UtilityWindow,
}

impl Placement {
    /// Every placement.
    pub const ALL: [Self; 4] = [
        Self::Widget,
        Self::SettingsWindow,
        Self::AboutWindow,
        Self::UtilityWindow,
    ];

    /// Stable index of this placement (0 … 3).
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Widget => 0,
            Self::SettingsWindow => 1,
            Self::AboutWindow => 2,
            Self::UtilityWindow => 3,
        }
    }
}

/// Interface language of the window showing the sponsor slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    /// Vietnamese.
    Vietnamese,
    /// English.
    English,
}
