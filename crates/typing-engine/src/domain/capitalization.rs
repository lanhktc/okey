//! `CapitalizationPolicy` and `SentenceState`.
//!
//! Tracks whether the next letter starts a sentence. It never
//! stores the previous token: it keeps only a classification (abbreviation candidates as a
//! bitmask, "looks like an address", "ends with a sentence terminal").

use crate::domain::tables::LanguageTables;

/// Classification of the current whitespace-delimited token (no content kept).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TokenClass {
    len: usize,
    abbreviations: u64,
    address_like: bool,
    last_dot: bool,
    ends_with_terminal: bool,
}

impl TokenClass {
    const fn new() -> Self {
        Self {
            len: 0,
            abbreviations: u64::MAX,
            address_like: false,
            last_dot: false,
            ends_with_terminal: false,
        }
    }

    fn feed(&mut self, c: char, tables: &LanguageTables) {
        let lower = c.to_lowercase().next().unwrap_or(c);
        for (i, abbr) in tables.abbreviations.iter().enumerate().take(64) {
            if abbr.chars().nth(self.len) != Some(lower) {
                self.abbreviations &= !(1u64 << i);
            }
        }
        // WHY: a dot followed by a letter (`a.com`, `TP.HCM`) or an address marker reads as
        // a web/e-mail address, after which no capitalization is wanted.
        if tables.address_markers.contains(&c) || (self.last_dot && c.is_alphanumeric()) {
            self.address_like = true;
        }
        self.last_dot = c == '.';
        // WHY: `het.")` still ends a sentence — closing punctuation keeps the terminal.
        self.ends_with_terminal = tables.sentence_terminals.contains(&c)
            || (self.ends_with_terminal && tables.closing_punctuation.contains(&c));
        self.len = self.len.saturating_add(1);
    }

    fn is_abbreviation(&self, tables: &LanguageTables) -> bool {
        tables
            .abbreviations
            .iter()
            .enumerate()
            .take(64)
            .any(|(i, abbr)| {
                self.abbreviations & (1u64 << i) != 0 && abbr.chars().count() == self.len
            })
    }
}

/// Sentence-level state of a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SentenceState {
    at_start: bool,
    suppress_next: bool,
    token: TokenClass,
}

impl SentenceState {
    /// State at the start of a session: the first letter starts a sentence.
    pub const fn new() -> Self {
        Self {
            at_start: true,
            suppress_next: false,
            token: TokenClass::new(),
        }
    }

    /// Called when a word starts with `c`; returns whether to capitalize it.
    pub fn on_word_start(&mut self, c: char, enabled: bool, tables: &LanguageTables) -> bool {
        let letter = c.is_alphabetic();
        let capitalize =
            enabled && letter && self.at_start && !self.suppress_next && !c.is_uppercase();
        if letter {
            self.suppress_next = false;
            self.at_start = false;
        } else if !tables.transparent_openers.contains(&c) {
            self.at_start = false;
        }
        capitalize
    }

    /// Feeds the final text of a committed word into the token classification.
    pub fn on_word_text(&mut self, text: &[char], tables: &LanguageTables) {
        for &c in text {
            self.token.feed(c, tables);
        }
    }

    /// Marks the current token as an expanded macro (never an abbreviation).
    pub fn on_macro(&mut self) {
        self.token.abbreviations = 0;
        self.token.len = self.token.len.saturating_add(1);
        self.token.ends_with_terminal = false;
    }

    /// Called for each word-boundary character.
    pub fn on_boundary(&mut self, c: char, tables: &LanguageTables) {
        if c == '\n' || c == '\r' {
            self.at_start = true;
            self.token = TokenClass::new();
        } else if c.is_whitespace() {
            if self.token.len > 0 {
                self.at_start = self.token.ends_with_terminal
                    && !self.token.address_like
                    && !self.token.is_abbreviation(tables);
            }
            self.token = TokenClass::new();
        } else {
            self.token.feed(c, tables);
            if !tables.transparent_openers.contains(&c) && !tables.sentence_terminals.contains(&c) {
                self.at_start = false;
            }
        }
    }

