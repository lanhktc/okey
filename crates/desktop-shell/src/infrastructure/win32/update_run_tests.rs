//! Two versions talk. The new one is this very test program, started again to behave in one
//! of a few ways; no window opens and no key is received.

use super::*;

const MANNER: &str = "OKEY_TEST_NEW_VERSION";

/// Not a test when started on its own: does nothing. Started again by the tests below, it is
/// the new version.
#[test]
fn the_new_version() {
    let Some(manner) = std::env::var_os(MANNER) else {
        return;
    };
    let manner = manner.to_string_lossy().into_owned();
    match manner.as_str() {
        "crashes" => std::process::exit(3),
        "hangs" => std::thread::sleep(Duration::from_secs(60)),
        _ => {}
    }
    say_ready();
    match manner.as_str() {
        "crashes-later" => std::process::exit(4),
        "closed" => {
            say_left();
            std::process::exit(0);
        }
        _ => {}
    }
    // What it was told is its exit code.
    std::process::exit(if previous_agrees() { 40 } else { 41 });
}

/// The output of a test program begins with lines of its own, so the pipe is not listened to
/// by `OkeyStarter` but skipped up to the first word.
fn started(manner: &str) -> NewVersion {
    let mut program = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "--nocapture",
            "infrastructure::win32::update_run::tests::the_new_version",
        ])
        .env(MANNER, manner)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let out = program.stdout.take().unwrap();
    let (sender, words) = mpsc::channel();
    std::thread::spawn(move || {
        use std::io::BufRead;
        let lines = std::io::BufReader::new(out).split(b'\n');
        for line in lines.map_while(Result::ok) {
            // `test … ... ready`: the harness writes the name without a line end.
            for word in [READY, LEFT] {
                if line.ends_with(word) {
                    let _nobody_listens = sender.send(word.to_vec());
                }
            }
        }
    });
    NewVersion { program, words }
}

const LONG: Duration = Duration::from_secs(20);
const SHORT: Duration = Duration::from_millis(400);

#[test]
fn a_new_version_that_works_is_told_to_stay() {
    let mut new = started("good");
    assert!(new.is_ready_within(LONG) && new.runs_for(SHORT));
    new.confirm();
    assert_eq!(new.program.wait().unwrap().code(), Some(40));
}

#[test]
fn a_new_version_that_ends_or_hangs_is_noticed() {
    assert!(!started("crashes").is_ready_within(LONG));
    let mut hangs = started("hangs");
    assert!(!hangs.is_ready_within(SHORT));
    hangs.stop();
    assert!(hangs.program.try_wait().unwrap().is_some(), "ended");
    let mut later = started("crashes-later");
    assert!(later.is_ready_within(LONG) && !later.runs_for(LONG));
}

#[test]
fn closed_by_the_user_is_no_failure() {
    let mut new = started("closed");
    assert!(new.is_ready_within(LONG) && new.runs_for(LONG));
    // Nobody reads this any more.
    new.confirm();
}

#[test]
fn a_previous_version_that_ends_without_a_word_is_noticed() {
    let mut new = started("good");
    assert!(new.is_ready_within(LONG));
    drop(new.program.stdin.take());
    assert_eq!(new.program.wait().unwrap().code(), Some(41));
}

#[test]
fn a_word_ends_with_its_line_or_with_the_pipe() {
    let mut input = &b"ready\nstay\r\nlong long long long\nx"[..];
    let mut next = || next_word(&mut input);
    assert_eq!(next(), READY);
    assert_eq!(next(), STAY);
    assert_eq!(next().len(), 16, "no longer than a word can be");
    assert_eq!(next(), b"ong");
    assert_eq!(next(), b"x");
    assert!(next().is_empty());
}

/// A program of a folder of this test, played by the command interpreter of Windows.
fn script(name: &str, lines: &str) -> PathBuf {
    let name = format!("okey-run-test-{}-{name}.cmd", std::process::id());
    let path = std::env::temp_dir().join(name);
    std::fs::write(&path, format!("@echo off\r\n{lines}\r\n")).unwrap();
    path
}

#[test]
fn a_started_version_is_heard_and_told() {
    let program = script(
        "good",
        "if not %1==--after-update exit /b 9\r\necho ready\r\nset /p x=\r\nif %x%==stay exit /b 0",
    );
    let mut starter = OkeyStarter::new(program.clone(), None);
    let mut new = starter.start_watched().unwrap();
    assert!(new.is_ready_within(LONG) && new.runs_for(SHORT));
    new.confirm();
    // It has nothing more to say and ends.
    assert!(!new.runs_for(LONG));
    std::fs::remove_file(program).unwrap();
}

#[test]
fn a_started_version_that_says_something_else_is_not_ready() {
    let program = script("strange", "echo hello\r\nexit /b 0");
    let mut new = OkeyStarter::new(program.clone(), None)
        .start_watched()
        .unwrap();
    assert!(!new.is_ready_within(LONG));
    new.stop();
    assert!(OkeyStarter::new(program.clone(), None).start());
    std::thread::sleep(SHORT);
    std::fs::remove_file(program).unwrap();
}

#[test]
fn windows_refuses_what_is_no_program() {
    let mut starter = OkeyStarter::new("C:/okey-test-khong-co/okey.exe".into(), None);
    assert!(starter.start_watched().is_none() && !starter.start());
    assert!(!is_watched(), "a test program has other arguments");
}
