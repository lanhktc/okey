//! Monotonic time values supplied by an adapter, and the processing budgets.
//!
//! The pure core never reads a clock: every "now" comes from the `Clock` port.

/// A monotonic instant or duration in microseconds (origin chosen by the adapter).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Micros(pub u64);

impl Micros {
    /// Zero.
    pub const ZERO: Self = Self(0);

    /// From milliseconds (saturating).
    pub const fn from_millis(ms: u64) -> Self {
        Self(ms.saturating_mul(1_000))
    }

    /// From seconds (saturating).
    pub const fn from_secs(s: u64) -> Self {
        Self(s.saturating_mul(1_000_000))
    }

    /// `self + other`, saturating.
    #[must_use]
    pub const fn saturating_add(self, other: Self) -> Self {
        Self(self.0.saturating_add(other.0))
    }

    /// `self - earlier`, zero when `earlier` is later (clock never goes backwards in the domain).
    #[must_use]
    pub const fn saturating_since(self, earlier: Self) -> Self {
        Self(self.0.saturating_sub(earlier.0))
    }
}

/// Hard per-key processing budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessingBudget {
    limit: Micros,
}

impl ProcessingBudget {
    /// The product budget: 5 ms.
    pub const PRODUCT: Self = Self {
        limit: Micros::from_millis(5),
    };

    /// A custom budget (tests, tuning).
    pub const fn new(limit: Micros) -> Self {
        Self { limit }
    }

    /// The limit.
    pub const fn limit(self) -> Micros {
        self.limit
    }

    /// Whether processing that started at `start` and is now at `now` exceeded the budget.
    pub fn exceeded(self, start: Micros, now: Micros) -> bool {
        now.saturating_since(start) > self.limit
    }
}

impl Default for ProcessingBudget {
    fn default() -> Self {
        Self::PRODUCT
    }
}

/// How long keys are passed through while waiting for the context of a field in an
/// application that needs UI Automation.
pub const PENDING_CONTEXT_LIMIT: Micros = Micros::from_millis(250);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budget_is_exceeded_only_strictly_above_the_limit() {
        let b = ProcessingBudget::PRODUCT;
        assert_eq!(b.limit(), Micros(5_000));
        assert!(!b.exceeded(Micros(100), Micros(5_100)));
        assert!(b.exceeded(Micros(100), Micros(5_101)));
        assert!(
            !b.exceeded(Micros(100), Micros(50)),
            "clock going backwards is not an overrun"
        );
        assert_eq!(ProcessingBudget::default(), b);
        assert!(ProcessingBudget::new(Micros(1)).exceeded(Micros(0), Micros(2)));
    }

    #[test]
    fn arithmetic_saturates() {
        assert_eq!(Micros(u64::MAX).saturating_add(Micros(1)), Micros(u64::MAX));
        assert_eq!(Micros(1).saturating_since(Micros(9)), Micros::ZERO);
        assert_eq!(Micros::from_secs(2), Micros(2_000_000));
        assert_eq!(Micros::from_millis(u64::MAX), Micros(u64::MAX));
        assert_eq!(PENDING_CONTEXT_LIMIT, Micros(250_000));
    }
}
