//! `TypingSession` aggregate root: turns each input signal into exactly one decision.
//!
//! `process` returns one `Decision` and is deterministic. Decisions are computed as the
//! minimal difference against the emitted text of the current word only. Nothing is kept
//! beyond that word, or in password fields and English mode; there is no I/O.

use std::fmt;
use std::sync::Arc;

use zeroize::{Zeroize, Zeroizing};

use crate::domain::capitalization::SentenceState;
use crate::domain::events::{
    ChangedOptions, CommitOutcome, TransformKind, TypingEvent, TypingObserver,
};
use crate::domain::input::{FieldContext, InputSignal, KeyInput, ResetReason};
use crate::domain::interpreter::{Context, Interpretation, interpret, is_valid_shape};
use crate::domain::letter::{Letter, Tone};
use crate::domain::macros::{MacroTable, TableVersion};
use crate::domain::options::{InputMode, OutputCharset, TypingOptions};
use crate::domain::render::render;
use crate::domain::rules::RuleSet;
use crate::domain::syllable::is_valid;
use crate::domain::tables::LanguageTables;
use crate::domain::text::{CaseMode, Decision, Text};
use crate::domain::word::{CharBuf, ComposingWord, MAX_WORD_LEN, WordShape, WordState};

/// A typing session in one input field. Owned by one thread at a time.
///
/// Created by `TypingSessionFactory`; never persisted (no repository exists on purpose).
pub struct TypingSession {
    options: TypingOptions,
    rules: &'static RuleSet,
    tables: &'static LanguageTables,
    macros: Arc<MacroTable>,
    word: ComposingWord,
    sentence: SentenceState,
    skip_word: bool,
    observer: Option<Box<dyn TypingObserver>>,
}

impl TypingSession {
    /// Builds an empty session (no composing word, at a sentence start).
    pub(crate) fn new(
        options: TypingOptions,
        rules: &'static RuleSet,
        tables: &'static LanguageTables,
        macros: Arc<MacroTable>,
    ) -> Self {
        Self {
            options,
            rules,
            tables,
            macros,
            word: ComposingWord::new(),
            sentence: SentenceState::new(),
            skip_word: false,
            observer: None,
        }
    }

    /// Current options.
    pub fn options(&self) -> &TypingOptions {
        &self.options
    }

    /// Version of the macro table snapshot in use.
    pub fn macro_version(&self) -> TableVersion {
        self.macros.version()
    }

    /// Number of characters of the composing word (0 when none). Never exposes content.
    pub fn composing_len(&self) -> usize {
        if self.word.is_active() {
            self.word.emitted.len()
        } else {
            0
        }
    }

    /// Attaches an observer that receives content-free events.
    pub fn set_observer(&mut self, observer: Box<dyn TypingObserver>) {
        self.observer = Some(observer);
    }

    /// Detaches the observer.
    pub fn clear_observer(&mut self) {
        self.observer = None;
    }

    /// Swaps in a new macro table snapshot (O(1); call between two keys).
    pub fn replace_macros(&mut self, table: Arc<MacroTable>) {
        let version = table.version();
        let entries = table.len();
        self.macros = table;
        self.emit(TypingEvent::MacroTableReplaced { version, entries });
    }

    /// Replaces already-validated options; drops the composing word without editing.
    pub(crate) fn apply_options(&mut self, options: TypingOptions, rules: &'static RuleSet) {
        let old = self.options;
        let changed = ChangedOptions {
            mode: old.mode != options.mode,
            input_method: old.input_method != options.input_method,
            tone_style: old.tone_style != options.tone_style,
            spell_check: old.spell_check != options.spell_check,
            auto_restore: old.auto_restore != options.auto_restore,
            auto_capitalize: old.auto_capitalize != options.auto_capitalize,
            macros: old.macros != options.macros
                || old.macros_in_english != options.macros_in_english,
            output_charset: old.output_charset != options.output_charset,
        };
        if changed == ChangedOptions::default() {
            return;
        }
        self.drop_word();
        self.options = options;
        self.rules = rules;
        self.emit(TypingEvent::TypingOptionsChanged { changed });
    }

