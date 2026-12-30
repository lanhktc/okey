//! Opens a shortcut through a short-lived second process of OKey: the shell parts Windows loads
//! for this stay behind in the process that asked — 194 handles and 6 threads measured.
//!
//! This is the only place where OKey starts a process or opens something.

use std::io::{Read, Write};
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx,
};
use windows_sys::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_ACCESS_DISABLED_BY_POLICY, ERROR_BAD_NET_NAME, ERROR_BAD_NETPATH,
    ERROR_CANCELLED, ERROR_FILE_NOT_FOUND, ERROR_NO_ASSOCIATION, ERROR_PATH_NOT_FOUND,
    GetLastError,
};
use windows_sys::Win32::UI::Shell::{
    SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, SW_SHOWNORMAL};

use super::{file_dialog, link_reader, quiet_crash, system, text_tools_window, wide};
use crate::application::launching::{
    MAX_PICTURE_BYTES, MAX_REQUEST_BYTES, OpenFailure, decode_picture_request, decode_pictures,
    decode_request, encode_picture_request, encode_pictures, encode_request, exit_code,
    result_of_exit_code,
};
use crate::domain::launcher::BOARD_CAPACITY;
use crate::domain::shortcut::{IconSource, ShortcutTarget, TargetKind};

/// Argument that makes `okey.exe` a helper. It carries no target: that comes through the
/// standard input.
const HELPER_ARGUMENT: &str = "--open-shortcut";
/// Argument that makes `okey.exe` a helper that only reads: it answers which pictures links
/// and documents have, and opens nothing.
const PICTURE_ARGUMENT: &str = "--read-pictures";
/// Argument that makes `okey.exe` a helper that asks where to save the activity log and writes
/// it there: the dialog would leave about 200 handles behind in OKey.
const EXPORT_ARGUMENT: &str = "--export-log";
/// The same for the failure report.
const EXPORT_CRASH_ARGUMENT: &str = "--export-crash";
/// The same for the macros.
const EXPORT_MACROS_ARGUMENT: &str = "--export-macros";
/// Argument that makes `okey.exe` a helper that lets the user pick a macro file and answers
/// with its content.
const PICK_ARGUMENT: &str = "--pick-macro-file";
/// Argument that makes `okey.exe` a helper that lets the user choose files for shortcuts and
/// answers with their paths. It opens nothing.
const SHORTCUTS_ARGUMENT: &str = "--pick-shortcuts";
/// Names offered when saving.
const LOG_NAME: &str = "okey-nhat-ky.txt";
const CRASH_NAME: &str = "okey-bao-loi.txt";
const MACROS_NAME: &str = "okey-go-tat.txt";
/// Most files taken from one dialog: more than fit on the board.
const MAX_PICKED: usize = 2 * BOARD_CAPACITY;
/// Most bytes of their paths, as many as [`MAX_PICKED`] long ones.
const MAX_PICKED_BYTES: u64 = 1024 * 1024;
/// How long the pictures may take; after that the shortcuts get the general one.
const PICTURE_WAIT: Duration = Duration::from_secs(5);

/// What a helper process was started for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Helper {
    /// Open one shortcut.
    Open,
    /// Read pictures.
    Pictures,
    /// Save the activity log where the user says.
    ExportLog,
    /// Save the failure report where the user says.
    ExportCrash,
    /// Save the macros where the user says.
    ExportMacros,
    /// Read the file the user picks.
    PickMacroFile,
    /// Answer with the files the user chooses for shortcuts.
    PickShortcuts,
    /// Show the window that converts text.
    TextTools,
}

/// The helper this process was started as, if any.
#[allow(
    clippy::disallowed_methods,
    reason = "the helper is recognized by its only argument"
)]
pub(super) fn helper() -> Option<Helper> {
    let argument = std::env::args_os().nth(1)?;
    if argument == HELPER_ARGUMENT {
        Some(Helper::Open)
    } else if argument == PICTURE_ARGUMENT {
        Some(Helper::Pictures)
    } else if argument == EXPORT_ARGUMENT {
        Some(Helper::ExportLog)
    } else if argument == EXPORT_CRASH_ARGUMENT {
        Some(Helper::ExportCrash)
    } else if argument == EXPORT_MACROS_ARGUMENT {
        Some(Helper::ExportMacros)
    } else if argument == PICK_ARGUMENT {
        Some(Helper::PickMacroFile)
    } else if argument == SHORTCUTS_ARGUMENT {
        Some(Helper::PickShortcuts)
    } else if argument == text_tools_window::ARGUMENT {
        Some(Helper::TextTools)
    } else {
        None
    }
}