    /// Whether the next letter starts a sentence.
    pub fn is_at_start(&self) -> bool {
        self.at_start
    }

    /// The user deleted a whole sentence-initial word: the next letter starts the sentence.
    pub fn restore_start(&mut self) {
        self.at_start = true;
    }

    /// The user deleted a letter that was just capitalized automatically: keep the next
    /// letter lowercase.
    pub fn undo_capitalization(&mut self) {
        self.at_start = true;
        self.suppress_next = true;
    }

    /// Context is unknown (caret moved, Backspace across words): no capitalization.
    pub fn forget(&mut self) {
        self.at_start = false;
        self.suppress_next = false;
        self.token = TokenClass::new();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::vietnamese::VIETNAMESE;

    fn after(text: &str) -> SentenceState {
        let mut state = SentenceState::new();
        let mut word = Vec::new();
        for c in text.chars() {
            if VIETNAMESE.is_boundary(c) {
                state.on_word_text(&word, &VIETNAMESE);
                word.clear();
                state.on_boundary(c, &VIETNAMESE);
            } else {
                if word.is_empty() {
                    state.on_word_start(c, true, &VIETNAMESE);
                }
                word.push(c);
            }
        }
        state
    }

    fn capitalizes_next(text: &str) -> bool {
        after(text).on_word_start('b', true, &VIETNAMESE)
    }

    #[test]
    fn session_start_is_a_sentence_start() {
        assert!(SentenceState::new().on_word_start('x', true, &VIETNAMESE));
        assert!(!SentenceState::new().on_word_start('x', false, &VIETNAMESE));
        assert!(!SentenceState::new().on_word_start('X', true, &VIETNAMESE));
    }

    #[test]
    fn terminal_then_space_starts_a_sentence() {
        assert!(capitalizes_next("xin chào. "));
        assert!(capitalizes_next("thật sao? "));
        assert!(capitalizes_next("ồ! "));
        assert!(capitalizes_next("hết.\n"));
        assert!(capitalizes_next("a.  "));
    }

    #[test]
    fn no_sentence_start_mid_sentence() {
        assert!(!capitalizes_next("xin chào "));
        assert!(!capitalizes_next("xin, "));
    }

    #[test]
    fn abbreviations_and_addresses_do_not_start_a_sentence() {
        assert!(!capitalizes_next("v.v. "));
        assert!(!capitalizes_next("TP. "));
        assert!(!capitalizes_next("xem vnexpress.net. "));
        assert!(!capitalizes_next("gửi a@b.c. "));
    }

    #[test]
    fn opening_quote_keeps_the_sentence_start() {
        let mut state = after("hết. ");
        state.on_boundary('"', &VIETNAMESE);
        assert!(state.on_word_start('b', true, &VIETNAMESE));
    }

    #[test]
    fn digits_consume_the_sentence_start() {
        let mut state = after("hết. ");
        assert!(!state.on_word_start('1', true, &VIETNAMESE));
        assert!(!state.on_word_start('b', true, &VIETNAMESE));
    }

    #[test]
    fn undo_keeps_next_letter_lowercase_once() {
        let mut state = SentenceState::new();
        assert!(state.on_word_start('b', true, &VIETNAMESE));
        state.undo_capitalization();
        assert!(!state.on_word_start('b', true, &VIETNAMESE));
    }

    #[test]
    fn forget_and_macro_clear_the_context() {
        let mut state = after("hết.");
        state.forget();
        state.on_boundary(' ', &VIETNAMESE);
        assert!(!state.on_word_start('b', true, &VIETNAMESE));
        let mut state = SentenceState::new();
        state.on_word_start('v', true, &VIETNAMESE);
        state.on_macro();
        state.on_boundary(' ', &VIETNAMESE);
        assert!(!state.on_word_start('b', true, &VIETNAMESE));
    }
}
