//! The privacy centre: the only place where permissions change and permits are given out.
//!
//! Order of a change: log, on the disk → record as
//! pending → permit → result into record, ledger and log. Whatever fails before the permit
//! means that nothing happens.

use super::ports::{Actual, ChangeStore, LedgerStore, LogStore, NotWritten, SystemChanges};
use crate::domain::change::{ChangeState, SystemChangeKind, SystemChangeRegistry};
use crate::domain::gate::{Action, Outcome, Receipt, SystemChangePermit};
use crate::domain::log::{LogEntry, LogEvent, LogGroup};
use crate::domain::permission::{
    ConsentBasis, LockedByAdministrator, PermissionKind, PermissionLedger, StoredLedger,
};

/// Size at which the current log file becomes the older one; both together stay near 1 MB.
pub const MAX_LOG_BYTES: u64 = 512 * 1024;

/// Why a permission was not granted. It is off in every case.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum GrantError {
    /// The administrator decided.
    #[error(transparent)]
    Locked(#[from] LockedByAdministrator),
    /// The records cannot be written, so nothing is done.
    #[error(transparent)]
    NotRecorded(#[from] NotWritten),
    /// Windows refused the change.
    #[error("the system refused the change")]
    Refused,
}

/// State of a permission as the user should see it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermissionStatus {
    /// Permission.
    pub kind: PermissionKind,
    /// Whether it works on this computer.
    pub on: bool,
    /// Something to tell.
    pub note: Option<StatusNote>,
}

/// What to tell about a permission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatusNote {
    /// The administrator decided.
    ByAdministrator,
    /// Allowed, but Windows has no such entry (any more): removed elsewhere, or another
    /// computer. Not repaired by ourselves.
    MissingHere,
    /// The entry belongs to another copy of OKey.
    OtherCopy(String),
    /// The user switched the entry off in Windows.
    SwitchedOffInWindows,
    /// Not allowed (any more), but the entry is still there.
    StillThere,
    /// There is something in the system that cannot be read; it is left alone.
    Unclear,
}

/// Entries to show.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LogPage {
    /// Newest first.
    pub entries: Vec<LogEntry>,
    /// Lines that are no entries.
    pub unreadable: usize,
    /// Older entries that match but are not shown.
    pub more: usize,
}

/// Outside world of the centre.
pub struct Parts {
    /// Answers.
    pub ledger: Box<dyn LedgerStore>,
    /// Changes.
    pub changes: Box<dyn ChangeStore>,
    /// Log.
    pub log: Box<dyn LogStore>,
    /// System.
    pub system: Box<dyn SystemChanges>,
}

/// The privacy centre.
pub struct PrivacyCenter {
    pub(super) parts: Parts,
    pub(super) ledger: PermissionLedger,
    registry: SystemChangeRegistry,
    /// Next number; known after the log was read once.
    next_seq: Option<u64>,
    /// The ledger on the disk could not be used at start.
    ledger_unusable: bool,
}

/// What the permission changes in the system; `None`: nothing.
fn change_of(kind: PermissionKind) -> Option<SystemChangeKind> {
    match kind {
        PermissionKind::StartupWithWindows => Some(SystemChangeKind::StartupRegistration),
        PermissionKind::AutoUpdateCheck => None,
    }
}

impl PrivacyCenter {
    /// Reads the records and compares them with the system. Changes nothing by itself, except
    /// what the administrator decided.
    pub fn start(mut parts: Parts) -> Self {
        let stored = parts.ledger.load();
        let ledger_unusable = stored == StoredLedger::Unusable;
        let ledger = PermissionLedger::new(stored, parts.system.admin_policy());
        let registry = parts.changes.load();
        let mut this = Self {
            parts,
            ledger,
            registry,
            next_seq: None,
            ledger_unusable,
        };
        if ledger_unusable {
            // WHY: without a file the next start would look like the first one, and ask. Not
            // possible for a file of a newer OKey, which stays as it is.
            let _told_again_next_time = this.save_ledger();
        }
        this.settle_pending();
        this.follow_administrator();
        this
    }

    /// Whether the ledger was broken: every permission is off then, and the user is told.
    pub fn ledger_unusable(&self) -> bool {
        self.ledger_unusable
    }

    /// A change was begun when OKey stopped: looks how it ended.
    fn settle_pending(&mut self) {
        let open: Vec<_> = self.registry.changes().to_vec();
        let now = self.parts.system.now();
        let mut settled = false;
        for change in open {
            if change.state != ChangeState::Pending {
                continue;
            }
            let state = match self.parts.system.actual(change.kind) {
                Actual::Active | Actual::SwitchedOff => ChangeState::Applied,
                Actual::Absent | Actual::Foreign(_) => ChangeState::Undone,
                // Looked at again at the next start.
                Actual::Unknown => continue,
            };
            self.registry.set(change.id, state, now);
            settled = true;
        }
        if settled {
            // Written again with the next change; the system is the truth meanwhile.
            let _later = self.save_changes();
        }
    }

