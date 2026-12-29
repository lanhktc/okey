//! Manual try-out of the input integration on Windows (milestone M1 "typing works on
//! Windows"). Not part of the release binary.
//!
//! Starts the service with default options (Telex, Ctrl+Shift to toggle) and runs until Enter
//! is pressed in this console or the time limit (seconds, default 300) is reached. Prints only
//! content-free events (mode changes, unsupported windows, channel health) — never keys.
//!
//! Do not run it together with another Vietnamese input method (UniKey): both would
//! transform the same keys.
//!
//! Usage: `cargo run -p windows-input-integration --example input_demo [seconds] [--no-console]`
//! (`--no-console`: for measurements — no console reader, stops only at the time limit).

#![allow(
    clippy::print_stdout,
    clippy::disallowed_methods,
    clippy::disallowed_types,
    clippy::disallowed_macros,
    reason = "interactive example: reads the console and prints events"
)]

#[cfg(windows)]
fn main() {
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use windows_input_integration::application::StartConfig;
    use windows_input_integration::infrastructure::win32;

    let args: Vec<String> = std::env::args().skip(1).collect();
    let seconds: u64 = args.iter().find_map(|a| a.parse().ok()).unwrap_or(300);
    // WHY: measurement runs have no console to read; skipping the reader thread keeps the
    // process close to what desktop-shell will host.
    let console = !args.iter().any(|a| a == "--no-console");
    let (service, rejected) = match win32::start(StartConfig::default(), None) {
        Ok(started) => started,
        Err(e) => {
            println!("cannot start: {e}");
            return;
        }
    };
    println!(
        "OKey input demo running for up to {seconds} s (Ctrl+Shift toggles VI/EN).{}",
        if console {
            " Press Enter here to stop."
        } else {
            ""
        }
    );
    if !rejected.is_empty() {
        println!("rejected profiles: {rejected:?}");
    }
    let (stop_tx, stop_rx) = mpsc::channel();
    if console {
        std::thread::spawn(move || {
            let mut line = String::new();
            let _read = std::io::stdin().read_line(&mut line);
            let _sent = stop_tx.send(());
        });
    }
    // Blocks on the event queue: no periodic wake-up while nothing happens (with a console,
    // at most once a second to notice Enter).
    let slice = if console {
        Duration::from_secs(1)
    } else {
        Duration::from_secs(seconds)
    };
    let deadline = Instant::now() + Duration::from_secs(seconds);
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        if stop_rx.try_recv().is_ok() {
            break;
        }
        if let Some(event) = service.wait_event(left.min(slice)) {
            println!("event: {event:?}");
        }
    }
    service.stop();
    println!("stopped");
}

#[cfg(not(windows))]
fn main() {
    println!("input_demo only runs on Windows");
}
