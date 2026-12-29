//! The data folder as a whole: can it be written, and deleting what OKey put there.

use std::path::PathBuf;

use privacy_permissions::domain::policy::STORED_FILES;

use super::file_ops::FileOps;
use super::file_store::{corrupt_names, with_suffix};
use crate::application::ports::{DataFolder, Deleted};

/// Written and deleted at once, to see whether that is possible.
const PROBE: &str = "okey-write-test.tmp";

/// The folder on the disk; without one nothing can be written.
pub struct FolderOnDisk<F> {
    ops: F,
    dir: Option<PathBuf>,
}

impl<F: FileOps> FolderOnDisk<F> {
    /// The folder `dir`.
    pub fn new(ops: F, dir: Option<PathBuf>) -> Self {
        Self { ops, dir }
    }
}

impl<F: FileOps> DataFolder for FolderOnDisk<F> {
    fn is_writable(&mut self) -> bool {
        let Some(dir) = &self.dir else {
            return false;
        };
        let probe = dir.join(PROBE);
        let written = self
            .ops
            .create_dir_all(dir)
            .and_then(|()| self.ops.append_synced(&probe, b"."))
            .and_then(|()| self.ops.remove(&probe));
        written.is_ok()
    }

    fn delete_files(&mut self) -> Deleted {
        let Some(dir) = &self.dir else {
            return Deleted::default();
        };
        let mut left = Vec::new();
        for name in STORED_FILES.iter().map(|f| f.name).chain([PROBE]) {
            let path = dir.join(name);
            let older = [".bak", ".tmp"].map(|s| with_suffix(&path, s));
            let set_aside: Vec<_> = corrupt_names(&path).collect();
            for path in std::iter::once(path).chain(older).chain(set_aside) {
                let is_left = self.ops.exists(&path) && self.ops.remove(&path).is_err();
                if is_left && let Some(name) = path.file_name() {
                    left.push(name.to_string_lossy().into_owned());
                }
            }
        }
        // Files of others are in it: it stays, with them.
        let has_others = left.is_empty() && self.ops.remove_empty_dir(dir).is_err();
        Deleted { left, has_others }
    }
}