    /// Processes one input signal and returns the single decision for it.
    ///
    /// Never fails: anything unexpected yields [`Decision::PassThrough`].
    pub fn process(&mut self, signal: InputSignal, context: FieldContext) -> Decision {
        if context == FieldContext::Password {
            self.drop_word();
            self.sentence.forget();
            return Decision::PassThrough;
        }
        match signal {
            InputSignal::Char(key) if self.tables.is_boundary(key.char()) => {
                self.on_boundary(key.char())
            }
            InputSignal::Char(key) => self.on_char(key, context),
            InputSignal::WordBoundary(c) => self.on_boundary(c),
            InputSignal::Backspace => self.on_backspace(),
            InputSignal::Reset(reason) => self.on_reset(reason),
        }
    }

    fn on_reset(&mut self, reason: ResetReason) -> Decision {
        self.drop_word();
        self.sentence.forget();
        self.emit(TypingEvent::SessionReset { reason });
        Decision::PassThrough
    }

    fn on_char(&mut self, key: KeyInput, context: FieldContext) -> Decision {
        if self.skip_word {
            return self.literal_decision(key.char(), key.char());
        }
        let vietnamese = self.options.mode == InputMode::Vietnamese;
        let track_english = !vietnamese && self.options.macros && self.options.macros_in_english;
        let mut c = key.char();
        if self.word.is_active() {
            self.word.auto_capitalized = false;
        } else {
            let enabled = vietnamese
                && self.options.auto_capitalize
                && context != FieldContext::CapitalizationExcluded;
            let opened_sentence = self.sentence.is_at_start();
            let mut capitalize = self.sentence.on_word_start(c, enabled, self.tables);
            if !vietnamese && !track_english {
                return Decision::PassThrough;
            }
            self.word.begin();
            self.word.opened_sentence = opened_sentence;
            if track_english {
                self.word.state = WordState::Frozen;
            }
            let mut upper = c.to_uppercase();
            // WHY: a letter whose uppercase is several characters (`ß`) would change the key
            // itself; leave it as typed.
            if upper.len() != 1 {
                capitalize = false;
            }
            if capitalize {
                c = upper.next().unwrap_or(c);
                self.word.auto_capitalized = true;
                self.emit(TypingEvent::SentenceStartCapitalized);
            }
        }
        if !self.word.raw.push(c) {
            // WHY: the word no longer fits the fixed buffer; stop tracking it rather than
            // allocate, and let every remaining key through untouched.
            self.drop_word();
            self.skip_word = true;
            return self.literal_decision(key.char(), key.char());
        }
        if self.word.state == WordState::Frozen {
            self.word.emitted.push(c);
            return self.literal_decision(c, key.char());
        }
        self.compose(c, key.char())
    }

    fn compose(&mut self, c: char, typed: char) -> Decision {
        let key = u8::try_from(c.to_ascii_lowercase()).ok();
        let upper = c.is_uppercase();
        if let Some(k) = key {
            if self.word.last_key == Some(k) {
                self.word.disable(k);
                self.word.undone = true;
                let restored = self.word.snapshot;
                return self.commit_literal(restored, c, typed, Some(TransformKind::Undo));
            }
            let actions = self.rules.actions_for(k);
            if !actions.is_empty() && !self.word.is_disabled(k) {
                let ctx = Context {
                    tables: self.tables,
                    spell_check: self.options.spell_check,
                };
                match interpret(&self.word.shape, actions, upper, &ctx) {
                    Interpretation::Applied(shape, kind) => {
                        return self.commit_transform(k, shape, kind, typed);
                    }
                    Interpretation::AlreadyApplied(shape) => {
                        self.word.disable(k);
                        self.word.undone = true;
                        return self.commit_literal(shape, c, typed, Some(TransformKind::Undo));
                    }
                    Interpretation::NotApplicable => {}
                }
            }
        }
        let shape = self.word.shape;
        self.commit_literal(shape, c, typed, None)
    }

