//! What the administrator of the machine decided.

use super::permission::PermissionKind;

/// Decisions of the administrator; read-only for the user and for OKey.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AdminPolicy {
    startup: Option<bool>,
    updates_off: bool,
    unreadable: bool,
}

impl AdminPolicy {
    /// No policy.
    pub const NONE: Self = Self {
        startup: None,
        updates_off: false,
        unreadable: false,
    };
    /// There is a policy, but it cannot be read: nothing may be switched on, nothing connects.
    pub const UNREADABLE: Self = Self {
        startup: None,
        updates_off: false,
        unreadable: true,
    };

    /// Start-up with Windows is forced on or off.
    pub fn startup(on: bool) -> Self {
        Self {
            startup: Some(on),
            ..Self::NONE
        }
    }

    /// The same, with every connection for updates forbidden. There is no way to force updates
    /// on.
    pub fn without_updates(self) -> Self {
        Self {
            updates_off: true,
            ..self
        }
    }

    /// Whether updates are forbidden, also when the user clicks.
    pub fn forbids_updates(self) -> bool {
        self.updates_off || self.unreadable
    }

    /// The value forced on a permission.
    pub fn forced(self, kind: PermissionKind) -> Option<bool> {
        if self.unreadable {
            return Some(false);
        }
        match kind {
            PermissionKind::StartupWithWindows => self.startup,
            PermissionKind::AutoUpdateCheck => self.updates_off.then_some(false),
        }
    }
}
