//! `InputChannel` aggregate — the ability to receive keys system-wide — and its pure watchdog
//! rules.

use super::budget::Micros;
use super::context::Privilege;
use super::events::InputEvent;

/// Delays of the automatic re-attach attempts: immediately, after 2 s, after 10 s.
pub const RECOVERY_DELAYS: [Micros; 3] =
    [Micros::ZERO, Micros::from_secs(2), Micros::from_secs(10)];

/// After this long `active`, the attempt counter starts over.
pub const ATTEMPTS_RESET_AFTER: Micros = Micros::from_secs(60);

/// Hook silent this long while the system had input means the hook was dropped.
pub const SILENCE_THRESHOLD_MS: u32 = 2_000;

/// The watchdog timer only runs while there was input this recently.
pub const WATCHDOG_ACTIVE_WINDOW_MS: u32 = 10_000;

/// Life-cycle state of the channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChannelState {
    /// Not attached (OKey stopped or not started).
    Detached,
    /// Receiving keys.
    Active,
    /// Detected as no longer receiving keys.
    Dropped,
    /// Re-attaching.
    Recovering,
    /// Gave up after the allowed attempts; waits for the user.
    Failed,
}

/// The key-receiving channel. Whenever it is not `Active`, keys reach applications untouched
/// (there is no "receives but does not return" state).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputChannel {
    state: ChannelState,
    attempts: u8,
    next_attempt_at: Option<Micros>,
    active_since: Option<Micros>,
}

impl Default for InputChannel {
    fn default() -> Self {
        Self {
            state: ChannelState::Detached,
            attempts: 0,
            next_attempt_at: None,
            active_since: None,
        }
    }
}

impl InputChannel {
    /// Current state.
    pub fn state(&self) -> ChannelState {
        self.state
    }

    /// Attempts used since the counter was last reset.
    pub fn attempts(&self) -> u8 {
        self.attempts
    }

    /// When the next attempt is due, while recovering.
    pub fn next_attempt_at(&self) -> Option<Micros> {
        self.next_attempt_at
    }

    /// The hooks were attached at start.
    pub fn attached(&mut self, now: Micros) {
        self.state = ChannelState::Active;
        self.attempts = 0;
        self.next_attempt_at = None;
        self.active_since = Some(now);
    }

    /// OKey stopped.
    pub fn detached(&mut self) {
        *self = Self::default();
    }

    /// The watchdog suspects the channel was dropped. Ignored unless `Active`.
    pub fn suspected_dropped(&mut self, now: Micros) -> Vec<InputEvent> {
        if self.state != ChannelState::Active {
            return Vec::new();
        }
        if self
            .active_since
            .is_some_and(|t| now.saturating_since(t) >= ATTEMPTS_RESET_AFTER)
        {
            self.attempts = 0;
        }
        self.state = ChannelState::Dropped;
        let mut events = vec![InputEvent::ChannelDropped];
        events.extend(self.schedule_next(now));
        events
    }

    /// Whether an attempt is due now.
    pub fn attempt_due(&self, now: Micros) -> bool {
        self.state == ChannelState::Recovering && self.next_attempt_at.is_some_and(|t| t <= now)
    }

    /// Result of a re-attach attempt.
    pub fn attempt_finished(&mut self, success: bool, now: Micros) -> Vec<InputEvent> {
        if self.state != ChannelState::Recovering {
            return Vec::new();
        }
        self.attempts = self.attempts.saturating_add(1);
        if success {
            self.state = ChannelState::Active;
            self.next_attempt_at = None;
            self.active_since = Some(now);
            return vec![InputEvent::ChannelRecovered {
                attempts: self.attempts,
            }];
        }
        self.schedule_next(now)
    }

    /// The user asked to try again (from `Failed`): a fresh series of attempts.
    pub fn retry_requested(&mut self, now: Micros) {
        if self.state == ChannelState::Failed {
            self.attempts = 0;
            self.state = ChannelState::Recovering;
            self.next_attempt_at = Some(now);
        }
    }

    fn schedule_next(&mut self, now: Micros) -> Vec<InputEvent> {
        match RECOVERY_DELAYS.get(usize::from(self.attempts)) {
            Some(delay) => {
                self.state = ChannelState::Recovering;
                self.next_attempt_at = Some(now.saturating_add(*delay));
                Vec::new()
            }
            None => {
                self.state = ChannelState::Failed;
                self.next_attempt_at = None;
                vec![InputEvent::ChannelFailed {
                    attempts: self.attempts,
                }]
            }
        }
    }
}

/// Millisecond tick of the system input clock (wraps every ~49.7 days).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Tick(pub u32);

impl Tick {
    /// Signed distance `self - earlier`, robust to wrap-around.
    fn since(self, earlier: Tick) -> i64 {
        i64::from(self.0.wrapping_sub(earlier.0).cast_signed())
    }
}