    /// Reads again what the administrator decided, and follows it when it is something else.
    pub fn refresh_policy(&mut self) {
        let was = self.ledger.clone();
        self.ledger.set_admin(self.parts.system.admin_policy());
        if self.ledger != was {
            self.follow_administrator();
        }
    }

    fn follow_administrator(&mut self) {
        for kind in PermissionKind::ALL {
            let Some(change) = change_of(kind).filter(|_| self.ledger.is_locked(kind)) else {
                continue;
            };
            let actual = self.parts.system.actual(change);
            let basis = ConsentBasis::Administrator;
            match (self.ledger.is_granted(kind), actual) {
                // The one case in which OKey registers by itself.
                (true, Actual::Absent) => {
                    let _shown_as_missing = self.apply(change, basis);
                }
                (false, Actual::Active | Actual::SwitchedOff) => {
                    let _shown_as_still_there = self.undo(change, basis);
                }
                _ => {}
            }
        }
    }

    // ---- First start ---------------------------------------------------------------------

    /// Whether the window of the first start has to be shown.
    pub fn must_ask(&self) -> bool {
        self.ledger.must_ask()
    }

    /// The user finished the window of the first start with these permissions checked, or
    /// skipped it with none: everything not checked is denied. An entry of
    /// this copy from an earlier time is taken back then: the answer was no.
    ///
    /// # Errors
    ///
    /// The first [`GrantError`]; the permissions concerned stay off.
    pub fn finish_first_run(&mut self, checked: &[PermissionKind]) -> Result<(), GrantError> {
        self.refresh_policy();
        let basis = ConsentBasis::FirstRun;
        let mut result = Ok(());
        for kind in PermissionKind::ALL {
            if self.ledger.is_locked(kind) {
                continue;
            }
            let outcome = if checked.contains(&kind) {
                let granted = self.grant(kind, basis);
                if granted.is_err() {
                    // An answer too: nobody is asked again. The first reason counts.
                    let _reason_known = self.deny(kind, basis);
                }
                granted
            } else {
                let denied = self.deny(kind, basis);
                self.take_back(kind, basis);
                denied.map_err(GrantError::from)
            };
            result = result.and(outcome);
        }
        self.ledger.asked();
        result
    }

    // ---- Requests by the user --------------------------------------------------------------

    /// The user opened the request for a permission; `false` when the administrator decided.
    pub fn open_request(&mut self, kind: PermissionKind) -> bool {
        let possible = !self.ledger.is_locked(kind);
        if possible {
            let _shown_when_granting = self.log(LogEvent::RequestOpened(kind));
        }
        possible
    }

    /// The user closed the request without allowing anything.
    pub fn cancel_request(&mut self, kind: PermissionKind) {
        let _nothing_changed = self.log(LogEvent::RequestCancelled(kind));
    }

    /// The user allowed a permission in the request.
    ///
    /// # Errors
    ///
    /// [`GrantError`]; the permission stays off.
    pub fn grant(&mut self, kind: PermissionKind, basis: ConsentBasis) -> Result<(), GrantError> {
        self.refresh_policy();
        if self.ledger.is_locked(kind) {
            return Err(LockedByAdministrator.into());
        }
        // WHY before the change: an answer that cannot be stored must not touch the system at
        // all. Taking the change back would not bring back what was there before it.
        self.save_ledger()?;
        let change = change_of(kind);
        match change {
            Some(change) => self.apply(change, basis)?,
            // Nothing else tells about it, so this line has to be there first.
            None => self.log(LogEvent::PermissionSet(kind, true, basis))?,
        }
        let now = self.parts.system.now();
        self.ledger.decide(kind, true, basis, now)?;
        if let Err(e) = self.save_ledger() {
            // Not remembered means not allowed: take it back.
            self.ledger.decide(kind, false, basis, now)?;
            match change {
                Some(change) => {
                    let _shown_as_still_there = self.undo(change, basis);
                }
                None => {
                    let _user_is_told = self.log(LogEvent::PermissionSet(kind, false, basis));
                }
            }
            return Err(e.into());
        }
        if change.is_some() {
            // The change itself is in the log already.
            let _already_logged = self.log(LogEvent::PermissionSet(kind, true, basis));
        }
        Ok(())
    }

