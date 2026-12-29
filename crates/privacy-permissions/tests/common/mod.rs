//! A computer made of memory: files that can fail, a start-up list, a clock.
#![allow(dead_code, reason = "each test file uses a part")]

use std::cell::RefCell;
use std::rc::Rc;

use privacy_permissions::application::center::{Parts, PrivacyCenter};
use privacy_permissions::application::ports::{
    Actual, ChangeStore, LedgerStore, LogStore, NotWritten, SystemChanges,
};
use privacy_permissions::domain::admin::AdminPolicy;
use privacy_permissions::domain::change::{SystemChange, SystemChangeKind, SystemChangeRegistry};
use privacy_permissions::domain::gate::{Action, Outcome, Receipt, SystemChangePermit};
use privacy_permissions::domain::permission::{Decision, PermissionKind, StoredLedger};
use privacy_permissions::domain::time::LocalTime;

pub const STARTUP: PermissionKind = PermissionKind::StartupWithWindows;

/// Everything outside the centre; survives a restart of OKey.
pub struct Computer {
    pub ledger: StoredLedger,
    pub ledger_fails: bool,
    pub changes: Vec<SystemChange>,
    pub changes_fail: bool,
    pub change_saves: usize,
    pub log: Vec<String>,
    pub old_log: Vec<String>,
    pub log_fails: bool,
    /// Entry in the start-up list.
    pub entry: Actual,
    pub refuses: bool,
    pub admin: AdminPolicy,
    /// What was done to the system, with the number of log lines at that moment.
    pub performed: Vec<(Action, usize)>,
    pub seconds: u8,
}

impl Default for Computer {
    fn default() -> Self {
        Self {
            ledger: StoredLedger::Missing,
            ledger_fails: false,
            changes: Vec::new(),
            changes_fail: false,
            change_saves: 0,
            log: Vec::new(),
            old_log: Vec::new(),
            log_fails: false,
            entry: Actual::Absent,
            refuses: false,
            admin: AdminPolicy::NONE,
            performed: Vec::new(),
            seconds: 0,
        }
    }
}

#[derive(Clone, Default)]
pub struct World(pub Rc<RefCell<Computer>>);

impl World {
    pub fn new() -> Self {
        Self::default()
    }

    /// A user who answered before.
    pub fn answered() -> Self {
        let world = Self::new();
        world.0.borrow_mut().ledger = StoredLedger::Known(Vec::new());
        world
    }

    /// Starts OKey.
    pub fn start(&self) -> PrivacyCenter {
        PrivacyCenter::start(Parts {
            ledger: Box::new(self.clone()),
            changes: Box::new(self.clone()),
            log: Box::new(self.clone()),
            system: Box::new(self.clone()),
        })
    }

    pub fn entry(&self) -> Actual {
        self.0.borrow().entry.clone()
    }

    pub fn touched(&self) -> usize {
        self.0.borrow().performed.len()
    }

    pub fn log(&self) -> Vec<String> {
        self.0.borrow().log.clone()
    }
}

fn unless(fails: bool) -> Result<(), NotWritten> {
    if fails { Err(NotWritten) } else { Ok(()) }
}

impl LedgerStore for World {
    fn load(&mut self) -> StoredLedger {
        self.0.borrow().ledger.clone()
    }
    fn save(&mut self, decisions: &[(PermissionKind, Decision)]) -> Result<(), NotWritten> {
        let mut c = self.0.borrow_mut();
        unless(c.ledger_fails)?;
        c.ledger = StoredLedger::Known(decisions.to_vec());
        Ok(())
    }
}

impl ChangeStore for World {
    fn load(&mut self) -> SystemChangeRegistry {
        SystemChangeRegistry::from_changes(self.0.borrow().changes.clone())
    }
    fn save(&mut self, changes: &[SystemChange]) -> Result<(), NotWritten> {
        let mut c = self.0.borrow_mut();
        unless(c.changes_fail)?;
        c.change_saves += 1;
        c.changes = changes.to_vec();
        Ok(())
    }
}

impl LogStore for World {
    fn lines(&mut self) -> Vec<String> {
        let c = self.0.borrow();
        c.old_log.iter().chain(&c.log).cloned().collect()
    }
    fn size(&mut self) -> u64 {
        self.0.borrow().log.iter().map(|l| l.len() as u64 + 2).sum()
    }
    fn append(&mut self, line: &str) -> Result<(), NotWritten> {
        let mut c = self.0.borrow_mut();
        unless(c.log_fails)?;
        c.log.push(line.to_owned());
        Ok(())
    }
    fn roll(&mut self) -> Result<(), NotWritten> {
        let mut c = self.0.borrow_mut();
        unless(c.log_fails)?;
        c.old_log = std::mem::take(&mut c.log);
        Ok(())
    }
    fn clear(&mut self) -> Result<(), NotWritten> {
        let mut c = self.0.borrow_mut();
        unless(c.log_fails)?;
        c.log.clear();
        c.old_log.clear();
        Ok(())
    }
}

impl SystemChanges for World {
    fn perform(&mut self, permit: SystemChangePermit) -> Receipt {
        let mut c = self.0.borrow_mut();
        let lines = c.log.len();
        c.performed.push((permit.action(), lines));
        assert_eq!(permit.kind(), SystemChangeKind::StartupRegistration);
        let outcome = match (permit.action(), &c.entry) {
            _ if c.refuses => Outcome::Failed,
            (Action::Undo, Actual::Foreign(_)) => Outcome::NotOurs,
            (Action::Apply, _) => {
                c.entry = Actual::Active;
                Outcome::Done
            }
            (Action::Undo, _) => {
                c.entry = Actual::Absent;
                Outcome::Done
            }
        };
        permit.finished(outcome)
    }
    fn actual(&self, _kind: SystemChangeKind) -> Actual {
        self.0.borrow().entry.clone()
    }
    fn admin_policy(&self) -> AdminPolicy {
        self.0.borrow().admin
    }
    fn now(&self) -> LocalTime {
        let second = self.0.borrow().seconds;
        LocalTime {
            year: 2026,
            month: 12,
            day: 25,
            hour: 9,
            minute: 0,
            second,
            offset: 420,
        }
    }
}
