//! `okey.exe --open-shortcut`, `--read-pictures` and `--export-log`: the helper answers with its
//! exit code and never becomes a second input method. Only targets that do not exist or are refused are used: nothing opens.
#![cfg(windows)]
#![allow(
    clippy::unwrap_used,
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "test of a child process"
)]

use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Exit code of the helper for a request; it is stopped when it does not end by itself.
fn helper(request: &str) -> Option<i32> {
    helper_for("--open-shortcut", request.as_bytes())
}

fn helper_for(argument: &str, request: &[u8]) -> Option<i32> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_okey"))
        .arg(argument)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let mut pipe = child.stdin.take().unwrap();
    pipe.write_all(request).unwrap();
    drop(pipe);
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(10) {
        if child.try_wait().unwrap().is_some() {
            return child.wait().unwrap().code();
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    child.kill().unwrap();
    child.wait().unwrap();
    None
}

#[test]
fn a_missing_target_is_answered_with_its_own_code() {
    let request = "program\nC:\\okey-test-khong-ton-tai\\x.exe";
    assert_eq!(helper(request), Some(10));
}

#[test]
fn a_refused_or_empty_request_opens_nothing_and_ends() {
    for request in ["", "document\nC:\\Windows\\x.bat", "web\nfile:///C:/x"] {
        assert_eq!(helper(request), Some(14), "{request:?}");
    }
}

#[test]
fn pictures_are_answered_line_by_line_and_nothing_else_happens() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_okey"))
        .arg("--read-pictures")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let request = "C:\\okey-test-khong-ton-tai\\a.lnk\nC:\\x.bat\nC:\\x.txt";
    let mut pipe = child.stdin.take().unwrap();
    pipe.write_all(request.as_bytes()).unwrap();
    drop(pipe);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let answer = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<_> = answer.split('\n').collect();
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[..2], ["", ""], "missing, refused");
}

#[test]
fn without_a_text_no_dialog_opens_and_the_helper_ends() {
    // Only the empty text: with any other a real dialog would appear on the screen.
    for argument in ["--export-log", "--export-macros", "--export-crash"] {
        assert_eq!(helper_for(argument, b""), Some(14));
    }
}
