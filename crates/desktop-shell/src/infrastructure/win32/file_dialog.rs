//! File dialogs of Windows, and the one file the user picks there: saves the activity log, a
//! failure report or the macros, reads a macro file. Runs in the helper process only: a dialog
//! leaves about 200 handles behind.

#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "reads or writes the one file the user chose in the dialog"
)]

use std::io::Read;
use std::path::{Path, PathBuf};

use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx,
};
use windows_sys::Win32::UI::Controls::Dialogs::{
    CommDlgExtendedError, GetOpenFileNameW, GetSaveFileNameW, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY,
    OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};

use super::{quiet_crash, wide};
use crate::application::launching::OpenFailure;

/// Most text taken: the log is at most about 1 MB, its readable form about twice that; the
/// macros are at most 7 MB. Also the largest file read.
pub(super) const MAX_TEXT: u64 = 8 * 1024 * 1024;
/// Longest path accepted from the dialog, in UTF-16 units.
const PATH_UNITS: usize = 32_768;

/// Which dialog.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Dialog {
    /// Where to save; the name offered.
    Save(&'static str),
    /// Which file to read.
    Open,
}

/// Asks where to save, `name` is offered; then reads the text and writes it there.
///
/// WHY in this order: programs of others run inside the dialog, and a crash of one of them may
/// leave the memory of this process on the disk. The text is not in it yet.
pub(super) fn save_from(mut input: impl Read, name: &'static str) -> Result<(), OpenFailure> {
    // Nothing to save means that somebody else started this helper: no dialog then.
    let mut first = [0_u8; 1];
    input
        .read_exact(&mut first)
        .map_err(|_| OpenFailure::Other)?;
    let path = ask_for_path(Dialog::Save(name))?;
    quiet_crash::keep_memory_private();
    write(&path, &read_text(first.as_slice().chain(input))?)
}

/// Content of the file the user picks.
pub(super) fn pick() -> Result<Vec<u8>, OpenFailure> {
    let path = ask_for_path(Dialog::Open)?;
    quiet_crash::keep_memory_private();
    read(&path)
}

/// Reads a plain file of limited size.
fn read(path: &Path) -> Result<Vec<u8>, OpenFailure> {
    let file = std::fs::File::open(path).map_err(failure)?;
    let facts = file.metadata().map_err(failure)?;
    if !facts.is_file() || facts.len() > MAX_TEXT {
        return Err(OpenFailure::Other);
    }
    let mut bytes = Vec::new();
    let read = file.take(MAX_TEXT + 1).read_to_end(&mut bytes);
    // It may have grown since.
    if read.map_err(failure)? as u64 > MAX_TEXT {
        return Err(OpenFailure::Other);
    }
    Ok(bytes)
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "used as the argument of map_err"
)]
fn failure(error: std::io::Error) -> OpenFailure {
    match error.kind() {
        std::io::ErrorKind::PermissionDenied => OpenFailure::Denied,
        _ => OpenFailure::Other,
    }
}

fn read_text(input: impl Read) -> Result<String, OpenFailure> {
    let mut text = String::new();
    let read = input.take(MAX_TEXT).read_to_string(&mut text);
    if read.is_err() || text.is_empty() {
        return Err(OpenFailure::Other);
    }
    Ok(text)
}