    fn commit_transform(
        &mut self,
        key: u8,
        shape: WordShape,
        kind: TransformKind,
        typed: char,
    ) -> Decision {
        self.word.snapshot = self.word.shape;
        self.word.last_key = Some(key);
        self.word.shape = shape;
        let target = self.rendered(&shape);
        self.emit_diff(&target, typed, Some(kind))
    }

    fn commit_literal(
        &mut self,
        shape: WordShape,
        c: char,
        typed: char,
        kind: Option<TransformKind>,
    ) -> Decision {
        self.word.last_key = None;
        let mut next = shape;
        let pushed = c.is_ascii_alphabetic()
            && u8::try_from(c).is_ok_and(|b| next.push(Letter::plain(b, c.is_ascii_uppercase())));
        let freeze = !pushed || (self.options.spell_check && !is_valid_shape(&next, self.tables));
        let mut target = if !freeze {
            self.rendered(&next)
        } else if kind.is_some() {
            self.rendered(&shape)
        } else {
            self.word.emitted.clone()
        };
        if freeze {
            target.push(c);
        }
        self.word.shape = next;
        if freeze {
            self.word.state = WordState::Frozen;
            self.emit(TypingEvent::WordFrozen { len: target.len() });
        }
        self.emit_diff(&target, typed, kind)
    }

    /// Replaces the emitted text by `target` with the minimal edit.
    fn emit_diff(
        &mut self,
        target: &CharBuf,
        typed: char,
        kind: Option<TransformKind>,
    ) -> Decision {
        let old = self.word.emitted.as_slice();
        let new = target.as_slice();
        let charset = self.charset();
        let common = old.iter().zip(new).take_while(|(a, b)| a == b).count();
        // WHY whole letters: a letter of a legacy character set may take two characters, and half
        // of it is another letter.
        let delete = charset.width(old.get(common..).unwrap_or(&[]));
        let insert = new.get(common..).unwrap_or(&[]);
        if delete == 0 && insert.is_empty() {
            // WHY: should not happen (every key changes the text); keep the application and
            // the engine in agreement by treating the key as a literal.
            self.word.emitted.push(typed);
            self.word.state = WordState::Frozen;
            return self.literal_decision(typed, typed);
        }
        let inserted = charset.width(insert);
        let decision = if delete == 0 && insert == [typed] {
            self.literal_decision(typed, typed)
        } else {
            let mut text = Text::new();
            for &ch in insert {
                text.push(ch);
            }
            Decision::replace(delete, text.in_charset(charset))
        };
        self.word.emitted.set(new);
        if let Some(kind) = kind {
            self.emit(TypingEvent::WordTransformed {
                kind,
                deleted: delete,
                inserted,
            });
        }
        decision
    }

    fn on_boundary(&mut self, c: char) -> Decision {
        if self.skip_word {
            self.skip_word = false;
            self.sentence.on_macro();
            self.sentence.on_boundary(c, self.tables);
            return Decision::PassThrough;
        }
        if !self.word.is_active() {
            self.sentence.on_boundary(c, self.tables);
            return Decision::PassThrough;
        }
        let decision = if let Some((expansion, case)) = self.macro_match() {
            let mut text = Text::with_shared(expansion, case);
            text.push(c);
            let text = text.in_charset(self.options.output_charset);
            let len = text.char_count();
            self.emit(TypingEvent::MacroExpanded {
                version: self.macros.version(),
                len,
            });
            self.emit(TypingEvent::WordCommitted {
                outcome: CommitOutcome::Macro,
            });
            self.sentence.on_macro();
            Decision::replace(self.emitted_width(), text)
        } else if self.should_restore() {
            self.restore(c)
        } else {
            let outcome = if self.word_is_valid() {
                CommitOutcome::Vietnamese
            } else {
                CommitOutcome::Literal
            };
            self.emit(TypingEvent::WordCommitted { outcome });
            self.sentence
                .on_word_text(self.word.emitted.as_slice(), self.tables);
            Decision::PassThrough
        };
        self.word.clear();
        self.sentence.on_boundary(c, self.tables);
        decision
    }

