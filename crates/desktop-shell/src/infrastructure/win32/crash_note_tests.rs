//! Real failures of a real process: this test program starts itself, holds made-up private
//! texts and the real names of this computer in memory, and fails in different ways.
#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "starts itself and looks at the file it leaves"
)]

use std::path::PathBuf;
use std::process::{Command, Stdio};

use super::*;
use crate::infrastructure::win32::link_reader::tests::Folder;
use crate::infrastructure::win32::quiet_crash;

/// Which failure, for the process that fails.
const KIND: &str = "OKEY_TEST_FAILURE";
/// Its data folder.
const PLACE: &str = "OKEY_TEST_FOLDER";
/// What the user typed and copied; ends in a letter of three bytes.
const TYPED: &str = "bimatcuatoiế";
const COPIED: &str = "noidungvuasaochep";
const THIS_TEST: &str = "a_failure_leaves_a_note_without_anything_private";

/// Names Windows has for the user and the computer.
fn names_here() -> Vec<String> {
    let names = ["USERNAME", "USERPROFILE", "COMPUTERNAME"];
    let found = names.iter().filter_map(|n| std::env::var(n).ok());
    found.filter(|v| v.len() > 2).collect()
}

fn deep(depth: u64) -> u64 {
    let room = std::hint::black_box([depth; 256]);
    if depth == u64::MAX {
        return 0;
    }
    deep(depth + 1) + room[255]
}

/// The process that fails.
fn fail(kind: &str) -> ! {
    quiet_crash::keep_memory_private();
    be_silent();
    let folder = PathBuf::from(std::env::var_os(PLACE).unwrap());
    note_failures(&folder, Version::parse("1.2.3").unwrap());
    // A second time changes nothing.
    note_failures(Path::new("C:/"), Version::NONE);
    let private = (TYPED.to_owned(), COPIED.to_owned(), names_here());
    let (typed, ..) = std::hint::black_box(&private);
    if kind == "removed" {
        note_nothing_more();
    }
    match kind {
        // Rust quotes the letter in the message.
        "quote" => drop(typed[..std::hint::black_box(typed.len() - 1)].to_owned()),
        "message" => panic!("{private:?}"),
        // SAFETY: not sound on purpose: Windows ends the process here.
        "memory" | "removed" => unsafe {
            std::ptr::write_volatile(std::ptr::without_provenance_mut(8), 1_u32);
        },
        "stack" => assert_eq!(deep(0), 1),
        _ => {}
    }
    std::process::exit(7)
}

/// Runs this test again as a process that fails: its exit code, what it printed, and the note
/// in its data folder. Windows must not have kept its memory.
fn failed(kind: &str, folder: &Path) -> (u32, String, Option<String>) {
    let exe = std::env::current_exe().unwrap();
    let child = Command::new(&exe)
        .args([THIS_TEST, "--nocapture"])
        .env(KIND, kind)
        .env(PLACE, folder)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let id = child.id();
    let output = child.wait_with_output().unwrap();
    let name = exe.file_name().unwrap().to_string_lossy().into_owned();
    let dumps = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("CrashDumps");
    assert!(!dumps.join(format!("{name}.{id}.dmp")).exists());
    let printed = [output.stdout, output.stderr].concat();
    (
        output.status.code().unwrap().cast_unsigned(),
        String::from_utf8_lossy(&printed).into_owned(),
        std::fs::read_to_string(folder.join(CRASH_FILE)).ok(),
    )
}

/// Whether one of `secrets` is in `text`, in capitals or not.
fn holds<'a>(text: &str, mut secrets: impl Iterator<Item = &'a String>) -> bool {
    let text = text.to_lowercase();
    secrets.any(|s| text.contains(&s.to_lowercase()))
}

