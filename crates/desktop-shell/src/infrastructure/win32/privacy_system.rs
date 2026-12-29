//! The system as the privacy centre sees it: start-up list, policy of the administrator, clock.

use std::path::PathBuf;
use std::ptr::null_mut;

use privacy_permissions::application::ports::{Actual, SystemChanges};
use privacy_permissions::domain::admin::AdminPolicy;
use privacy_permissions::domain::change::SystemChangeKind;
use privacy_permissions::domain::gate::{Action, Outcome, Receipt, SystemChangePermit};
use privacy_permissions::domain::time::LocalTime;
use windows_sys::Win32::Foundation::{
    ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_SUCCESS, ERROR_UNSUPPORTED_TYPE, SYSTEMTIME,
};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegGetValueW,
};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};

use super::startup::StartupList;
use super::wide;

/// Where administration tools of Windows put policies; users cannot write there.
const POLICY: &str = r"Software\Policies\OKey";
const STARTUP_POLICY: &str = "StartupWithWindows";
/// 0 forbids every connection for updates.
const UPDATES_POLICY: &str = "Updates";
/// `GetTimeZoneInformation`: daylight saving time is in effect.
const DAYLIGHT: u32 = 2;

/// The real system.
pub(super) struct PrivacySystem {
    startup: StartupList,
    elevated: bool,
}

impl PrivacySystem {
    /// For this copy of OKey. `elevated`: it runs with administrator rights.
    pub(super) fn new(exe: Option<PathBuf>, elevated: bool) -> Self {
        Self {
            elevated,
            startup: StartupList::of_user(exe),
        }
    }
}

impl SystemChanges for PrivacySystem {
    fn perform(&mut self, permit: SystemChangePermit) -> Receipt {
        // WHY: with the password of an administrator, "this user" is that administrator. The
        // entry would start OKey with their account instead.
        if self.elevated && permit.action() == Action::Apply {
            return permit.finished(Outcome::Failed);
        }
        match permit.kind() {
            SystemChangeKind::StartupRegistration => self.startup.perform(permit),
        }
    }

    fn actual(&self, kind: SystemChangeKind) -> Actual {
        match kind {
            SystemChangeKind::StartupRegistration => self.startup.actual(),
        }
    }

    fn admin_policy(&self) -> AdminPolicy {
        read_policy(HKEY_LOCAL_MACHINE, POLICY)
    }

    fn now(&self) -> LocalTime {
        now()
    }
}

/// Reads the policy; a value that cannot be read locks everything, a value that makes no sense
/// is none.
fn read_policy(root: HKEY, key: &str) -> AdminPolicy {
    let values = [STARTUP_POLICY, UPDATES_POLICY].map(|name| read_value(root, key, name));
    let [Ok(startup), Ok(updates)] = values else {
        return AdminPolicy::UNREADABLE;
    };
    let policy = match startup {
        Some(0) => AdminPolicy::startup(false),
        Some(1) => AdminPolicy::startup(true),
        _ => AdminPolicy::NONE,
    };
    // Only "no" means something: nobody can force OKey to connect.
    if updates == Some(0) {
        policy.without_updates()
    } else {
        policy
    }
}

/// A number of the policy; `None` when there is none.
fn read_value(root: HKEY, key: &str, name: &str) -> Result<Option<u32>, u32> {
    let (key, name) = (wide(key), wide(name));
    let mut value = 0_u32;
    let mut size = u32::try_from(size_of::<u32>()).unwrap_or(0);
    // SAFETY: NUL-terminated names; `value` is valid for `size` bytes and only a DWORD is
    // accepted. Read only.
    let status = unsafe {
        RegGetValueW(
            root,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut value).cast(),
            &mut size,
        )
    };
    match status {
        ERROR_SUCCESS => Ok(Some(value)),
        ERROR_FILE_NOT_FOUND | ERROR_UNSUPPORTED_TYPE | ERROR_MORE_DATA => Ok(None),
        error => Err(error),
    }
}