    fn restore(&mut self, c: char) -> Decision {
        let mut text = Text::new();
        let fits = self.word.raw.as_slice().iter().all(|&k| text.push(k)) && text.push(c);
        if !fits {
            self.emit(TypingEvent::WordCommitted {
                outcome: CommitOutcome::Literal,
            });
            return Decision::PassThrough;
        }
        let text = text.in_charset(self.charset());
        let deleted = self.emitted_width();
        let inserted = text.char_count();
        self.emit(TypingEvent::WordRestored { deleted, inserted });
        self.emit(TypingEvent::WordCommitted {
            outcome: CommitOutcome::Restored,
        });
        self.sentence
            .on_word_text(self.word.raw.as_slice(), self.tables);
        Decision::replace(deleted, text)
    }

    fn should_restore(&self) -> bool {
        self.options.mode == InputMode::Vietnamese
            && self.options.auto_restore
            && !self.word.undone
            && !self.word_is_valid()
            && self.word.emitted.as_slice() != self.word.raw.as_slice()
    }

    fn word_is_valid(&self) -> bool {
        if self.word.state == WordState::Frozen {
            return false;
        }
        let mut spelling = ['\0'; MAX_WORD_LEN];
        let len = self.word.shape.spelling(&mut spelling);
        is_valid(
            spelling.get(..len).unwrap_or(&[]),
            self.word.shape.tone,
            self.tables,
        )
    }

    /// Macro expansion for the finished word, with the case to apply.
    fn macro_match(&self) -> Option<(Arc<str>, CaseMode)> {
        let vietnamese = self.options.mode == InputMode::Vietnamese;
        if !self.options.macros
            || !(vietnamese || self.options.macros_in_english)
            || self.macros.is_empty()
        {
            return None;
        }
        // Assumption: transformed text in Vietnamese mode, raw keys in
        // English mode. Assumption: keys are case-insensitive.
        let source = if vietnamese {
            self.word.emitted.as_slice()
        } else {
            self.word.raw.as_slice()
        };
        let mut buf = Zeroizing::new([0u8; MAX_WORD_LEN * 8]);
        let mut len = 0usize;
        for lower in source.iter().flat_map(|c| c.to_lowercase()) {
            let end = len.checked_add(lower.len_utf8())?;
            lower.encode_utf8(buf.get_mut(len..end)?);
            len = end;
        }
        let key = std::str::from_utf8(buf.get(..len)?).ok()?;
        let expansion = self.macros.lookup(key)?.clone();
        let mut letters = source.iter().filter(|c| c.is_alphabetic());
        let first_upper = letters.clone().next().is_some_and(|c| c.is_uppercase());
        let all_upper = letters.clone().count() >= 2 && letters.all(|c| c.is_uppercase());
        let case = if all_upper {
            CaseMode::Upper
        } else if first_upper {
            CaseMode::CapitalizeFirst
        } else {
            CaseMode::AsIs
        };
        Some((expansion, case))
    }

    fn on_backspace(&mut self) -> Decision {
        if self.skip_word {
            return Decision::PassThrough;
        }
        if !self.word.is_active() {
            self.sentence.forget();
            return Decision::PassThrough;
        }
        let undo_capitalization = self.word.auto_capitalized && self.word.emitted.len() == 1;
        let opened_sentence = self.word.opened_sentence;
        let removed = self.word.emitted.pop();
        let decision = self.backspace_decision(removed);
        if self.word.emitted.is_empty() {
            self.word.clear();
            if undo_capitalization {
                self.sentence.undo_capitalization();
            } else if opened_sentence {
                self.sentence.restore_start();
            }
            return decision;
        }
        // Assumption: drop the last displayed character, then rebuild the
        // syllable from what remains; the remaining text becomes the new raw sequence.
        self.word.forget_history();
        let shown = self.word.emitted.clone();
        self.word.raw.set(shown.as_slice());
        if self.options.mode == InputMode::English {
            return decision;
        }
        match self.shape_from_text(shown.as_slice()) {
            Some(shape) if !self.options.spell_check || is_valid_shape(&shape, self.tables) => {
                self.word.shape = shape;
                self.word.state = WordState::Composing;
            }
            _ => {
                self.word.shape.zeroize();
                self.word.state = WordState::Frozen;
            }
        }
        decision
    }

