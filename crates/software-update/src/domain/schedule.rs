//! When OKey looks for a new version by itself: once a day at most, and
//! with one timer that exists only while the permission is on.

use std::time::Duration;

/// Time between two checks.
pub const BETWEEN_CHECKS: Duration = Duration::from_secs(24 * 60 * 60);
/// Time after the start of OKey before it looks at all: starting has to be quick.
pub const AFTER_START: Duration = Duration::from_secs(2 * 60);

/// How long to wait before the next check. `last` and `now`: seconds since 1970. A clock that
/// was set back does not stop the checks for years: then it is time.
pub fn wait_before_check(last: Option<u64>, now: u64) -> Duration {
    let since = last.and_then(|last| now.checked_sub(last));
    since.map_or(Duration::ZERO, |s| {
        BETWEEN_CHECKS.saturating_sub(Duration::from_secs(s))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_has_to_pass_and_a_clock_set_back_does_not_block() {
        const NOW: u64 = 1_800_000_000;
        assert_eq!(wait_before_check(None, NOW), Duration::ZERO);
        assert_eq!(wait_before_check(Some(NOW), NOW), BETWEEN_CHECKS);
        let hour = Duration::from_secs(3600);
        assert_eq!(wait_before_check(Some(NOW - 23 * 3600), NOW), hour);
        assert_eq!(wait_before_check(Some(NOW - 86_400), NOW), Duration::ZERO);
        assert_eq!(wait_before_check(Some(NOW + 1), NOW), Duration::ZERO);
        assert_eq!(wait_before_check(Some(0), u64::MAX), Duration::ZERO);
    }
}
