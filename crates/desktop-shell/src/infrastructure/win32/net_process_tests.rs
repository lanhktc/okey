//! What OKey makes of `okey-net.exe`, whatever that does. The program is played by the command
//! interpreter of Windows; nothing connects.

use std::path::PathBuf;
use std::sync::Arc;

use privacy_permissions::application::center::PrivacyCenter;
use privacy_permissions::domain::connection::{ConnectionBasis, UserActionToken, Version};
use privacy_permissions::domain::net_protocol::exit_code;
use privacy_permissions::domain::permission::StoredLedger;

use super::*;
use crate::infrastructure::win32::startup::tests::{TestKey, World};

/// A folder of this test only, deleted afterwards.
struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _nothing_else_is_in_it = std::fs::remove_dir_all(&self.0);
    }
}

fn folder(name: &str) -> Folder {
    let name = format!("okey-net-test-{}-{name}", std::process::id());
    let path = std::env::temp_dir().join(name);
    std::fs::create_dir_all(&path).unwrap();
    Folder(path)
}

/// A program that runs this command, whatever arguments it gets.
fn program(folder: &Folder, command: &str) -> PathBuf {
    let path = folder.0.join("okey-net.cmd");
    std::fs::write(&path, format!("@echo off\r\n{command}\r\n")).unwrap();
    path
}

fn run(name: &str, command: &str, time: Duration) -> (ConnectionReport, Vec<u8>) {
    let folder = folder(name);
    let program = program(&folder, command);
    fetch_one(&program, Fetch::ReleaseInfo, time, &Connection::default())
}

const LONG: Duration = Duration::from_secs(20);

#[test]
fn content_hosts_and_outcome_are_taken_over() {
    let command = "echo abc\r\necho github.com>&2\r\necho evil.example>&2\r\nexit /b 0";
    let (report, content) = run("good", command, LONG);
    assert_eq!(content, b"abc\r\n");
    assert_eq!(report.outcome, ConnectionOutcome::Done);
    let hosts: Vec<_> = report.hosts.iter().map(|h| h.as_str()).collect();
    assert_eq!((hosts, report.received), (vec!["github.com"], 5));
}

#[test]
fn every_way_to_fail_has_its_own_outcome() {
    for outcome in [ConnectionOutcome::Blocked, ConnectionOutcome::NotThere] {
        let command = format!("exit /b {}", exit_code(outcome));
        let (report, content) = run("fails", &command, LONG);
        assert_eq!((report.outcome, content.len()), (outcome, 0));
    }
    let (report, _) = run("strange", "exit /b 3", LONG);
    assert_eq!(report.outcome, ConnectionOutcome::NoProgram);
    let missing = fetch_one(
        Path::new("C:/okey-test-khong-co/okey-net.exe"),
        Fetch::ReleaseInfo,
        LONG,
        &Connection::default(),
    );
    assert_eq!(missing.0.outcome, ConnectionOutcome::NoProgram);
}

#[test]
fn endless_data_and_silence_are_ended() {
    let line = "x".repeat(1000);
    let endless = format!(":again\r\necho {line}\r\ngoto again");
    let (report, content) = run("endless", &endless, LONG);
    assert_eq!(report.outcome, ConnectionOutcome::TooLarge);
    assert!(content.is_empty());
    let short = Duration::from_millis(300);
    let (report, _) = run("silent", "pause >nul\r\n:again\r\ngoto again", short);
    assert_eq!(report.outcome, ConnectionOutcome::TimedOut);
}

#[test]
fn the_user_ends_it_and_nothing_more_is_started() {
    let folder = folder("stopped");
    let path = program(&folder, ":again\r\ngoto again");
    let connection = Arc::new(Connection::default());
    let from_the_window = Arc::clone(&connection);
    let stop = std::thread::spawn(move || {
        while from_the_window.state().program.is_none() {
            std::thread::sleep(Duration::from_millis(5));
        }
        from_the_window.stop();
    });
    let (report, _) = fetch_one(&path, Fetch::ReleaseInfo, LONG, &connection);
    stop.join().unwrap();
    assert_eq!(report.outcome, ConnectionOutcome::Cancelled);
    let (next, _) = fetch_one(&path, Fetch::ReleaseInfo, LONG, &connection);
    assert_eq!(next.outcome, ConnectionOutcome::Cancelled);
}

#[test]
fn a_permit_without_a_folder_or_program_comes_back_with_the_reason() {
    let world = World::new(
        &TestKey::new(),
        "C:/okey.exe",
        StoredLedger::Known(Vec::new()),
    );
    let mut center = PrivacyCenter::start(world.parts());
    let aim = UpdateAim::Download(Version::parse("0.2.0").unwrap());
    let empty = folder("empty");
    for folder in [None, Some(empty.0.as_path())] {
        let click = ConnectionBasis::UserAction(UserActionToken::from_click(aim));
        let files = [ProgramFile::OkeyNet, ProgramFile::Okey];
        let permit = center.allow_connection(click, &files).unwrap();
        let fetched = fetch(folder, permit, &Connection::default());
        assert_eq!(fetched.receipt.outcome(), ConnectionOutcome::NoProgram);
        assert!(fetched.contents.is_empty());
        center.connection_ended(fetched.receipt);
    }
}
