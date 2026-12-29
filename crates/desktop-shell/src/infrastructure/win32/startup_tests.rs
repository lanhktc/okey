//! With a key of this run only: the real start-up list is never touched.
#![allow(
    clippy::disallowed_methods,
    reason = "writes and deletes the key of this test"
)]

use std::cell::RefCell;
use std::rc::Rc;

use privacy_permissions::application::center::{Parts, PrivacyCenter, StatusNote};
use privacy_permissions::application::ports::{
    ChangeStore, LedgerStore, LogStore, NotWritten, SystemChanges,
};
use privacy_permissions::domain::admin::AdminPolicy;
use privacy_permissions::domain::change::{SystemChange, SystemChangeKind, SystemChangeRegistry};
use privacy_permissions::domain::permission::{
    ConsentBasis, Decision, PermissionKind, StoredLedger,
};
use privacy_permissions::domain::time::LocalTime;
use windows_sys::Win32::System::Registry::{REG_BINARY, RegDeleteTreeW};

use super::*;

/// A key below `HKCU\\Software` that exists only during a test.
pub(crate) struct TestKey(pub(crate) String);

impl TestKey {
    pub(crate) fn new() -> Self {
        use std::hash::{BuildHasher, Hasher};
        let unique = std::collections::hash_map::RandomState::new()
            .build_hasher()
            .finish();
        Self(format!(r"Software\okey-test-{unique:016x}"))
    }

    pub(crate) fn set(&self, sub: &str, name: &str, kind: u32, data: &[u8]) {
        let (key, name) = (wide(&format!(r"{}\{sub}", self.0)), wide(name));
        // SAFETY: NUL-terminated names; `data` is valid for its length.
        let status = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                kind,
                data.as_ptr().cast(),
                u32::try_from(data.len()).unwrap(),
            )
        };
        assert_eq!(status, ERROR_SUCCESS);
    }
}

impl Drop for TestKey {
    fn drop(&mut self) {
        assert!(self.0.starts_with(r"Software\okey-test-"));
        // SAFETY: NUL-terminated name of the key made by this test.
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(&self.0).as_ptr()) };
    }
}

fn list(key: &TestKey, exe: &str) -> StartupList {
    StartupList {
        run: format!(r"{}\Run", key.0),
        approved: format!(r"{}\Approved", key.0),
        exe: Some(exe.into()),
    }
}

/// A centre whose only real part is the start-up list.
#[derive(Clone)]
pub(crate) struct World(
    Rc<StartupList>,
    Rc<RefCell<Vec<String>>>,
    Rc<RefCell<StoredLedger>>,
);

impl World {
    /// With the start-up list below `key`.
    pub(crate) fn new(key: &TestKey, exe: &str, ledger: StoredLedger) -> Self {
        Self::with(list(key, exe), ledger)
    }

    fn with(list: StartupList, ledger: StoredLedger) -> Self {
        Self(Rc::new(list), Rc::default(), Rc::new(RefCell::new(ledger)))
    }

    pub(crate) fn parts(&self) -> Parts {
        Parts {
            ledger: Box::new(self.clone()),
            changes: Box::new(self.clone()),
            log: Box::new(self.clone()),
            system: Box::new(self.clone()),
        }
    }
}

impl LedgerStore for World {
    fn load(&mut self) -> StoredLedger {
        self.2.borrow().clone()
    }
    fn save(&mut self, decisions: &[(PermissionKind, Decision)]) -> Result<(), NotWritten> {
        *self.2.borrow_mut() = StoredLedger::Known(decisions.to_vec());
        Ok(())
    }
}
impl ChangeStore for World {
    fn load(&mut self) -> SystemChangeRegistry {
        SystemChangeRegistry::default()
    }
    fn save(&mut self, _: &[SystemChange]) -> Result<(), NotWritten> {
        Ok(())
    }
}
impl LogStore for World {
    fn lines(&mut self) -> Vec<String> {
        self.1.borrow().clone()
    }
    fn size(&mut self) -> u64 {
        0
    }
    fn append(&mut self, line: &str) -> Result<(), NotWritten> {
        self.1.borrow_mut().push(line.to_owned());
        Ok(())
    }
    fn roll(&mut self) -> Result<(), NotWritten> {
        Ok(())
    }
    fn clear(&mut self) -> Result<(), NotWritten> {
        self.1.borrow_mut().clear();
        Ok(())
    }
}
impl SystemChanges for World {
    fn perform(&mut self, permit: SystemChangePermit) -> Receipt {
        self.0.perform(permit)
    }
    fn actual(&self, _: SystemChangeKind) -> Actual {
        self.0.actual()
    }
    fn admin_policy(&self) -> AdminPolicy {
        AdminPolicy::NONE
    }
    fn now(&self) -> LocalTime {
        LocalTime::parse("2026-12-25T09:05:07+07:00").unwrap()
    }
}

