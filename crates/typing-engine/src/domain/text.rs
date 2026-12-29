//! Output value objects: the inserted [`Text`] and the [`Decision`] returned per signal.
//!
//! Both carry typed content, so `Debug` prints lengths only. Neither implements `Display`.

use std::fmt;
use std::sync::Arc;

use zeroize::Zeroize;

use crate::domain::options::OutputCharset;
use crate::domain::word::MAX_WORD_LEN;

/// Inline capacity in bytes: a full word of 3-byte characters plus a boundary character.
const INLINE_CAP: usize = (MAX_WORD_LEN + 1) * 4;

/// How the shared part of a [`Text`] is cased when read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum CaseMode {
    /// As stored.
    #[default]
    AsIs,
    /// Every character uppercased.
    Upper,
    /// First character uppercased.
    CapitalizeFirst,
}

/// Text to insert: precomposed Unicode (NFC), or the characters that stand for it in a legacy
/// character set.
///
/// It is either a short inline string (rendered word, restored keys) or a macro expansion
/// borrowed from the shared macro table followed by an inline suffix (the boundary
/// character). Building it never allocates. Both parts hold Unicode; the character set is
/// applied when the text is read.
#[derive(Clone)]
pub struct Text {
    shared: Option<Arc<str>>,
    case: CaseMode,
    charset: OutputCharset,
    inline: [u8; INLINE_CAP],
    inline_len: usize,
}

impl Text {
    /// Empty text.
    pub(crate) const fn new() -> Self {
        Self {
            shared: None,
            case: CaseMode::AsIs,
            charset: OutputCharset::UnicodePrecomposed,
            inline: [0; INLINE_CAP],
            inline_len: 0,
        }
    }

    /// Text made of a shared expansion (cased on read) followed by an inline suffix.
    pub(crate) fn with_shared(expansion: Arc<str>, case: CaseMode) -> Self {
        Self {
            shared: Some(expansion),
            case,
            ..Self::new()
        }
    }

    /// The same text for an application that uses `charset`.
    pub(crate) fn in_charset(mut self, charset: OutputCharset) -> Self {
        self.charset = charset;
        self
    }

    /// Appends a character to the inline part; returns `false` when it does not fit.
    pub(crate) fn push(&mut self, c: char) -> bool {
        let width = c.len_utf8();
        let Some(end) = self.inline_len.checked_add(width) else {
            return false;
        };
        let Some(slot) = self.inline.get_mut(self.inline_len..end) else {
            return false;
        };
        c.encode_utf8(slot);
        self.inline_len = end;
        true
    }

    /// Iterates the characters of the text, as the application gets them.
    pub fn chars(&self) -> TextChars<'_> {
        TextChars {
            unicode: UnicodeChars {
                shared: self.shared.as_deref().map(str::chars),
                case: self.case,
                first: true,
                pending: None,
                inline: self.inline_str().chars(),
            },
            charset: self.charset,
            second: None,
        }
    }

    /// Number of characters.
    pub fn char_count(&self) -> usize {
        self.chars().count()
    }

    /// Whether the text has no character.
    pub fn is_empty(&self) -> bool {
        self.inline_len == 0 && self.shared.as_deref().is_none_or(str::is_empty)
    }

    /// Copies the text into a new `String` (allocates; for the caller's convenience).
    pub fn to_owned_string(&self) -> String {
        self.chars().collect()
    }

    fn inline_str(&self) -> &str {
        self.inline
            .get(..self.inline_len)
            .and_then(|bytes| std::str::from_utf8(bytes).ok())
            .unwrap_or("")
    }
}

// WHY: the inline buffer holds a rendered word or restored raw keys; wipe it when the
// caller drops the decision.
impl Drop for Text {
    fn drop(&mut self) {
        self.inline.zeroize();
        self.inline_len = 0;
    }
}

impl PartialEq for Text {
    fn eq(&self, other: &Self) -> bool {
        self.chars().eq(other.chars())
    }
}

impl Eq for Text {}

impl fmt::Debug for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Text")
            .field("chars", &self.char_count())
            .finish()
    }
}

/// Iterator over the characters of a [`Text`].
pub struct TextChars<'a> {
    unicode: UnicodeChars<'a>,
    charset: OutputCharset,
    /// Second character of the letter given last.
    second: Option<char>,
}

impl Iterator for TextChars<'_> {
    type Item = char;

    fn next(&mut self) -> Option<char> {
        if let Some(second) = self.second.take() {
            return Some(second);
        }
        let (first, second) = self.charset.encode(self.unicode.next()?);
        self.second = second;
        Some(first)
    }
}

/// The characters before the character set is applied.
struct UnicodeChars<'a> {
    shared: Option<std::str::Chars<'a>>,
    case: CaseMode,
    first: bool,
    pending: Option<std::char::ToUppercase>,
    inline: std::str::Chars<'a>,
}

