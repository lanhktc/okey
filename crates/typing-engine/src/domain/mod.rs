//! Domain layer: value objects, the `ComposingWord` entity, the `TypingSession` and
//! `MacroTable` aggregates, domain services and domain events.

pub mod events;
pub mod input;
pub mod letter;
pub mod macros;
pub mod options;
pub mod rules;
pub mod session;
pub mod text;
pub mod word;

pub(crate) mod capitalization;
pub(crate) mod charset;
pub(crate) mod interpreter;
pub(crate) mod normalize;
pub(crate) mod render;
pub(crate) mod syllable;
pub(crate) mod tables;
pub(crate) mod tone;