    /// The key itself removes one character; a letter made of two needs both removed.
    fn backspace_decision(&self, removed: Option<char>) -> Decision {
        match self.charset().width(removed.as_slice()) {
            0 | 1 => Decision::PassThrough,
            width => Decision::replace(width, Text::new()),
        }
    }

    /// Character set of the word being typed. Keys of English mode reach the application as
    /// they are.
    fn charset(&self) -> OutputCharset {
        match self.options.mode {
            InputMode::Vietnamese => self.options.output_charset,
            InputMode::English => OutputCharset::UnicodePrecomposed,
        }
    }

    /// Characters the application holds for the word being typed.
    fn emitted_width(&self) -> usize {
        self.charset().width(self.word.emitted.as_slice())
    }

    /// Decision for a literal key: pass it through unless the application needs another
    /// character (changed case, legacy character set).
    fn literal_decision(&self, effective: char, typed: char) -> Decision {
        let charset = self.charset();
        if charset.encode(effective) == (typed, None) {
            Decision::PassThrough
        } else {
            let mut text = Text::new();
            text.push(effective);
            Decision::replace(0, text.in_charset(charset))
        }
    }

    /// Rebuilds a word structure from displayed text; `None` if it is not one syllable.
    fn shape_from_text(&self, text: &[char]) -> Option<WordShape> {
        let mut shape = WordShape::new();
        for &c in text {
            let (letter, tone) = self.tables.parse_char(c)?;
            if tone != Tone::Level {
                if shape.tone != Tone::Level {
                    return None;
                }
                shape.tone = tone;
            }
            if !shape.push(letter) {
                return None;
            }
        }
        Some(shape)
    }

    fn rendered(&self, shape: &WordShape) -> CharBuf {
        let mut out = ['\0'; MAX_WORD_LEN];
        let len = render(shape, self.options.tone_style, self.tables, &mut out);
        let mut buf = CharBuf::new();
        buf.set(out.get(..len).unwrap_or(&[]));
        out.zeroize();
        buf
    }

    fn drop_word(&mut self) {
        self.word.clear();
        self.skip_word = false;
    }

    fn emit(&mut self, event: TypingEvent) {
        if let Some(observer) = self.observer.as_mut() {
            observer.on_event(event);
        }
    }
}

