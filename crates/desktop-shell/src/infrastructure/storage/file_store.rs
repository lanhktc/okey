//! One settings file: read with fallbacks, replaced as a whole.

use std::io;
use std::path::{Path, PathBuf};

use typing_engine::InputMode;
use windows_input_integration::domain::app_id::AppId;

use super::codec::{
    DecodeError, Decoded, decode_launcher, decode_macros, decode_modes, decode_settings,
    encode_launcher, encode_macros, encode_modes, encode_settings,
};
use super::file_ops::FileOps;
use crate::application::errors::SaveError;
use crate::application::ports::{
    LauncherStore, LoadNotice, Loaded, MacroStore, ModeMemory, ModeMemoryStore, SettingsStore,
};
use crate::domain::language::UiLanguage;
use crate::domain::launcher::LauncherBoard;
use crate::domain::macro_catalog::MacroCatalog;
use crate::domain::settings::UserSettings;
use crate::domain::ui_style::UiStyle;

/// Name of the settings file.
pub const SETTINGS_FILE: &str = "settings.toml";
/// Name of the remembered modes file.
pub const MODES_FILE: &str = "app-modes.toml";
/// Name of the shortcut file.
pub const LAUNCHER_FILE: &str = "launcher.toml";
/// Name of the macro file.
pub const MACROS_FILE: &str = "macros.toml";
/// Largest file read.
pub const MAX_FILE_BYTES: u64 = 256 * 1024;
/// Largest shortcut file read: 48 shortcuts with the longest paths still fit.
pub const MAX_LAUNCHER_BYTES: u64 = 1024 * 1024;

/// Largest macro file read.
pub const MAX_MACRO_BYTES: u64 = 8 * 1024 * 1024;

/// Names tried for a damaged file that is set aside.
const MAX_CORRUPT_COPIES: u32 = 100;

/// A settings file in the data folder; without a folder nothing is read or written.
pub struct FileStore<F> {
    pub(super) ops: F,
    pub(super) dir: Option<PathBuf>,
    /// The file on disk was not understood and could not be set aside, or belongs to a newer
    /// OKey: it must stay as it is.
    pub(super) read_only: bool,
}

pub(super) fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// Names for a damaged file that is set aside, in the order they are used.
pub(super) fn corrupt_names(path: &Path) -> impl Iterator<Item = PathBuf> {
    let numbered = (2..=MAX_CORRUPT_COPIES).map(|n| with_suffix(path, &format!(".corrupt{n}")));
    std::iter::once(with_suffix(path, ".corrupt")).chain(numbered)
}

/// Result of reading one file.
pub(super) enum Read<T> {
    Missing,
    Good(Decoded<T>),
    Damaged,
    Newer,
    Unreadable,
}

impl<F: FileOps> FileStore<F> {
    /// A store in `dir`.
    pub fn new(ops: F, dir: Option<PathBuf>) -> Self {
        Self {
            ops,
            dir,
            read_only: false,
        }
    }