/// ChannelHealthMonitor rule: the hook is considered dropped when the system received input
/// more than 2 s after the hook was last called, while the foreground application has the
/// same privilege as OKey (higher-privilege windows never reach the hook).
pub fn hook_seems_dropped(
    last_system_input: Tick,
    last_hook_call: Tick,
    foreground: Privilege,
) -> bool {
    foreground == Privilege::Same
        && last_system_input.since(last_hook_call) > i64::from(SILENCE_THRESHOLD_MS)
}

/// Whether the periodic watchdog check should keep running (only while the user is active,
/// so an idle machine is never woken up).
pub fn watchdog_timer_needed(now: Tick, last_system_input: Tick) -> bool {
    now.since(last_system_input) <= i64::from(WATCHDOG_ACTIVE_WINDOW_MS)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(secs: u64) -> Micros {
        Micros::from_secs(secs)
    }

    #[test]
    fn recovers_on_first_attempt() {
        let mut c = InputChannel::default();
        assert_eq!(c.state(), ChannelState::Detached);
        c.attached(s(0));
        assert_eq!(c.suspected_dropped(s(5)), vec![InputEvent::ChannelDropped]);
        assert_eq!(c.state(), ChannelState::Recovering);
        assert!(c.attempt_due(s(5)));
        assert_eq!(
            c.attempt_finished(true, s(5)),
            vec![InputEvent::ChannelRecovered { attempts: 1 }]
        );
        assert_eq!(c.state(), ChannelState::Active);
        assert_eq!(c.attempts(), 1);
    }

    #[test]
    fn gives_up_after_three_attempts_on_the_0_2_10_schedule() {
        let mut c = InputChannel::default();
        c.attached(s(0));
        c.suspected_dropped(s(100));
        assert_eq!(c.next_attempt_at(), Some(s(100)));
        assert!(c.attempt_finished(false, s(100)).is_empty());
        assert_eq!(c.next_attempt_at(), Some(s(102)));
        assert!(!c.attempt_due(s(101)));
        assert!(c.attempt_due(s(102)));
        assert!(c.attempt_finished(false, s(102)).is_empty());
        assert_eq!(c.next_attempt_at(), Some(s(112)));
        assert_eq!(
            c.attempt_finished(false, s(112)),
            vec![InputEvent::ChannelFailed { attempts: 3 }]
        );
        assert_eq!(c.state(), ChannelState::Failed);
        assert!(!c.attempt_due(s(200)));
        assert!(
            c.attempt_finished(true, s(200)).is_empty(),
            "ignored when not recovering"
        );
        c.retry_requested(s(300));
        assert_eq!(c.state(), ChannelState::Recovering);
        assert_eq!(c.attempts(), 0);
        assert!(c.attempt_due(s(300)));
    }

    #[test]
    fn attempt_counter_resets_after_sixty_seconds_active() {
        let mut c = InputChannel::default();
        c.attached(s(0));
        c.suspected_dropped(s(1));
        c.attempt_finished(false, s(1));
        c.attempt_finished(true, s(3));
        assert_eq!(c.attempts(), 2);
        // Dropped again soon: one attempt left.
        c.suspected_dropped(s(10));
        assert_eq!(c.next_attempt_at(), Some(s(20)));
        c.attempt_finished(true, s(20));
        // Dropped after 60 s active: counter restarts.
        c.suspected_dropped(s(90));
        assert_eq!(c.next_attempt_at(), Some(s(90)));
    }

    #[test]
    fn suspicion_is_ignored_unless_active_and_retry_unless_failed() {
        let mut c = InputChannel::default();
        assert!(c.suspected_dropped(s(1)).is_empty());
        c.retry_requested(s(1));
        assert_eq!(c.state(), ChannelState::Detached);
        c.attached(s(1));
        c.detached();
        assert_eq!(c, InputChannel::default());
    }

    #[test]
    fn watchdog_rules() {
        assert!(hook_seems_dropped(
            Tick(5_001),
            Tick(3_000),
            Privilege::Same
        ));
        assert!(!hook_seems_dropped(
            Tick(5_000),
            Tick(3_000),
            Privilege::Same
        ));
        assert!(!hook_seems_dropped(
            Tick(9_000),
            Tick(3_000),
            Privilege::Higher
        ));
        assert!(!hook_seems_dropped(
            Tick(9_000),
            Tick(3_000),
            Privilege::Unknown
        ));
        // Wrap-around of the 32-bit tick.
        assert!(hook_seems_dropped(
            Tick(2_500),
            Tick(u32::MAX - 100),
            Privilege::Same
        ));
        assert!(!hook_seems_dropped(
            Tick(10),
            Tick(u32::MAX - 100),
            Privilege::Same
        ));
        assert!(watchdog_timer_needed(Tick(20_000), Tick(10_000)));
        assert!(!watchdog_timer_needed(Tick(20_001), Tick(10_000)));
        assert!(watchdog_timer_needed(Tick(5), Tick(u32::MAX - 5)));
    }
}
