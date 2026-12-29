//! Only one OKey handles keys.

/// How many times a second copy looks for the first one…
const ATTEMPTS: u32 = 20;
/// …and how long it waits in between: 2 seconds in total.
pub const ATTEMPT_PAUSE_MS: u64 = 100;

/// The per-login-session lock and the way to reach the copy holding it.
pub trait InstanceGate {
    /// Takes the lock; `false` when another copy holds it.
    fn acquire(&mut self) -> bool;

    /// Gives the lock back.
    fn release(&mut self);

    /// Asks the copy holding the lock to show itself; `false` when it cannot be reached.
    fn signal_running(&mut self) -> bool;

    /// Waits [`ATTEMPT_PAUSE_MS`].
    fn pause(&mut self);
}

/// What this copy does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Launch {
    /// No other copy: run.
    Run,
    /// The other copy was asked to show itself: leave.
    HandedOver,
    /// Another copy holds the lock but does not answer: tell the user and leave.
    Stuck,
}

/// Decides before anything else happens (no window, no hook yet).
pub fn decide_launch(gate: &mut dyn InstanceGate) -> Launch {
    for attempt in 0..ATTEMPTS {
        if attempt > 0 {
            gate.pause();
        }
        // WHY: retried each time — the other copy may just be exiting, or still starting.
        if gate.acquire() {
            return Launch::Run;
        }
        if gate.signal_running() {
            return Launch::HandedOver;
        }
    }
    Launch::Stuck
}

/// The same with updates in mind. `watch`: held by the previous version from before it gives
/// up `main` until the update is over, so whoever gets `main` and finds `watch` taken came in
/// between two versions, and leaves without touching anything. `is_watched`: this copy is the
/// new version.
pub fn decide_start(
    main: &mut dyn InstanceGate,
    watch: &mut dyn InstanceGate,
    is_watched: bool,
) -> Launch {
    if is_watched {
        return decide_launch(main);
    }
    // Asked first too, so as not to take `main` from the new version even for a moment.
    if !is_free(watch) {
        main.signal_running();
        return Launch::HandedOver;
    }
    let launch = decide_launch(main);
    if launch == Launch::Run && !is_free(watch) {
        main.release();
        return Launch::HandedOver;
    }
    launch
}

fn is_free(gate: &mut dyn InstanceGate) -> bool {
    let free = gate.acquire();
    if free {
        gate.release();
    }
    free
}

/// Keeps third copies away while two versions change places. Another copy that is starting
/// holds the lock for a moment only. `false`: the versions must not change places now.
pub fn keep_others_away(watch: &mut dyn InstanceGate) -> bool {
    for attempt in 0..ATTEMPTS {
        if attempt > 0 {
            watch.pause();
        }
        if watch.acquire() {
            return true;
        }
    }
    false
}
