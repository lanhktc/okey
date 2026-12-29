//! Keeps Windows from writing the memory of OKey to the disk when it stops unexpectedly: the
//! word being typed is in there.

use windows_sys::Win32::System::Diagnostics::Debug::{
    SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX, SetErrorMode,
};

/// No crash report of this process. Counts for this process and the ones it starts, changes
/// nothing on the computer.
pub(super) fn keep_memory_private() {
    // SAFETY: plain flags.
    unsafe { SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX) };
}

/// Back to what Windows does by default. WHY: a started program inherits the mode, and the
/// applications of the user must keep their crash reports.
pub(super) fn restore_default() {
    // SAFETY: plain flags.
    unsafe { SetErrorMode(0) };
}

#[cfg(test)]
mod tests {
    use windows_sys::Win32::System::Diagnostics::Debug::GetErrorMode;

    use super::*;

    #[test]
    fn the_mode_is_set_and_given_back() {
        keep_memory_private();
        // SAFETY: no arguments.
        let mode = || unsafe { GetErrorMode() };
        let both = SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX;
        assert_eq!(mode() & both, both);
        restore_default();
        assert_eq!(mode() & both, 0);
    }

    /// Runs this very test again as a process that keeps a made-up text in memory and crashes.
    /// Says something only where Windows is set to keep such files (spike E did that);
    /// `Verify-Privacy.ps1` checks the real program.
    #[test]
    #[allow(
        clippy::disallowed_methods,
        clippy::disallowed_types,
        reason = "starts itself and looks for crash files"
    )]
    fn a_crash_leaves_no_file_with_the_memory() {
        const NAME: &str = "OKEY_TEST_CRASH";
        if std::env::var_os(NAME).is_some() {
            keep_memory_private();
            let canary: Vec<u16> = "made-up text".encode_utf16().collect();
            std::hint::black_box(&canary);
            std::process::abort();
        }
        let exe = std::env::current_exe().unwrap();
        let status = std::process::Command::new(&exe)
            .args(["a_crash_leaves_no_file_with_the_memory", "--nocapture"])
            .env(NAME, "1")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .and_then(|mut child| Ok((child.id(), child.wait()?)));
        let (pid, status) = status.unwrap();
        assert!(!status.success());
        std::thread::sleep(std::time::Duration::from_millis(1_500));
        let folder = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from);
        let folder = folder.unwrap().join("CrashDumps");
        let name = exe.file_name().unwrap().to_string_lossy().into_owned();
        assert!(!folder.join(format!("{name}.{pid}.dmp")).exists());
    }
}
