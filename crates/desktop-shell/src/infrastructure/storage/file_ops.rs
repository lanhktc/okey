//! The few file operations the store needs, behind a port so that a failure can be injected
//! at every step.

#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "the settings files are the only files OKey touches"
)]

use std::io::{self, Read, Write};
use std::path::Path;

/// File operations.
pub trait FileOps {
    /// Reads at most `limit` + 1 bytes (one more than allowed tells "too large").
    ///
    /// # Errors
    ///
    /// The error of the system; `NotFound` when there is no such file.
    fn read(&self, path: &Path, limit: u64) -> io::Result<Vec<u8>>;

    /// Creates the folder and its parents.
    ///
    /// # Errors
    ///
    /// The error of the system.
    fn create_dir_all(&self, dir: &Path) -> io::Result<()>;

    /// Writes a new file, in place of a leftover one, and waits until it is on the disk.
    ///
    /// # Errors
    ///
    /// The error of the system.
    fn write_synced(&self, path: &Path, bytes: &[u8]) -> io::Result<()>;

    /// Puts `new` in the place of the existing `target`, keeping the old one as `backup`.
    ///
    /// # Errors
    ///
    /// The error of the system. `target` or `backup` then still holds the old content.
    fn replace(&self, new: &Path, target: &Path, backup: &Path) -> io::Result<()>;

    /// Renames `from` to `to`.
    ///
    /// # Errors
    ///
    /// The error of the system.
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;

    /// Whether something exists at `path`.
    fn exists(&self, path: &Path) -> bool;

    /// Adds to the end of a file, created when missing, and waits until it is on the disk.
    ///
    /// # Errors
    ///
    /// The error of the system.
    fn append_synced(&self, path: &Path, bytes: &[u8]) -> io::Result<()>;

    /// Deletes a file; a missing one is fine.
    ///
    /// # Errors
    ///
    /// The error of the system.
    fn remove(&self, path: &Path) -> io::Result<()>;

    /// Deletes a folder that is empty; a missing one is fine.
    ///
    /// # Errors
    ///
    /// The error of the system, also when something is in it.
    fn remove_empty_dir(&self, dir: &Path) -> io::Result<()>;

    /// Size of a file in bytes; 0 when there is none.
    fn size(&self, path: &Path) -> u64;
}

/// The real file system.
#[derive(Debug, Clone, Copy, Default)]
pub struct DiskOps;

/// `FILE_FLAG_OPEN_REPARSE_POINT`: a link is opened as what it is, not followed.
#[cfg(windows)]
const OPEN_LINK_ITSELF: u32 = 0x0020_0000;

impl FileOps for DiskOps {
    fn read(&self, path: &Path, limit: u64) -> io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        std::fs::File::open(path)?
            .take(limit.saturating_add(1))
            .read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    fn create_dir_all(&self, dir: &Path) -> io::Result<()> {
        std::fs::create_dir_all(dir)
    }

    fn write_synced(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        // WHY: a leftover or planted file or link of that name is removed, never written
        // through.
        self.remove(path)?;
        let mut file = std::fs::File::create_new(path)?;
        file.write_all(bytes)?;
        file.sync_all()
    }

    fn replace(&self, new: &Path, target: &Path, backup: &Path) -> io::Result<()> {
        #[cfg(windows)]
        {
            crate::infrastructure::win32::files::replace_file(new, target, backup)
        }
        #[cfg(not(windows))]
        {
            std::fs::rename(target, backup)?;
            std::fs::rename(new, target)
        }
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        std::fs::rename(from, to)
    }

    fn exists(&self, path: &Path) -> bool {
        // When in doubt (no access, dangling link) something is there: it must not be
        // overwritten.
        !matches!(std::fs::symlink_metadata(path), Err(e) if e.kind() == io::ErrorKind::NotFound)
    }

    fn append_synced(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        let mut options = std::fs::OpenOptions::new();
        options.append(true).create(true);
        #[cfg(windows)]
        std::os::windows::fs::OpenOptionsExt::custom_flags(&mut options, OPEN_LINK_ITSELF);
        let mut file = options.open(path)?;
        // WHY: a planted link would send the text into a file that is not OKey's.
        if !file.metadata()?.file_type().is_file() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        file.write_all(bytes)?;
        file.sync_all()
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        match std::fs::remove_file(path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    fn remove_empty_dir(&self, dir: &Path) -> io::Result<()> {
        match std::fs::remove_dir(dir) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    fn size(&self, path: &Path) -> u64 {
        std::fs::metadata(path).map_or(0, |m| m.len())
    }
}
