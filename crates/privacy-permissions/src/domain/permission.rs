//! Permissions and their ledger: the only truth about what the user allowed.

use super::admin::AdminPolicy;
use super::language::Text;
use super::time::LocalTime;

/// Something OKey does only while the user allows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PermissionKind {
    /// Start when the user signs in to Windows.
    StartupWithWindows,
    /// Look for a new version once a day.
    AutoUpdateCheck,
}

impl PermissionKind {
    /// Every permission of this version, in display order. Only of features that exist.
    pub const ALL: [Self; 2] = [Self::StartupWithWindows, Self::AutoUpdateCheck];

    /// Word in the records.
    pub fn word(self) -> &'static str {
        match self {
            Self::StartupWithWindows => "startup-with-windows",
            Self::AutoUpdateCheck => "auto-update-check",
        }
    }

    /// Permission for a word.
    pub fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.word() == word)
    }

    /// What the user is told before deciding.
    pub fn descriptor(self) -> PermissionDescriptor {
        match self {
            Self::StartupWithWindows => STARTUP,
            Self::AutoUpdateCheck => AUTO_UPDATE_CHECK,
        }
    }
}

/// Everything a user needs to decide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PermissionDescriptor {
    /// Goes up when the meaning changes, not for better wording: the user is then asked again.
    pub version: u32,
    /// Name.
    pub title: Text,
    /// What OKey does.
    pub what: Text,
    /// When.
    pub when: Text,
    /// What is sent, and where to.
    pub sends: Text,
    /// What changes in the system.
    pub changes: Text,
    /// Where to switch it off.
    pub switch_off: Text,
}

const STARTUP: PermissionDescriptor = PermissionDescriptor {
    version: 1,
    title: Text {
        vi: "Khởi động cùng Windows",
        en: "Start with Windows",
    },
    what: Text {
        vi: "OKey tự chạy để bạn gõ được tiếng Việt ngay.",
        en: "OKey starts by itself, so that you can type Vietnamese right away.",
    },
    when: Text {
        vi: "Mỗi lần bạn đăng nhập vào Windows.",
        en: "Each time you sign in to Windows.",
    },
    sends: Text {
        vi: "Không gửi gì đi đâu.",
        en: "Nothing is sent anywhere.",
    },
    changes: Text {
        vi: "Ghi một mục tên \"OKey\" vào danh sách khởi động của riêng bạn. Tài khoản khác trên máy không bị ảnh hưởng.",
        en: "Adds an entry named \"OKey\" to your own start-up list. Other accounts on this computer are not affected.",
    },
    switch_off: Text {
        vi: "Tắt ở Cài đặt → Quyền & riêng tư, hoặc trong Task Manager.",
        en: "Switch it off in Settings → Permissions & privacy, or in Task Manager.",
    },
};

const AUTO_UPDATE_CHECK: PermissionDescriptor = PermissionDescriptor {
    version: 1,
    title: Text {
        vi: "Tự kiểm tra cập nhật",
        en: "Update checks",
    },
    what: Text {
        vi: "OKey tải một file công khai từ GitHub để xem có bản mới không. OKey chỉ báo, không tự tải hay cài.",
        en: "OKey downloads one public file from GitHub to see whether there is a new version. It only tells you: it never downloads or installs a version by itself.",
    },
    when: Text {
        vi: "Mỗi ngày một lần, khi OKey đang chạy.",
        en: "Once a day, while OKey is running.",
    },
    sends: Text {
        vi: "Không gửi gì về bạn hay máy của bạn. Như mọi trang web, GitHub thấy địa chỉ IP.",
        en: "Nothing about you or your computer is sent. Like every web site, GitHub sees your IP address.",
    },
    changes: Text {
        vi: "Không thay đổi gì trong Windows.",
        en: "Nothing is changed in Windows.",
    },
    switch_off: Text {
        vi: "Tắt ở Cài đặt → Quyền & riêng tư.",
        en: "Switch it off in Settings → Permissions & privacy.",
    },
};

/// Where the user decided. There is no way to a granted permission without one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConsentBasis {
    /// Window of the first start.
    FirstRun,
    /// Request opened from the permissions page.
    PermissionsPage,
    /// The administrator of the machine.
    Administrator,
}

