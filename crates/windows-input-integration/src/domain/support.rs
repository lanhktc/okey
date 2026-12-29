//! Support status of the current target (SupportEvaluator).

use super::channel::ChannelState;
use super::context::Privilege;

/// Why the current window is not supported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UnsupportedReason {
    /// The application runs with a higher privilege than OKey.
    HigherPrivilege,
    /// OKey could not re-attach its key channel.
    ChannelFailed,
    /// Delivery failed in an application of unknown privilege.
    StrategyUnavailable,
}

/// Whether OKey can type into the current window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SupportStatus {
    /// Fully supported.
    Supported,
    /// Not supported in this window; every key passes through untouched.
    Unsupported(UnsupportedReason),
}

impl SupportStatus {
    /// Whether supported.
    pub fn is_supported(self) -> bool {
        self == SupportStatus::Supported
    }
}

/// SupportEvaluator: channel health and privilege of the target → status. OKey never raises
/// its own privilege.
pub fn evaluate_support(
    privilege: Privilege,
    channel: ChannelState,
    delivery_failed_here: bool,
) -> SupportStatus {
    if channel == ChannelState::Failed {
        return SupportStatus::Unsupported(UnsupportedReason::ChannelFailed);
    }
    match privilege {
        Privilege::Higher => SupportStatus::Unsupported(UnsupportedReason::HigherPrivilege),
        Privilege::Unknown if delivery_failed_here => {
            SupportStatus::Unsupported(UnsupportedReason::StrategyUnavailable)
        }
        Privilege::Same | Privilege::Unknown => SupportStatus::Supported,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluation() {
        use ChannelState::*;
        assert_eq!(
            evaluate_support(Privilege::Same, Active, false),
            SupportStatus::Supported
        );
        assert_eq!(
            evaluate_support(Privilege::Same, Active, true),
            SupportStatus::Supported
        );
        assert_eq!(
            evaluate_support(Privilege::Unknown, Active, false),
            SupportStatus::Supported
        );
        assert_eq!(
            evaluate_support(Privilege::Unknown, Active, true),
            SupportStatus::Unsupported(UnsupportedReason::StrategyUnavailable)
        );
        assert_eq!(
            evaluate_support(Privilege::Higher, Recovering, false),
            SupportStatus::Unsupported(UnsupportedReason::HigherPrivilege)
        );
        assert_eq!(
            evaluate_support(Privilege::Higher, Failed, false),
            SupportStatus::Unsupported(UnsupportedReason::ChannelFailed)
        );
        assert!(SupportStatus::Supported.is_supported());
        assert!(!SupportStatus::Unsupported(UnsupportedReason::ChannelFailed).is_supported());
    }
}