impl fmt::Debug for TypingSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TypingSession")
            .field("options", &self.options)
            .field("word", &self.word)
            .field("macro_version", &self.macros.version())
            .field("observer", &self.observer.is_some())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::options::{InputMethod, ToneStyle};
    use crate::infrastructure::rule_sets::{TELEX, VNI};
    use crate::infrastructure::vietnamese::VIETNAMESE;

    fn session(options: TypingOptions) -> TypingSession {
        let rules = match options.input_method {
            InputMethod::Telex => &TELEX,
            InputMethod::Vni => &VNI,
        };
        TypingSession::new(options, rules, &VIETNAMESE, Arc::new(MacroTable::empty()))
    }

    /// Applies decisions to a string like an application would.
    fn type_into(s: &mut TypingSession, keys: &str, screen: &mut String) {
        for c in keys.chars() {
            let signal = match c {
                '<' => InputSignal::Backspace,
                _ => InputSignal::Char(KeyInput::new(c).unwrap()),
            };
            match s.process(signal, FieldContext::Normal) {
                Decision::PassThrough if c == '<' => {
                    screen.pop();
                }
                Decision::PassThrough => screen.push(c),
                Decision::Replace { delete, insert } => {
                    for _ in 0..delete {
                        screen.pop();
                    }
                    screen.push_str(&insert.to_owned_string());
                }
            }
        }
    }

    fn typed(options: TypingOptions, keys: &str) -> String {
        let mut s = session(options);
        let mut screen = String::new();
        type_into(&mut s, keys, &mut screen);
        screen
    }

    #[test]
    fn telex_word_becomes_vietnamese() {
        assert_eq!(
            typed(TypingOptions::default(), "tieengs vieetj"),
            "tiếng việt"
        );
    }

    #[test]
    fn repeated_transform_key_undoes_it() {
        let o = TypingOptions::default();
        assert_eq!(typed(o, "ass"), "as");
        assert_eq!(typed(o, "asss"), "ass");
        assert_eq!(typed(o, "aaa"), "aa");
        assert_eq!(typed(o, "ww"), "w");
        assert_eq!(typed(o, "ddd"), "dd");
    }

    #[test]
    fn vni_digits_transform() {
        let o = TypingOptions {
            input_method: InputMethod::Vni,
            ..TypingOptions::default()
        };
        assert_eq!(typed(o, "tie6ng1 vie65t"), "tiếng việt");
        assert_eq!(typed(o, "a11"), "a1");
        assert_eq!(typed(o, "d9"), "đ");
    }

    #[test]
    fn tone_moves_when_letters_are_added() {
        let o = TypingOptions {
            tone_style: ToneStyle::Old,
            ..TypingOptions::default()
        };
        assert_eq!(typed(o, "hoas"), "hóa");
        assert_eq!(typed(o, "hoasn"), "hoán");
    }

    #[test]
    fn backspace_rebuilds_the_syllable() {
        let o = TypingOptions::default();
        assert_eq!(typed(o, "tieengs<x"), "tiễn");
        assert_eq!(typed(o, "a<<b"), "b");
    }

    #[test]
    fn invalid_words_freeze_and_restore() {
        let o = TypingOptions::default();
        assert_eq!(typed(o, "text "), "text ");
        assert_eq!(typed(o, "class "), "class ");
        let no_restore = TypingOptions {
            auto_restore: false,
            ..o
        };
        assert_eq!(typed(no_restore, "text "), "tẽt ");
    }

    #[test]
    fn overflowing_word_passes_through() {
        let long = "a".repeat(MAX_WORD_LEN + 5);
        let o = TypingOptions {
            spell_check: false,
            ..TypingOptions::default()
        };
        let out = typed(o, &format!("{long} as"));
        assert!(out.ends_with(" á"));
    }

    #[test]
    fn english_mode_passes_everything() {
        let o = TypingOptions {
            mode: InputMode::English,
            ..TypingOptions::default()
        };
        assert_eq!(typed(o, "tieengs "), "tieengs ");
    }

    #[test]
    fn password_field_passes_and_drops_the_word() {
        let mut s = session(TypingOptions::default());
        let key = InputSignal::Char(KeyInput::new('a').unwrap());
        s.process(key, FieldContext::Normal);
        assert_eq!(s.composing_len(), 1);
        assert_eq!(
            s.process(key, FieldContext::Password),
            Decision::PassThrough
        );
        assert_eq!(s.composing_len(), 0);
    }

    #[test]
    fn options_change_resets_the_word_without_editing() {
        let mut s = session(TypingOptions::default());
        let mut screen = String::new();
        type_into(&mut s, "hoa", &mut screen);
        let new = TypingOptions {
            tone_style: ToneStyle::New,
            ..TypingOptions::default()
        };
        s.apply_options(new, &TELEX);
        assert_eq!(s.composing_len(), 0);
        s.apply_options(new, &TELEX);
        type_into(&mut s, " hoaf", &mut screen);
        assert_eq!(screen, "hoa hoà");
    }

    #[test]
    fn letters_with_multi_char_uppercase_are_not_capitalized() {
        let o = TypingOptions {
            auto_capitalize: true,
            spell_check: false,
            ..TypingOptions::default()
        };
        assert_eq!(typed(o, "ßa"), "ßa");
        assert_eq!(typed(o, "ba"), "Ba");
    }

    #[test]
    fn debug_hides_typed_content() {
        let mut s = session(TypingOptions::default());
        let mut screen = String::new();
        type_into(&mut s, "zqxj", &mut screen);
        let printed = format!("{s:?}");
        assert!(!printed.contains("zqxj"));
        assert!(printed.contains("raw_len: 4"));
    }
}
