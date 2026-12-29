//! A disk in memory that can fail at every step.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "test helper")]

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use desktop_shell::infrastructure::storage::file_ops::FileOps;

/// A disk in memory that can stop working after a number of changes.
#[derive(Clone, Default)]
pub struct Disk {
    pub files: Rc<RefCell<BTreeMap<PathBuf, Vec<u8>>>>,
    /// Changes still allowed before everything fails (power cut).
    pub left: Rc<Cell<Option<u32>>>,
    /// Half of a write reaches the disk before the cut.
    pub torn: Rc<Cell<bool>>,
    pub unreadable: Rc<Cell<bool>>,
    pub dirs_removed: Rc<Cell<u32>>,
    /// Files that cannot be deleted.
    pub locked: Rc<RefCell<Vec<PathBuf>>>,
}

impl Disk {
    fn step(&self) -> io::Result<()> {
        match self.left.get() {
            Some(0) => Err(io::Error::other("power cut")),
            Some(n) => {
                self.left.set(Some(n - 1));
                Ok(())
            }
            None => Ok(()),
        }
    }
    pub fn put(&self, name: &str, text: &str) {
        self.files
            .borrow_mut()
            .insert(dir().join(name), text.as_bytes().to_vec());
    }
    pub fn text(&self, name: &str) -> Option<String> {
        let files = self.files.borrow();
        let bytes = files.get(&dir().join(name))?;
        Some(String::from_utf8(bytes.clone()).unwrap())
    }
    pub fn names(&self) -> Vec<String> {
        self.files
            .borrow()
            .keys()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect()
    }
}

impl FileOps for Disk {
    fn read(&self, path: &Path, limit: u64) -> io::Result<Vec<u8>> {
        if self.unreadable.get() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let files = self.files.borrow();
        let bytes = files.get(path).ok_or(io::ErrorKind::NotFound)?;
        let end = bytes.len().min(usize::try_from(limit).unwrap() + 1);
        Ok(bytes.iter().copied().take(end).collect())
    }
    fn create_dir_all(&self, _dir: &Path) -> io::Result<()> {
        self.step()
    }
    fn write_synced(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        if let Err(e) = self.step() {
            if self.torn.get() {
                let half = bytes.iter().copied().take(bytes.len() / 2).collect();
                self.files.borrow_mut().insert(path.to_owned(), half);
            }
            return Err(e);
        }
        self.files
            .borrow_mut()
            .insert(path.to_owned(), bytes.to_vec());
        Ok(())
    }
    fn replace(&self, new: &Path, target: &Path, backup: &Path) -> io::Result<()> {
        // As two renames, so that the cut can also fall between them.
        self.rename(target, backup)?;
        self.rename(new, target)
    }
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.step()?;
        let mut files = self.files.borrow_mut();
        let bytes = files.remove(from).ok_or(io::ErrorKind::NotFound)?;
        files.insert(to.to_owned(), bytes);
        Ok(())
    }
    fn exists(&self, path: &Path) -> bool {
        self.files.borrow().contains_key(path)
    }
    fn append_synced(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        let cut = self.step();
        let part = if cut.is_ok() {
            bytes
        } else if self.torn.get() {
            &bytes[..bytes.len() / 2]
        } else {
            &[]
        };
        let mut files = self.files.borrow_mut();
        files.entry(path.to_owned()).or_default().extend(part);
        cut
    }
    fn remove(&self, path: &Path) -> io::Result<()> {
        self.step()?;
        if self.locked.borrow().iter().any(|l| l == path) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        self.files.borrow_mut().remove(path);
        Ok(())
    }
    fn remove_empty_dir(&self, dir: &Path) -> io::Result<()> {
        self.step()?;
        if self.files.borrow().keys().any(|p| p.starts_with(dir)) {
            return Err(io::ErrorKind::DirectoryNotEmpty.into());
        }
        self.dirs_removed.set(self.dirs_removed.get() + 1);
        Ok(())
    }
    fn size(&self, path: &Path) -> u64 {
        self.files.borrow().get(path).map_or(0, |b| b.len() as u64)
    }
}

/// The data folder.
pub fn dir() -> PathBuf {
    PathBuf::from("data")
}
