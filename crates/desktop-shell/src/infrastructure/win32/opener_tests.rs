//! The helper side. Nothing is opened on the screen: missing targets, refused requests, and
//! one program of Windows that ends at once without a window.

use super::*;
use crate::domain::shortcut::classify_path;
use crate::infrastructure::win32::link_reader::tests::{Folder, write_link};

#[test]
fn a_missing_target_is_reported_as_missing() {
    let target = classify_path(r"C:\okey-test-khong-ton-tai\x.exe", false).unwrap();
    let request = encode_request(&target);
    assert_eq!(serve(request.as_bytes()), Err(OpenFailure::NotFound));
}

#[test]
fn a_request_okey_would_not_send_opens_nothing() {
    for bad in [
        &b""[..],
        b"document\nC:\\Windows\\System32\\x.bat",
        b"program\ncalc.exe",
        b"web\nfile:///C:/Windows/System32/calc.exe",
        b"program\nC:\\Windows\\System32\\calc.exe /x",
    ] {
        assert!(serve(bad).is_err());
    }
    let endless = vec![b'a'; 100_000];
    assert_eq!(serve(&endless[..]), Err(OpenFailure::Other));
}

#[test]
fn a_program_is_started() {
    // Without arguments it ends immediately and shows nothing.
    let file = system::system_folder().unwrap().join("rundll32.exe");
    let target = classify_path(&file.display().to_string(), false).unwrap();
    assert_eq!(open_here(&target), Ok(()));
}

#[test]
fn a_helper_that_cannot_start_is_a_failure_and_tests_are_no_helper() {
    let target = classify_path(r"C:\x.exe", false).unwrap();
    let nowhere = Path::new(r"C:\okey-test-khong-ton-tai\okey.exe");
    assert_eq!(open_with(nowhere, &target), Err(OpenFailure::Other));
    assert_eq!(start_text_tools(nowhere), Err(OpenFailure::Other));
    assert_eq!(pick_shortcuts_with(nowhere), Err(OpenFailure::Other));
    assert_eq!(helper(), None);
    assert_eq!(ask_for_pictures(nowhere, &[], Duration::ZERO), None);
}

#[test]
fn a_helper_that_answers_something_unknown_is_a_failure() {
    // Any program that ends by itself with an error, without a window.
    let program = system::system_folder().unwrap().join("whoami.exe");
    let target = classify_path(r"C:\x.exe", false).unwrap();
    assert_eq!(open_with(&program, &target), Err(OpenFailure::Other));
    // Not waited for: what becomes of it is not known here.
    assert_eq!(start_text_tools(&program), Ok(()));
}

#[test]
fn the_paths_another_process_answers_with_are_limited() {
    let paths = |bytes: &[u8]| decode_paths(bytes);
    assert_eq!(paths(b"C:\\a.lnk\nC:\\b.exe"), [r"C:\a.lnk", r"C:\b.exe"]);
    assert_eq!(paths(b"\n\nC:\\a.lnk\n"), [r"C:\a.lnk"]);
    assert!(paths(b"").is_empty() && paths(b"\xFF\xFE").is_empty());
    let many = "C:\\a.lnk\n".repeat(5_000);
    assert_eq!(paths(many.as_bytes()).len(), MAX_PICKED);
}

/// A folder of this run with a script beside everything; the script would leave a trace.
struct Trap(std::path::PathBuf);

impl Trap {
    #[allow(clippy::disallowed_methods, reason = "test folder")]
    fn new() -> Self {
        use std::hash::{BuildHasher, Hasher};
        let unique = std::collections::hash_map::RandomState::new()
            .build_hasher()
            .finish();
        let dir = std::env::temp_dir().join(format!("okey-test-{unique:016x}"));
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["Tool.bat", "evil.bat"] {
            std::fs::write(dir.join(name), "@echo x > \"%~dp0trace.txt\"\r\n").unwrap();
        }
        Self(dir)
    }

    fn path(&self, name: &str) -> String {
        self.0.join(name).display().to_string()
    }

    #[allow(clippy::disallowed_methods, reason = "gives a script time to run")]
    fn was_sprung(&self) -> bool {
        std::thread::sleep(std::time::Duration::from_millis(400));
        self.0.join("trace.txt").exists()
    }
}

impl Drop for Trap {
    #[allow(clippy::disallowed_methods, reason = "removes what this test created")]
    fn drop(&mut self) {
        let _gone = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_missing_folder_never_becomes_the_script_beside_it() {
    let trap = Trap::new();
    // `Tool` does not exist, `Tool.bat` does; `evil.bat` is a script stored as a folder.
    for (name, expected) in [
        ("Tool", OpenFailure::NotFound),
        ("evil.bat", OpenFailure::NotFound),
    ] {
        let target = classify_path(&trap.path(name), true).unwrap();
        assert_eq!(open_here(&target), Err(expected), "{name}");
    }
    let program = classify_path(&trap.path("Tool.exe"), false).unwrap();
    assert_eq!(open_here(&program), Err(OpenFailure::NotFound));
    assert!(!trap.was_sprung());
}

#[test]
fn errors_of_windows_become_reasons_a_user_understands() {
    for (error, expected) in [
        (ERROR_FILE_NOT_FOUND, OpenFailure::NotFound),
        (ERROR_BAD_NETPATH, OpenFailure::NotFound),
        (ERROR_NO_ASSOCIATION, OpenFailure::NoProgram),
        (ERROR_ACCESS_DENIED, OpenFailure::Denied),
        (ERROR_ACCESS_DISABLED_BY_POLICY, OpenFailure::Denied),
        (ERROR_CANCELLED, OpenFailure::Cancelled),
        (0xDEAD, OpenFailure::Other),
    ] {
        assert_eq!(failure_of(error), expected, "{error}");
    }
}

#[test]
fn pictures_are_read_and_refused_paths_get_none() {
    let folder = Folder::new();
    let link = folder.0.join("Ứng dụng.lnk").display().to_string();
    let program = r"C:\Windows\System32\rundll32.exe";
    let shell = r"C:\Windows\System32\shell32.dll";
    write_link(&link, program, Some((shell, 7)));
    let request = format!("C:\\x.bat\n{link}\nx.txt");
    let answer = serve_pictures(request.as_bytes());
    let pictures = decode_pictures(answer.as_bytes(), 3);
    assert_eq!(pictures, [None, IconSource::new(shell, 7), None]);
    assert_eq!(serve_pictures(&b""[..]), "");
}

#[test]
fn an_odd_or_late_answer_is_no_picture() {
    // Any program that ends by itself with an error, without a window.
    let program = system::system_folder().unwrap().join("whoami.exe");
    let paths = [r"C:\a.txt".to_owned()];
    let answer = ask_for_pictures(&program, &paths, Duration::from_secs(5));
    assert_eq!(decode_pictures(&answer.unwrap_or_default(), 1), [None]);
    let nothing_in_no_time = ask_for_pictures(&program, &paths, Duration::ZERO);
    assert_eq!(nothing_in_no_time, None);
}
