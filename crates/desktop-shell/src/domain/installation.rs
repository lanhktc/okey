//! Where this copy of OKey keeps its data (InstallationFactory, DataLocationResolver).

use std::path::{Path, PathBuf};

/// Marker file next to the executable that makes a copy portable.
pub const PORTABLE_MARKER: &str = "okey.portable";
/// Data folder of a portable copy, next to the executable.
const PORTABLE_DATA_DIR: &str = "data";
/// Data folder of an installed copy, inside the user's local application data.
const INSTALLED_DATA_DIR: &str = "OKey";

/// How this copy of OKey is present on the machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InstallationMode {
    /// For the current user, data in the user's profile.
    Installed,
    /// Self-contained folder; nothing is written outside it.
    Portable,
}

/// The data folder of this copy. OKey creates no machine or installation identifier: the folder is the identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataLocation {
    /// Installed or portable.
    pub mode: InstallationMode,
    /// Folder holding the settings files.
    pub dir: PathBuf,
}

/// Picks the data folder. `None` when it cannot be known (OKey then runs with default
/// settings and saves nothing, rather than writing to a guessed place).
pub fn resolve_data_location(
    exe_dir: Option<&Path>,
    has_portable_marker: bool,
    local_app_data: Option<&Path>,
) -> Option<DataLocation> {
    if has_portable_marker {
        return exe_dir.map(|dir| DataLocation {
            mode: InstallationMode::Portable,
            dir: dir.join(PORTABLE_DATA_DIR),
        });
    }
    local_app_data.map(|dir| DataLocation {
        mode: InstallationMode::Installed,
        dir: dir.join(INSTALLED_DATA_DIR),
    })
}

/// Whether the program was started from inside a ZIP file: Windows then unpacks only this one
/// file into the temporary folder, without the marker beside it.
pub fn runs_from_archive(exe_dir: &Path, has_portable_marker: bool, temporary: &Path) -> bool {
    let lower = |p: &Path| PathBuf::from(p.to_string_lossy().to_lowercase());
    !has_portable_marker && lower(exe_dir).starts_with(lower(temporary))
}

/// The command that starts a program: its path in quotes, so that a folder name with a blank
/// does not end the name of the program.
pub fn start_command(exe: &Path) -> String {
    format!("\"{}\"", exe.display())
}

/// Whether two commands start the same program: Windows does not tell upper from lower case.
pub fn is_same_command(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// Longest program path shown.
const SHOWN_PATH: usize = 200;

/// The program of a command somebody else wrote, to show to the user: one line of limited
/// length, without characters that change the order of the text.
pub fn program_of(command: &str) -> String {
    let is_shown = |c: &char| {
        !c.is_control()
            && !matches!(c, '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
    };
    let mut path: String = command
        .trim_matches('"')
        .chars()
        .filter(is_shown)
        .take(SHOWN_PATH + 1)
        .collect();
    if path.chars().count() > SHOWN_PATH {
        path.pop();
        path.push('…');
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_marker_file_decides_between_portable_and_installed() {
        let exe = Path::new("stick").join("OKey");
        let local = Path::new("home").join("local");
        let portable = resolve_data_location(Some(&exe), true, Some(&local)).unwrap();
        assert_eq!(portable.mode, InstallationMode::Portable);
        assert_eq!(portable.dir, exe.join("data"));
        let installed = resolve_data_location(Some(&exe), false, Some(&local)).unwrap();
        assert_eq!(installed.mode, InstallationMode::Installed);
        assert_eq!(installed.dir, local.join("OKey"));
        assert_eq!(resolve_data_location(Some(&exe), false, None), None);
        assert_eq!(resolve_data_location(None, true, Some(&local)), None);
    }

    #[test]
    fn a_lonely_program_in_the_temporary_folder_was_started_from_a_zip_file() {
        let temporary = Path::new("C:/Users/x/AppData/Local/Temp");
        let unpacked = Path::new("c:/users/X/AppData/Local/TEMP/Temp1_OKey.zip/OKey");
        assert!(runs_from_archive(unpacked, false, temporary));
        assert!(
            !runs_from_archive(unpacked, true, temporary),
            "unpacked whole"
        );
        let other = Path::new("C:/Users/x/AppData/Local/Temporary/OKey");
        assert!(!runs_from_archive(other, false, temporary));
    }

    #[test]
    fn a_start_command_is_quoted_and_compared_as_windows_does() {
        let command = start_command(Path::new("my folder/okey.exe"));
        assert_eq!(command, "\"my folder/okey.exe\"");
        assert!(is_same_command(&command, &command.to_uppercase()));
        assert!(!is_same_command(&command, "my folder/okey.exe"));
        assert_eq!(program_of(&command), "my folder/okey.exe");
        assert_eq!(program_of("C:/other.exe"), "C:/other.exe");
        assert_eq!(program_of("\"a\r\nb\u{202E}c\""), "abc");
        let long = program_of(&"x".repeat(30_000));
        assert_eq!(long.chars().count(), SHOWN_PATH + 1);
        assert!(long.ends_with('…'));
    }
}