fn center(list: StartupList) -> PrivacyCenter {
    PrivacyCenter::start(World::with(list, StoredLedger::Known(Vec::new())).parts())
}

const KIND: PermissionKind = PermissionKind::StartupWithWindows;
const PAGE: ConsentBasis = ConsentBasis::PermissionsPage;

#[test]
fn granting_adds_the_quoted_path_and_revoking_removes_it() {
    let key = TestKey::new();
    let exe = r"C:\Thư mục có dấu\okey.exe";
    let look = || list(&key, exe);
    assert_eq!(look().actual(), Actual::Absent);
    let mut center = center(look());
    center.grant(KIND, PAGE).unwrap();
    assert_eq!(look().actual(), Actual::Active);
    assert!(matches!(look().read(), Value::Is(v) if v == format!("\"{exe}\"")));
    assert_eq!(list(&key, &exe.to_uppercase()).actual(), Actual::Active);
    center.revoke(KIND).unwrap();
    assert_eq!(look().actual(), Actual::Absent);
    center.retry_undo(KIND);
    assert_eq!(look().actual(), Actual::Absent, "nothing to do is fine");
}

#[test]
fn the_entry_of_another_copy_is_shown_and_left_alone() {
    let key = TestKey::new();
    center(list(&key, r"D:\khac\okey.exe"))
        .grant(KIND, PAGE)
        .unwrap();
    let mut mine = center(list(&key, r"C:\day\okey.exe"));
    let other = StatusNote::OtherCopy(r"D:\khac\okey.exe".into());
    assert_eq!(mine.status().remove(0).note, Some(other));
    mine.revoke(KIND).unwrap();
    assert_eq!(list(&key, r"D:\khac\okey.exe").actual(), Actual::Active);
}

#[test]
fn task_manager_can_switch_the_entry_off() {
    let key = TestKey::new();
    let look = || list(&key, r"C:\okey.exe");
    center(look()).grant(KIND, PAGE).unwrap();
    for (first, expected) in [(3_u8, Actual::SwitchedOff), (2, Actual::Active)] {
        let mut data = [0_u8; 12];
        data[0] = first;
        key.set("Approved", ENTRY, REG_BINARY, &data);
        assert_eq!(look().actual(), expected);
    }
}

#[test]
fn a_value_of_another_type_is_not_guessed_and_no_program_means_no_entry() {
    let key = TestKey::new();
    key.set("Run", ENTRY, REG_BINARY, &[1, 2, 3]);
    assert_eq!(list(&key, r"C:\okey.exe").actual(), Actual::Unknown);
    let mut other = center(list(&key, r"C:\okey.exe"));
    assert!(other.grant(KIND, PAGE).is_err(), "not replaced");
    // Allowed, then somebody replaced the entry: taking back leaves it alone.
    let mine = TestKey::new();
    let mut center_of_mine = center(list(&mine, r"C:\okey.exe"));
    center_of_mine.grant(KIND, PAGE).unwrap();
    mine.set("Run", ENTRY, REG_BINARY, &[1, 2, 3]);
    center_of_mine.revoke(KIND).unwrap();
    assert_eq!(list(&mine, r"C:\okey.exe").actual(), Actual::Unknown);
    let nowhere = StartupList {
        exe: None,
        ..list(&TestKey::new(), "")
    };
    assert!(center(nowhere).grant(KIND, PAGE).is_err());
}

#[test]
fn the_product_uses_the_list_windows_reads() {
    let list = StartupList::of_user(None);
    assert!(list.run.ends_with(r"\CurrentVersion\Run"));
    assert!(list.approved.ends_with(r"\StartupApproved\Run"));
}
