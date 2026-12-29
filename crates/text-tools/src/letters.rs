//! `LetterChanger`: removes Vietnamese marks, changes capitals and small letters.

use typing_engine::application::alphabet::without_marks;

/// A change of the letters of a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LetterChange {
    /// `Đường` → `Duong`.
    RemoveMarks,
    /// `Đường` → `ĐƯỜNG`.
    Upper,
    /// `Đường` → `đường`.
    Lower,
}

impl LetterChange {
    /// The changed text. Letters of other languages stay as they are.
    pub(crate) fn apply(self, text: &str) -> String {
        let change = |c: char| {
            let is_vietnamese = c.is_ascii() || without_marks(c) != c;
            // Every one of these letters has exactly one capital and one small letter.
            let other = match self {
                _ if !is_vietnamese => None,
                Self::RemoveMarks => Some(without_marks(c)),
                Self::Upper => c.to_uppercase().next(),
                Self::Lower => c.to_lowercase().next(),
            };
            other.unwrap_or(c)
        };
        text.chars().map(change).collect()
    }
}
