//! Domain events. In-process only; payloads never contain typed characters. `AppId` appears only where desktop-shell needs it.

use typing_engine::InputMode;

use super::app_id::AppId;
use super::context::Fullscreen;
use super::mode::ModeSource;
use super::profile::{DeliveryStrategy, ProfileId};
use super::support::{SupportStatus, UnsupportedReason};

/// Event raised by the input integration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputEvent {
    /// The effective mode changed (tray icon update).
    ModeChanged {
        /// New mode.
        mode: InputMode,
        /// Why it is in effect.
        source: ModeSource,
    },
    /// The per-application memory recorded a mode (desktop-shell persists it).
    AppModeRemembered {
        /// Application.
        app: AppId,
        /// Mode.
        mode: InputMode,
    },
    /// The foreground application changed.
    ForegroundChanged {
        /// Full-screen state.
        fullscreen: Fullscreen,
        /// Support status.
        support: SupportStatus,
    },
    /// The current window became unsupported (tray status + tooltip).
    TargetUnsupported {
        /// Reason.
        reason: UnsupportedReason,
    },
    /// The current window is supported again.
    TargetSupported,
    /// A key was passed through because processing exceeded the budget (count only).
    KeyPassedThroughOnBudget,
    /// Delivery failed (diagnostics).
    DeliveryFailed {
        /// Strategy used.
        strategy: DeliveryStrategy,
        /// Profile in effect.
        profile: ProfileId,
    },
    /// The key channel was found dropped.
    ChannelDropped,
    /// The key channel was re-attached.
    ChannelRecovered {
        /// Attempts used.
        attempts: u8,
    },
    /// The key channel could not be re-attached (desktop-shell informs the user).
    ChannelFailed {
        /// Attempts used.
        attempts: u8,
    },
}