/// Local time with its distance to UTC.
pub(super) fn now() -> LocalTime {
    let mut time = SYSTEMTIME::default();
    let mut zone = TIME_ZONE_INFORMATION::default();
    // SAFETY: both structures are valid for writes.
    let daylight = unsafe {
        GetLocalTime(&mut time);
        GetTimeZoneInformation(&mut zone) == DAYLIGHT
    };
    let extra = if daylight {
        zone.DaylightBias
    } else {
        zone.StandardBias
    };
    let small = |n: u16| u8::try_from(n).unwrap_or(0);
    LocalTime {
        year: time.wYear,
        month: small(time.wMonth),
        day: small(time.wDay),
        hour: small(time.wHour),
        minute: small(time.wMinute),
        second: small(time.wSecond),
        // Windows counts minutes west of UTC.
        offset: i16::try_from(-(zone.Bias + extra)).unwrap_or(0),
    }
}

#[cfg(test)]
mod tests {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, REG_DWORD, REG_SZ};

    use privacy_permissions::application::center::{Parts, PrivacyCenter};
    use privacy_permissions::domain::permission::{ConsentBasis, PermissionKind, StoredLedger};

    use super::*;
    use crate::infrastructure::win32::startup::tests::{TestKey, World};

    #[test]
    fn only_zero_and_one_are_a_policy() {
        let key = TestKey::new();
        let path = format!(r"{}\Policy", key.0);
        let read = || read_policy(HKEY_CURRENT_USER, &path);
        assert_eq!(read(), AdminPolicy::NONE);
        for (value, expected) in [
            (0_u32, AdminPolicy::startup(false)),
            (1, AdminPolicy::startup(true)),
            (7, AdminPolicy::NONE),
        ] {
            key.set("Policy", STARTUP_POLICY, REG_DWORD, &value.to_le_bytes());
            assert_eq!(read(), expected);
        }
        key.set("Policy", STARTUP_POLICY, REG_SZ, &[49, 0, 0, 0]);
        assert_eq!(read(), AdminPolicy::NONE, "a text is not a decision");
        assert_eq!(read_policy(null_mut(), &path), AdminPolicy::UNREADABLE);
        for (value, forbidden) in [(0_u32, true), (1, false), (7, false)] {
            key.set("Policy", UPDATES_POLICY, REG_DWORD, &value.to_le_bytes());
            assert_eq!(read().forbids_updates(), forbidden, "{value}");
        }
        key.set("Policy", UPDATES_POLICY, REG_DWORD, &0_u32.to_le_bytes());
        key.set("Policy", STARTUP_POLICY, REG_DWORD, &1_u32.to_le_bytes());
        assert_eq!(read(), AdminPolicy::startup(true).without_updates());
    }

    #[test]
    fn with_administrator_rights_nothing_is_added_to_the_start_up_list() {
        let world = World::new(&TestKey::new(), "C:/okey.exe", StoredLedger::Missing);
        // No program: even a wrong turn could not reach the real list.
        let system = Box::new(PrivacySystem::new(None, true));
        let parts = Parts {
            system,
            ..world.parts()
        };
        let mut center = PrivacyCenter::start(parts);
        let kind = PermissionKind::StartupWithWindows;
        let refused = center.grant(kind, ConsentBasis::PermissionsPage);
        assert!(refused.is_err());
    }

    #[test]
    fn the_clock_gives_a_time_the_log_can_hold() {
        let now = now();
        assert!(now.year >= 2026);
        assert_eq!(LocalTime::parse(&now.to_string()), Some(now));
        // Looks at the real computer without changing anything.
        let system = PrivacySystem::new(None, false);
        assert!(system.now() >= now);
        let _whatever_it_is = system.admin_policy();
        let _whatever_is_there = system.actual(SystemChangeKind::StartupRegistration);
    }
}
