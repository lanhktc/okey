//! The folder of `okey.exe`.
//!
//! Windows does not let the only name of a running program be given to another file, but it
//! does when the program has a second name. So every replacement, forwards and back, first
//! gives the file in place another name (tried 2026-12-28).

use std::path::{Path, PathBuf};

use privacy_permissions::domain::connection::ProgramFile;
use privacy_permissions::domain::net_protocol::MAX_FILE;
use sha2::Digest;

use super::disk::Disk;
use crate::application::ports::{FileFailed, FolderProblem, ProgramFiles};
use crate::application::verify::is_as_signed;
use crate::domain::release::FileDescriptor;

/// Written and deleted at once, to see whether the folder can be updated. The second one is
/// its second name.
const PROBE: [&str; 2] = ["okey-update-test.new", "okey-update-test.old"];

/// The program files on a disk.
pub struct ProgramFolder<D> {
    disk: D,
    dir: PathBuf,
    place: String,
}

/// Name of a portable folder in its own state: it stays the same when the folder is moved.
const PORTABLE: &str = "portable";

/// Tells the program folder from others that share its data folder: a fingerprint, so that
/// the state does not say where OKey is.
fn place_of(program: &Path, data: Option<&Path>) -> String {
    if data.is_some_and(|d| d.starts_with(program)) {
        return PORTABLE.to_owned();
    }
    let path = program.to_string_lossy().to_lowercase();
    let digest = sha2::Sha256::digest(path.as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// Name of the kept previous file: `okey.old.exe` starts with a double click.
pub fn kept_name(file: ProgramFile) -> String {
    let name = file.name();
    match name.rsplit_once('.') {
        Some((stem, ending)) => format!("{stem}.old.{ending}"),
        None => format!("{name}.old"),
    }
}

impl<D: Disk> ProgramFolder<D> {
    /// The folder `dir`, whose state is kept in `data`.
    pub fn new(disk: D, dir: PathBuf, data: Option<&Path>) -> Self {
        let place = place_of(&dir, data);
        Self { disk, dir, place }
    }

    fn current(&self, file: ProgramFile) -> PathBuf {
        self.dir.join(file.name())
    }

    fn kept(&self, file: ProgramFile) -> PathBuf {
        self.dir.join(kept_name(file))
    }

    /// The new file. Its ending cannot be started, not even by mistake.
    fn new_one(&self, file: ProgramFile) -> PathBuf {
        self.dir.join(format!("{}.new", file.name()))
    }

    /// Second name of a file that is being replaced on the way back.
    fn leaving(&self, file: ProgramFile) -> PathBuf {
        self.dir.join(format!("{}.old", file.name()))
    }

    /// Every name an update adds.
    fn added_names(&self) -> impl Iterator<Item = PathBuf> {
        ProgramFile::ALL
            .into_iter()
            .flat_map(|f| [self.new_one(f), self.kept(f), self.leaving(f)])
    }

    fn has_content(&self, path: &Path, file: &FileDescriptor) -> bool {
        let content = self.disk.read(path, MAX_FILE);
        content.is_ok_and(|c| is_as_signed(file, &c))
    }
}

impl<D: Disk> ProgramFiles for ProgramFolder<D> {
    fn place(&self) -> String {
        self.place.clone()
    }

    fn check_folder(&mut self) -> Result<(), FolderProblem> {
        if self.added_names().any(|path| self.disk.exists(&path)) {
            return Err(FolderProblem::NameTaken);
        }
        let [probe, second] = PROBE.map(|name| self.dir.join(name));
        let leftover = self.disk.remove(&second);
        let written = leftover.and_then(|()| self.disk.write_new(&probe, b"."));
        let named = written.is_ok() && self.disk.add_name(&probe, &second).is_ok();
        let removed = self.disk.remove(&second).and(self.disk.remove(&probe));
        match (written.and(removed), named) {
            (Err(_), _) => Err(FolderProblem::NotWritable),
            (Ok(()), false) => Err(FolderProblem::CannotReplace),
            (Ok(()), true) => Ok(()),
        }
    }

    fn is_current(&mut self, file: &FileDescriptor) -> bool {
        self.has_content(&self.current(file.file), file)
    }

    fn put_new(&mut self, file: &FileDescriptor, content: &[u8]) -> Result<(), FileFailed> {
        let path = self.new_one(file.file);
        self.disk
            .write_new(&path, content)
            .map_err(|_| FileFailed)?;
        // Security software may have changed or taken it away.
        self.has_content(&path, file)
            .then_some(())
            .ok_or(FileFailed)
    }

    fn swap_in(&mut self, file: ProgramFile) -> Result<(), FileFailed> {
        let (current, new) = (self.current(file), self.new_one(file));
        if !self.disk.exists(&new) {
            return Err(FileFailed);
        }
        // Somebody may have deleted a text file: then there is nothing to keep.
        if self.disk.exists(&current) {
            let named = self.disk.add_name(&current, &self.kept(file));
            named.map_err(|_| FileFailed)?;
        }
        self.disk
            .put_in_place(&new, &current)
            .map_err(|_| FileFailed)
    }

    fn put_back(&mut self, file: ProgramFile) -> Result<(), FileFailed> {
        let (current, kept, leaving) = (self.current(file), self.kept(file), self.leaving(file));
        if !self.disk.exists(&kept) {
            return Ok(());
        }
        // It may be the program that is running. When it has that name already, from an
        // attempt before, this fails and is not needed.
        let _has_a_second_name = self.disk.add_name(&current, &leaving);
        let back = self.disk.put_in_place(&kept, &current);
        // Fails while it is running; done when everything is cleaned up.
        let _cleaned_up_later = self.disk.remove(&leaving);
        back.map_err(|_| FileFailed)
    }

    fn clean_up(&mut self) -> Result<(), FileFailed> {
        let removed: Vec<_> = self.added_names().map(|p| self.disk.remove(&p)).collect();
        let result: Result<(), _> = removed.into_iter().collect();
        result.map_err(|_| FileFailed)
    }
}