impl ConsentBasis {
    /// Every value.
    pub const ALL: [Self; 3] = [Self::FirstRun, Self::PermissionsPage, Self::Administrator];

    /// Word in the records.
    pub fn word(self) -> &'static str {
        match self {
            Self::FirstRun => "first-run",
            Self::PermissionsPage => "permissions-page",
            Self::Administrator => "administrator",
        }
    }

    /// Value for a word.
    pub fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|b| b.word() == word)
    }
}

/// The user's answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Decision {
    /// Allowed or not.
    pub granted: bool,
    /// Where.
    pub basis: ConsentBasis,
    /// Version of the description the answer is about.
    pub version: u32,
    /// When.
    pub at: LocalTime,
}

/// What is known about the permissions when OKey starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoredLedger {
    /// There was never a ledger: the first start.
    Missing,
    /// Answers given before.
    Known(Vec<(PermissionKind, Decision)>),
    /// The ledger cannot be used. Nothing is allowed then, and nobody is asked: it is a
    /// broken file, not a new user.
    Unusable,
}

/// The administrator decided about this permission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("set by the administrator")]
pub struct LockedByAdministrator;

/// The permissions and the answers about them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermissionLedger {
    decisions: Vec<(PermissionKind, Decision)>,
    admin: AdminPolicy,
    must_ask: bool,
}

impl PermissionLedger {
    /// The ledger at start-up. An answer about an older description no longer counts, and is
    /// the only reason besides the first start to ask by ourselves.
    pub fn new(stored: StoredLedger, admin: AdminPolicy) -> Self {
        let (mut decisions, first) = match stored {
            StoredLedger::Missing => (Vec::new(), true),
            StoredLedger::Known(decisions) => (decisions, false),
            StoredLedger::Unusable => (Vec::new(), false),
        };
        let before = decisions.len();
        decisions.retain(|(kind, d)| !d.granted || d.version == kind.descriptor().version);
        let changed = decisions.len() < before;
        Self {
            decisions,
            admin,
            must_ask: first || changed,
        }
    }

    /// Whether OKey shows the request by itself: once, on the first start.
    pub fn must_ask(&self) -> bool {
        // With every permission locked there is nothing to ask.
        self.must_ask
            && PermissionKind::ALL
                .iter()
                .any(|k| self.admin.forced(*k).is_none())
    }

    /// Whether the permission is granted now; the administrator wins.
    pub fn is_granted(&self, kind: PermissionKind) -> bool {
        self.admin
            .forced(kind)
            .unwrap_or_else(|| self.answer(kind).is_some_and(|d| d.granted))
    }

    /// Whether the administrator decided.
    pub fn is_locked(&self, kind: PermissionKind) -> bool {
        self.admin.forced(kind).is_some()
    }

    fn answer(&self, kind: PermissionKind) -> Option<Decision> {
        let found = self.decisions.iter().find(|(k, _)| *k == kind);
        found.map(|(_, d)| *d)
    }

    /// Records an answer of the user.
    ///
    /// # Errors
    ///
    /// [`LockedByAdministrator`]; nothing changes then.
    pub fn decide(
        &mut self,
        kind: PermissionKind,
        granted: bool,
        basis: ConsentBasis,
        at: LocalTime,
    ) -> Result<(), LockedByAdministrator> {
        if self.is_locked(kind) {
            return Err(LockedByAdministrator);
        }
        let version = kind.descriptor().version;
        let decision = Decision {
            granted,
            basis,
            version,
            at,
        };
        self.decisions.retain(|(k, _)| *k != kind);
        self.decisions.push((kind, decision));
        Ok(())
    }

    /// What the administrator decided.
    pub(crate) fn admin(&self) -> AdminPolicy {
        self.admin
    }

    /// The administrator may have decided something else meanwhile.
    pub(crate) fn set_admin(&mut self, admin: AdminPolicy) {
        self.admin = admin;
    }

    /// The question was answered or skipped.
    pub fn asked(&mut self) {
        self.must_ask = false;
    }

    /// The answers, to store.
    pub fn decisions(&self) -> &[(PermissionKind, Decision)] {
        &self.decisions
    }
}
