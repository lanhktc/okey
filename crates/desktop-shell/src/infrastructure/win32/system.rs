//! Read-only facts about this machine, plus giving memory back after a window closes.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{CloseHandle, HWND, INVALID_HANDLE_VALUE, LPARAM, SYSTEMTIME};
use windows_sys::Win32::Security::{
    GetTokenInformation, TOKEN_ELEVATION_TYPE, TOKEN_QUERY, TokenElevationType,
    TokenElevationTypeFull,
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN,
    GetDriveTypeW, GetFileAttributesW, GetLongPathNameW, GetTempPathW, INVALID_FILE_ATTRIBUTES,
};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows_sys::Win32::System::SystemInformation::{GetLocalTime, GetTickCount64};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, OpenProcessToken, SetProcessWorkingSetSize,
};
use windows_sys::Win32::UI::Shell::{FOLDERID_LocalAppData, FOLDERID_System, SHGetKnownFolderPath};
use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId};
use windows_sys::core::{BOOL, GUID};

use super::wide;
use crate::application::clock::ClockTime;
use crate::application::countdown::Now;
use crate::domain::shortcut::ShortcutHealth;
use crate::domain::tray::TaskbarTheme;

/// Longest path returned by Windows that is accepted.
const MAX_PATH_UNITS: usize = 32_768;
/// `GetDriveTypeW`: a network drive.
const DRIVE_REMOTE: u32 = 4;
/// Longest chain of links looked at.
const MAX_LINKS: u32 = 8;

/// What the clock of this computer shows.
pub(super) fn local_time() -> ClockTime {
    let mut time = SYSTEMTIME::default();
    // SAFETY: `time` is valid for writes.
    unsafe { GetLocalTime(&mut time) };
    let small = |n: u16| u8::try_from(n).unwrap_or(0);
    ClockTime {
        year: time.wYear.into(),
        month: small(time.wMonth),
        day: small(time.wDay),
        weekday: small(time.wDayOfWeek),
        hour: small(time.wHour),
        minute: small(time.wMinute),
        second: small(time.wSecond),
        millisecond: time.wMilliseconds,
    }
}

/// This moment, also for a countdown.
pub(super) fn now() -> Now {
    Now {
        // SAFETY: no arguments.
        ticks: unsafe { GetTickCount64() },
        time: local_time(),
    }
}

/// Taskbar background (Windows 10 and later; a missing value means the default, dark).
pub(super) fn taskbar_theme() -> TaskbarTheme {
    let key = wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let name = wide("SystemUsesLightTheme");
    let mut value = 0_u32;
    let mut size = u32::try_from(size_of::<u32>()).unwrap_or(0);
    // SAFETY: NUL-terminated names; `value` is valid for `size` bytes and only a DWORD is
    // accepted. Read only.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut value).cast(),
            &mut size,
        )
    };
    if status == 0 && value != 0 {
        TaskbarTheme::Light
    } else {
        TaskbarTheme::Dark
    }
}

/// The same path with long names only. WHY: a path can come in its old short form
/// (`NGUYEN~1`), and two forms of one folder do not compare as equal.
fn long_path(path: &Path) -> Option<PathBuf> {
    let short = wide(&path.display().to_string());
    let mut long = [0_u16; 1024];
    let room = u32::try_from(long.len()).ok()?;
    // SAFETY: NUL-terminated text that outlives the call; `long` is valid for `room` units.
    let length = unsafe { GetLongPathNameW(short.as_ptr(), long.as_mut_ptr(), room) };
    let long = long.get(..usize::try_from(length).ok()?)?;
    (!long.is_empty()).then(|| PathBuf::from(String::from_utf16_lossy(long)))
}

/// Folder for temporary files.
pub(super) fn temporary_folder() -> Option<PathBuf> {
    let mut path = [0_u16; 512];
    let room = u32::try_from(path.len()).ok()?;
    // SAFETY: `path` is valid for `room` units.
    let length = unsafe { GetTempPathW(room, path.as_mut_ptr()) };
    let path = path.get(..usize::try_from(length).ok()?)?;
    long_path(Path::new(&String::from_utf16_lossy(path)))
}

/// The running executable.
#[allow(
    clippy::disallowed_methods,
    reason = "needed to find the portable marker file and to start the helper"
)]
pub(super) fn exe_path() -> Option<PathBuf> {
    std::env::current_exe().ok()
}

/// Folder of the running executable.
pub(super) fn exe_dir() -> Option<PathBuf> {
    let path = exe_path()?;
    let dir = path.parent()?;
    Some(long_path(dir).unwrap_or_else(|| dir.to_owned()))
}

/// Whether a file exists.
pub(super) fn file_exists(path: &Path) -> bool {
    path.is_file()
}

