//! Changes OKey made outside its own folders, so that each one can be taken back.

use super::permission::{ConsentBasis, PermissionKind};
use super::time::LocalTime;

/// Finished changes kept for the user; older ones are dropped.
const MAX_UNDONE: usize = 50;

/// Identity of a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChangeId(pub u32);

/// Something OKey can change in the system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SystemChangeKind {
    /// Entry in the start-up list of the user.
    StartupRegistration,
}

impl SystemChangeKind {
    /// Every kind.
    pub const ALL: [Self; 1] = [Self::StartupRegistration];

    /// Word in the records.
    pub fn word(self) -> &'static str {
        match self {
            Self::StartupRegistration => "startup-registration",
        }
    }

    /// Kind for a word.
    pub fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.word() == word)
    }

    /// The permission it needs.
    pub fn permission(self) -> PermissionKind {
        match self {
            Self::StartupRegistration => PermissionKind::StartupWithWindows,
        }
    }
}

/// How far a change is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChangeState {
    /// Written down before it is made.
    Pending,
    /// Made.
    Applied,
    /// Taken back.
    Undone,
    /// Could not be taken back; the user is told.
    UndoFailed,
}

impl ChangeState {
    /// Every state.
    pub const ALL: [Self; 4] = [Self::Pending, Self::Applied, Self::Undone, Self::UndoFailed];

    /// Word in the records.
    pub fn word(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Applied => "applied",
            Self::Undone => "undone",
            Self::UndoFailed => "undo-failed",
        }
    }

    /// State for a word.
    pub fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.word() == word)
    }

    /// Whether something may be left in the system.
    pub fn is_open(self) -> bool {
        self != Self::Undone
    }
}

/// One change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SystemChange {
    /// Identity.
    pub id: ChangeId,
    /// What.
    pub kind: SystemChangeKind,
    /// Who allowed it.
    pub basis: ConsentBasis,
    /// How far it is.
    pub state: ChangeState,
    /// Last time the state changed.
    pub at: LocalTime,
}

/// Every change, oldest first.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SystemChangeRegistry {
    changes: Vec<SystemChange>,
}

impl SystemChangeRegistry {
    /// Stored changes; of several with one identity the first counts.
    pub fn from_changes(changes: Vec<SystemChange>) -> Self {
        let mut this = Self::default();
        for change in changes {
            if this.get(change.id).is_none() {
                this.changes.push(change);
            }
        }
        this
    }

    /// The changes.
    pub fn changes(&self) -> &[SystemChange] {
        &self.changes
    }

    /// A change.
    pub fn get(&self, id: ChangeId) -> Option<&SystemChange> {
        self.changes.iter().find(|c| c.id == id)
    }

    /// The change of a kind that may still be in the system.
    pub fn open(&self, kind: SystemChangeKind) -> Option<&SystemChange> {
        let mut newest = self.changes.iter().rev();
        newest.find(|c| c.kind == kind && c.state.is_open())
    }

    /// Writes down a change before it is made.
    pub(crate) fn begin(
        &mut self,
        kind: SystemChangeKind,
        basis: ConsentBasis,
        at: LocalTime,
    ) -> ChangeId {
        let last = self.changes.iter().map(|c| c.id.0).max().unwrap_or(0);
        // A file somebody changed can hold the highest number: then the first free one.
        let id = last
            .checked_add(1)
            .or_else(|| (1..=u32::MAX).find(|n| self.get(ChangeId(*n)).is_none()));
        let id = ChangeId(id.unwrap_or(last));
        self.changes.push(SystemChange {
            id,
            kind,
            basis,
            state: ChangeState::Pending,
            at,
        });
        id
    }

    /// The system has the state of the change `id` now: whatever was open before it for the
    /// same thing is over.
    pub(crate) fn close_older(&mut self, id: ChangeId, at: LocalTime) {
        let kind = self.get(id).map(|c| c.kind);
        for change in &mut self.changes {
            if change.id != id && Some(change.kind) == kind && change.state.is_open() {
                (change.state, change.at) = (ChangeState::Undone, at);
            }
        }
    }

    pub(crate) fn set(&mut self, id: ChangeId, state: ChangeState, at: LocalTime) {
        if let Some(change) = self.changes.iter_mut().find(|c| c.id == id) {
            (change.state, change.at) = (state, at);
        }
        let mut undone = self.changes.iter().filter(|c| !c.state.is_open()).count();
        self.changes.retain(|c| {
            let drop = !c.state.is_open() && undone > MAX_UNDONE;
            undone -= usize::from(drop);
            !drop
        });
    }
}
