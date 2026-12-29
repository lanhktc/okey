//! Domain events and the observer port.
//!
//! Events are for in-process use only (tests, UI indicators). Payloads never contain key,
//! word or macro content — only kinds and lengths.

use crate::domain::input::ResetReason;
use crate::domain::macros::TableVersion;

/// Kind of transform applied to the composing word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransformKind {
    /// A tone was set.
    Tone,
    /// The tone was removed.
    RemoveTone,
    /// A diacritic was added (or replaced).
    Diacritic,
    /// A standalone letter was produced by a transform key (Telex `w` → `ư`).
    StandaloneLetter,
    /// A transform was undone by repeating its key.
    Undo,
}

/// How a word ended at the word boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CommitOutcome {
    /// Kept as a valid Vietnamese syllable.
    Vietnamese,
    /// Kept as typed (not Vietnamese, nothing to restore).
    Literal,
    /// Replaced by the raw keys (auto-restore).
    Restored,
    /// Replaced by a macro expansion.
    Macro,
}

/// Set of option names that changed (no option values).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct ChangedOptions {
    /// Mode changed.
    pub mode: bool,
    /// Input method changed.
    pub input_method: bool,
    /// Tone style changed.
    pub tone_style: bool,
    /// Spell check changed.
    pub spell_check: bool,
    /// Auto-restore changed.
    pub auto_restore: bool,
    /// Auto-capitalize changed.
    pub auto_capitalize: bool,
    /// Macro switches changed.
    pub macros: bool,
    /// Output charset changed.
    pub output_charset: bool,
}

/// Something that happened in a typing session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TypingEvent {
    /// The composing word was transformed.
    WordTransformed {
        /// Kind of transform.
        kind: TransformKind,
        /// Characters deleted.
        deleted: usize,
        /// Characters inserted.
        inserted: usize,
    },
    /// The word became frozen (literal).
    WordFrozen {
        /// Word length when frozen.
        len: usize,
    },
    /// The word ended at a boundary.
    WordCommitted {
        /// How it ended.
        outcome: CommitOutcome,
    },
    /// Auto-restore replaced the word with its raw keys.
    WordRestored {
        /// Characters deleted.
        deleted: usize,
        /// Characters inserted (including the boundary character).
        inserted: usize,
    },
    /// A macro was expanded.
    MacroExpanded {
        /// Version of the macro table used.
        version: TableVersion,
        /// Length of the inserted text (including the boundary character).
        len: usize,
    },
    /// The first letter of a sentence was capitalized automatically.
    SentenceStartCapitalized,
    /// The composing word was dropped.
    SessionReset {
        /// Why.
        reason: ResetReason,
    },
    /// Options were replaced.
    TypingOptionsChanged {
        /// Which options changed.
        changed: ChangedOptions,
    },
    /// The session received a new macro table snapshot.
    MacroTableReplaced {
        /// New version.
        version: TableVersion,
        /// Number of entries.
        entries: usize,
    },
}

/// Port to observe session events (optional; none by default).
///
/// Implementations must not persist events or send them out of the process.
pub trait TypingObserver: Send {
    /// Called synchronously for each event.
    fn on_event(&mut self, event: TypingEvent);
}
