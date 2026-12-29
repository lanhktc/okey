//! The moment between two versions: the previous one starts the new one, listens to it and
//! agrees or ends it; the new one says that it works. They talk through the standard input
//! and output of the new one, with three words and nothing else.

#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "starts okey.exe of its own folder and nothing else; talks through its standard input and output"
)]

use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use software_update::application::ports::{Launcher, Watched};

use super::instance::NamedMutexGate;

/// Argument that tells a new version that the previous one is watching.
const AFTER_UPDATE: &str = "--after-update";
/// The new version receives keys and shows its icon.
const READY: &[u8] = b"ready";
/// The user closed the new version before the time was over; it had been working.
const LEFT: &[u8] = b"left";
/// The previous version agrees and is about to end.
const STAY: &[u8] = b"stay";
/// Longest line with a word.
const MAX_LINE: usize = 16;
/// Between two looks whether the new version still runs.
const LOOK_AGAIN: Duration = Duration::from_millis(100);

/// Whether this copy was started by the previous version.
pub(super) fn is_watched() -> bool {
    std::env::args_os()
        .nth(1)
        .is_some_and(|a| a == AFTER_UPDATE)
}

/// Tells the previous version that this one works.
pub(super) fn say_ready() {
    say(READY);
}

/// Tells the previous version that the user closed this one.
pub(super) fn say_left() {
    say(LEFT);
}

fn say(word: &[u8]) {
    let mut out = std::io::stdout();
    // Nobody listening: the answer will be missing too, and then this copy decides itself.
    let line = [word, b"\n"].concat();
    let _nobody_there = out.write_all(&line).and_then(|()| out.flush());
}

/// Waits for the previous version: `true` when it agrees, `false` when it ended without a
/// word. Runs on a short-lived thread.
pub(super) fn previous_agrees() -> bool {
    next_word(&mut std::io::stdin()) == STAY
}

/// The word in the next line; empty when the other side has closed the pipe.
fn next_word(input: &mut impl Read) -> Vec<u8> {
    let mut word = Vec::new();
    let mut byte = [0];
    while word.len() < MAX_LINE && matches!(input.read(&mut byte), Ok(1)) {
        word.extend(byte);
        if byte == *b"\n" {
            break;
        }
    }
    word.trim_ascii().to_vec()
}

/// Starts `okey.exe` of a folder.
pub(super) struct OkeyStarter {
    program: PathBuf,
    /// Keeps a third copy from starting while two are at work; given back before the previous
    /// version is started again.
    watch: Option<NamedMutexGate>,
}

impl OkeyStarter {
    /// `program`: the full path of `okey.exe`.
    pub(super) fn new(program: PathBuf, watch: Option<NamedMutexGate>) -> Self {
        Self { program, watch }
    }

    fn command(&self) -> Command {
        let mut command = Command::new(&self.program);
        command.stderr(Stdio::null());
        command
    }
}

impl Launcher for OkeyStarter {
    fn start_watched(&mut self) -> Option<Box<dyn Watched>> {
        let started = self
            .command()
            .arg(AFTER_UPDATE)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn();
        let mut program = started.ok()?;
        let mut out = program.stdout.take()?;
        let (sender, words) = mpsc::channel();
        let listen = move || {
            loop {
                let word = next_word(&mut out);
                if word.is_empty() || sender.send(word).is_err() {
                    break;
                }
            }
        };
        let mut new = NewVersion { program, words };
        // Without a thread it cannot be heard, so it cannot stay.
        if std::thread::Builder::new().spawn(listen).is_err() {
            new.stop();
            return None;
        }
        Some(Box::new(new))
    }

    fn start(&mut self) -> bool {
        self.watch = None;
        let mut command = self.command();
        command.stdin(Stdio::null()).stdout(Stdio::null());
        command.spawn().is_ok()
    }
}

/// The new version while this one watches it.
struct NewVersion {
    program: Child,
    words: Receiver<Vec<u8>>,
}

impl Watched for NewVersion {
    fn is_ready_within(&mut self, limit: Duration) -> bool {
        // The pipe closes when it ends, so this does not wait for a program that is gone.
        self.words.recv_timeout(limit).is_ok_and(|w| w == READY)
    }

    fn runs_for(&mut self, time: Duration) -> bool {
        let end = Instant::now() + time;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return true;
            }
            match self.words.recv_timeout(left.min(LOOK_AGAIN)) {
                // Closed by the user, in good order.
                Ok(word) if word == LEFT => return true,
                Ok(_) => {}
                // Its output is closed only when it ends.
                Err(RecvTimeoutError::Disconnected) => return false,
                Err(RecvTimeoutError::Timeout) => {
                    if !matches!(self.program.try_wait(), Ok(None)) {
                        // It may have said good-bye just before.
                        return self.words.try_iter().any(|w| w == LEFT);
                    }
                }
            }
        }
    }

    fn confirm(&mut self) {
        if let Some(mut input) = self.program.stdin.take() {
            // Gone: then nobody needs to know.
            let _closed_by_the_user = input.write_all(&[STAY, b"\n"].concat());
        }
    }

    fn stop(&mut self) {
        // It may have ended by itself.
        let _ended = self.program.kill();
        let _reaped = self.program.wait();
    }
}

#[cfg(test)]
#[path = "update_run_tests.rs"]
mod tests;
