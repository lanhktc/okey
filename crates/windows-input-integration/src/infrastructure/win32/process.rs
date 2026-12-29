//! Process queries for the context thread: executable name (→ `AppId`) and integrity level.
//! Read-only; OKey never changes its own or another process's privilege.

use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::Security::{
    GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, IsValidSid,
    TOKEN_MANDATORY_LABEL, TOKEN_QUERY, TokenIntegrityLevel,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};

use crate::domain::app_id::AppId;
use crate::domain::context::Privilege;

/// Closes a kernel handle on drop.
struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: the handle was opened by us and is closed exactly once.
            unsafe { CloseHandle(self.0) };
        }
    }
}

fn open_process(pid: u32) -> Option<OwnedHandle> {
    // SAFETY: plain values; a null result is handled.
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    (!h.is_null()).then_some(OwnedHandle(h))
}

/// Application id of a process: executable file name only (no path, no title).
pub fn app_id_of(pid: u32) -> Option<AppId> {
    let process = open_process(pid)?;
    let mut buf = [0_u16; 1024];
    let mut len = u32::try_from(buf.len()).unwrap_or(0);
    // SAFETY: `buf` is valid for `len` UTF-16 units; `len` is updated to the written length.
    let ok = unsafe {
        QueryFullProcessImageNameW(process.0, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len)
    } != 0;
    if !ok {
        return None;
    }
    let path = String::from_utf16_lossy(buf.get(..usize::try_from(len).ok()?)?);
    let id = AppId::from_image_path(&path);
    buf.iter_mut().for_each(|u| *u = 0);
    id
}

/// Mandatory integrity RID of a process token.
fn integrity_of_handle(process: HANDLE) -> Option<u32> {
    let mut token: HANDLE = null_mut();
    // SAFETY: `token` is valid for writes; closed by OwnedHandle.
    if unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) } == 0 {
        return None;
    }
    let token = OwnedHandle(token);
    let mut needed = 0_u32;
    // SAFETY: size query with a null buffer of length 0.
    unsafe { GetTokenInformation(token.0, TokenIntegrityLevel, null_mut(), 0, &mut needed) };
    let minimum = u32::try_from(size_of::<TOKEN_MANDATORY_LABEL>()).ok()?;
    if needed < minimum || needed > 4_096 {
        return None;
    }
    // WHY: u64 storage keeps TOKEN_MANDATORY_LABEL (which holds a pointer) correctly aligned.
    let mut buf = vec![0_u64; usize::try_from(needed).ok()?.div_ceil(8)];
    // SAFETY: `buf` provides at least `needed` writable bytes.
    if unsafe {
        GetTokenInformation(
            token.0,
            TokenIntegrityLevel,
            buf.as_mut_ptr().cast(),
            needed,
            &mut needed,
        )
    } == 0
    {
        return None;
    }
    // SAFETY: on success the buffer starts with a TOKEN_MANDATORY_LABEL whose SID points into it.
    let sid = unsafe { (*buf.as_ptr().cast::<TOKEN_MANDATORY_LABEL>()).Label.Sid };
    // SAFETY: `sid` points into `buf`, which is alive; validated before use.
    if sid.is_null() || unsafe { IsValidSid(sid) } == 0 {
        return None;
    }
    // SAFETY: valid SID; the count pointer points into the SID.
    let count = unsafe { *GetSidSubAuthorityCount(sid) };
    let last = u32::from(count.checked_sub(1)?);
    // SAFETY: `last` < sub-authority count of a valid SID.
    Some(unsafe { *GetSidSubAuthority(sid, last) })
}

/// Integrity RID of OKey itself.
pub fn own_integrity() -> Option<u32> {
    // SAFETY: the pseudo-handle of the current process needs no closing.
    integrity_of_handle(unsafe { GetCurrentProcess() })
}

/// Privilege of a process relative to OKey.
pub fn privilege_of(pid: u32, own: Option<u32>) -> Privilege {
    compare_integrity(
        open_process(pid).and_then(|p| integrity_of_handle(p.0)),
        own,
    )
}

/// Pure comparison of integrity levels; unknown on either side gives `Unknown`.
pub fn compare_integrity(target: Option<u32>, own: Option<u32>) -> Privilege {
    match (target, own) {
        (Some(t), Some(o)) if t > o => Privilege::Higher,
        (Some(_), Some(_)) => Privilege::Same,
        _ => Privilege::Unknown,
    }
}
