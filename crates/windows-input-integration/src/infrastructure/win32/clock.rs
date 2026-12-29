//! `QueryPerformanceCounter` clock (processing budget).

use windows_sys::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};

use crate::application::Clock;
use crate::domain::budget::Micros;

/// Monotonic clock in microseconds.
#[derive(Debug, Clone, Copy)]
pub struct QpcClock {
    ticks_per_sec: u64,
}

impl QpcClock {
    /// Reads the counter frequency once.
    pub fn new() -> Self {
        let mut freq = 0_i64;
        // SAFETY: `freq` is a valid, writable i64 for the duration of the call.
        unsafe { QueryPerformanceFrequency(&mut freq) };
        Self {
            ticks_per_sec: u64::try_from(freq).unwrap_or(1).max(1),
        }
    }
}

impl Default for QpcClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for QpcClock {
    fn now(&self) -> Micros {
        let mut count = 0_i64;
        // SAFETY: `count` is a valid, writable i64 for the duration of the call.
        unsafe { QueryPerformanceCounter(&mut count) };
        Micros(ticks_to_micros(
            u64::try_from(count).unwrap_or(0),
            self.ticks_per_sec,
        ))
    }
}

/// Converts counter ticks to microseconds without overflow.
fn ticks_to_micros(ticks: u64, ticks_per_sec: u64) -> u64 {
    let micros = u128::from(ticks) * 1_000_000 / u128::from(ticks_per_sec.max(1));
    u64::try_from(micros).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversion_and_monotonicity() {
        assert_eq!(ticks_to_micros(10_000_000, 10_000_000), 1_000_000);
        assert_eq!(ticks_to_micros(u64::MAX, 1), u64::MAX);
        assert_eq!(ticks_to_micros(5, 0), 5_000_000);
        let c = QpcClock::default();
        let a = c.now();
        let b = c.now();
        assert!(b >= a);
    }
}
