//! The host and updates: timers, the connection going on, and leaving for the new version.

use std::sync::Arc;
use std::time::Duration;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyWindow, KillTimer};

use super::{Host, start_timer, update, with_host};
use crate::application::shell::Effect;
use crate::application::updates::{Fetched, UpdateTimer};
use crate::infrastructure::win32::net_process::Connection;
use crate::infrastructure::win32::{sheet_window::SheetWindow, update_run};

const TIMER_UPDATE_CHECK: usize = 6;
const TIMER_UPDATE_SETTLE: usize = 7;
const TIMER_UPDATE_CLEAN_UP: usize = 8;

/// Why the message loop ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(in crate::infrastructure::win32) enum Leaving {
    /// The user, or Windows.
    #[default]
    ForGood,
    /// The new version takes over.
    ChangeOver,
    /// OKey has to be started again.
    StartAgain,
}

fn number_of(timer: UpdateTimer) -> usize {
    match timer {
        UpdateTimer::Check => TIMER_UPDATE_CHECK,
        UpdateTimer::Settle => TIMER_UPDATE_SETTLE,
        UpdateTimer::CleanUp => TIMER_UPDATE_CLEAN_UP,
    }
}

/// Every timer of updating, to test them.
#[cfg(test)]
pub(super) const TIMERS: [usize; 3] = [
    TIMER_UPDATE_CHECK,
    TIMER_UPDATE_SETTLE,
    TIMER_UPDATE_CLEAN_UP,
];

/// OKey is leaving: ends the connection going on, and lets a previous version that is watching
/// know that this is no failure. May be called twice.
pub(super) fn leave_in_order(host: &mut Host) {
    host.connection.stop();
    if host.app.leaves_in_order() {
        update_run::say_left();
    }
}

/// The timer with this number.
pub(super) fn timer_of(number: usize) -> Option<UpdateTimer> {
    let all = [
        UpdateTimer::Check,
        UpdateTimer::Settle,
        UpdateTimer::CleanUp,
    ];
    all.into_iter().find(|t| number_of(*t) == number)
}

fn set_timer(window: HWND, timer: UpdateTimer, after: Option<Duration>) {
    match after {
        // A day has 86,400,000 milliseconds; Windows takes 2,147,483,647.
        Some(after) => {
            let delay = u32::try_from(after.as_millis()).unwrap_or(u32::MAX);
            start_timer(window, number_of(timer), delay);
        }
        // SAFETY: plain values; a timer that does not run only makes the call fail.
        None => unsafe {
            KillTimer(window, number_of(timer));
        },
    }
}

/// Does what updating asked for. Not `interactive`: nothing connects, and no window comes to
/// the front.
pub(super) fn perform(effect: Effect, window: HWND, interactive: bool) {
    match effect {
        Effect::Fetch(permit) if interactive => {
            with_host(|h| {
                // A new one: the last one may have been stopped.
                h.connection = Arc::new(Connection::default());
                h.jobs.fetch(permit, Arc::clone(&h.connection));
            });
        }
        Effect::Fetch(permit) => {
            let nothing = Fetched {
                receipt: permit.finished(Vec::new()),
                contents: Vec::new(),
            };
            update(|app| app.fetched(nothing));
        }
        Effect::StopFetch => {
            with_host(|h| h.connection.stop());
        }
        Effect::RaiseUpdate if interactive => {
            with_host(|h| {
                h.remember_focus();
                if let Some(sheet) = &h.update {
                    SheetWindow::raise(sheet, true);
                }
            });
        }
        Effect::UpdateTimer(timer, after) => set_timer(window, timer, after),
        Effect::SayReady => {
            update_run::say_ready();
            with_host(|h| h.jobs.listen_to_previous());
        }
        Effect::ChangeOver => leave(window, Leaving::ChangeOver),
        Effect::StartAgain => leave(window, Leaving::StartAgain),
        _ => {}
    }
}

fn leave(window: HWND, leaving: Leaving) {
    with_host(|h| h.leaving = leaving);
    // SAFETY: window of this thread; destroyed once (a second call only fails).
    unsafe { DestroyWindow(window) };
}
