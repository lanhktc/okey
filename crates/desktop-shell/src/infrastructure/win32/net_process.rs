//! Lets `okey-net.exe` connect, as a permit says. OKey itself has no code to do so; whatever comes back is only bytes until its
//! signature is checked.

#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "starts okey-net.exe and nothing else; a thread reads its answer so that waiting can end"
)]

use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use privacy_permissions::domain::connection::{
    ConnectionOutcome, ConnectionPermit, ConnectionReport, ProgramFile, UpdateAim,
};
use privacy_permissions::domain::net_protocol::{Fetch, MAX_REPORT, decode_hosts, outcome_of};

use crate::application::updates::Fetched;

/// The connection going on, so that it can be ended from the UI thread.
#[derive(Default)]
pub(super) struct Connection(Mutex<State>);

#[derive(Default)]
struct State {
    program: Option<Child>,
    /// Nothing more is to be started for this permit.
    stopped: bool,
}

impl Connection {
    fn state(&self) -> MutexGuard<'_, State> {
        // Nothing in it can be half done.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Ends the program that connects; the thread waiting for it reports that.
    pub(super) fn stop(&self) {
        let mut state = self.state();
        state.stopped = true;
        if let Some(program) = &mut state.program {
            // It may have ended by itself.
            let _ended = program.kill();
        }
    }

    fn end(&self, kill: bool) -> Option<ExitStatus> {
        let mut program = self.state().program.take()?;
        if kill {
            let _ended = program.kill();
        }
        program.wait().ok()
    }
}

/// Makes the connections of a permit, one after the other; none after one that failed. Runs on
/// a short-lived thread. `folder`: where `okey-net.exe` is.
pub(super) fn fetch(
    folder: Option<&Path>,
    permit: ConnectionPermit,
    connection: &Connection,
) -> Fetched {
    let program = folder.map(|f| f.join(ProgramFile::OkeyNet.name()));
    let aim = permit.aim();
    let fetches: Vec<_> = match aim {
        UpdateAim::Check => vec![Fetch::of(aim, None)],
        UpdateAim::Download(_) => {
            let files = permit.files().iter();
            files.map(|f| Fetch::of(aim, Some(*f))).collect()
        }
    };
    let (mut reports, mut contents) = (Vec::new(), Vec::new());
    for fetch in fetches.into_iter().flatten() {
        let (report, content) = match &program {
            Some(program) => fetch_one(program, fetch, fetch.time_limit(), connection),
            None => without_connection(ConnectionOutcome::NoProgram),
        };
        let failed = report.outcome != ConnectionOutcome::Done;
        reports.push(report);
        if failed {
            break;
        }
        contents.push(content);
    }
    Fetched {
        receipt: permit.finished(reports),
        contents,
    }
}

fn without_connection(outcome: ConnectionOutcome) -> (ConnectionReport, Vec<u8>) {
    (ConnectionReport::without_connection(outcome), Vec::new())
}

/// Runs the program once.
fn fetch_one(
    program: &Path,
    fetch: Fetch,
    time: Duration,
    connection: &Connection,
) -> (ConnectionReport, Vec<u8>) {
    let (content, report) = {
        let mut state = connection.state();
        if state.stopped {
            return without_connection(ConnectionOutcome::Cancelled);
        }
        let started = Command::new(program)
            .args(fetch.arguments())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();
        let Ok(mut child) = started else {
            return without_connection(ConnectionOutcome::NoProgram);
        };
        let pipes = (child.stdout.take(), child.stderr.take());
        state.program = Some(child);
        match pipes {
            (Some(content), Some(report)) => (content, report),
            _ => return without_connection(ConnectionOutcome::NoProgram),
        }
    };
    let (sender, received) = mpsc::channel();
    let read = move || {
        let mut bytes = Vec::new();
        let read = content.take(fetch.limit() + 1).read_to_end(&mut bytes);
        let count = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        let too_much = count > fetch.limit();
        // Told at once: a program that never stops sending has to be ended first.
        if too_much || read.is_err() {
            bytes.clear();
        }
        let mut hosts = Vec::new();
        if !too_much {
            // Without a list nothing is known about the hosts; the outcome still is.
            let _partly = report.take(MAX_REPORT).read_to_end(&mut hosts);
        }
        // Nobody waits any more when the time is over.
        let _late = sender.send((bytes, hosts, count, too_much));
    };
    let reader = std::thread::Builder::new()
        .name("okey-net".into())
        .spawn(read);
    let answer = received.recv_timeout(time);
    let is_over = matches!(answer, Ok((_, _, _, false)));
    let status = connection.end(!is_over);
    let _done = reader.map(std::thread::JoinHandle::join);
    let stopped = connection.state().stopped;
    let (bytes, hosts, received, too_much) = answer.clone().unwrap_or_default();
    let outcome = if stopped {
        ConnectionOutcome::Cancelled
    } else if too_much {
        ConnectionOutcome::TooLarge
    } else if answer == Err(RecvTimeoutError::Timeout) {
        ConnectionOutcome::TimedOut
    } else {
        outcome_of(status.and_then(|s| s.code()))
    };
    let report = ConnectionReport {
        outcome,
        hosts: decode_hosts(&hosts),
        received,
    };
    (report, bytes)
}

#[cfg(test)]
#[path = "net_process_tests.rs"]
mod tests;
