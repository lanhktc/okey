//! Ports of the application layer: implemented by `infrastructure::win32` in the product and
//! by fakes in tests.

use std::sync::Arc;
use std::sync::mpsc::Sender;

use crate::domain::budget::Micros;
use crate::domain::delivery::{DeliveryOutcome, DeliveryPlan};
use crate::domain::events::InputEvent;

/// Applies a delivery plan to the focused application as one block.
pub trait InputBackend {
    /// Sends the plan; reports how much was sent.
    fn deliver(&mut self, plan: &DeliveryPlan) -> DeliveryOutcome;

    /// Sends a neutral key while Alt/Win is held, so releasing it does not open the menu bar
    /// or the Start menu after a toggle chord swallowed its key.
    fn mask_modifier(&mut self);
}

/// Monotonic clock.
pub trait Clock {
    /// Now.
    fn now(&self) -> Micros;
}

/// Receives events; must never block the input thread.
pub trait EventSink {
    /// Emits one event.
    fn emit(&mut self, event: InputEvent);
}

/// Re-attaches the key hooks (input thread).
pub trait HookControl {
    /// Removes and installs the hooks again; `true` on success.
    fn reattach(&mut self) -> bool;
}

/// Wakes desktop-shell when events are queued (for example with `PostMessageW` to its window).
///
/// Called on the input thread, inside the keyboard hook: it must return immediately — post a
/// message, never `SendMessage`, never wait for a lock — or Windows may drop the hook.
pub trait Waker: Send + Sync {
    /// Signals that events are waiting.
    fn wake(&self);
}

/// Event sink backed by a channel, waking desktop-shell after each event.
pub struct ChannelSink {
    tx: Sender<InputEvent>,
    waker: Option<Arc<dyn Waker>>,
}

impl ChannelSink {
    /// A sink sending into `tx`.
    pub fn new(tx: Sender<InputEvent>, waker: Option<Arc<dyn Waker>>) -> Self {
        Self { tx, waker }
    }
}

impl EventSink for ChannelSink {
    fn emit(&mut self, event: InputEvent) {
        // WHY: when desktop-shell dropped the receiver nobody listens; typing must go on.
        if self.tx.send(event).is_ok()
            && let Some(waker) = &self.waker
        {
            waker.wake();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc;

    use super::*;

    struct CountingWaker(AtomicUsize);
    impl Waker for CountingWaker {
        fn wake(&self) {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
    }

    #[test]
    fn channel_sink_sends_and_wakes_and_survives_a_closed_receiver() {
        let (tx, rx) = mpsc::channel();
        let waker = Arc::new(CountingWaker(AtomicUsize::new(0)));
        let mut sink = ChannelSink::new(tx, Some(waker.clone()));
        sink.emit(InputEvent::TargetSupported);
        assert_eq!(rx.try_recv(), Ok(InputEvent::TargetSupported));
        assert_eq!(waker.0.load(Ordering::Relaxed), 1);
        drop(rx);
        sink.emit(InputEvent::TargetSupported);
        assert_eq!(waker.0.load(Ordering::Relaxed), 1);
    }
}
