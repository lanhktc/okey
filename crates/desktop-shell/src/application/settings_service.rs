//! SettingsDistributor: a change is validated by the Unit that owns the option before it is
//! stored or applied.

use windows_input_integration::application::{InputCoordinatorFactory, OptionsRejected};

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
    let next = current.with(change);
    // No utility shortcut exists yet.
    InputCoordinatorFactory::validate_options(&next.input, &[])?;
    Ok(next)
}
