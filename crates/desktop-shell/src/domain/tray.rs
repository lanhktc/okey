//! What the tray icon shows (`TrayStatus`), derived from the events of
//! `windows-input-integration`. Never stored.

use typing_engine::InputMode;
use windows_input_integration::domain::events::InputEvent;
use windows_input_integration::domain::support::UnsupportedReason;

/// Status shown by the tray icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrayStatus {
    /// Typing works, in this mode.
    Mode(InputMode),
    /// OKey cannot type into the current window.
    Unsupported(UnsupportedReason),
    /// OKey does not receive keys at all.
    ChannelFailed,
}

/// Background of the taskbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TaskbarTheme {
    /// Light taskbar: dark icon.
    Light,
    /// Dark taskbar: light icon.
    Dark,
}

/// Picture of the tray icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TrayIcon {
    /// Status.
    pub glyph: TrayGlyph,
    /// Background it must stand out from.
    pub theme: TaskbarTheme,
}

/// The four pictures; they differ in shape, not only in color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrayGlyph {
    /// `V` cut out of a filled O.
    Vietnamese,
    /// `E` in an outlined O.
    English,
    /// A bar in an outlined O: not working in this window.
    Unsupported,
    /// `!` in a filled O of a warning color: keys are not received.
    Failed,
}

impl TrayStatus {
    /// Picture for this status.
    pub fn glyph(self) -> TrayGlyph {
        match self {
            Self::Mode(InputMode::Vietnamese) => TrayGlyph::Vietnamese,
            Self::Mode(InputMode::English) => TrayGlyph::English,
            Self::Unsupported(_) => TrayGlyph::Unsupported,
            Self::ChannelFailed => TrayGlyph::Failed,
        }
    }
}

/// Label under the floating button: the typing method, or the legacy character set in use.
/// Derived, never stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TypingLabel {
    /// Text; it alone tells the labels apart, the color only helps.
    pub text: &'static str,
    /// A legacy character set: text looks broken unless the document uses its fonts.
    pub is_warning: bool,
}

/// Folds input events into the status to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrayProjection {
    mode: InputMode,
    unsupported: Option<UnsupportedReason>,
    channel_failed: bool,
}

impl TrayProjection {
    /// Right after a start attempt.
    pub fn new(mode: InputMode, channel_failed: bool) -> Self {
        Self {
            mode,
            unsupported: None,
            channel_failed,
        }
    }

    /// Mode in effect.
    pub fn mode(&self) -> InputMode {
        self.mode
    }

    /// Whether OKey receives no key (the menu then offers "Try again").
    pub fn channel_failed(&self) -> bool {
        self.channel_failed
    }

    /// Applies one event.
    pub fn apply(&mut self, event: &InputEvent) {
        match event {
            InputEvent::ModeChanged { mode, .. } => self.mode = *mode,
            // WHY: a failed channel makes every window "unsupported"; it is shown as one
            // state (`channel_failed`), not as a property of the window.
            InputEvent::TargetUnsupported {
                reason: UnsupportedReason::ChannelFailed,
            } => {}
            InputEvent::TargetUnsupported { reason } => self.unsupported = Some(*reason),
            InputEvent::TargetSupported => self.unsupported = None,
            InputEvent::ChannelFailed { .. } => self.channel_failed = true,
            InputEvent::ChannelRecovered { .. } => self.channel_failed = false,
            InputEvent::AppModeRemembered { .. }
            | InputEvent::ForegroundChanged { .. }
            | InputEvent::KeyPassedThroughOnBudget
            | InputEvent::DeliveryFailed { .. }
            | InputEvent::ChannelDropped => {}
        }
    }

    /// Status to show.
    pub fn status(&self) -> TrayStatus {
        if self.channel_failed {
            return TrayStatus::ChannelFailed;
        }
        self.unsupported
            .map_or(TrayStatus::Mode(self.mode), TrayStatus::Unsupported)
    }
}