/// The helper: reads one request, serves it, returns the exit code.
#[allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "the request comes through the standard input, the answer leaves the same way"
)]
///
/// `version`: of the product, to show.
pub(super) fn run_helper(helper: Helper, version: &str) -> i32 {
    match helper {
        Helper::Open => exit_code(serve(std::io::stdin())),
        Helper::Pictures => {
            let answer = serve_pictures(std::io::stdin());
            let sent = std::io::stdout().write_all(answer.as_bytes());
            i32::from(sent.is_err())
        }
        // Something may be opened from a dialog, and it must keep its crash reports. Nothing
        // of the user is in this process before the dialog is closed.
        Helper::ExportLog => {
            quiet_crash::restore_default();
            exit_code(file_dialog::save_from(std::io::stdin(), LOG_NAME))
        }
        Helper::ExportCrash => {
            quiet_crash::restore_default();
            exit_code(file_dialog::save_from(std::io::stdin(), CRASH_NAME))
        }
        Helper::ExportMacros => {
            quiet_crash::restore_default();
            exit_code(file_dialog::save_from(std::io::stdin(), MACROS_NAME))
        }
        Helper::PickMacroFile => {
            quiet_crash::restore_default();
            let sent = file_dialog::pick().and_then(|bytes| {
                let sent = std::io::stdout().write_all(&bytes);
                sent.map_err(|_| OpenFailure::Other)
            });
            exit_code(sent)
        }
        Helper::PickShortcuts => {
            quiet_crash::restore_default();
            // A path holds no line break.
            let sent = file_dialog::pick_paths().and_then(|paths| {
                let sent = std::io::stdout().write_all(paths.join("\n").as_bytes());
                sent.map_err(|_| OpenFailure::Other)
            });
            exit_code(sent)
        }
        // The text of the user is in this process, so its memory stays private to the end.
        Helper::TextTools => text_tools_window::run(version),
    }
}

/// Answers a request for pictures.
fn serve_pictures(input: impl Read) -> String {
    let mut bytes = Vec::new();
    // An unreadable request is an empty one: no picture.
    let _read = input.take(MAX_PICTURE_BYTES).read_to_end(&mut bytes);
    let paths = decode_picture_request(&bytes);
    let pictures = paths
        .into_iter()
        .map(|p| p.and_then(link_reader::picture_of));
    encode_pictures(&pictures.collect::<Vec<_>>())
}

fn serve(input: impl Read) -> Result<(), OpenFailure> {
    let mut bytes = Vec::new();
    input
        .take(MAX_REQUEST_BYTES)
        .read_to_end(&mut bytes)
        .map_err(|_| OpenFailure::Other)?;
    // Classified again: only a kind of target OKey would have accepted is opened.
    let target = decode_request(&bytes).ok_or(OpenFailure::Other)?;
    open_here(&target)
}

/// Checks that exactly this file or folder is there.
///
/// WHY: for a name that does not exist, Windows also tries `name.bat`, `name.exe` and others;
/// and a folder may have been replaced by a script of the same name.
fn is_what_it_was(target: &ShortcutTarget) -> Result<(), OpenFailure> {
    if target.kind() == TargetKind::WebUrl {
        return Ok(());
    }
    let facts = match Path::new(target.location()).metadata() {
        Ok(facts) => facts,
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            return Err(OpenFailure::Denied);
        }
        Err(_) => return Err(OpenFailure::NotFound),
    };
    if facts.is_dir() == (target.kind() == TargetKind::Folder) {
        Ok(())
    } else {
        Err(OpenFailure::NotFound)
    }
}

/// Opens a target like a double click in Explorer: default action, no arguments, the rights
/// of this process, every warning of Windows left on.
#[allow(
    clippy::disallowed_methods,
    reason = "the single place that opens something, in the helper process only"
)]
fn open_here(target: &ShortcutTarget) -> Result<(), OpenFailure> {
    is_what_it_was(target)?;
    // The opened application must keep its crash reports: it inherits the mode of this process.
    quiet_crash::restore_default();
    let file = match target.kind() {
        // With the separator nothing but a folder can be meant.
        TargetKind::Folder => format!("{}\\", target.location().trim_end_matches('\\')),
        _ => target.location().to_owned(),
    };
    let file = wide(&file);
    let folder = match target.kind() {
        TargetKind::WebUrl | TargetKind::Folder => None,
        _ => Path::new(target.location()).parent(),
    };
    let folder = folder.map(|f| wide(&f.display().to_string()));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: u32::try_from(size_of::<SHELLEXECUTEINFOW>()).unwrap_or(0),
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpFile: file.as_ptr(),
        lpDirectory: folder.as_ref().map_or(std::ptr::null(), |f| f.as_ptr()),
        nShow: SW_SHOWNORMAL,
        ..SHELLEXECUTEINFOW::default()
    };
    // SAFETY: complete structure with NUL-terminated texts that outlive the call. Some handlers
    // are COM objects, so COM is started first; the helper ends right after, which closes it.
    // The error is read right after the call, before any other one.
    let error = unsafe {
        let _started = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        if ShellExecuteExW(&mut info) != 0 {
            return Ok(());
        }
        GetLastError()
    };
    Err(failure_of(error))
}

