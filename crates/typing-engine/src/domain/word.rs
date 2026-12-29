//! The composing word (`ComposingWord` entity) and its fixed-capacity buffers.
//!
//! Every buffer has a fixed capacity and is wiped with `zeroize` when the word ends, is
//! reset, when the field becomes a password field, and on drop.

use std::fmt;

use zeroize::Zeroize;

use crate::domain::letter::{Letter, Tone};

/// Maximum number of keys kept for one composing word. A longer word stops being tracked
/// and its remaining keys pass through unchanged.
pub const MAX_WORD_LEN: usize = 40;

/// Structured content of a word: letters plus the syllable tone.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct WordShape {
    letters: [Letter; MAX_WORD_LEN],
    len: usize,
    pub tone: Tone,
}

impl WordShape {
    /// Empty shape.
    pub const fn new() -> Self {
        Self {
            letters: [Letter {
                base: 0,
                mark: crate::domain::letter::Mark::None,
                upper: false,
            }; MAX_WORD_LEN],
            len: 0,
            tone: Tone::Level,
        }
    }

    /// Letters of the shape.
    pub fn letters(&self) -> &[Letter] {
        self.letters.get(..self.len).unwrap_or(&[])
    }

    /// Mutable access to one letter.
    pub fn letter_mut(&mut self, index: usize) -> Option<&mut Letter> {
        if index < self.len {
            self.letters.get_mut(index)
        } else {
            None
        }
    }

    /// Appends a letter; returns `false` when full.
    pub fn push(&mut self, letter: Letter) -> bool {
        match self.letters.get_mut(self.len) {
            Some(slot) => {
                *slot = letter;
                self.len += 1;
                true
            }
            None => false,
        }
    }

    /// Number of letters.
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.len
    }

    /// Writes the lowercase spelling (diacritics, no tone) into `out`; returns its length.
    pub fn spelling(&self, out: &mut [char; MAX_WORD_LEN]) -> usize {
        for (slot, letter) in out.iter_mut().zip(self.letters()) {
            *slot = letter.spelling();
        }
        self.len
    }
}

impl Zeroize for WordShape {
    fn zeroize(&mut self) {
        self.letters.zeroize();
        self.len.zeroize();
        self.tone = Tone::Level;
    }
}

/// Whether the word still transforms keys or only passes them through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WordState {
    /// Keys are interpreted by the rule set.
    Composing,
    /// The word cannot be Vietnamese any more; keys pass through as literals.
    Frozen,
}

/// Fixed-capacity character buffer.
#[derive(Clone)]
pub(crate) struct CharBuf {
    chars: [char; MAX_WORD_LEN],
    len: usize,
}

impl CharBuf {
    /// Empty buffer.
    pub const fn new() -> Self {
        Self {
            chars: ['\0'; MAX_WORD_LEN],
            len: 0,
        }
    }

    /// Content.
    pub fn as_slice(&self) -> &[char] {
        self.chars.get(..self.len).unwrap_or(&[])
    }

    /// Appends a character; returns `false` when full.
    pub fn push(&mut self, c: char) -> bool {
        match self.chars.get_mut(self.len) {
            Some(slot) => {
                *slot = c;
                self.len += 1;
                true
            }
            None => false,
        }
    }

    /// Removes and returns the last character, wiping its slot.
    pub fn pop(&mut self) -> Option<char> {
        let last = self.len.checked_sub(1)?;
        let slot = self.chars.get_mut(last)?;
        let c = *slot;
        slot.zeroize();
        self.len = last;
        Some(c)
    }

    /// Replaces the content; returns `false` (leaving the buffer unchanged) when too long.
    pub fn set(&mut self, content: &[char]) -> bool {
        if content.len() > MAX_WORD_LEN {
            return false;
        }
        self.chars.zeroize();
        for (slot, c) in self.chars.iter_mut().zip(content) {
            *slot = *c;
        }
        self.len = content.len();
        true
    }

    /// Number of characters.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether empty.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

// WHY: temporary copies (rendered text, emitted clones) hold word content.
impl Drop for CharBuf {
    fn drop(&mut self) {
        self.zeroize();
    }
}

impl Zeroize for CharBuf {
    fn zeroize(&mut self) {
        self.chars.zeroize();
        self.len.zeroize();
    }
}

/// The word being typed (entity, identity = position in the session).
pub(crate) struct ComposingWord {
    /// Raw key sequence (sensitive): what the user typed for this word.
    pub raw: CharBuf,
    /// Structured letters and tone.
    pub shape: WordShape,
    /// Text the application is believed to display for this word, in Unicode. In a legacy
    /// character set it holds more characters: `OutputCharset::width` counts them.
    pub emitted: CharBuf,
    /// Shape before the last transform, for immediate transform undo.
    pub snapshot: WordShape,
    /// ASCII lowercase key of the last transform, if the previous key was a transform.
    pub last_key: Option<u8>,
    /// Keys disabled for the rest of the word after a transform undo (ASCII bitmask).
    disabled: u128,
    /// Composing or frozen.
    pub state: WordState,
    /// Whether a word is in progress.
    active: bool,
    /// Whether the first letter was capitalized automatically.
    pub auto_capitalized: bool,
    /// Whether the word started at a sentence start.
    pub opened_sentence: bool,
    /// Whether the user undid a transform in this word (the literal result is intended,
    /// so auto-restore must not bring the raw keys back).
    pub undone: bool,
}

impl ComposingWord {
    /// No word in progress.
    pub const fn new() -> Self {
        Self {
            raw: CharBuf::new(),
            shape: WordShape::new(),
            emitted: CharBuf::new(),
            snapshot: WordShape::new(),
            last_key: None,
            disabled: 0,
            state: WordState::Composing,
            active: false,
            auto_capitalized: false,
            opened_sentence: false,
            undone: false,
        }
    }

