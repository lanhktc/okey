//! A computer for the privacy centre: the real files on a disk in memory, a pretended start-up
//! list and clock.
#![allow(dead_code, clippy::unwrap_used, reason = "test helper")]

use std::cell::RefCell;
use std::rc::Rc;

use desktop_shell::infrastructure::storage::privacy_codec::encode_ledger;
use desktop_shell::infrastructure::storage::privacy_store::{
    ChangesFile, LEDGER_FILE, LedgerFile, LogFile,
};
use privacy_permissions::application::center::Parts;
use privacy_permissions::application::ports::{Actual, SystemChanges};
use privacy_permissions::domain::admin::AdminPolicy;
use privacy_permissions::domain::change::SystemChangeKind;
use privacy_permissions::domain::gate::{Action, Outcome, Receipt, SystemChangePermit};
use privacy_permissions::domain::time::LocalTime;

use super::disk::{Disk, dir};

/// The start-up list of Windows.
pub struct Windows {
    pub entry: Actual,
    pub refuses: bool,
    pub admin: AdminPolicy,
    /// Changes made or tried.
    pub touched: usize,
}

#[derive(Clone)]
pub struct Computer {
    pub windows: Rc<RefCell<Windows>>,
    pub disk: Disk,
}

impl Computer {
    /// OKey was never started here.
    pub fn new() -> Self {
        let windows = Windows {
            entry: Actual::Absent,
            refuses: false,
            admin: AdminPolicy::NONE,
            touched: 0,
        };
        Self {
            windows: Rc::new(RefCell::new(windows)),
            disk: Disk::default(),
        }
    }

    /// The user answered before, and allowed nothing.
    pub fn answered() -> Self {
        let computer = Self::new();
        computer.disk.put(LEDGER_FILE, &encode_ledger(&[]));
        computer
    }

    pub fn parts(&self) -> Parts {
        let folder = || Some(dir());
        Parts {
            ledger: Box::new(LedgerFile::new(self.disk.clone(), folder())),
            changes: Box::new(ChangesFile::new(self.disk.clone(), folder())),
            log: Box::new(LogFile::new(self.disk.clone(), folder())),
            system: Box::new(self.clone()),
        }
    }

    pub fn entry(&self) -> Actual {
        self.windows.borrow().entry.clone()
    }

    pub fn touched(&self) -> usize {
        self.windows.borrow().touched
    }
}

impl SystemChanges for Computer {
    fn perform(&mut self, permit: SystemChangePermit) -> Receipt {
        let mut windows = self.windows.borrow_mut();
        windows.touched += 1;
        let outcome = if windows.refuses {
            Outcome::Failed
        } else if permit.action() == Action::Undo && matches!(windows.entry, Actual::Foreign(_)) {
            Outcome::NotOurs
        } else {
            windows.entry = match permit.action() {
                Action::Apply => Actual::Active,
                Action::Undo => Actual::Absent,
            };
            Outcome::Done
        };
        permit.finished(outcome)
    }
    fn actual(&self, _: SystemChangeKind) -> Actual {
        self.entry()
    }
    fn admin_policy(&self) -> AdminPolicy {
        self.windows.borrow().admin
    }
    fn now(&self) -> LocalTime {
        LocalTime::parse("2026-12-25T09:05:07+07:00").unwrap()
    }
}
