//! Notes in the data folder that OKey failed, at the moment it does, and lets Windows end it as
//! before. Nothing of what OKey was working on
//! is written: the message of a Rust failure may quote it and is never looked at.
//!
//! Not noted, because Windows ends the program without calling anything: running out of memory,
//! `abort`, and damage Windows or the compiler finds by itself (fail fast).

use std::fmt::{self, Write};
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::FromRawHandle;
use std::path::{Component, Path, Prefix};
use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use privacy_permissions::domain::connection::Version;
use privacy_permissions::domain::crash::{CrashCause, CrashNote, MAX_NOTE_BYTES, SourcePlace};
use windows_sys::Win32::Foundation::{GENERIC_WRITE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CREATE_NEW, CreateDirectoryW, CreateFileW, DeleteFileW, FILE_ATTRIBUTE_NORMAL,
};
use windows_sys::Win32::System::Diagnostics::Debug::{
    EXCEPTION_POINTERS, SetUnhandledExceptionFilter,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};

use super::{privacy_system, wide};
use crate::infrastructure::storage::crash_file::CRASH_FILE;

/// `EXCEPTION_CONTINUE_SEARCH`: Windows goes on as if nobody had looked.
const GO_ON: i32 = 0;

/// Everything the note needs, made ready while OKey is well.
struct Ready {
    folder: Vec<u16>,
    file: Vec<u16>,
    version: Version,
    /// Where `okey.exe` is in memory.
    program: (usize, usize),
}

static READY: OnceLock<Ready> = OnceLock::new();
/// A failure is being noted, or nothing may be any more. The first one counts; one while
/// writing only ends OKey.
static NOTING: AtomicBool = AtomicBool::new(false);

/// Takes the hook of Rust away, which prints the message of a failure: it may quote what is
/// being typed, and somebody may have led the output into a file. Has to come before anything
/// can fail; notes start with [`note_failures`].
pub(super) fn be_silent() {
    std::panic::set_hook(Box::new(|failure| {
        let place = failure.location();
        let place = place.and_then(|l| SourcePlace::of(l.file(), l.line()));
        note(CrashCause::Program(place));
    }));
}

/// OKey was removed from this computer: nothing is written any more.
pub(super) fn note_nothing_more() {
    NOTING.store(true, Ordering::SeqCst);
}

/// A path for calls of Windows: also a long one, and as it is, whatever is in its name.
fn for_windows(path: &Path) -> Vec<u16> {
    let whole = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
    let is_on_drive = matches!(
        whole.components().next(),
        Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_))
    );
    let start = if is_on_drive { r"\\?\" } else { "" };
    let units = start.encode_utf16().chain(whole.as_os_str().encode_wide());
    units.chain(std::iter::once(0)).collect()
}

/// From here on a failure of this process leaves a note in `folder`.
pub(super) fn note_failures(folder: &Path, version: Version) {
    let ready = Ready {
        folder: for_windows(folder),
        file: for_windows(&folder.join(CRASH_FILE)),
        version,
        program: program_in_memory(),
    };
    if READY.set(ready).is_err() {
        return;
    }
    // SAFETY: a function that lives as long as the program.
    unsafe { SetUnhandledExceptionFilter(Some(windows_stops_okey)) };
}

/// First address of `okey.exe` and its length, from the header Windows loaded with it.
fn program_in_memory() -> (usize, usize) {
    /// Offset of the offset of the header, and of the size of the image in the header.
    const HEADER: usize = 0x3C;
    const SIZE_OF_IMAGE: usize = 0x50;
    // SAFETY: the module of the program itself starts with these headers and stays loaded; both
    // numbers are inside them.
    unsafe {
        let base = GetModuleHandleW(null()).cast::<u8>().cast_const();
        let header: u32 = base.add(HEADER).cast::<u32>().read_unaligned();
        let size = base.add(header as usize + SIZE_OF_IMAGE).cast::<u32>();
        (base as usize, size.read_unaligned() as usize)
    }
}

