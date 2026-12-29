//! The note OKey left when it failed. Written by
//! `win32::crash_note` at that moment; read and deleted here at the next start.

use std::path::PathBuf;

use privacy_permissions::domain::crash::MAX_NOTE_BYTES;

use super::file_ops::FileOps;
use crate::application::ports::CrashStore;

/// Name of the note.
pub const CRASH_FILE: &str = "crash.txt";

/// The note in the data folder.
pub struct CrashFile<F> {
    ops: F,
    path: Option<PathBuf>,
    build: fn() -> Option<u32>,
}

impl<F: FileOps> CrashFile<F> {
    /// The note in `dir`. `build` asks Windows for its build number.
    pub fn new(ops: F, dir: Option<PathBuf>, build: fn() -> Option<u32>) -> Self {
        Self {
            ops,
            path: dir.map(|d| d.join(CRASH_FILE)),
            build,
        }
    }
}

impl<F: FileOps> CrashStore for CrashFile<F> {
    fn load(&mut self) -> Option<String> {
        // One byte more than allowed is read: a longer file is no note then.
        let limit = u64::try_from(MAX_NOTE_BYTES).ok()?;
        let bytes = self.ops.read(self.path.as_ref()?, limit).ok()?;
        let fits = bytes.len() <= MAX_NOTE_BYTES;
        // What is no text is no note either; the empty one is not taken for one.
        let text = String::from_utf8(bytes).ok().filter(|_| fits);
        Some(text.unwrap_or_default())
    }

    fn delete(&mut self) {
        if let Some(path) = &self.path {
            // Still there: the next start asks again.
            let _asked_again = self.ops.remove(path);
        }
    }

    fn windows_build(&self) -> Option<u32> {
        (self.build)()
    }
}