#[test]
fn a_failure_leaves_a_note_without_anything_private() {
    if let Ok(kind) = std::env::var(KIND) {
        fail(&kind);
    }
    let place = Folder::new();
    let folder = place.0.join("chưa có");
    // The name of this file could hold the name of a user, such as "test".
    let here = "desktop-shell/src/infrastructure/win32/crash_note_tests.rs";
    let program = format!("program {here}:");
    let private = [TYPED, "bimatcuatoi", "ế", COPIED].map(str::to_owned);
    // Windows ends the process with its own code: nobody took the failure away from it. 101 is
    // the test program; OKey itself aborts.
    for (kind, cause, code) in [
        ("quote", program.as_str(), 101),
        ("message", program.as_str(), 101),
        ("memory", "system C0000005 ", 0xC000_0005),
        ("stack", "system C00000FD ", 0xC000_00FD),
    ] {
        let (ended, printed, text) = failed(kind, &folder);
        assert_eq!(ended, code, "{kind}");
        assert!(!holds(&printed, private.iter()), "{kind}: printed");
        let text = text.unwrap();
        let note = CrashNote::parse(&text);
        assert_eq!(note.unwrap().version.to_string(), "1.2.3", "{kind}");
        assert!(text.contains(&format!("cause {cause}")), "{kind}: {text}");
        let names = names_here();
        let text = text.replace(here, "");
        assert!(!holds(&text, names.iter().chain(&private)), "{kind}");
        let entries = std::fs::read_dir(&folder).unwrap();
        assert_eq!(entries.count(), 1, "{kind}: only the note");
    }
    // Ending normally leaves nothing.
    std::fs::remove_file(folder.join(CRASH_FILE)).unwrap();
    assert_eq!(failed("none", &folder).2, None);
    // After OKey was removed nothing is written any more, not even the folder.
    std::fs::remove_dir(&folder).unwrap();
    assert_eq!(failed("removed", &folder).0, 0xC000_0005);
    assert!(!folder.exists());
}

#[test]
fn a_long_path_and_any_name_are_fine() {
    let place = Folder::new();
    let mut folder = place.0.clone();
    for _ in 0..6 {
        folder.push("thu-muc-".repeat(6));
    }
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join(CRASH_FILE);
    assert!(file.as_os_str().len() > 260);
    write_new(&for_windows(&folder), &for_windows(&file), b"x");
    assert_eq!(std::fs::read(&file).unwrap(), b"x");
    let share = for_windows(Path::new(r"\\server\share"));
    assert_eq!(String::from_utf16(&share).unwrap(), "\\\\server\\share\0");
}

#[test]
fn an_older_note_is_replaced_and_a_planted_link_is_not_written_through() {
    let place = Folder::new();
    let (file, other) = (place.0.join(CRASH_FILE), place.0.join("cua-toi.txt"));
    std::fs::write(&other, "của tôi").unwrap();
    std::fs::hard_link(&other, &file).unwrap();
    let text = for_windows;
    write_new(&text(&place.0), &text(&file), b"one");
    write_new(&text(&place.0), &text(&file), b"2");
    assert_eq!(std::fs::read(&file).unwrap(), b"2");
    assert_eq!(std::fs::read_to_string(&other).unwrap(), "của tôi");
    // Where nothing can be written nothing happens.
    let nowhere = place.0.join("khong/co");
    write_new(&text(&nowhere), &text(&nowhere.join("x")), b"3");
    assert!(!nowhere.exists());
}

#[test]
fn a_place_is_told_only_inside_of_the_program() {
    assert_eq!(offset_in((100, 50), 100), Some(0));
    assert_eq!(offset_in((100, 50), 149), Some(49));
    assert_eq!(offset_in((100, 50), 150), None);
    assert_eq!(offset_in((100, 50), 99), None);
    let program = program_in_memory();
    assert!(offset_in(program, offset_in as *const () as usize).is_some());
    assert_eq!(offset_in(program, 8), None);
    let library = GetModuleHandleW as *const () as usize;
    // The import may be a jump inside of the program; a heap address never is.
    let heap = Box::new(library);
    assert_eq!(offset_in(program, (&raw const *heap) as usize), None);
}

#[test]
fn a_note_that_does_not_fit_is_an_error_not_half_a_note() {
    let mut page = Page {
        bytes: [0; MAX_NOTE_BYTES],
        used: 0,
    };
    assert!(page.write_str(&"a".repeat(MAX_NOTE_BYTES)).is_ok());
    assert!(page.write_str("b").is_err());
}

#[test]
fn windows_tells_its_build_number() {
    assert!(windows_build().is_some_and(|b| b >= 10_240));
}
