//! The gate: the only place permits come from. Code that changes the system takes a permit by
//! value, so it does not compile without one, and one permit serves once.
//!
//! ```compile_fail
//! use privacy_permissions::domain::gate::SystemChangePermit;
//! // The fields are private and nothing outside this crate creates a permit.
//! let permit = SystemChangePermit {};
//! ```
//!
//! ```compile_fail
//! use privacy_permissions::domain::gate::{Outcome, SystemChangePermit};
//! fn twice(permit: SystemChangePermit) {
//!     let first = permit.finished(Outcome::Done);
//!     let second = permit.finished(Outcome::Done);
//! }
//! ```

use super::change::{ChangeId, SystemChangeKind};

/// Make a change or take it back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    /// Make it.
    Apply,
    /// Take it back.
    Undo,
}

/// Permission to do one thing once. Created by the gate only, after the decision was logged.
#[derive(Debug, PartialEq, Eq)]
#[must_use = "a permit allows a change that then has to be made and reported"]
pub struct SystemChangePermit {
    id: ChangeId,
    kind: SystemChangeKind,
    action: Action,
}

/// How a permitted change ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Outcome {
    /// Done.
    Done,
    /// The system refused; nothing changed.
    Failed,
    /// Nothing to take back: what is there belongs to somebody else and was left alone.
    NotOurs,
}

/// Report about a used permit. Only [`SystemChangePermit::finished`] creates it.
#[derive(Debug, PartialEq, Eq)]
#[must_use = "the result has to be recorded"]
pub struct Receipt {
    pub(crate) id: ChangeId,
    pub(crate) kind: SystemChangeKind,
    pub(crate) action: Action,
    pub(crate) outcome: Outcome,
}

impl SystemChangePermit {
    pub(crate) fn new(id: ChangeId, kind: SystemChangeKind, action: Action) -> Self {
        Self { id, kind, action }
    }

    /// What may be changed.
    pub fn kind(&self) -> SystemChangeKind {
        self.kind
    }

    /// Make it or take it back.
    pub fn action(&self) -> Action {
        self.action
    }

    /// Uses the permit up and reports the result.
    pub fn finished(self, outcome: Outcome) -> Receipt {
        Receipt {
            id: self.id,
            kind: self.kind,
            action: self.action,
            outcome,
        }
    }
}
