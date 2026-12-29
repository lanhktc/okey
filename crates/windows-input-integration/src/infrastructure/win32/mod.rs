//! Win32 adapters of the ports (Windows only) — the only module allowed to use `unsafe`. Every `unsafe` block states its
//! invariant in a `SAFETY:` comment. OKey never asks for more privilege than it was started
//! with.
//!
//! Threads: the input thread owns the hooks and the pipeline; the context thread computes
//! foreground contexts and runs the watchdog; desktop-shell talks to both through
//! [`InputService`] and receives events through its channel plus an optional [`Waker`].

#![allow(unsafe_code, reason = "FFI boundary of the crate")]

pub mod clock;
mod context_thread;
pub mod focus;
pub mod fullscreen;
mod input_thread;
pub mod keymap;
pub mod layout_toggle;
mod messages;
pub mod process;
pub mod send;
mod uia;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc;
use std::thread::JoinHandle;

use std::time::Duration;

use windows_sys::Win32::System::SystemInformation::GetTickCount;

use self::context_thread::ContextCommand;
pub use self::layout_toggle::layout_toggle_conflict;
use self::messages::{
    Mailbox, WM_OKEY_ARM, WM_OKEY_CLICK, WM_OKEY_CONTEXT_WAKE, WM_OKEY_WAKE, post,
};
use crate::application::{
    ChannelSink, InputCommand, InputCoordinatorFactory, InputRuntime, InputService, ServiceStopped,
    StartConfig, StartError, Waker,
};
use crate::domain::catalog::RejectedProfile;
use crate::infrastructure::product_profiles::builtin_profiles;

/// Millisecond tick of the system clock (same scale as `GetLastInputInfo`).
pub(crate) fn tick() -> u32 {
    // SAFETY: no arguments.
    unsafe { GetTickCount() }
}

/// Signals shared between the hook callbacks and the context thread (atomics only).
pub(crate) struct Signals {
    /// Tick of the last hook call (liveness of the key channel).
    pub(crate) last_hook_tick: AtomicU32,
    /// Whether the watchdog timer is running.
    pub(crate) watchdog_armed: AtomicBool,
    /// `InputCoordinator::field_epoch`, published after every key and click.
    pub(crate) field_epoch: AtomicU32,
    /// Context thread id (0 until started).
    pub(crate) context_thread: AtomicU32,
}

impl Signals {
    fn new() -> Self {
        Self {
            last_hook_tick: AtomicU32::new(tick()),
            watchdog_armed: AtomicBool::new(false),
            field_epoch: AtomicU32::new(0),
            context_thread: AtomicU32::new(0),
        }
    }

    /// Called by the hooks after every key and click, before the application gets it: a context
    /// computed from now on speaks about the field that is focused then.
    pub(crate) fn publish_epoch(&self, epoch: u32) {
        self.field_epoch.store(epoch, Ordering::Release);
    }

    /// Called by the mouse hook when the left button is released.
    pub(crate) fn request_click_refresh(&self) {
        post(self.context_thread.load(Ordering::Relaxed), WM_OKEY_CLICK);
    }

    /// Called by the hooks on every event: records liveness and wakes the watchdog if idle.
    pub(crate) fn note_hook_call(&self) {
        self.last_hook_tick.store(tick(), Ordering::Relaxed);
        if !self.watchdog_armed.swap(true, Ordering::Relaxed)
            && !post(self.context_thread.load(Ordering::Relaxed), WM_OKEY_ARM)
        {
            self.watchdog_armed.store(false, Ordering::Relaxed);
        }
    }
}

/// The two worker threads behind an [`InputService`].
struct Win32Runtime {
    input: Mailbox<InputCommand>,
    context: Mailbox<ContextCommand>,
    joins: Vec<JoinHandle<()>>,
    stopped: bool,
}

/// How long `shutdown` waits for the worker threads before leaving them detached.
const SHUTDOWN_WAIT: Duration = Duration::from_secs(2);

impl InputRuntime for Win32Runtime {
    fn send(&mut self, command: InputCommand) -> Result<(), ServiceStopped> {
        if self.stopped {
            return Err(ServiceStopped);
        }
        if let InputCommand::SetCatalog(catalog) = &command {
            self.context
                .send(ContextCommand::Catalog(Arc::clone(catalog)));
        }
        let delivered = if matches!(command, InputCommand::RecheckContext) {
            self.context.send(ContextCommand::Recheck)
        } else {
            self.input.send(command)
        };
        if delivered {
            Ok(())
        } else {
            Err(ServiceStopped)
        }
    }

    fn shutdown(&mut self) {
        if self.stopped {
            return;
        }
        self.stopped = true;
        self.input.send(InputCommand::Stop);
        self.context.send(ContextCommand::Stop);
        let joins = std::mem::take(&mut self.joins);
        join_with_timeout(joins, || {
            self.input.wake();
            self.context.wake();
        });
    }
}