    /// The user takes a permission back. It is off from now on, whatever happens to the
    /// change in the system; [`Self::status`] tells when that is still there.
    ///
    /// # Errors
    ///
    /// [`NotWritten`] when the answer could not be stored: it counts until OKey ends.
    pub fn revoke(&mut self, kind: PermissionKind) -> Result<(), NotWritten> {
        let basis = ConsentBasis::PermissionsPage;
        if self.ledger.is_locked(kind) {
            return Ok(());
        }
        let stored = self.deny(kind, basis);
        self.take_back(kind, basis);
        stored
    }

    /// Tries again to take back what is still in the system.
    pub fn retry_undo(&mut self, kind: PermissionKind) {
        if !self.ledger.is_granted(kind) {
            self.take_back(kind, ConsentBasis::PermissionsPage);
        }
    }

    fn deny(&mut self, kind: PermissionKind, basis: ConsentBasis) -> Result<(), NotWritten> {
        let now = self.parts.system.now();
        if self.ledger.decide(kind, false, basis, now).is_err() {
            return Ok(());
        }
        let stored = self.save_ledger();
        let logged = self.log(LogEvent::PermissionSet(kind, false, basis));
        stored.and(logged)
    }

    fn take_back(&mut self, kind: PermissionKind, basis: ConsentBasis) {
        let Some(change) = change_of(kind) else {
            return;
        };
        let there = matches!(
            self.parts.system.actual(change),
            Actual::Active | Actual::SwitchedOff
        );
        if there || self.registry.open(change).is_some() {
            let _shown_as_still_there = self.undo(change, basis);
        }
    }

    /// The user removes OKey from this computer: every permission ends, and everything this copy
    /// changed in the system is taken back, also what the administrator wanted. Returns what is, or may be, still there; calling it again
    /// tries again. An entry of another copy is not touched and not returned.
    pub fn take_everything_back(&mut self) -> Vec<SystemChangeKind> {
        let basis = ConsentBasis::PermissionsPage;
        // Taking back is allowed even when nothing can be written any more.
        let _shown_if_kept = self.log(LogEvent::RemovalStarted);
        for kind in PermissionKind::ALL {
            if !self.ledger.is_locked(kind) && self.ledger.is_granted(kind) {
                let _off_in_any_case = self.deny(kind, basis);
            }
            self.take_back(kind, basis);
        }
        let may_be_there = |kind: &SystemChangeKind| {
            let actual = self.parts.system.actual(*kind);
            // A change that could not be taken back stays open, also when nobody can tell
            // whether it is there.
            matches!(actual, Actual::Active | Actual::SwitchedOff)
                || self.registry.open(*kind).is_some()
        };
        let all = SystemChangeKind::ALL.into_iter();
        all.filter(may_be_there).collect()
    }

    // ---- The gate --------------------------------------------------------------------------

    fn apply(&mut self, change: SystemChangeKind, basis: ConsentBasis) -> Result<(), GrantError> {
        self.log(LogEvent::ChangeAllowed(change, Action::Apply, basis))?;
        let now = self.parts.system.now();
        let id = self.registry.begin(change, basis, now);
        if let Err(e) = self.save_changes() {
            self.registry.set(id, ChangeState::Undone, now);
            return Err(e.into());
        }
        let permit = SystemChangePermit::new(id, change, Action::Apply);
        let receipt = self.parts.system.perform(permit);
        if self.record(&receipt) == Outcome::Done {
            Ok(())
        } else {
            Err(GrantError::Refused)
        }
    }

    /// Takes a change back. WHY not refused when the log cannot be written: that would leave
    /// something in the system the user no longer wants. Taking back is always allowed.
    fn undo(&mut self, change: SystemChangeKind, basis: ConsentBasis) -> Outcome {
        let _undone_anyway = self.log(LogEvent::ChangeAllowed(change, Action::Undo, basis));
        let known = self.registry.open(change).map(|c| c.id);
        let now = self.parts.system.now();
        let id = known.unwrap_or_else(|| self.registry.begin(change, basis, now));
        let permit = SystemChangePermit::new(id, change, Action::Undo);
        let receipt = self.parts.system.perform(permit);
        self.record(&receipt)
    }

    /// Records how a permitted change ended.
    fn record(&mut self, receipt: &Receipt) -> Outcome {
        let state = match (receipt.action, receipt.outcome) {
            (Action::Apply, Outcome::Done) => ChangeState::Applied,
            (Action::Undo, Outcome::Failed) => ChangeState::UndoFailed,
            (Action::Apply, _) | (Action::Undo, _) => ChangeState::Undone,
        };
        let now = self.parts.system.now();
        self.registry.set(receipt.id, state, now);
        if receipt.outcome == Outcome::Done {
            self.registry.close_older(receipt.id, now);
        }
        // The change is made: a failure here cannot undo it. At the next start the pending
        // entry on the disk is compared with the system.
        let _settled_at_start = self.save_changes();
        let event = LogEvent::ChangeEnded(receipt.kind, receipt.action, receipt.outcome);
        let _allowed_is_logged = self.log(event);
        receipt.outcome
    }

