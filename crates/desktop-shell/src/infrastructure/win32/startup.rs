//! The entry in the start-up list of the user.
//!
//! This is the only place in OKey that writes to the registry, and it takes a permit to do so.

use std::path::PathBuf;
use std::ptr::null_mut;

use privacy_permissions::application::ports::Actual;
use privacy_permissions::domain::gate::{Action, Outcome, Receipt, SystemChangePermit};
use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW,
    RegSetKeyValueW,
};

use super::wide;
use crate::domain::installation::{is_same_command, program_of, start_command};

/// Name of the entry.
const ENTRY: &str = "OKey";
/// Programs Windows starts when this user signs in.
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Where Task Manager keeps which of them are switched off. Only read.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
/// Longest value read, in UTF-16 units: the longest path, quotes and end.
const MAX_VALUE: usize = 32_770;

/// The start-up list of this user.
pub(super) struct StartupList {
    run: String,
    approved: String,
    /// The program to start.
    exe: Option<PathBuf>,
}

/// What is under a name in the registry.
enum Value<T> {
    Missing,
    Unreadable,
    Is(T),
}

impl StartupList {
    /// The real list, for this copy of OKey.
    pub(super) fn of_user(exe: Option<PathBuf>) -> Self {
        Self {
            run: RUN.to_owned(),
            approved: APPROVED.to_owned(),
            exe,
        }
    }

    fn command(&self) -> Option<String> {
        self.exe.as_deref().map(start_command)
    }

    fn read(&self) -> Value<String> {
        let mut buffer = vec![0_u16; MAX_VALUE];
        let bytes = buffer.len() * size_of::<u16>();
        match get(&self.run, RRF_RT_REG_SZ, buffer.as_mut_ptr().cast(), bytes) {
            (ERROR_SUCCESS, _) => {
                let end = buffer.iter().position(|c| *c == 0).unwrap_or(0);
                let text = buffer.get(..end).unwrap_or(&[]);
                Value::Is(String::from_utf16_lossy(text))
            }
            (ERROR_FILE_NOT_FOUND, _) => Value::Missing,
            _ => Value::Unreadable,
        }
    }

    /// Whether Task Manager switched the entry off: the first byte of its value is then odd.
    fn is_switched_off(&self) -> bool {
        let mut data = [0_u8; 12];
        let read = get(
            &self.approved,
            RRF_RT_REG_BINARY,
            data.as_mut_ptr().cast(),
            data.len(),
        );
        read.0 == ERROR_SUCCESS && read.1 > 0 && data.first().is_some_and(|b| b % 2 == 1)
    }

    /// Looks, without changing anything.
    pub(super) fn actual(&self) -> Actual {
        let value = match self.read() {
            Value::Missing => return Actual::Absent,
            Value::Unreadable => return Actual::Unknown,
            Value::Is(value) => value,
        };
        let ours = self.command();
        if ours.is_some_and(|c| is_same_command(&c, &value)) {
            if self.is_switched_off() {
                Actual::SwitchedOff
            } else {
                Actual::Active
            }
        } else {
            Actual::Foreign(program_of(&value))
        }
    }

    /// Does what the permit says.
    pub(super) fn perform(&self, permit: SystemChangePermit) -> Receipt {
        let outcome = match permit.action() {
            Action::Apply => self.register(),
            Action::Undo => match self.actual() {
                Actual::Absent => Outcome::Done,
                // Belongs to another copy of OKey, or somebody changed it: left alone.
                Actual::Foreign(_) => Outcome::NotOurs,
                // Not known to be ours.
                Actual::Unknown => Outcome::Failed,
                Actual::Active | Actual::SwitchedOff => self.remove(),
            },
        };
        permit.finished(outcome)
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "the one registry entry OKey writes, with a permit only"
    )]
    fn register(&self) -> Outcome {
        let Some(command) = self.command() else {
            return Outcome::Failed;
        };
        // Something OKey never writes is there: not replaced.
        if matches!(self.read(), Value::Unreadable) {
            return Outcome::Failed;
        }
        let (key, name, value) = (wide(&self.run), wide(ENTRY), wide(&command));
        let bytes = u32::try_from(value.len() * size_of::<u16>()).unwrap_or(0);
        // SAFETY: NUL-terminated texts that outlive the call; `value` is valid for `bytes`.
        let status = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                REG_SZ,
                value.as_ptr().cast(),
                bytes,
            )
        };
        done(status == ERROR_SUCCESS)
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "takes the entry back, with a permit only"
    )]
    fn remove(&self) -> Outcome {
        let (key, name) = (wide(&self.run), wide(ENTRY));
        // SAFETY: NUL-terminated texts that outlive the call.
        let status = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) };
        done(status == ERROR_SUCCESS || status == ERROR_FILE_NOT_FOUND)
    }
}

fn done(ok: bool) -> Outcome {
    if ok { Outcome::Done } else { Outcome::Failed }
}

/// Reads the value of [`ENTRY`] under a key of the user: status and bytes read. `data` must be
/// valid for writes of `bytes` bytes.
fn get(key: &str, kind: u32, data: *mut core::ffi::c_void, bytes: usize) -> (u32, u32) {
    let (key, name) = (wide(key), wide(ENTRY));
    let mut size = u32::try_from(bytes).unwrap_or(0);
    // SAFETY: NUL-terminated names; `data` is valid for `size` bytes (contract above), and
    // Windows writes no more than that.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            kind,
            null_mut(),
            data,
            &mut size,
        )
    };
    (status, size)
}

#[cfg(test)]
#[path = "startup_tests.rs"]
pub(super) mod tests;