/// Meaning of an error of Windows for the user.
fn failure_of(error: u32) -> OpenFailure {
    match error {
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND | ERROR_BAD_NETPATH | ERROR_BAD_NET_NAME => {
            OpenFailure::NotFound
        }
        ERROR_NO_ASSOCIATION => OpenFailure::NoProgram,
        ERROR_ACCESS_DENIED | ERROR_ACCESS_DISABLED_BY_POLICY => OpenFailure::Denied,
        ERROR_CANCELLED => OpenFailure::Cancelled,
        _ => OpenFailure::Other,
    }
}

/// Opens a target through a helper process and waits for its answer. Runs on a short-lived
/// thread: Windows may be asking the user something meanwhile.
pub(super) fn open(target: &ShortcutTarget) -> Result<(), OpenFailure> {
    let exe = system::exe_path().ok_or(OpenFailure::Other)?;
    open_with(&exe, target)
}

fn open_with(exe: &Path, target: &ShortcutTarget) -> Result<(), OpenFailure> {
    ask_helper(exe, HELPER_ARGUMENT, &encode_request(target))
}

/// Starts a helper that shows something to the user, gives it `request`, waits for its answer.
#[allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "starts okey.exe itself as the helper, nothing else"
)]
fn ask_helper(exe: &Path, argument: &str, request: &str) -> Result<(), OpenFailure> {
    use std::process::{Command, Stdio};
    let mut helper = Command::new(exe)
        .arg(argument)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| OpenFailure::Other)?;
    // The user just clicked in OKey, so OKey may hand on the right to come to the front;
    // otherwise the opened window could stay behind.
    // SAFETY: plain value.
    unsafe { AllowSetForegroundWindow(helper.id()) };
    let sent = helper
        .stdin
        .take()
        .is_some_and(|mut pipe| pipe.write_all(request.as_bytes()).is_ok());
    let status = helper.wait().map_err(|_| OpenFailure::Other)?;
    // First what the helper says: it does not read the whole text when the user cancels.
    result_of_exit_code(status.code().unwrap_or(-1))?;
    if sent {
        Ok(())
    } else {
        Err(OpenFailure::Other)
    }
}

/// Lets a helper process ask the user where to save `text`, and waits for it. Runs on a
/// short-lived thread. Closing the dialog is [`OpenFailure::Cancelled`].
pub(super) fn export_log(text: &str) -> Result<(), OpenFailure> {
    let exe = system::exe_path().ok_or(OpenFailure::Other)?;
    ask_helper(&exe, EXPORT_ARGUMENT, text)
}

/// The same for the failure report.
pub(super) fn export_crash(text: &str) -> Result<(), OpenFailure> {
    let exe = system::exe_path().ok_or(OpenFailure::Other)?;
    ask_helper(&exe, EXPORT_CRASH_ARGUMENT, text)
}

/// The same for the macros.
pub(super) fn export_macros(text: &str) -> Result<(), OpenFailure> {
    let exe = system::exe_path().ok_or(OpenFailure::Other)?;
    ask_helper(&exe, EXPORT_MACROS_ARGUMENT, text)
}

/// Lets a helper process ask the user for a macro file; its content. Runs on a short-lived
/// thread.
pub(super) fn pick_macro_file() -> Result<Vec<u8>, OpenFailure> {
    let exe = system::exe_path().ok_or(OpenFailure::Other)?;
    pick_with(&exe, PICK_ARGUMENT, file_dialog::MAX_TEXT)
}

/// Lets a helper process ask the user for files that become shortcuts; their paths, which are
/// looked at like dropped ones. Runs on a short-lived thread.
pub(super) fn pick_shortcuts() -> Result<Vec<String>, OpenFailure> {
    let exe = system::exe_path().ok_or(OpenFailure::Other)?;
    pick_shortcuts_with(&exe)
}