/// Offset of an address in the program; `None` outside of it.
fn offset_in((base, size): (usize, usize), address: usize) -> Option<u32> {
    let offset = address.checked_sub(base).filter(|o| *o < size)?;
    u32::try_from(offset).ok()
}

/// Called by Windows, on the thread that failed. Takes no memory from Rust: the failure may be
/// about just that.
unsafe extern "system" fn windows_stops_okey(failure: *const EXCEPTION_POINTERS) -> i32 {
    // SAFETY: Windows passes valid pointers for the time of this call; checked for null all the
    // same.
    let record = unsafe { failure.as_ref().and_then(|f| f.ExceptionRecord.as_ref()) };
    if let (Some(record), Some(ready)) = (record, READY.get()) {
        note(CrashCause::System {
            code: record.ExceptionCode.cast_unsigned(),
            offset: offset_in(ready.program, record.ExceptionAddress as usize),
        });
    }
    GO_ON
}

/// Text in a fixed place; what does not fit is an error.
struct Page {
    bytes: [u8; MAX_NOTE_BYTES],
    used: usize,
}

impl Write for Page {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let end = self.used + text.len();
        let room = self.bytes.get_mut(self.used..end).ok_or(fmt::Error)?;
        room.copy_from_slice(text.as_bytes());
        self.used = end;
        Ok(())
    }
}

fn note(cause: CrashCause<'_>) {
    let Some(ready) = READY.get() else {
        return;
    };
    if NOTING.swap(true, Ordering::SeqCst) {
        return;
    }
    let note = CrashNote {
        version: ready.version,
        at: privacy_system::now(),
        cause,
    };
    let mut page = Page {
        bytes: [0; MAX_NOTE_BYTES],
        used: 0,
    };
    if write!(page, "{note}").is_ok()
        && let Some(text) = page.bytes.get(..page.used)
    {
        write_new(&ready.folder, &ready.file, text);
    }
}

/// Puts the note in the place of an older one. When that is not possible there is none.
#[allow(
    clippy::disallowed_types,
    reason = "the one file of this module; the path was made ready before"
)]
fn write_new(folder: &[u16], file: &[u16], text: &[u8]) {
    // SAFETY: NUL-terminated paths that outlive the calls. The old file is deleted, not written
    // over: a planted link would send the text into a file that is not OKey's.
    let handle = unsafe {
        CreateDirectoryW(folder.as_ptr(), null());
        DeleteFileW(file.as_ptr());
        CreateFileW(
            file.as_ptr(),
            GENERIC_WRITE,
            0,
            null(),
            CREATE_NEW,
            FILE_ATTRIBUTE_NORMAL,
            null_mut(),
        )
    };
    if handle != INVALID_HANDLE_VALUE {
        // SAFETY: opened above and owned by nothing else; closed when it is dropped.
        let mut file = unsafe { std::fs::File::from_raw_handle(handle) };
        // Half a note is no note: the next start deletes it.
        let _whole_or_nothing = io::Write::write_all(&mut file, text);
    }
}

/// Build number of Windows, which tells the versions apart. Read only.
pub(super) fn windows_build() -> Option<u32> {
    let key = wide(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
    let name = wide("CurrentBuildNumber");
    let mut value = [0_u16; 16];
    let mut size = u32::try_from(size_of_val(&value)).ok()?;
    // SAFETY: NUL-terminated names; `value` is valid for `size` bytes and only a text is
    // accepted, which Windows ends with NUL.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            value.as_mut_ptr().cast(),
            &mut size,
        )
    };
    let digits = value.split(|c| *c == 0).next()?;
    let number = String::from_utf16(digits).ok()?.parse().ok();
    number.filter(|_| status == 0)
}

#[cfg(test)]
#[path = "crash_note_tests.rs"]
mod tests;
