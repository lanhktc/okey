//! Foreground context: which application and which field keys are going to.
//!
//! Two shapes, matching - [`FocusSnapshot`]: what the input thread reads cheaply on every key (focused window id,
//!   process id, a hint from the window class);
//! - [`ForegroundContext`]: what the context thread computes asynchronously (application,
//!   privilege, full screen, field kind, UI Automation class name).
//!
//! Unknown values are `Unknown`, never guessed. No window title, no field
//! content.

use super::app_id::AppId;

/// Opaque identity of the focused field (a window handle value on Windows). Not content.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FocusTarget(pub u64);

/// Opaque identity of the process owning the focused window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ProcessKey(pub u32);

/// Hint derived from the focused window class, readable in microseconds on the input thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FocusHint {
    /// A standard Win32 edit control; `password` is its `ES_PASSWORD` style.
    Win32Edit {
        /// The control is a password box.
        password: bool,
    },
    /// Chromium/Electron user-interface window (address bar lives here).
    ChromiumUi,
    /// Chromium/Electron web-content window.
    ChromiumContent,
    /// Firefox (Gecko) window.
    Gecko,
    /// Surface of a Store application, inside the frame Windows draws around it.
    StoreApp,
    /// The same kind of surface elsewhere (Start menu, search, Windows Terminal). Keys do not
    /// wait here: people type right after opening the Start menu.
    Xaml,
    /// The sign-in dialog of Windows ("Windows Security"). It does not tell which of its
    /// fields is focused, so all of it counts as a password field.
    SignInDialog,
    /// Anything else.
    Other,
}

impl FocusHint {
    /// Whether keys wait (within a limit) until UI Automation told the kind of the field: a
    /// password field of these surfaces is not visible from the window alone.
    pub fn waits_for_field_kind(self) -> bool {
        matches!(
            self,
            FocusHint::ChromiumUi
                | FocusHint::ChromiumContent
                | FocusHint::Gecko
                | FocusHint::StoreApp
        )
    }

    /// Whether UI Automation is asked about the field. `plain`: the application is known to
    /// have no password field Windows could tell about ([`ProfileFlags::plain_fields`]).
    ///
    /// [`ProfileFlags::plain_fields`]: super::profile::ProfileFlags::plain_fields
    pub fn is_asked_about(self, plain: bool) -> bool {
        self.waits_for_field_kind() || (self == FocusHint::Xaml && !plain)
    }
}

/// Whose window is in the foreground, as far as the mode is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Surface {
    /// An application the user types in (File Explorer windows included).
    #[default]
    Application,
    /// The taskbar, the tray overflow or a window of OKey itself: the user passes through it to
    /// operate OKey, so it never owns a mode.
    TaskbarOrSelf,
}

/// What the input thread knows about the focus when a key arrives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FocusSnapshot {
    /// Focused field.
    pub target: FocusTarget,
    /// Owning process.
    pub process: ProcessKey,
    /// Window-class hint.
    pub hint: FocusHint,
    /// Whether the foreground window can own a mode.
    pub surface: Surface,
}

/// Whether the target application covers its screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Fullscreen {
    /// Full screen (exclusive or borderless covering the monitor).
    Yes,
    /// Not full screen.
    No,
    /// Could not be determined: never switches to English automatically.
    Unknown,
}

/// Privilege of the target application relative to OKey.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Privilege {
    /// Same or lower integrity level.
    Same,
    /// Higher integrity level: OKey cannot deliver characters.
    Higher,
    /// Could not be determined: still served.
    Unknown,
}

/// Kind of the focused field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FieldKind {
    /// Ordinary field.
    Normal,
    /// Password field: never transformed, nothing buffered.
    Password,
    /// Unknown: handled as an ordinary field (documented limitation).
    Unknown,
}

/// Context computed asynchronously by the context thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForegroundContext {
    /// Focused field the context was computed for.
    pub target: FocusTarget,
    /// Owning process.
    pub process: ProcessKey,
    /// Application, when its executable name could be read.
    pub app: Option<AppId>,
    /// Full-screen state.
    pub fullscreen: Fullscreen,
    /// Privilege relative to OKey.
    pub privilege: Privilege,
    /// Field kind.
    pub field: FieldKind,
    /// UI Automation `ClassName` of the focused element (structural property, not content),
    /// when it was queried.
    pub focused_class: Option<Box<str>>,
    /// For a recognized address bar: whether the selection/caret ends at the end of the
    /// field (position comparison, no text read). `None` when not asked or not answered.
    pub caret_at_end: Option<bool>,
    /// Whether the foreground window can own a mode.
    pub surface: Surface,
    /// Value of the coordinator's counter of possible field changes when this context was
    /// computed: an answer about an earlier field says nothing about the present one.
    pub field_epoch: u32,
}

impl ForegroundContext {
    /// A context with every property unknown except the identities.
    pub fn unknown(target: FocusTarget, process: ProcessKey) -> Self {
        Self {
            target,
            process,
            app: None,
            fullscreen: Fullscreen::Unknown,
            privilege: Privilege::Unknown,
            field: FieldKind::Unknown,
            focused_class: None,
            caret_at_end: None,
            field_epoch: 0,
            surface: Surface::Application,
        }
    }
}

/// Role of the focused field, as far as delivery is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FocusRole {
    /// A browser address bar (recognized by UI Automation class or, provisionally, by window class).
    AddressBar,
    /// Any other field.
    Other,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn which_surfaces_are_asked_about_and_waited_for() {
        for hint in [
            FocusHint::ChromiumUi,
            FocusHint::ChromiumContent,
            FocusHint::Gecko,
            FocusHint::StoreApp,
        ] {
            assert!(hint.waits_for_field_kind(), "{hint:?}");
            assert!(hint.is_asked_about(true), "{hint:?}");
        }
        assert!(!FocusHint::Xaml.waits_for_field_kind());
        assert!(FocusHint::Xaml.is_asked_about(false));
        assert!(!FocusHint::Xaml.is_asked_about(true));
        for hint in [FocusHint::Other, FocusHint::Win32Edit { password: true }] {
            assert!(!hint.is_asked_about(false), "{hint:?}");
        }
    }

    #[test]
    fn unknown_context_has_every_property_unknown() {
        let c = ForegroundContext::unknown(FocusTarget(1), ProcessKey(2));
        assert_eq!(c.app, None);
        assert_eq!(c.fullscreen, Fullscreen::Unknown);
        assert_eq!(c.privilege, Privilege::Unknown);
        assert_eq!(c.field, FieldKind::Unknown);
        assert_eq!(c.focused_class, None);
    }
}
