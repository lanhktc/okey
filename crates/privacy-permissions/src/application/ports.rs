//! What the privacy centre needs from the outside; `desktop-shell` provides it.

use crate::domain::admin::AdminPolicy;
use crate::domain::change::{SystemChange, SystemChangeKind, SystemChangeRegistry};
use crate::domain::gate::{Receipt, SystemChangePermit};
use crate::domain::permission::{Decision, PermissionKind, StoredLedger};
use crate::domain::time::LocalTime;

/// A record could not be written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the record could not be written")]
pub struct NotWritten;

/// Keeps the answers of the user.
pub trait LedgerStore {
    /// Reads the ledger. A damaged or newer file is [`StoredLedger::Unusable`]; an older
    /// version of it must not be used, it may hold a permission taken back since.
    fn load(&mut self) -> StoredLedger;

    /// Replaces the ledger; no older version stays behind.
    ///
    /// # Errors
    ///
    /// [`NotWritten`].
    fn save(&mut self, decisions: &[(PermissionKind, Decision)]) -> Result<(), NotWritten>;
}

/// Keeps the changes made in the system.
pub trait ChangeStore {
    /// Reads the changes, from the previous version when the file is damaged.
    fn load(&mut self) -> SystemChangeRegistry;

    /// Replaces them.
    ///
    /// # Errors
    ///
    /// [`NotWritten`].
    fn save(&mut self, changes: &[SystemChange]) -> Result<(), NotWritten>;
}

/// The files of the activity log.
pub trait LogStore {
    /// Lines of the older and the current file, oldest first; empty when there is none.
    fn lines(&mut self) -> Vec<String>;

    /// Size of the current file in bytes.
    fn size(&mut self) -> u64;

    /// Adds a line to the current file and returns when it is on the disk.
    ///
    /// # Errors
    ///
    /// [`NotWritten`].
    fn append(&mut self, line: &str) -> Result<(), NotWritten>;

    /// The current file becomes the older one, in place of the older one there was.
    ///
    /// # Errors
    ///
    /// [`NotWritten`].
    fn roll(&mut self) -> Result<(), NotWritten>;

    /// Deletes both files.
    ///
    /// # Errors
    ///
    /// [`NotWritten`] when something is left.
    fn clear(&mut self) -> Result<(), NotWritten>;
}

/// What is really in the system.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Actual {
    /// The change is there and works.
    Active,
    /// The change is there, but the user switched it off in Windows.
    SwitchedOff,
    /// It is not there.
    Absent,
    /// Something of the same name is there that this copy of OKey did not make: its path.
    Foreign(String),
    /// It cannot be read.
    Unknown,
}

/// The only way to the system.
pub trait SystemChanges {
    /// Makes or takes back exactly what the permit says.
    fn perform(&mut self, permit: SystemChangePermit) -> Receipt;

    /// Looks, without changing anything.
    fn actual(&self, kind: SystemChangeKind) -> Actual;

    /// What the administrator decided; read-only.
    fn admin_policy(&self) -> AdminPolicy;

    /// The clock.
    fn now(&self) -> LocalTime;
}