    pub(super) fn read<T>(&self, path: &Path, limit: u64, decode: Decode<T>) -> Read<T> {
        let bytes = match self.ops.read(path, limit) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Read::Missing,
            Err(_) => return Read::Unreadable,
        };
        if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > limit {
            return Read::Damaged;
        }
        match decode(&bytes) {
            Ok(decoded) => Read::Good(decoded),
            Err(DecodeError::Damaged) => Read::Damaged,
            Err(DecodeError::Newer) => Read::Newer,
        }
    }

    pub(super) fn load_file<T: Default>(
        &mut self,
        name: &str,
        limit: u64,
        decode: Decode<T>,
    ) -> Loaded<T> {
        let default = |notice| Loaded {
            value: T::default(),
            notice,
        };
        let Some(path) = self.dir.as_ref().map(|d| d.join(name)) else {
            return default(None);
        };
        let damaged = match self.read(&path, limit, decode) {
            Read::Good(d) => {
                return Loaded {
                    value: d.value,
                    notice: d.some_reset.then_some(LoadNotice::SomeEntriesReset),
                };
            }
            Read::Newer => {
                self.read_only = true;
                return default(Some(LoadNotice::NewerVersion));
            }
            Read::Unreadable => {
                self.read_only = true;
                return default(Some(LoadNotice::Unreadable));
            }
            Read::Missing => false,
            Read::Damaged => {
                self.read_only = !self.set_aside(&path);
                true
            }
        };
        // WHY: the file can also be missing because OKey stopped between the two renames of
        // a save; the previous version is then the current one, and nothing is wrong.
        match self.read(&with_suffix(&path, ".bak"), limit, decode) {
            Read::Good(d) => Loaded {
                value: d.value,
                notice: damaged.then_some(LoadNotice::RecoveredFromBackup),
            },
            Read::Newer => {
                self.read_only = true;
                default(Some(LoadNotice::NewerVersion))
            }
            Read::Unreadable => {
                self.read_only = true;
                default(Some(LoadNotice::Unreadable))
            }
            Read::Missing | Read::Damaged => {
                default(damaged.then_some(LoadNotice::ResetToDefaults))
            }
        }
    }

    /// Language and look of the interface in the settings file, for a process that shows a window
    /// but does not own the data: a damaged file is left to OKey, nothing is written.
    pub fn appearance(&self) -> (UiLanguage, UiStyle) {
        let Some(path) = self.dir.as_ref().map(|d| d.join(SETTINGS_FILE)) else {
            return Default::default();
        };
        let previous = with_suffix(&path, ".bak");
        let read = |path: &PathBuf| match self.read(path, MAX_FILE_BYTES, decode_settings) {
            Read::Good(settings) => {
                let settings = settings.value;
                Some((settings.effective_language(), settings.style))
            }
            _ => None,
        };
        [path, previous].iter().find_map(read).unwrap_or_default()
    }

    /// Renames a damaged file so the user can still look into it; `false` when impossible.
    pub(super) fn set_aside(&self, path: &Path) -> bool {
        corrupt_names(path)
            .find(|p| !self.ops.exists(p))
            .is_some_and(|aside| self.ops.rename(path, &aside).is_ok())
    }

    pub(super) fn save_file(&mut self, name: &str, text: &str) -> Result<(), SaveError> {
        if self.read_only {
            return Err(SaveError::ReadOnly);
        }
        let dir = self.dir.as_ref().ok_or(SaveError::Io)?;
        let path = dir.join(name);
        let temporary = with_suffix(&path, ".tmp");
        self.write(dir, &path, &temporary, text)
            .map_err(|_| SaveError::Io)
    }

    fn write(&self, dir: &Path, path: &Path, temporary: &Path, text: &str) -> io::Result<()> {
        self.ops.create_dir_all(dir)?;
        self.ops.write_synced(temporary, text.as_bytes())?;
        if self.ops.exists(path) {
            self.ops
                .replace(temporary, path, &with_suffix(path, ".bak"))
        } else {
            self.ops.rename(temporary, path)
        }
    }
}

pub(super) type Decode<T> = fn(&[u8]) -> Result<Decoded<T>, DecodeError>;

impl<F: FileOps> SettingsStore for FileStore<F> {
    fn load(&mut self) -> Loaded<UserSettings> {
        self.load_file(SETTINGS_FILE, MAX_FILE_BYTES, decode_settings)
    }

    fn save(&mut self, settings: &UserSettings) -> Result<(), SaveError> {
        self.save_file(SETTINGS_FILE, &encode_settings(settings))
    }
}

impl<F: FileOps> ModeMemoryStore for FileStore<F> {
    fn load(&mut self) -> Loaded<ModeMemory> {
        self.load_file(MODES_FILE, MAX_FILE_BYTES, decode_modes)
    }

    fn save(&mut self, memory: &[(AppId, InputMode)]) -> Result<(), SaveError> {
        self.save_file(MODES_FILE, &encode_modes(memory))
    }

    fn forget(&mut self, memory: &[(AppId, InputMode)]) -> Result<(), SaveError> {
        // The second save turns the first one into the previous version.
        ModeMemoryStore::save(self, memory)?;
        ModeMemoryStore::save(self, memory)
    }
}

impl<F: FileOps> LauncherStore for FileStore<F> {
    fn load(&mut self) -> Loaded<LauncherBoard> {
        self.load_file(LAUNCHER_FILE, MAX_LAUNCHER_BYTES, decode_launcher)
    }

    fn save(&mut self, board: &LauncherBoard) -> Result<(), SaveError> {
        self.save_file(LAUNCHER_FILE, &encode_launcher(board))
    }

    fn forget(&mut self, board: &LauncherBoard) -> Result<(), SaveError> {
        // The second save turns the first one into the previous version.
        LauncherStore::save(self, board)?;
        LauncherStore::save(self, board)
    }
}

impl<F: FileOps> MacroStore for FileStore<F> {
    fn load(&mut self) -> Loaded<MacroCatalog> {
        self.load_file(MACROS_FILE, MAX_MACRO_BYTES, decode_macros)
    }

    fn save(&mut self, catalog: &MacroCatalog) -> Result<(), SaveError> {
        self.save_file(MACROS_FILE, &encode_macros(catalog))
    }

    fn forget(&mut self, catalog: &MacroCatalog) -> Result<(), SaveError> {
        // The second save turns the first one into the previous version.
        MacroStore::save(self, catalog)?;
        MacroStore::save(self, catalog)
    }
}
