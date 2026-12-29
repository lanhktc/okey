//! # typing-engine
//!
//! Pure-logic Vietnamese typing core of OKey. It consumes [`InputSignal`]s together with a
//! [`FieldContext`] and returns exactly one [`Decision`] per signal: either pass the key
//! through unchanged ([`Decision::PassThrough`]) or delete `N` characters before the caret and
//! insert a string ([`Decision::Replace`]): precomposed (NFC) Unicode, or the characters of the
//! legacy character set chosen in [`OutputCharset`].
//!
//! - No I/O, no logging, no OS dependency.
//! - The composing-word buffer has a fixed capacity and is actively wiped with `zeroize`. Types holding keystroke content never print
//!   that content through `Debug`.
//! - Telex/VNI rules, initials, rhymes and the precomposed table are constant tables compiled
//!   into the binary.
//!
//! ```
//! use std::sync::Arc;
//! use typing_engine::{
//!     Decision, FieldContext, InputSignal, KeyInput, MacroTable, TypingOptions,
//!     TypingSessionFactory,
//! };
//!
//! let mut session =
//!     TypingSessionFactory::create(TypingOptions::default(), Arc::new(MacroTable::empty()))?;
//! let mut screen = String::new();
//! for ch in "vieetj".chars() {
//!     let key = KeyInput::new(ch).expect("printable character");
//!     match session.process(InputSignal::Char(key), FieldContext::Normal) {
//!         Decision::PassThrough => screen.push(ch),
//!         Decision::Replace { delete, insert } => {
//!             for _ in 0..delete {
//!                 screen.pop();
//!             }
//!             screen.push_str(&insert.to_owned_string());
//!         }
//!     }
//! }
//! assert_eq!(screen, "việt");
//! # Ok::<(), typing_engine::OptionsError>(())
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod application;
pub mod domain;
pub mod infrastructure;

pub use application::errors::{MacroRejection, OptionsError};
pub use application::macro_factory::{
    DuplicateKey, MacroBuildReport, MacroTableFactory, RawMacroEntry, RejectedEntry,
};
pub use application::session_factory::{
    TypingSessionFactory, available_input_methods, validate_options,
};
pub use domain::events::{
    ChangedOptions, CommitOutcome, TransformKind, TypingEvent, TypingObserver,
};
pub use domain::input::{FieldContext, InputSignal, KeyInput, ResetReason};
pub use domain::letter::{Mark, Tone};
pub use domain::macros::{MacroTable, TableVersion};
pub use domain::options::{InputMethod, InputMode, OutputCharset, ToneStyle, TypingOptions};
pub use domain::rules::{Action, KeyRule, RuleSet};
pub use domain::session::TypingSession;
pub use domain::text::{Decision, Text, TextChars};
pub use domain::word::MAX_WORD_LEN;
