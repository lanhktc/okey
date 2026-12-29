//! What updating needs from the outside.

use std::time::Duration;

use privacy_permissions::domain::connection::ProgramFile;

use crate::domain::release::FileDescriptor;
use crate::domain::state::UpdateState;

/// The state could not be written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the state of the update could not be written")]
pub struct NotSaved;

/// Keeps [`UpdateState`] in `update.toml`.
pub trait UpdateStore {
    /// Reads the state; an absent, damaged or newer file is an empty one: OKey then neither
    /// replaces nor deletes any program file by itself.
    fn load(&mut self) -> UpdateState;

    /// Replaces the state as a whole and returns when it is on the disk.
    ///
    /// # Errors
    ///
    /// [`NotSaved`]; the previous state is still there.
    fn save(&mut self, state: &UpdateState) -> Result<(), NotSaved>;
}

/// A program file could not be written, replaced or deleted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a program file could not be changed")]
pub struct FileFailed;

/// Why the folder of OKey cannot be updated. Known before anything is downloaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FolderProblem {
    /// OKey may not write there. It never asks for administrator rights.
    #[error("the folder of the program cannot be written")]
    NotWritable,
    /// The drive cannot give a file a second name (FAT, exFAT). Without one Windows does not
    /// let a running program be replaced.
    #[error("the drive cannot replace a running program")]
    CannotReplace,
    /// A file has a name an update needs, and OKey did not put it there.
    #[error("a file with a name the update needs is already there")]
    NameTaken,
}

/// The files of OKey in its folder. Three names per file: the file itself, the new one next to
/// it (`okey.exe.new`), and the kept previous one (`okey.old.exe`).
pub trait ProgramFiles {
    /// Tells this folder from others in the state; says nothing about where it is.
    fn place(&self) -> String;

    /// Looks whether an update is possible here; leaves nothing behind.
    ///
    /// # Errors
    ///
    /// [`FolderProblem`].
    fn check_folder(&mut self) -> Result<(), FolderProblem>;

    /// Whether the file in use has exactly this content.
    fn is_current(&mut self, file: &FileDescriptor) -> bool;

    /// Writes the new file next to the one in use and reads it back.
    ///
    /// # Errors
    ///
    /// [`FileFailed`], also when something else is there afterwards.
    fn put_new(&mut self, file: &FileDescriptor, content: &[u8]) -> Result<(), FileFailed>;

    /// Keeps the file in use under its second name and puts the new one in its place, in one
    /// step: at no moment there is no file.
    ///
    /// # Errors
    ///
    /// [`FileFailed`]; the file in use is then still the previous one.
    fn swap_in(&mut self, file: ProgramFile) -> Result<(), FileFailed>;

    /// Puts the kept previous file back in one step; does nothing when none was kept.
    ///
    /// # Errors
    ///
    /// [`FileFailed`]; the kept file is still there.
    fn put_back(&mut self, file: ProgramFile) -> Result<(), FileFailed>;

    /// Deletes every new and every kept file.
    ///
    /// # Errors
    ///
    /// [`FileFailed`] when one is left.
    fn clean_up(&mut self) -> Result<(), FileFailed>;
}

/// The new version while the previous one is watching it.
pub trait Watched {
    /// Waits until it says that it receives keys and shows its icon; `false` when it does not
    /// in time, or ends.
    fn is_ready_within(&mut self, limit: Duration) -> bool;

    /// Waits; `false` as soon as it ends.
    fn runs_for(&mut self, time: Duration) -> bool;

    /// Tells it that it may stay.
    fn confirm(&mut self);

    /// Ends it.
    fn stop(&mut self);
}

/// Starts `okey.exe` of the folder of this copy, and nothing else.
pub trait Launcher {
    /// Starts it as a new version to be watched; `None` when Windows refuses.
    fn start_watched(&mut self) -> Option<Box<dyn Watched>>;

    /// Starts it as the user would; `false` when Windows refuses.
    fn start(&mut self) -> bool;
}