/// Joins the threads, re-sending wake-ups while waiting; after [`SHUTDOWN_WAIT`] the
/// remaining threads are left detached rather than hanging desktop-shell (their hooks are
/// removed by Windows when the process exits).
#[allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "bounded wait for the worker threads at shutdown"
)]
fn join_with_timeout(joins: Vec<JoinHandle<()>>, rewake: impl Fn()) {
    let deadline = std::time::Instant::now() + SHUTDOWN_WAIT;
    let mut pending = joins;
    while !pending.is_empty() && std::time::Instant::now() < deadline {
        let (done, rest): (Vec<_>, Vec<_>) = pending.into_iter().partition(JoinHandle::is_finished);
        for join in done {
            let _finished = join.join();
        }
        pending = rest;
        if !pending.is_empty() {
            rewake();
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

/// Starts the input integration: validates the configuration, attaches the hooks on the
/// input thread and starts the context thread. Returns the service and the user profiles
/// that were refused.
///
/// # Errors
///
/// Returns a [`StartError`] when the configuration is invalid, the hooks cannot be attached
/// or a thread cannot be started. In every error case no hook stays attached.
pub fn start(
    config: StartConfig,
    waker: Option<Arc<dyn Waker>>,
) -> Result<(InputService, Vec<RejectedProfile>), StartError> {
    let builtin = builtin_profiles();
    let utility = config.utility_shortcuts.clone();
    let (coordinator, rejected) = InputCoordinatorFactory::create(config, &builtin)?;
    let catalog = Arc::new(coordinator.catalog().clone());
    let (event_tx, event_rx) = mpsc::channel();
    let (input_tx, input_rx) = mpsc::channel();
    let (context_tx, context_rx) = mpsc::channel();
    let signals = Arc::new(Signals::new());
    let (input_thread, input_join) = input_thread::spawn(
        coordinator,
        ChannelSink::new(event_tx, waker),
        Arc::clone(&signals),
        input_rx,
    )?;
    let input = Mailbox::new(input_tx, input_thread, WM_OKEY_WAKE);
    let (context_thread, context_join) = match context_thread::spawn(
        Some(input.clone()),
        catalog,
        Arc::clone(&signals),
        context_rx,
    ) {
        Ok(started) => started,
        Err(e) => {
            input.send(InputCommand::Stop);
            join_with_timeout(vec![input_join], || {
                input.wake();
            });
            return Err(e);
        }
    };
    signals
        .context_thread
        .store(context_thread, Ordering::Relaxed);
    let runtime = Win32Runtime {
        input,
        context: Mailbox::new(context_tx, context_thread, WM_OKEY_CONTEXT_WAKE),
        joins: vec![input_join, context_join],
        stopped: false,
    };
    Ok((
        InputService::new(Box::new(runtime), event_rx, builtin, utility),
        rejected,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hook_calls_record_liveness_and_try_to_arm_the_watchdog() {
        let signals = Signals::new();
        let before = signals.last_hook_tick.load(Ordering::Relaxed);
        signals.note_hook_call();
        assert!(
            signals
                .last_hook_tick
                .load(Ordering::Relaxed)
                .wrapping_sub(before)
                < 60_000
        );
        signals.publish_epoch(7);
        assert_eq!(signals.field_epoch.load(Ordering::Acquire), 7);
        assert!(
            !signals.watchdog_armed.load(Ordering::Relaxed),
            "no context thread yet: stays disarmed"
        );
    }

    #[test]
    fn a_runtime_whose_threads_are_gone_reports_stopped_and_shuts_down_once() {
        let (input_tx, input_rx) = mpsc::channel();
        let (context_tx, context_rx) = mpsc::channel();
        drop((input_rx, context_rx));
        let mut runtime = Win32Runtime {
            input: Mailbox::new(input_tx, 0, WM_OKEY_WAKE),
            context: Mailbox::new(context_tx, 0, WM_OKEY_CONTEXT_WAKE),
            joins: Vec::new(),
            stopped: false,
        };
        for command in [InputCommand::RetryChannel, InputCommand::RecheckContext] {
            assert_eq!(runtime.send(command), Err(ServiceStopped));
        }
        runtime.shutdown();
        runtime.shutdown();
        assert_eq!(
            runtime.send(InputCommand::RetryChannel),
            Err(ServiceStopped)
        );
    }

    #[test]
    #[allow(
        clippy::disallowed_methods,
        clippy::disallowed_types,
        reason = "test thread and timing"
    )]
    fn joining_gives_up_after_the_deadline_instead_of_hanging() {
        let (tx, rx) = mpsc::channel::<()>();
        let stuck = std::thread::spawn(move || {
            let _closed = rx.recv();
        });
        let started = std::time::Instant::now();
        join_with_timeout(vec![stuck], || {});
        assert!(started.elapsed() >= SHUTDOWN_WAIT);
        drop(tx);
    }
}
