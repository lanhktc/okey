//! Mailboxes between the worker threads. Payloads travel through an in-process `mpsc`
//! queue; the Windows thread message only wakes the receiver and carries nothing, so a
//! message forged by another process can at most cause an extra (harmless) wake-up.

use std::ptr::null_mut;
use std::sync::mpsc::Sender;

use windows_sys::Win32::UI::WindowsAndMessaging::{
    MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, WM_APP,
};

/// Input thread: commands are waiting in its mailbox.
pub(crate) const WM_OKEY_WAKE: u32 = WM_APP + 1;
/// Context thread: recompute the foreground context.
pub(crate) const WM_OKEY_FOCUS: u32 = WM_APP + 2;
/// Context thread: input was seen, arm the watchdog timer.
pub(crate) const WM_OKEY_ARM: u32 = WM_APP + 3;
/// Context thread: commands are waiting in its mailbox.
pub(crate) const WM_OKEY_CONTEXT_WAKE: u32 = WM_APP + 4;
/// Context thread: the left mouse button was released; re-read the context shortly after
/// (the caret may have moved inside the same field).
pub(crate) const WM_OKEY_CLICK: u32 = WM_APP + 5;

/// Makes sure the calling thread has a message queue (before anyone posts to it).
pub(crate) fn ensure_queue() {
    let mut msg = MSG::default();
    // SAFETY: `msg` is valid for writes; PM_NOREMOVE leaves the queue untouched.
    unsafe { PeekMessageW(&mut msg, null_mut(), WM_APP, WM_APP, PM_NOREMOVE) };
}

/// Posts a message without payload; `false` when the thread is gone or its queue is full.
pub(crate) fn post(thread_id: u32, msg: u32) -> bool {
    // SAFETY: plain values, no pointer is transferred.
    unsafe { PostThreadMessageW(thread_id, msg, 0, 0) != 0 }
}

/// A queue to a worker thread plus its wake-up message.
pub(crate) struct Mailbox<T> {
    tx: Sender<T>,
    thread_id: u32,
    wake: u32,
}

impl<T> Clone for Mailbox<T> {
    fn clone(&self) -> Self {
        Self {
            tx: self.tx.clone(),
            thread_id: self.thread_id,
            wake: self.wake,
        }
    }
}

impl<T> Mailbox<T> {
    /// A mailbox to `thread_id`, woken with `wake`.
    pub(crate) fn new(tx: Sender<T>, thread_id: u32, wake: u32) -> Self {
        Self {
            tx,
            thread_id,
            wake,
        }
    }

    /// Queues `value` and wakes the thread. `false` only when the thread is gone; a lost
    /// wake-up is caught up at the thread's next message.
    pub(crate) fn send(&self, value: T) -> bool {
        if self.tx.send(value).is_err() {
            return false;
        }
        post(self.thread_id, self.wake);
        true
    }

    /// Wakes the thread without sending anything.
    pub(crate) fn wake(&self) -> bool {
        post(self.thread_id, self.wake)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetMessageW;

    use super::*;

    #[test]
    #[allow(clippy::disallowed_methods, reason = "test spawns a receiving thread")]
    fn a_value_reaches_the_other_thread_and_the_wake_message_carries_nothing() {
        let (tid_tx, tid_rx) = mpsc::channel();
        let (tx, rx) = mpsc::channel::<String>();
        let receiver = std::thread::spawn(move || {
            ensure_queue();
            // SAFETY: reads this thread's id.
            tid_tx.send(unsafe { GetCurrentThreadId() }).unwrap();
            let mut m = MSG::default();
            // SAFETY: standard blocking read of this thread's queue.
            unsafe { GetMessageW(&mut m, null_mut(), 0, 0) };
            assert_eq!((m.message, m.wParam, m.lParam), (WM_OKEY_WAKE, 0, 0));
            rx.try_recv().unwrap()
        });
        let tid = tid_rx.recv().unwrap();
        let mailbox = Mailbox::new(tx, tid, WM_OKEY_WAKE);
        assert!(mailbox.clone().send(String::from("payload")));
        assert_eq!(receiver.join().unwrap(), "payload");
        assert!(!mailbox.send(String::from("late")), "receiver gone");
        assert!(!mailbox.wake());
        assert!(!post(0, WM_OKEY_ARM));
    }
}