fn ask_for_path(which: Dialog) -> Result<PathBuf, OpenFailure> {
    let (name, flags) = match which {
        Dialog::Save(name) => (name, OFN_OVERWRITEPROMPT),
        Dialog::Open => ("", OFN_FILEMUSTEXIST),
    };
    let mut buffer = offered(name);
    // Pairs of name and pattern, each with its end, and an empty one.
    let (filter, extension) = (wide("*.txt\0*.txt\0"), wide("txt"));
    let mut dialog = OPENFILENAMEW {
        lStructSize: u32::try_from(size_of::<OPENFILENAMEW>()).unwrap_or(0),
        lpstrFilter: filter.as_ptr(),
        lpstrFile: buffer.as_mut_ptr(),
        nMaxFile: u32::try_from(PATH_UNITS).unwrap_or(0),
        lpstrDefExt: extension.as_ptr(),
        Flags: flags | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY | OFN_NOCHANGEDIR,
        ..OPENFILENAMEW::default()
    };
    // SAFETY: complete structure; its texts and the buffer, valid for `nMaxFile` units,
    // outlive the call. The dialog uses COM objects, so COM is started first; the process ends
    // right after, which closes it.
    let (chosen, error) = unsafe {
        let _started = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let chosen = match which {
            Dialog::Save(_) => GetSaveFileNameW(&mut dialog),
            Dialog::Open => GetOpenFileNameW(&mut dialog),
        };
        (chosen, CommDlgExtendedError())
    };
    if chosen == 0 {
        return Err(why_none(error));
    }
    chosen_path(&buffer)
}

/// Room for a path, starting with the name offered.
fn offered(name: &str) -> Vec<u16> {
    let mut buffer: Vec<u16> = name.encode_utf16().collect();
    buffer.resize(PATH_UNITS, 0);
    buffer
}

/// Why the dialog gave no path: closing it is no error.
fn why_none(error: u32) -> OpenFailure {
    if error == 0 {
        OpenFailure::Cancelled
    } else {
        OpenFailure::Other
    }
}

/// The path in the buffer. A name that is no valid text is refused: changing it would write
/// to another file than the one the user chose.
fn chosen_path(buffer: &[u16]) -> Result<PathBuf, OpenFailure> {
    let end = buffer.iter().position(|c| *c == 0).unwrap_or(0);
    let path = String::from_utf16(buffer.get(..end).unwrap_or(&[]));
    match path {
        Ok(path) if !path.is_empty() => Ok(PathBuf::from(path)),
        _ => Err(OpenFailure::Other),
    }
}

/// Writes the file with a mark that tells older programs the text is UTF-8.
fn write(path: &Path, text: &str) -> Result<(), OpenFailure> {
    std::fs::write(path, format!("\u{feff}{text}")).map_err(failure)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::win32::link_reader::tests::Folder;

    #[test]
    fn the_text_is_written_as_it_came_and_problems_are_told() {
        let folder = Folder::new();
        let path = folder.0.join("nhật ký.txt");
        let text = read_text("dòng một\r\n".as_bytes()).unwrap();
        write(&path, &text).unwrap();
        assert_eq!(
            std::fs::read(&path).unwrap(),
            "\u{feff}dòng một\r\n".as_bytes()
        );
        assert_eq!(read(&path).unwrap(), "\u{feff}dòng một\r\n".as_bytes());
        assert!(read(&folder.0).is_err());
        assert!(read(&folder.0.join("khong-co")).is_err());
        let large = folder.0.join("lon.txt");
        std::fs::File::create(&large)
            .unwrap()
            .set_len(MAX_TEXT + 1)
            .unwrap();
        assert_eq!(read(&large), Err(OpenFailure::Other));
        // A folder is not a file.
        assert!(write(&folder.0, &text).is_err());
        assert_eq!(read_text(&b""[..]), Err(OpenFailure::Other));
        assert_eq!(read_text(&b"\xFF"[..]), Err(OpenFailure::Other));
    }

    #[test]
    fn the_path_of_the_dialog_is_taken_as_it_is_or_not_at_all() {
        let offered = offered("ten.txt");
        assert_eq!(offered.len(), PATH_UNITS);
        assert_eq!(chosen_path(&offered), Ok(PathBuf::from("ten.txt")));
        assert_eq!(chosen_path(&[0; 4]), Err(OpenFailure::Other));
        assert_eq!(chosen_path(&[0x41, 0xD800, 0]), Err(OpenFailure::Other));
        assert_eq!(chosen_path(&[0x41; 4]), Err(OpenFailure::Other), "no end");
        assert_eq!(why_none(0), OpenFailure::Cancelled);
        assert_eq!(why_none(0x3003), OpenFailure::Other);
    }
}
