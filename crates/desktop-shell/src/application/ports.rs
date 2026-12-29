//! Ports of the application layer: implemented by `infrastructure` in the product and by fakes
//! in tests.

use std::sync::Arc;

use typing_engine::{InputMode, MacroTable};
use windows_input_integration::application::{ServiceError, StartConfig, StartError};
use windows_input_integration::domain::app_id::AppId;
use windows_input_integration::domain::chord::ToggleChord;
use windows_input_integration::domain::events::InputEvent;
use windows_input_integration::domain::options::InputOptions;

use super::errors::SaveError;
use crate::domain::launcher::LauncherBoard;
use crate::domain::macro_catalog::MacroCatalog;
use crate::domain::settings::UserSettings;

/// Modes remembered per application, least recently used first.
pub type ModeMemory = Vec<(AppId, InputMode)>;

/// What happened while reading a file (told to the user).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LoadNotice {
    /// The file was damaged; the previous version was used.
    RecoveredFromBackup,
    /// The file was damaged and there was no previous version: defaults.
    ResetToDefaults,
    /// Some entries had values OKey does not know: those entries use their defaults.
    SomeEntriesReset,
    /// The file comes from a newer OKey: defaults, and the file is not touched.
    NewerVersion,
    /// The file or folder could not be read: defaults, and nothing is written.
    Unreadable,
}

/// Result of reading a file: always a usable value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loaded<T> {
    /// Value to use.
    pub value: T,
    /// What to tell the user, if anything.
    pub notice: Option<LoadNotice>,
}

/// Keeps [`UserSettings`] (UserSettingsRepository).
pub trait SettingsStore {
    /// Reads the settings; never fails, see [`LoadNotice`].
    fn load(&mut self) -> Loaded<UserSettings>;

    /// Replaces the stored settings as a whole.
    ///
    /// # Errors
    ///
    /// [`SaveError`]; the stored settings are then unchanged.
    fn save(&mut self, settings: &UserSettings) -> Result<(), SaveError>;
}

/// Keeps the per-application modes (AppModeMemoryStore): names and modes only.
pub trait ModeMemoryStore {
    /// Reads the memory; never fails, see [`LoadNotice`].
    fn load(&mut self) -> Loaded<ModeMemory>;

    /// Replaces the stored memory as a whole.
    ///
    /// # Errors
    ///
    /// [`SaveError`]; the stored memory is then unchanged.
    fn save(&mut self, memory: &[(AppId, InputMode)]) -> Result<(), SaveError>;

    /// As [`ModeMemoryStore::save`], after the user deleted entries: they must not survive in a
    /// previous version either.
    ///
    /// # Errors
    ///
    /// [`SaveError`]; the deleted entries may then still be stored.
    fn forget(&mut self, memory: &[(AppId, InputMode)]) -> Result<(), SaveError>;
}

/// Keeps the shortcuts of the widget (LauncherBoardRepository).
pub trait LauncherStore {
    /// Reads the board; never fails, see [`LoadNotice`].
    fn load(&mut self) -> Loaded<LauncherBoard>;

    /// Replaces the stored board as a whole.
    ///
    /// # Errors
    ///
    /// [`SaveError`]; the stored board is then unchanged.
    fn save(&mut self, board: &LauncherBoard) -> Result<(), SaveError>;

    /// As [`LauncherStore::save`], after the user deleted a shortcut: it must not survive in a
    /// previous version either.
    ///
    /// # Errors
    ///
    /// [`SaveError`]; the deleted shortcut may then still be stored.
    fn forget(&mut self, board: &LauncherBoard) -> Result<(), SaveError>;
}

/// Keeps the macros (MacroCatalogRepository).
pub trait MacroStore {
    /// Reads the macros; never fails, see [`LoadNotice`].
    fn load(&mut self) -> Loaded<MacroCatalog>;

    /// Replaces the stored macros as a whole.
    ///
    /// # Errors
    ///
    /// [`SaveError`]; the stored macros are then unchanged.
    fn save(&mut self, catalog: &MacroCatalog) -> Result<(), SaveError>;

    /// As [`MacroStore::save`], after the user deleted a macro: it must not survive in the
    /// previous version either. A damaged file that was set aside is not touched.
    ///
    /// # Errors
    ///
    /// [`SaveError`]; the deleted macro may then still be stored.
    fn forget(&mut self, catalog: &MacroCatalog) -> Result<(), SaveError>;
}

/// What deleting the data left behind.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Deleted {
    /// Names of files of OKey that could not be deleted.
    pub left: Vec<String>,
    /// The folder is still there: something that is not of OKey is in it.
    pub has_others: bool,
}

/// The folder with the files of OKey, as a whole.
pub trait DataFolder {
    /// Whether files can be written there. Leaves nothing behind.
    fn is_writable(&mut self) -> bool;

    /// Deletes the files OKey knows by name, with their older versions, then the folder when it
    /// is empty.
    fn delete_files(&mut self) -> Deleted;
}

/// The note about a failure of an earlier run.
pub trait CrashStore {
    /// Content of the note, whatever it is; `None` when there is none or it cannot be read.
    fn load(&mut self) -> Option<String>;

    /// Deletes it.
    fn delete(&mut self);

    /// Build number of Windows.
    fn windows_build(&self) -> Option<u32>;
}

/// The running input integration (`InputService` in the product).
pub trait InputControl {
    /// Applies options from the next word on.
    ///
    /// # Errors
    ///
    /// [`ServiceError`] when refused or stopped.
    fn set_options(&mut self, options: InputOptions) -> Result<(), ServiceError>;

    /// Changes the mode of the application the user types in.
    ///
    /// # Errors
    ///
    /// [`ServiceError`] when stopped.
    fn set_mode(&mut self, mode: InputMode) -> Result<(), ServiceError>;

    /// Replaces the per-application memory (after the user removed entries).
    ///
    /// # Errors
    ///
    /// [`ServiceError`] when stopped.
    fn replace_mode_memory(&mut self, memory: ModeMemory) -> Result<(), ServiceError>;

    /// Uses these macros from the next word on.
    ///
    /// # Errors
    ///
    /// [`ServiceError`] when stopped.
    fn replace_macros(&mut self, table: Arc<MacroTable>) -> Result<(), ServiceError>;

    /// Tries to receive keys again.
    ///
    /// # Errors
    ///
    /// [`ServiceError`] when stopped.
    fn retry_channel(&mut self) -> Result<(), ServiceError>;

    /// The window the user types in may have gone full screen, or left it: look again.
    ///
    /// # Errors
    ///
    /// [`ServiceError`] when stopped.
    fn recheck_context(&mut self) -> Result<(), ServiceError>;

    /// Next queued event, without waiting.
    fn next_event(&mut self) -> Option<InputEvent>;

    /// Stops receiving keys.
    fn stop(self: Box<Self>);
}

/// Starts the input integration and answers questions about this machine's keyboard setup.
pub trait InputStarter {
    /// Starts receiving keys.
    ///
    /// # Errors
    ///
    /// [`StartError`]; keys then reach applications untouched.
    fn start(&mut self, config: StartConfig) -> Result<Box<dyn InputControl>, StartError>;

    /// Whether `chord` is also the Windows shortcut that switches keyboard layouts here.
    fn collides_with_layout_switch(&self, chord: ToggleChord) -> bool;
}
