//! SettingsDistributor: a change is validated by the Unit that owns the option before it is
//! stored or applied.

use windows_input_integration::application::{InputCoordinatorFactory, OptionsRejected};

use crate::domain::hide_hotkey::HIDE_HOTKEY;
use crate::domain::settings::{SettingChange, UserSettings};

/// Settings after `change`, or the owner's reason for refusing it.
///
/// # Errors
///
/// [`OptionsRejected`] from the owner; `current` stays in effect.
pub fn changed(
    current: &UserSettings,
    change: SettingChange,
) -> Result<UserSettings, OptionsRejected> {
    // WHY only a new toggle chord: one that was chosen before OKey used these keys stays, and
    // must not stand in the way of every other change.
    let is_taken = matches!(change, SettingChange::ToggleChord(_)) && current.floating.hide_hotkey;
    let next = current.with(change);
    let utilities: &[_] = if is_taken { &[HIDE_HOTKEY] } else { &[] };
    InputCoordinatorFactory::validate_options(&next.input, utilities)?;
    Ok(next)
}

/// Settings after a change read from the file: like [`changed`], but a toggle chord that is also
/// the shortcut of a utility is kept.
///
/// # Errors
///
/// [`OptionsRejected`] from the owner; `current` stays in effect.
pub fn restored(
    current: &UserSettings,
    change: SettingChange,
) -> Result<UserSettings, OptionsRejected> {
    let next = current.with(change);
    InputCoordinatorFactory::validate_options(&next.input, &[])?;
    Ok(next)
}