/// The user's local (non-roaming) application data folder.
pub(super) fn local_app_data() -> Option<PathBuf> {
    known_folder(&FOLDERID_LocalAppData)
}

/// `System32`.
pub(super) fn system_folder() -> Option<PathBuf> {
    known_folder(&FOLDERID_System)
}

fn known_folder(id: &GUID) -> Option<PathBuf> {
    let mut raw = null_mut();
    // SAFETY: `raw` is valid for writes; default flags, current user.
    let result = unsafe { SHGetKnownFolderPath(id, 0, null_mut(), &mut raw) };
    let path = if result >= 0 && !raw.is_null() {
        // SAFETY: on success `raw` points to a NUL-terminated string; the scan stops there.
        let units = (0..MAX_PATH_UNITS)
            .take_while(|i| unsafe { *raw.add(*i) } != 0)
            .count();
        // SAFETY: `units` elements before the terminator were just read.
        let text = unsafe { std::slice::from_raw_parts(raw, units) };
        String::from_utf16(text).ok().map(PathBuf::from)
    } else {
        None
    };
    // SAFETY: allocated by the call above; freeing null is allowed.
    unsafe { CoTaskMemFree(raw.cast_const().cast()) };
    path
}

/// Whether a path starts with a drive letter mapped to another computer. Only the table of
/// drives is read; the other computer is not contacted.
pub(super) fn is_remote_drive(path: &str) -> bool {
    let Some(letter) = path.chars().next().filter(char::is_ascii_alphabetic) else {
        return true;
    };
    let root = wide(&format!("{letter}:\\"));
    // SAFETY: NUL-terminated root that outlives the call.
    unsafe { GetDriveTypeW(root.as_ptr()) == DRIVE_REMOTE }
}

/// Whether looking at `path` could contact another computer: a mapped drive, or a link on the
/// way that leads to one. Links are read, not followed.
pub(super) fn leads_elsewhere(path: &str) -> bool {
    fn follow(path: &Path, left: u32) -> bool {
        let text = path.to_string_lossy();
        // What a link holds may start with `\\?\`, also for a local path.
        let text = text.strip_prefix(r"\\?\").unwrap_or(&text);
        if left == 0 || is_remote_drive(text) {
            return true;
        }
        let mut parts: Vec<_> = path.ancestors().collect();
        parts.reverse();
        parts
            .into_iter()
            .filter_map(|part| Some((part, part.read_link().ok()?)))
            .any(|(part, target)| {
                let base = part.parent().unwrap_or(part);
                follow(&base.join(target), left - 1)
            })
    }
    follow(Path::new(path), MAX_LINKS)
}

/// Whether reading the content of a file would fetch it first (OneDrive and the like).
fn is_only_in_the_cloud(path: &str) -> bool {
    let file = wide(path);
    // SAFETY: NUL-terminated path that outlives the call; only attributes are read.
    let attributes = unsafe { GetFileAttributesW(file.as_ptr()) };
    let fetched = FILE_ATTRIBUTE_OFFLINE
        | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS
        | FILE_ATTRIBUTE_RECALL_ON_OPEN;
    attributes != INVALID_FILE_ATTRIBUTES && attributes & fetched != 0
}

/// Whether a picture can be read from `path` without any network traffic.
pub(super) fn is_at_hand(path: &str) -> bool {
    !leads_elsewhere(path) && !is_only_in_the_cloud(path)
}

/// State of a shortcut target with a drive letter.
pub(super) fn target_health(path: &str) -> ShortcutHealth {
    if leads_elsewhere(path) {
        return ShortcutHealth::NotChecked;
    }
    match Path::new(path).metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => ShortcutHealth::Broken,
        // Anything else, such as no permission to look, says nothing about the target.
        _ => ShortcutHealth::Ok,
    }
}

/// Whether the user started OKey with raised rights ("Run as administrator"). Without user
/// account control there is no lower level to come back to, and this is `false`. When Windows
/// does not tell, the careful answer is `true`.
pub(super) fn is_elevated() -> bool {
    let mut token = null_mut();
    // SAFETY: `token` is valid for writes; pseudo-handle of this process.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
        return true;
    }
    let mut kind = TOKEN_ELEVATION_TYPE::default();
    let mut size = u32::try_from(size_of::<TOKEN_ELEVATION_TYPE>()).unwrap_or(0);
    // SAFETY: `kind` is valid for `size` bytes; the token is closed once.
    let known = unsafe {
        let ok = GetTokenInformation(
            token,
            TokenElevationType,
            (&raw mut kind).cast(),
            size,
            &mut size,
        );
        CloseHandle(token);
        ok != 0
    };
    !known || kind == TokenElevationTypeFull
}

