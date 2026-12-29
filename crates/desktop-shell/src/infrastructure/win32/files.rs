//! Replacing a file as a whole.

use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr::null;

use windows_sys::Win32::Storage::FileSystem::{REPLACEFILE_WRITE_THROUGH, ReplaceFileW};

fn wide_path(path: &Path) -> Vec<u16> {
    path.as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// Puts `new` in the place of `target` in one step, keeping the old content as `backup`.
///
/// # Errors
///
/// The error of Windows.
pub fn replace_file(new: &Path, target: &Path, backup: &Path) -> io::Result<()> {
    let (target, new, backup) = (wide_path(target), wide_path(new), wide_path(backup));
    // SAFETY: three NUL-terminated paths that outlive the call; the reserved parameters are
    // null as documented.
    let ok = unsafe {
        ReplaceFileW(
            target.as_ptr(),
            new.as_ptr(),
            backup.as_ptr(),
            REPLACEFILE_WRITE_THROUGH,
            null(),
            null(),
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