    /// Whether a word is in progress.
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Starts a new, empty word.
    pub fn begin(&mut self) {
        self.clear();
        self.active = true;
    }

    /// Ends the word and wipes every buffer.
    pub fn clear(&mut self) {
        self.raw.zeroize();
        self.shape.zeroize();
        self.emitted.zeroize();
        self.snapshot.zeroize();
        self.last_key = None;
        self.disabled.zeroize();
        self.state = WordState::Composing;
        self.active = false;
        self.auto_capitalized = false;
        self.opened_sentence = false;
        self.undone = false;
    }

    /// Disables a key for the rest of the word.
    pub fn disable(&mut self, key: u8) {
        if let Some(bit) = 1u128.checked_shl(u32::from(key)) {
            self.disabled |= bit;
        }
    }

    /// Whether a key is disabled.
    pub fn is_disabled(&self, key: u8) -> bool {
        1u128
            .checked_shl(u32::from(key))
            .is_some_and(|bit| self.disabled & bit != 0)
    }

    /// Forgets the transform history (after Backspace).
    pub fn forget_history(&mut self) {
        self.snapshot.zeroize();
        self.last_key = None;
        self.disabled = 0;
    }
}

impl Drop for ComposingWord {
    fn drop(&mut self) {
        self.clear();
    }
}

impl fmt::Debug for ComposingWord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ComposingWord")
            .field("active", &self.active)
            .field("state", &self.state)
            .field("raw_len", &self.raw.len())
            .field("emitted_len", &self.emitted.len())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn char_buf_push_pop_and_capacity() {
        let mut buf = CharBuf::new();
        for _ in 0..MAX_WORD_LEN {
            assert!(buf.push('a'));
        }
        assert!(!buf.push('a'));
        assert_eq!(buf.pop(), Some('a'));
        assert_eq!(buf.len(), MAX_WORD_LEN - 1);
        let mut empty = CharBuf::new();
        assert_eq!(empty.pop(), None);
        assert!(empty.is_empty());
    }

    #[test]
    fn char_buf_set_rejects_too_long_content() {
        let mut buf = CharBuf::new();
        assert!(buf.set(&['x', 'y']));
        assert_eq!(buf.as_slice(), &['x', 'y']);
        assert!(!buf.set(&['z'; MAX_WORD_LEN + 1]));
        assert_eq!(buf.as_slice(), &['x', 'y']);
    }

    #[test]
    fn shape_push_respects_capacity_and_spells() {
        let mut shape = WordShape::new();
        for _ in 0..MAX_WORD_LEN {
            assert!(shape.push(Letter::plain(b'a', false)));
        }
        assert!(!shape.push(Letter::plain(b'a', false)));
        let mut out = ['\0'; MAX_WORD_LEN];
        assert_eq!(shape.spelling(&mut out), MAX_WORD_LEN);
        assert!(shape.letter_mut(MAX_WORD_LEN).is_none());
        assert!(shape.letter_mut(0).is_some());
    }

    #[test]
    fn clear_wipes_every_buffer() {
        let mut word = ComposingWord::new();
        word.begin();
        word.raw.push('s');
        word.emitted.push('s');
        word.shape.push(Letter::plain(b's', false));
        word.snapshot.push(Letter::plain(b's', false));
        word.disable(b's');
        word.last_key = Some(b's');
        word.clear();
        assert!(!word.is_active());
        assert!(word.raw.is_empty() && word.emitted.is_empty());
        assert_eq!(word.shape.len(), 0);
        // The slots themselves are wiped, not only the lengths.
        assert!(
            word.raw
                .chars
                .iter()
                .chain(&word.emitted.chars)
                .all(|c| *c == '\0')
        );
        assert!(
            word.shape
                .letters
                .iter()
                .chain(&word.snapshot.letters)
                .all(|l| *l == Letter::default())
        );
        assert!(!word.is_disabled(b's'));
        assert_eq!(word.last_key, None);
    }

    #[test]
    fn disabled_keys_are_tracked_per_key() {
        let mut word = ComposingWord::new();
        word.disable(b'a');
        assert!(word.is_disabled(b'a'));
        assert!(!word.is_disabled(b'b'));
        word.disable(200);
        assert!(!word.is_disabled(200));
        word.forget_history();
        assert!(!word.is_disabled(b'a'));
    }

    #[test]
    fn debug_shows_lengths_not_content() {
        let mut word = ComposingWord::new();
        word.begin();
        word.raw.push('q');
        let printed = format!("{word:?}");
        assert!(printed.contains("raw_len: 1"));
        assert!(!printed.contains('q'));
    }
}