/// Processes owning a top-level window of this login session.
fn processes_with_windows() -> HashSet<u32> {
    unsafe extern "system" fn add(window: HWND, set: LPARAM) -> BOOL {
        let mut pid = 0;
        // SAFETY: `pid` is valid for writes; `set` is the pointer passed below, alive and not
        // aliased while `EnumWindows` runs.
        unsafe {
            GetWindowThreadProcessId(window, &mut pid);
            (*(set as *mut HashSet<u32>)).insert(pid);
        }
        1
    }
    let mut set = HashSet::new();
    // SAFETY: the callback only uses `set` during this call.
    unsafe { EnumWindows(Some(add), (&raw mut set) as LPARAM) };
    set
}

/// Executable names of the processes of this login session that have a window.
pub(super) fn process_names() -> Vec<String> {
    let here = processes_with_windows();
    let mut names = Vec::new();
    // SAFETY: plain values; the handle is checked and closed below.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == INVALID_HANDLE_VALUE {
        return names;
    }
    let mut entry = PROCESSENTRY32W {
        dwSize: u32::try_from(size_of::<PROCESSENTRY32W>()).unwrap_or(0),
        ..PROCESSENTRY32W::default()
    };
    // SAFETY: `entry` is valid for writes and `dwSize` is set.
    let mut more = unsafe { Process32FirstW(snapshot, &mut entry) } != 0;
    while more {
        if here.contains(&entry.th32ProcessID) {
            let name: Vec<u16> = entry
                .szExeFile
                .iter()
                .copied()
                .take_while(|c| *c != 0)
                .collect();
            names.push(String::from_utf16_lossy(&name));
        }
        // SAFETY: as above.
        more = unsafe { Process32NextW(snapshot, &mut entry) } != 0;
    }
    // SAFETY: opened above, closed once.
    unsafe { CloseHandle(snapshot) };
    names
}

/// Seconds since 1970, for the daily check. A clock before that is 0.
#[allow(
    clippy::disallowed_types,
    clippy::disallowed_methods,
    reason = "infrastructure::win32 reads the clock for the application layer"
)]
pub(super) fn seconds_since_1970() -> u64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    since.map_or(0, |s| s.as_secs())
}

/// Gives the memory used by a closed window back to Windows.
pub(super) fn trim_working_set() {
    // SAFETY: pseudo-handle of this process; (-1, -1) asks to trim the working set.
    unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) };
}

#[cfg(test)]
mod tests {
    use windows_sys::Win32::Storage::FileSystem::GetShortPathNameW;

    use super::*;

    #[test]
    fn facts_of_this_machine_are_readable() {
        let _theme = taskbar_theme();
        let local = local_app_data().unwrap();
        assert!(local.is_absolute() && local.is_dir());
        let exe = exe_dir().unwrap();
        assert!(exe.is_dir() && !file_exists(&exe));
        let temporary = temporary_folder().unwrap();
        assert!(temporary.is_dir() && !temporary.display().to_string().contains('~'));
        trim_working_set();
    }

    #[test]
    fn a_short_path_becomes_the_long_one() {
        let long = Path::new(r"C:\Program Files");
        let mut short = [0_u16; 64];
        let name = wide(&long.display().to_string());
        // SAFETY: NUL-terminated text; `short` is valid for the length given.
        let n = unsafe { GetShortPathNameW(name.as_ptr(), short.as_mut_ptr(), 64) };
        let short = String::from_utf16_lossy(&short[..usize::try_from(n).unwrap()]);
        assert_eq!(long_path(Path::new(&short)).unwrap(), long, "{short}");
        assert_eq!(long_path(Path::new(r"C:\okey-khong-co")), None);
    }

    #[test]
    fn targets_are_looked_at_only_on_this_computer() {
        let here = system_folder().unwrap().display().to_string();
        assert!(!is_remote_drive(&here) && is_remote_drive(r"\\nas\x"));
        assert_eq!(target_health(&here), ShortcutHealth::Ok);
        let gone = format!(r"{here}\okey-test-khong-ton-tai");
        assert_eq!(target_health(&gone), ShortcutHealth::Broken);
        assert_eq!(target_health(r"\\nas\x"), ShortcutHealth::NotChecked);
        assert!(is_at_hand(&here) && !is_at_hand(r"\\nas\x"));
        // A junction every Windows has; it stays on this computer.
        assert!(!leads_elsewhere(r"C:\Documents and Settings\x"));
        let _depends_on_how_the_tests_were_started = is_elevated();
    }

    #[test]
    fn processes_of_this_session_are_listed_by_file_name_only() {
        let names = process_names();
        assert!(names.iter().all(|n| !n.contains('\\')));
    }
}
