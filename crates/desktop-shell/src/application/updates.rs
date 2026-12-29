//! What the shell needs to offer updates, and the results the host brings back.

use privacy_permissions::domain::connection::{ConnectionReceipt, ProgramFile, Version};
use software_update::application::center::Facts;
use software_update::application::change_over::Opening;
use software_update::application::ports::{
    FileFailed, FolderProblem, NotSaved, ProgramFiles, UpdateStore,
};
use software_update::domain::keys::TrustedKeySet;
use software_update::domain::release::FileDescriptor;
use software_update::domain::state::UpdateState;

/// Adapters and facts about updating.
pub struct Updates {
    /// `update.toml`.
    pub store: Box<dyn UpdateStore>,
    /// Files of the program.
    pub files: Box<dyn ProgramFiles>,
    /// Facts about this copy.
    pub facts: Facts,
    /// How this copy starts, after an unfinished update was looked at.
    pub opening: Opening,
    /// Seconds since 1970.
    pub clock: Box<dyn Fn() -> u64>,
}

impl Updates {
    /// For a copy that cannot be updated because its own folder is unknown: it says so and
    /// never connects.
    pub fn impossible(current: Version) -> Self {
        Self {
            store: Box::new(Nowhere),
            files: Box::new(Nowhere),
            facts: Facts {
                current,
                has_source: false,
                keys: TrustedKeySet::default(),
                elevated: false,
                is_okey_exe: false,
            },
            opening: Opening::Usual(None),
            clock: Box::new(|| 0),
        }
    }
}

/// No folder at all.
struct Nowhere;

impl UpdateStore for Nowhere {
    fn load(&mut self) -> UpdateState {
        UpdateState::default()
    }
    fn save(&mut self, _: &UpdateState) -> Result<(), NotSaved> {
        Err(NotSaved)
    }
}

impl ProgramFiles for Nowhere {
    fn place(&self) -> String {
        String::new()
    }
    fn check_folder(&mut self) -> Result<(), FolderProblem> {
        Err(FolderProblem::NotWritable)
    }
    fn is_current(&mut self, _: &FileDescriptor) -> bool {
        false
    }
    fn put_new(&mut self, _: &FileDescriptor, _: &[u8]) -> Result<(), FileFailed> {
        Err(FileFailed)
    }
    fn swap_in(&mut self, _: ProgramFile) -> Result<(), FileFailed> {
        Err(FileFailed)
    }
    fn put_back(&mut self, _: ProgramFile) -> Result<(), FileFailed> {
        Err(FileFailed)
    }
    fn clean_up(&mut self) -> Result<(), FileFailed> {
        Ok(())
    }
}

/// What came back for a permit.
#[derive(Debug)]
pub struct Fetched {
    /// Report about every connection.
    pub receipt: ConnectionReceipt,
    /// What arrived, in the order of the permit; not trusted.
    pub contents: Vec<Vec<u8>>,
}

/// Timers of updating; each exists only while it is needed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateTimer {
    /// Time to look for a new version, or to see whether it is.
    Check,
    /// A new version has to be ready, or has run long enough.
    Settle,
    /// Delete the files of the previous version.
    CleanUp,
}
