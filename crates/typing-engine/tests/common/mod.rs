//! Test support shared by the Feature-Tests: a simulated application text field that
//! applies the engine's decisions, plus key-sequence notation.
//!
//! Key notation: every character is one key, except the tokens `<BS>` (Backspace),
//! `<RESET>` (caret moved), `<ENTER>` (word boundary `\n`) and `<TAB>` (word boundary `\t`).

#![allow(dead_code, reason = "each Feature-Test binary uses a different subset")]
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test support: a broken expectation must abort the test"
)]

use std::sync::Arc;

use typing_engine::{
    Decision, FieldContext, InputMethod, InputSignal, KeyInput, MacroTable, MacroTableFactory,
    RawMacroEntry, ResetReason, TableVersion, ToneStyle, TypingOptions, TypingSession,
    TypingSessionFactory,
};

/// Splits a key-sequence notation into signals.
pub fn signals(keys: &str) -> Vec<InputSignal> {
    let mut out = Vec::new();
    let mut rest = keys;
    while let Some(c) = rest.chars().next() {
        let token = [
            ("<BS>", InputSignal::Backspace),
            ("<RESET>", InputSignal::Reset(ResetReason::CaretMoved)),
            ("<ENTER>", InputSignal::WordBoundary('\n')),
            ("<TAB>", InputSignal::WordBoundary('\t')),
        ]
        .into_iter()
        .find(|(t, _)| rest.starts_with(t));
        if let Some((t, signal)) = token {
            out.push(signal);
            rest = &rest[t.len()..];
        } else {
            out.push(InputSignal::Char(
                KeyInput::new(c).expect("printable key in notation"),
            ));
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

/// A simulated text field driven by a typing session.
pub struct Field {
    pub session: TypingSession,
    pub context: FieldContext,
    screen: Vec<char>,
    word_start: usize,
}

impl Field {
    /// Field with the given options and no macro.
    pub fn new(options: TypingOptions) -> Self {
        Self::with_macros(options, &[])
    }

    /// Field with the given options and macro entries `(key, expansion)`.
    pub fn with_macros(options: TypingOptions, macros: &[(&str, &str)]) -> Self {
        let entries: Vec<RawMacroEntry> = macros
            .iter()
            .map(|(k, v)| RawMacroEntry::new(*k, *v))
            .collect();
        let (table, report) = MacroTableFactory::build(&entries, TableVersion(0));
        assert!(report.rejected.is_empty() && report.duplicates.is_empty());
        Self::with_table(options, Arc::new(table))
    }

    /// Field with an existing macro table.
    pub fn with_table(options: TypingOptions, table: Arc<MacroTable>) -> Self {
        let session = TypingSessionFactory::create(options, table).expect("valid options");
        Self {
            session,
            context: FieldContext::Normal,
            screen: Vec::new(),
            word_start: 0,
        }
    }

    /// Sends one signal and applies the decision like an application would. Also checks
    /// a replace never deletes before the current word.
    pub fn send(&mut self, signal: InputSignal) -> Decision {
        let decision = self.session.process(signal, self.context);
        match (&decision, signal) {
            (Decision::PassThrough, InputSignal::Char(k)) => self.screen.push(k.char()),
            (Decision::PassThrough, InputSignal::WordBoundary(c)) => self.screen.push(c),
            (Decision::PassThrough, InputSignal::Backspace) => {
                self.screen.pop();
            }
            (Decision::PassThrough, InputSignal::Reset(_)) => {}
            (Decision::Replace { delete, insert }, _) => {
                assert!(
                    *delete <= self.screen.len() - self.word_start,
                    "replace deletes before the current word"
                );
                for _ in 0..*delete {
                    self.screen.pop();
                }
                self.screen.extend(insert.chars());
            }
        }
        self.word_start = self.word_start.min(self.screen.len());
        let boundary = match signal {
            InputSignal::Char(k) => {
                k.char().is_whitespace() || ".,;:!?\"'()[]{}<>/\\-_".contains(k.char())
            }
            InputSignal::WordBoundary(_) | InputSignal::Reset(_) => true,
            InputSignal::Backspace => false,
        };
        if boundary {
            self.word_start = self.screen.len();
        }
        decision
    }

    /// Types a key-sequence notation.
    pub fn type_keys(&mut self, keys: &str) -> &mut Self {
        for signal in signals(keys) {
            self.send(signal);
        }
        self
    }

    /// Text currently displayed.
    pub fn text(&self) -> String {
        self.screen.iter().collect()
    }
}

/// Text displayed after typing `keys` with `options`.
pub fn typed(options: TypingOptions, keys: &str) -> String {
    Field::new(options).type_keys(keys).text()
}

/// Default options with Telex.
pub fn telex() -> TypingOptions {
    TypingOptions::default()
}

/// Default options with VNI.
pub fn vni() -> TypingOptions {
    TypingOptions {
        input_method: InputMethod::Vni,
        ..TypingOptions::default()
    }
}

/// Options with a tone style.
pub fn style(options: TypingOptions, tone_style: ToneStyle) -> TypingOptions {
    TypingOptions {
        tone_style,
        ..options
    }
}
