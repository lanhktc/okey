//! The three files of the privacy centre.

use std::path::PathBuf;

use privacy_permissions::application::center::MAX_LOG_BYTES;
use privacy_permissions::application::ports::{ChangeStore, LedgerStore, LogStore, NotWritten};
use privacy_permissions::domain::change::{SystemChange, SystemChangeRegistry};
use privacy_permissions::domain::permission::{Decision, PermissionKind, StoredLedger};

use super::file_ops::FileOps;
use super::file_store::{FileStore, MAX_FILE_BYTES, Read};
use super::privacy_codec::{decode_changes, decode_ledger, encode_changes, encode_ledger};

/// Name of the permission file.
pub const LEDGER_FILE: &str = "permissions.toml";
/// Name of the file with the changes made in Windows.
pub const CHANGES_FILE: &str = "system-changes.toml";
/// Name of the activity log.
pub const LOG_FILE: &str = "activity.log";
/// Name of its older part.
pub const OLD_LOG_FILE: &str = "activity.old.log";

/// Most of a log file that is read: somebody may have put anything there.
const MAX_LOG_READ: u64 = 2 * MAX_LOG_BYTES;

/// The permission file.
pub struct LedgerFile<F>(FileStore<F>);

impl<F: FileOps> LedgerFile<F> {
    /// The file in `dir`.
    pub fn new(ops: F, dir: Option<PathBuf>) -> Self {
        Self(FileStore::new(ops, dir))
    }
}

impl<F: FileOps> LedgerStore for LedgerFile<F> {
    fn load(&mut self) -> StoredLedger {
        let Some(path) = self.0.dir.as_ref().map(|d| d.join(LEDGER_FILE)) else {
            return StoredLedger::Unusable;
        };
        match self.0.read(&path, MAX_FILE_BYTES, decode_ledger) {
            Read::Good(decoded) => StoredLedger::Known(decoded.value),
            Read::Missing => StoredLedger::Missing,
            // WHY no `.bak` here: it may hold a permission that was taken back since.
            Read::Damaged => {
                self.0.read_only = !self.0.set_aside(&path);
                StoredLedger::Unusable
            }
            Read::Newer | Read::Unreadable => {
                self.0.read_only = true;
                StoredLedger::Unusable
            }
        }
    }

    fn save(&mut self, decisions: &[(PermissionKind, Decision)]) -> Result<(), NotWritten> {
        let text = encode_ledger(decisions);
        self.0.save_file(LEDGER_FILE, &text).map_err(|_| NotWritten)
    }
}

/// The file with the changes made in Windows.
pub struct ChangesFile<F>(FileStore<F>);

impl<F: FileOps> ChangesFile<F> {
    /// The file in `dir`.
    pub fn new(ops: F, dir: Option<PathBuf>) -> Self {
        Self(FileStore::new(ops, dir))
    }
}

impl<F: FileOps> ChangeStore for ChangesFile<F> {
    fn load(&mut self) -> SystemChangeRegistry {
        let loaded = self
            .0
            .load_file(CHANGES_FILE, MAX_FILE_BYTES, decode_changes);
        loaded.value
    }

    fn save(&mut self, changes: &[SystemChange]) -> Result<(), NotWritten> {
        let text = encode_changes(changes);
        self.0
            .save_file(CHANGES_FILE, &text)
            .map_err(|_| NotWritten)
    }
}

/// The activity log.
pub struct LogFile<F> {
    ops: F,
    dir: Option<PathBuf>,
    /// The end of the file was looked at since OKey started.
    end_checked: bool,
}

impl<F: FileOps> LogFile<F> {
    /// The files in `dir`.
    pub fn new(ops: F, dir: Option<PathBuf>) -> Self {
        Self {
            ops,
            dir,
            end_checked: false,
        }
    }

    fn path(&self, name: &str) -> Result<PathBuf, NotWritten> {
        self.dir.as_ref().map(|d| d.join(name)).ok_or(NotWritten)
    }

    fn bytes(&self, name: &str) -> Vec<u8> {
        let path = self.path(name).ok();
        path.and_then(|p| self.ops.read(&p, MAX_LOG_READ).ok())
            .unwrap_or_default()
    }
}

impl<F: FileOps> LogStore for LogFile<F> {
    fn lines(&mut self) -> Vec<String> {
        [OLD_LOG_FILE, LOG_FILE]
            .into_iter()
            .flat_map(|name| {
                let text = String::from_utf8_lossy(&self.bytes(name)).into_owned();
                let lines = text.lines().filter(|l| !l.is_empty());
                lines.map(str::to_owned).collect::<Vec<_>>()
            })
            .collect()
    }

    fn size(&mut self) -> u64 {
        self.path(LOG_FILE).map_or(0, |p| self.ops.size(&p))
    }

    fn append(&mut self, line: &str) -> Result<(), NotWritten> {
        let path = self.path(LOG_FILE)?;
        if let Some(dir) = &self.dir {
            self.ops.create_dir_all(dir).map_err(|_| NotWritten)?;
        }
        // WHY: a power cut can leave half a line; the next entry must not be glued to it.
        let torn = !self.end_checked && self.bytes(LOG_FILE).last().is_some_and(|b| *b != b'\n');
        let start = if torn { "\r\n" } else { "" };
        let written = self
            .ops
            .append_synced(&path, format!("{start}{line}\r\n").as_bytes());
        self.end_checked = written.is_ok();
        written.map_err(|_| NotWritten)
    }

    fn roll(&mut self) -> Result<(), NotWritten> {
        let (current, old) = (self.path(LOG_FILE)?, self.path(OLD_LOG_FILE)?);
        self.ops.remove(&old).map_err(|_| NotWritten)?;
        self.ops.rename(&current, &old).map_err(|_| NotWritten)
    }

    fn clear(&mut self) -> Result<(), NotWritten> {
        for name in [OLD_LOG_FILE, LOG_FILE] {
            let path = self.path(name)?;
            self.ops.remove(&path).map_err(|_| NotWritten)?;
        }
        Ok(())
    }
}