impl Iterator for UnicodeChars<'_> {
    type Item = char;

    fn next(&mut self) -> Option<char> {
        if let Some(pending) = self.pending.as_mut() {
            if let Some(c) = pending.next() {
                return Some(c);
            }
            self.pending = None;
        }
        if let Some(shared) = self.shared.as_mut() {
            if let Some(c) = shared.next() {
                let upper = match self.case {
                    CaseMode::AsIs => false,
                    CaseMode::Upper => true,
                    CaseMode::CapitalizeFirst => self.first,
                };
                self.first = false;
                if !upper {
                    return Some(c);
                }
                let mut mapped = c.to_uppercase();
                let head = mapped.next();
                self.pending = Some(mapped);
                return head;
            }
            self.shared = None;
        }
        self.inline.next()
    }
}

impl fmt::Debug for TextChars<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("TextChars(..)")
    }
}

/// The single decision returned for each input signal.
#[derive(Clone, PartialEq, Eq)]
pub enum Decision {
    /// Let the application handle the key (or the signal) unchanged.
    PassThrough,
    /// Swallow the key, delete `delete` characters before the caret, then insert `insert`.
    /// Never both zero/empty.
    Replace {
        /// Characters to delete before the caret, counted as the application holds them: a
        /// letter of VNI Windows may take two.
        delete: usize,
        /// Text to insert.
        insert: Text,
    },
}

impl Decision {
    /// Builds a replace decision, degrading the invalid `Replace(0, "")` to `PassThrough`.
    pub(crate) fn replace(delete: usize, insert: Text) -> Self {
        if delete == 0 && insert.is_empty() {
            Decision::PassThrough
        } else {
            Decision::Replace { delete, insert }
        }
    }
}

impl fmt::Debug for Decision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Decision::PassThrough => f.write_str("PassThrough"),
            Decision::Replace { delete, insert } => f
                .debug_struct("Replace")
                .field("delete", delete)
                .field("insert_chars", &insert.char_count())
                .finish(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Text {
        let mut t = Text::new();
        for c in s.chars() {
            assert!(t.push(c));
        }
        t
    }

    #[test]
    fn inline_text_round_trips() {
        let t = text("tiếng ");
        assert_eq!(t.to_owned_string(), "tiếng ");
        assert_eq!(t.char_count(), 6);
        assert!(!t.is_empty());
        assert!(Text::new().is_empty());
    }

    #[test]
    fn inline_text_rejects_overflow() {
        let mut t = Text::new();
        let mut pushed = 0;
        while t.push('ữ') {
            pushed += 1;
        }
        assert_eq!(pushed, INLINE_CAP / 3);
    }

    #[test]
    fn shared_text_applies_case_then_suffix() {
        let exp: Arc<str> = Arc::from("việt nam");
        let mut upper = Text::with_shared(exp.clone(), CaseMode::Upper);
        assert!(upper.push(' '));
        assert_eq!(upper.to_owned_string(), "VIỆT NAM ");
        let first = Text::with_shared(exp.clone(), CaseMode::CapitalizeFirst);
        assert_eq!(first.to_owned_string(), "Việt nam");
        let as_is = Text::with_shared(exp, CaseMode::AsIs);
        assert_eq!(as_is.to_owned_string(), "việt nam");
        assert!(Text::with_shared(Arc::from(""), CaseMode::AsIs).is_empty());
    }

    #[test]
    fn uppercase_expanding_to_several_chars_is_kept_whole() {
        let t = Text::with_shared(Arc::from("ß"), CaseMode::Upper);
        assert_eq!(t.to_owned_string(), "SS");
    }

    #[test]
    fn a_character_set_applies_to_both_parts_after_the_case() {
        let mut t = Text::with_shared(Arc::from("ấ€"), CaseMode::Upper);
        assert!(t.push('đ'));
        let vni = t.clone().in_charset(OutputCharset::VniWindows);
        assert_eq!(vni.to_owned_string(), "A\u{C1}€\u{F1}");
        assert_eq!(vni.char_count(), 4);
        let tcvn3 = t.in_charset(OutputCharset::Tcvn3);
        assert_eq!(tcvn3.to_owned_string(), "\u{CA}€\u{AE}");
    }

    #[test]
    fn text_equality_compares_characters() {
        let shared = Text::with_shared(Arc::from("ab"), CaseMode::AsIs);
        assert_eq!(shared, text("ab"));
        assert_ne!(text("ab"), text("ba"));
    }

    #[test]
    fn empty_replace_degrades_to_pass_through() {
        assert_eq!(Decision::replace(0, Text::new()), Decision::PassThrough);
        assert!(matches!(
            Decision::replace(1, Text::new()),
            Decision::Replace { delete: 1, .. }
        ));
    }

    #[test]
    fn debug_prints_lengths_only() {
        let d = Decision::replace(2, text("zqx"));
        assert_eq!(format!("{d:?}"), "Replace { delete: 2, insert_chars: 3 }");
        assert_eq!(format!("{:?}", Decision::PassThrough), "PassThrough");
        assert_eq!(format!("{:?}", text("zqx").chars()), "TextChars(..)");
    }
}
