//! The whole way: limit, read, change letters, write.

use std::fmt;

use typing_engine::OutputCharset;

use crate::letters::LetterChange;
use crate::read::{Reader, SourceCharset};
use crate::write::write;

/// Longest text converted in one go, in characters.
pub const MAX_CHARS: usize = 1_000_000;

/// The text has more than [`MAX_CHARS`] characters: nothing of it is converted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooLong;

impl fmt::Display for TooLong {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the text has more than {MAX_CHARS} characters")
    }
}

impl std::error::Error for TooLong {}

/// What to do with a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conversion {
    from: SourceCharset,
    to: OutputCharset,
    changes: Vec<LetterChange>,
}

impl Conversion {
    /// From one character set to another, letters unchanged.
    pub fn new(from: SourceCharset, to: OutputCharset) -> Self {
        Self {
            from,
            to,
            changes: Vec::new(),
        }
    }

    /// The same with these changes, made in this order.
    #[must_use]
    pub fn with_changes(&self, changes: &[LetterChange]) -> Self {
        Self {
            changes: changes.to_vec(),
            ..self.clone()
        }
    }

    /// Nothing to do at all. Not for Unicode: there loose marks are joined.
    fn is_nothing(&self) -> bool {
        let same = matches!(
            (self.from, self.to),
            (SourceCharset::Tcvn3, OutputCharset::Tcvn3)
                | (SourceCharset::VniWindows, OutputCharset::VniWindows)
        );
        same && self.changes.is_empty()
    }
}

/// A converted text.
#[derive(Clone, PartialEq, Eq)]
pub struct Converted {
    /// The text.
    pub text: String,
    /// Characters the target character set does not have; they are in the text as they were.
    pub kept: usize,
}

impl fmt::Debug for Converted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Content-free.
        f.debug_struct("Converted")
            .field("kept", &self.kept)
            .finish_non_exhaustive()
    }
}

/// Converts `text`.
///
/// # Errors
///
/// [`TooLong`] for more than [`MAX_CHARS`] characters.
pub fn convert(text: &str, conversion: &Conversion) -> Result<Converted, TooLong> {
    // Bytes first: a short text needs no counting.
    if text.len() > MAX_CHARS && text.chars().nth(MAX_CHARS).is_some() {
        return Err(TooLong);
    }
    if conversion.is_nothing() {
        return Ok(Converted {
            text: text.to_owned(),
            kept: 0,
        });
    }
    let mut unicode = Reader::new(conversion.from).read(text);
    for change in &conversion.changes {
        unicode = change.apply(&unicode);
    }
    Ok(write(unicode, conversion.to))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_never_printed() {
        let secret = Converted {
            text: "bí mật".into(),
            kept: 1,
        };
        assert_eq!(format!("{secret:?}"), "Converted { kept: 1, .. }");
        assert!(TooLong.to_string().contains("1000000"));
    }
}
