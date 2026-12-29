//! Where an update of this copy takes place: the state in the data folder, and the files next
//! to `okey.exe`.

use std::path::PathBuf;

use privacy_permissions::domain::connection::{ProgramFile, Version};
use privacy_permissions::domain::policy::SOURCE_ADDRESS;
use software_update::application::center::Facts;
use software_update::application::change_over::{After, Opening, change_over, recover};
use software_update::application::ports::Launcher;
use software_update::domain::keys::TrustedKeySet;
use software_update::domain::recovery::Started;
use software_update::infrastructure::disk::RealDisk;
use software_update::infrastructure::program_folder::{ProgramFolder, kept_name};
use software_update::infrastructure::state_file::StateFile;

use super::instance::NamedMutexGate;
use super::system;
use super::update_run::OkeyStarter;
use crate::application::updates::Updates;

/// The two folders.
pub(super) struct Place {
    program: PathBuf,
    data: Option<PathBuf>,
}

/// Whether the program that runs is the file with this name.
fn runs_as(name: &str) -> bool {
    let path = system::exe_path();
    let file = path.as_ref().and_then(|p| p.file_name());
    file.is_some_and(|f| f.eq_ignore_ascii_case(name))
}

impl Place {
    /// `program`: folder of `okey.exe`; `data`: folder of the state.
    pub(super) fn new(program: PathBuf, data: Option<PathBuf>) -> Self {
        Self { program, data }
    }

    fn store(&self) -> StateFile<RealDisk> {
        StateFile::new(RealDisk, self.data.clone())
    }

    fn files(&self) -> ProgramFolder<RealDisk> {
        ProgramFolder::new(RealDisk, self.program.clone(), self.data.as_deref())
    }

    fn starter(&self, watch: Option<NamedMutexGate>) -> OkeyStarter {
        OkeyStarter::new(self.program.join(ProgramFile::Okey.name()), watch)
    }

    /// Looks at an unfinished update, before anything else of OKey starts.
    pub(super) fn open(&self, version: Version, watched: bool) -> Opening {
        let started = Started {
            version,
            as_old_file: runs_as(&kept_name(ProgramFile::Okey)),
            watched,
        };
        recover(&mut self.store(), &mut self.files(), started)
    }

    /// What the shell needs.
    pub(super) fn updates(&self, version: Version, opening: Opening, elevated: bool) -> Updates {
        Updates {
            store: Box::new(self.store()),
            files: Box::new(self.files()),
            facts: Facts {
                current: version,
                has_source: SOURCE_ADDRESS.is_some(),
                keys: TrustedKeySet::product(),
                elevated,
                is_okey_exe: runs_as(ProgramFile::Okey.name()),
            },
            opening,
            clock: Box::new(system::seconds_since_1970),
        }
    }

    /// Puts the new version in place and watches it. `watch` keeps third copies away.
    pub(super) fn change_over(&self, watch: NamedMutexGate) -> After {
        let mut starter = self.starter(Some(watch));
        change_over(&mut self.store(), &mut self.files(), &mut starter)
    }

    /// Starts `okey.exe` of this folder; `false` when Windows refuses.
    pub(super) fn start(&self) -> bool {
        self.starter(None).start()
    }
}

#[cfg(test)]
#[path = "update_place_tests.rs"]
mod tests;
