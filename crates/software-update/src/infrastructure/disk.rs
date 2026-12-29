//! The few things done to files, behind a port: tests cut the power after each of them.

#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "the only place of the crate that touches files"
)]

use std::io::{self, Read, Write};
use std::path::Path;

/// File operations.
pub trait Disk {
    /// Reads at most `limit` + 1 bytes (one more than allowed tells "too large").
    ///
    /// # Errors
    ///
    /// The error of the system; `NotFound` when there is no such file.
    fn read(&self, path: &Path, limit: u64) -> io::Result<Vec<u8>>;

    /// Whether something has this name. When in doubt it does.
    fn exists(&self, path: &Path) -> bool;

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
    fn write_new(&self, path: &Path, bytes: &[u8]) -> io::Result<()>;

    /// Gives the file a second name.
    ///
    /// # Errors
    ///
    /// The error of the system; `AlreadyExists` when something has that name.
    fn add_name(&self, path: &Path, second: &Path) -> io::Result<()>;

    /// Puts `from` in the place of `to` in one step, then waits until that is on the disk as
    /// far as Windows allows.
    ///
    /// # Errors
    ///
    /// The error of the system; both are then as before.
    fn put_in_place(&self, from: &Path, to: &Path) -> io::Result<()>;

    /// Deletes a file; a missing one is fine.
    ///
    /// # Errors
    ///
    /// The error of the system.
    fn remove(&self, path: &Path) -> io::Result<()>;
}

/// The real disk.
#[derive(Debug, Clone, Copy, Default)]
pub struct RealDisk;

impl Disk for RealDisk {
    fn read(&self, path: &Path, limit: u64) -> io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        let file = std::fs::File::open(path)?;
        file.take(limit.saturating_add(1)).read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    fn exists(&self, path: &Path) -> bool {
        !matches!(std::fs::symlink_metadata(path), Err(e) if e.kind() == io::ErrorKind::NotFound)
    }

    fn create_dir_all(&self, dir: &Path) -> io::Result<()> {
        std::fs::create_dir_all(dir)
    }

    fn write_new(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        // WHY: a leftover or planted file or link of that name is removed, never written
        // through.
        self.remove(path)?;
        let mut file = std::fs::File::create_new(path)?;
        file.write_all(bytes)?;
        file.sync_all()
    }

    fn add_name(&self, path: &Path, second: &Path) -> io::Result<()> {
        std::fs::hard_link(path, second)
    }

    fn put_in_place(&self, from: &Path, to: &Path) -> io::Result<()> {
        std::fs::rename(from, to)?;
        // A program that is running cannot be opened for writing; its name is then on the disk
        // with the next thing that is.
        if let Ok(file) = std::fs::OpenOptions::new().write(true).open(to) {
            let _replaced_already = file.sync_all();
        }
        Ok(())
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        match std::fs::remove_file(path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
}