    fn save_ledger(&mut self) -> Result<(), NotWritten> {
        self.parts.ledger.save(self.ledger.decisions())
    }

    fn save_changes(&mut self) -> Result<(), NotWritten> {
        self.parts.changes.save(self.registry.changes())
    }

    // ---- What the user sees ------------------------------------------------------------------

    /// Permissions as they are on this computer now.
    pub fn status(&self) -> Vec<PermissionStatus> {
        let one = |kind| {
            let granted = self.ledger.is_granted(kind);
            let locked = self.ledger.is_locked(kind);
            let Some(change) = change_of(kind) else {
                let note = locked.then_some(StatusNote::ByAdministrator);
                let on = granted;
                return PermissionStatus { kind, on, note };
            };
            let actual = self.parts.system.actual(change);
            let (on, note) = match (granted, actual) {
                (true, Actual::Active) => (true, None),
                (true, Actual::Unknown) => (true, Some(StatusNote::Unclear)),
                (true, Actual::SwitchedOff) => (true, Some(StatusNote::SwitchedOffInWindows)),
                (true, Actual::Absent) => (false, Some(StatusNote::MissingHere)),
                (_, Actual::Foreign(path)) => (false, Some(StatusNote::OtherCopy(path))),
                (false, Actual::Active | Actual::SwitchedOff) => {
                    (false, Some(StatusNote::StillThere))
                }
                (false, Actual::Unknown) => (false, Some(StatusNote::Unclear)),
                (false, Actual::Absent) => (false, None),
            };
            let note = match note {
                None if locked => Some(StatusNote::ByAdministrator),
                other => other,
            };
            PermissionStatus { kind, on, note }
        };
        PermissionKind::ALL.into_iter().map(one).collect()
    }

    /// Whether the administrator decided about a permission.
    pub fn is_locked(&self, kind: PermissionKind) -> bool {
        self.ledger.is_locked(kind)
    }

    /// Changes that may still be in the system (for the removal of OKey).
    pub fn open_changes(&self) -> impl Iterator<Item = SystemChangeKind> {
        let all = SystemChangeKind::ALL.into_iter();
        all.filter(|k| self.registry.open(*k).is_some())
    }

    // ---- Log -----------------------------------------------------------------------------------

    /// The newest entries of a group (`None`: all), at most `limit`.
    pub fn log_page(&mut self, group: Option<LogGroup>, limit: usize) -> LogPage {
        let lines = self.parts.log.lines();
        let mut page = LogPage::default();
        for line in lines.iter().rev() {
            match LogEntry::parse(line) {
                None => page.unreadable += 1,
                Some(e) if group.is_some_and(|g| g != e.event.group()) => {}
                Some(e) if page.entries.len() < limit => page.entries.push(e),
                Some(_) => page.more += 1,
            }
        }
        page
    }

    /// Deletes the log; one entry tells that this happened.
    ///
    /// # Errors
    ///
    /// [`NotWritten`] when something is left or the entry could not be written.
    pub fn clear_log(&mut self) -> Result<(), NotWritten> {
        let seq = self.next_seq();
        self.parts.log.clear()?;
        self.next_seq = Some(seq);
        self.log(LogEvent::Cleared { by_user: true })
    }

    fn next_seq(&mut self) -> u64 {
        *self.next_seq.get_or_insert_with(|| {
            let lines = self.parts.log.lines();
            let last = lines.iter().rev().find_map(|l| LogEntry::parse(l));
            last.map_or(1, |e| e.seq.saturating_add(1))
        })
    }

    pub(super) fn log(&mut self, event: LogEvent) -> Result<(), NotWritten> {
        if self.parts.log.size() >= MAX_LOG_BYTES {
            // Number first: rolling drops lines.
            self.next_seq();
            self.parts.log.roll()?;
            self.append(LogEvent::Cleared { by_user: false })?;
        }
        self.append(event)
    }

    fn append(&mut self, event: LogEvent) -> Result<(), NotWritten> {
        let seq = self.next_seq();
        let at = self.parts.system.now();
        let entry = LogEntry { seq, at, event };
        self.parts.log.append(&entry.to_line())?;
        self.next_seq = Some(seq.saturating_add(1));
        Ok(())
    }
}