fn pick_shortcuts_with(exe: &Path) -> Result<Vec<String>, OpenFailure> {
    pick_with(exe, SHORTCUTS_ARGUMENT, MAX_PICKED_BYTES).map(|bytes| decode_paths(&bytes))
}

/// One path per line, as many as can matter. They come from another process: what they lead to
/// is decided where dropped items are looked at.
fn decode_paths(bytes: &[u8]) -> Vec<String> {
    let text = std::str::from_utf8(bytes).unwrap_or_default();
    let paths = text.split('\n').filter(|path| !path.is_empty());
    paths.take(MAX_PICKED).map(str::to_owned).collect()
}

#[allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "starts okey.exe itself as the helper, nothing else"
)]
fn pick_with(exe: &Path, argument: &str, limit: u64) -> Result<Vec<u8>, OpenFailure> {
    use std::process::{Command, Stdio};
    let mut helper = Command::new(exe)
        .arg(argument)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| OpenFailure::Other)?;
    // SAFETY: plain value. The user just clicked in OKey: the dialog may come to the front.
    unsafe { AllowSetForegroundWindow(helper.id()) };
    let mut bytes = Vec::new();
    let read = helper.stdout.take().map(|pipe| {
        let mut pipe = pipe.take(limit + 1);
        pipe.read_to_end(&mut bytes)
    });
    let status = helper.wait().map_err(|_| OpenFailure::Other)?;
    result_of_exit_code(status.code().unwrap_or(-1))?;
    match read {
        Some(Ok(_)) if bytes.len() as u64 <= limit => Ok(bytes),
        _ => Err(OpenFailure::Other),
    }
}

/// Starts the process with the window that converts text and lets it be: no text goes there,
/// nothing is waited for, no handle is kept. Runs on a short-lived thread.
pub(super) fn open_text_tools() -> Result<(), OpenFailure> {
    let exe = system::exe_path().ok_or(OpenFailure::Other)?;
    start_text_tools(&exe)
}

#[allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "starts okey.exe itself as the helper, nothing else"
)]
fn start_text_tools(exe: &Path) -> Result<(), OpenFailure> {
    use std::process::{Command, Stdio};
    let helper = Command::new(exe)
        .arg(text_tools_window::ARGUMENT)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| OpenFailure::Other)?;
    // SAFETY: plain value. The user just clicked in OKey: the window may come to the front.
    unsafe { AllowSetForegroundWindow(helper.id()) };
    Ok(())
}

/// Pictures of links and documents, read by a helper process. Runs on a short-lived thread.
/// Whatever goes wrong, the answer is "no picture" for the paths concerned.
pub(super) fn pictures_of(paths: &[String]) -> Vec<Option<IconSource>> {
    let exe = system::exe_path();
    let answer = exe.and_then(|exe| ask_for_pictures(&exe, paths, PICTURE_WAIT));
    decode_pictures(&answer.unwrap_or_default(), paths.len())
}

#[allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "starts okey.exe itself as the helper; a thread reads the answer so that waiting can end"
)]
fn ask_for_pictures(exe: &Path, paths: &[String], wait: Duration) -> Option<Vec<u8>> {
    use std::process::{Command, Stdio};
    let mut helper = Command::new(exe)
        .arg(PICTURE_ARGUMENT)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let (mut request, answer) = (helper.stdin.take()?, helper.stdout.take()?);
    let text = encode_picture_request(paths);
    let (sender, received) = mpsc::channel();
    let read = move || {
        let sent = request.write_all(text.as_bytes()).is_ok();
        // Closed: the helper sees the end of the request.
        drop(request);
        let mut bytes = Vec::new();
        let read = answer.take(MAX_PICTURE_BYTES).read_to_end(&mut bytes);
        if sent && read.is_ok() {
            // Nobody waits any more when the time is over.
            let _late = sender.send(bytes);
        }
    };
    // Not `thread::spawn`: that ends OKey when Windows has no thread left. Without one the
    // sender is gone and there is no answer.
    let reader = std::thread::Builder::new().spawn(read);
    let answer = received.recv_timeout(wait).ok();
    // Usually it has ended already. A stuck one (a slow network) is stopped: it only reads.
    let _ended = helper.kill();
    let _reaped = helper.wait();
    let _done = reader.map(std::thread::JoinHandle::join);
    answer
}

#[cfg(test)]
#[path = "opener_tests.rs"]
mod tests;
