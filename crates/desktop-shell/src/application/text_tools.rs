//! The window that converts text, as data: what the user did in it and what it shows. The
//! conversion itself is in `text-tools`; the clipboard is read and written by the window.

use std::fmt;

use text_tools::{Conversion, Converted, Guess, LetterChange, SourceCharset, convert, guess};
use typing_engine::OutputCharset;

use super::settings_form::plain;
use super::text::{TextKey, guessed_charset, kept_characters, name_and_version, text};
use crate::domain::language::UiLanguage;

/// Character sets of the source, in the order shown.
pub const SOURCES: [SourceCharset; 3] = [
    SourceCharset::Unicode,
    SourceCharset::Tcvn3,
    SourceCharset::VniWindows,
];
/// Character sets of the result, in the same order.
pub const TARGETS: [OutputCharset; 3] = [
    OutputCharset::UnicodePrecomposed,
    OutputCharset::Tcvn3,
    OutputCharset::VniWindows,
];
/// Their names.
const NAMES: [TextKey; 3] = [
    TextKey::CharsetUnicode,
    TextKey::CharsetTcvn3,
    TextKey::CharsetVni,
];

/// Why the clipboard was not read or written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClipboardProblem {
    /// Another application holds it.
    Busy,
    /// There is no text in it.
    NoText,
    /// The text is longer than OKey converts.
    TooLong,
}

/// What the user did in the window.
#[derive(Clone, PartialEq, Eq)]
pub enum TextToolsInput {
    /// Changed the source text, which is now this.
    Edited(String),
    /// Pasted something; the source text is now this.
    Pasted(String),
    /// Wanted to paste.
    NotPasted(ClipboardProblem),
    /// Copied the result, or wanted to.
    Copied(Result<(), ClipboardProblem>),
    /// Chose the character set of the source ([`SOURCES`]).
    From(usize),
    /// Chose the character set of the result ([`TARGETS`]).
    To(usize),
    /// Removes the marks, or no longer.
    RemoveMarks(bool),
    /// Capitals only, or no longer.
    Upper(bool),
    /// Small letters only, or no longer.
    Lower(bool),
}

impl fmt::Debug for TextToolsInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Without the text.
        f.write_str(match self {
            Self::Edited(_) => "Edited",
            Self::Pasted(_) => "Pasted",
            Self::NotPasted(_) => "NotPasted",
            Self::Copied(_) => "Copied",
            Self::From(_) => "From",
            Self::To(_) => "To",
            Self::RemoveMarks(_) => "RemoveMarks",
            Self::Upper(_) => "Upper",
            Self::Lower(_) => "Lower",
        })
    }
}

/// Fixed labels of the window, access keys included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextToolsLabels {
    /// Window title.
    pub title: &'static str,
    /// Name of the first choice.
    pub from: &'static str,
    /// Name of the second choice.
    pub to: &'static str,
    /// Values of both choices, without access keys.
    pub charsets: [String; 3],
    /// Name of the source text.
    pub source: &'static str,
    /// Name of the result.
    pub result: &'static str,
    /// Paste.
    pub paste: &'static str,
    /// Remove marks.
    pub remove_marks: &'static str,
    /// Capitals.
    pub upper: &'static str,
    /// Small letters.
    pub lower: &'static str,
    /// Copy the result.
    pub copy: &'static str,
    /// What gets lost.
    pub note: &'static str,
    /// Name and version of the product.
    pub version: String,
}

impl TextToolsLabels {
    /// The labels in `language`; `version`: of the product.
    pub fn new(language: UiLanguage, version: &str) -> Self {
        let t = |key| text(key, language);
        Self {
            title: t(TextKey::TextToolsTitle),
            from: t(TextKey::TextToolsFrom),
            to: t(TextKey::TextToolsTo),
            charsets: NAMES.map(|key| plain(t(key))),
            source: t(TextKey::TextToolsSource),
            result: t(TextKey::TextToolsResult),
            paste: t(TextKey::TextToolsPaste),
            remove_marks: t(TextKey::TextToolsRemoveMarks),
            upper: t(TextKey::TextToolsUpper),
            lower: t(TextKey::TextToolsLower),
            copy: t(TextKey::TextToolsCopy),
            note: t(TextKey::TextToolsNote),
            version: name_and_version(version),
        }
    }
}

/// What the window shows besides its labels.
#[derive(Clone, PartialEq, Eq)]
pub struct TextToolsView<'a> {
    /// Index in [`SOURCES`].
    pub from: usize,
    /// Index in [`TARGETS`].
    pub to: usize,
    /// Marks are removed.
    pub remove_marks: bool,
    /// Capitals only.
    pub upper: bool,
    /// Small letters only.
    pub lower: bool,
    /// The converted text.
    pub result: &'a str,
    /// Whether there is something to copy.
    pub can_copy: bool,
    /// What the user should know; may be empty.
    pub message: String,
}

impl fmt::Debug for TextToolsView<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TextToolsView")
            .field("from", &self.from)
            .field("to", &self.to)
            .finish_non_exhaustive()
    }
}

/// State of the window. Nothing of it is stored.
pub struct TextToolsForm {
    language: UiLanguage,
    source: String,
    guess: Guess,
    /// The user chose the character set of the source.
    is_chosen: bool,
    from: usize,
    to: usize,
    remove_marks: bool,
    case: Option<LetterChange>,
    /// `None`: too long.
    converted: Option<Converted>,
    /// About the clipboard, until something else happens.
    clipboard: Option<TextKey>,
}

impl fmt::Debug for TextToolsForm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TextToolsForm")
            .field("from", &self.from)
            .field("to", &self.to)
            .finish_non_exhaustive()
    }
}

fn problem(problem: ClipboardProblem) -> TextKey {
    match problem {
        ClipboardProblem::Busy => TextKey::TextToolsBusy,
        ClipboardProblem::NoText => TextKey::TextToolsNoText,
        ClipboardProblem::TooLong => TextKey::TextToolsTooLong,
    }
}

impl TextToolsForm {
    /// An empty window: anything → Unicode.
    pub fn new(language: UiLanguage) -> Self {
        Self {
            language,
            source: String::new(),
            guess: Guess::default(),
            is_chosen: false,
            from: 0,
            to: 0,
            remove_marks: false,
            case: None,
            converted: None,
            clipboard: None,
        }
    }

    /// Takes in what the user did; the result follows at once.
    pub fn used(&mut self, input: TextToolsInput) {
        self.clipboard = None;
        match input {
            TextToolsInput::NotPasted(why) => {
                self.clipboard = Some(problem(why));
                return;
            }
            TextToolsInput::Copied(result) => {
                self.clipboard = Some(result.map_or_else(problem, |()| TextKey::TextToolsCopied));
                return;
            }
            TextToolsInput::Edited(text) => self.source_is(text, false),
            TextToolsInput::Pasted(text) => self.source_is(text, true),
            TextToolsInput::From(index) if index < SOURCES.len() => {
                self.from = index;
                self.is_chosen = true;
            }
            TextToolsInput::To(index) if index < TARGETS.len() => self.to = index,
            TextToolsInput::From(_) | TextToolsInput::To(_) => return,
            TextToolsInput::RemoveMarks(on) => self.remove_marks = on,
            TextToolsInput::Upper(on) => self.case = on.then_some(LetterChange::Upper),
            TextToolsInput::Lower(on) => self.case = on.then_some(LetterChange::Lower),
        }
        self.convert();
    }

    /// The guess only chooses for the user, who can choose again.
    /// What the user chose stays until a pasted text is certainly something else; a guess the
    /// user has already corrected is not made again.
    fn source_is(&mut self, text: String, pasted: bool) {
        let before = std::mem::replace(&mut self.guess, guess(&text));
        self.source = text;
        if self.source.is_empty() {
            self.is_chosen = false;
        }
        let is_news = pasted && self.guess.is_certain && self.guess != before;
        if !self.is_chosen || is_news {
            self.is_chosen = false;
            let guessed = SOURCES.iter().position(|c| *c == self.guess.charset);
            self.from = guessed.unwrap_or_default();
        }
    }

    fn convert(&mut self) {
        let charsets = SOURCES.get(self.from).zip(TARGETS.get(self.to));
        self.converted = charsets.and_then(|(from, to)| {
            let changes = self.remove_marks.then_some(LetterChange::RemoveMarks);
            let changes: Vec<_> = changes.into_iter().chain(self.case).collect();
            let conversion = Conversion::new(*from, *to).with_changes(&changes);
            convert(&self.source, &conversion).ok()
        });
    }

    /// What the window shows now.
    pub fn view(&self) -> TextToolsView<'_> {
        let result = self.converted.as_ref().map_or("", |c| c.text.as_str());
        TextToolsView {
            from: self.from,
            to: self.to,
            remove_marks: self.remove_marks,
            upper: self.case == Some(LetterChange::Upper),
            lower: self.case == Some(LetterChange::Lower),
            result,
            can_copy: !result.is_empty(),
            message: self.message(),
        }
    }

    /// Name of a character set in a sentence.
    fn name(&self, index: usize) -> String {
        let key = NAMES.get(index).copied();
        plain(text(key.unwrap_or(TextKey::CharsetUnicode), self.language))
    }

    /// First what went wrong or what OKey assumed, then what the user needs for the result.
    fn message(&self) -> String {
        let t = |key| text(key, self.language).to_owned();
        if let Some(key) = self.clipboard {
            return t(key);
        }
        if self.source.is_empty() {
            return String::new();
        }
        let Some(converted) = &self.converted else {
            return t(TextKey::TextToolsTooLong);
        };
        let (from, to) = (SOURCES.get(self.from), TARGETS.get(self.to));
        let first = if converted.kept > 0 {
            Some(kept_characters(
                converted.kept,
                &self.name(self.to),
                self.language,
            ))
        } else if self.is_chosen {
            None
        } else if self.guess.is_certain {
            let is_old = self.guess.charset != SourceCharset::Unicode;
            is_old.then(|| guessed_charset(&self.name(self.from), self.language))
        } else {
            // Without accents it is the same text in every character set.
            (!self.source.is_ascii()).then(|| t(TextKey::TextToolsUnsure))
        };
        let font = match (from, to) {
            (_, Some(OutputCharset::Tcvn3)) => Some(TextKey::TextToolsToTcvn3),
            (_, Some(OutputCharset::VniWindows)) => Some(TextKey::TextToolsToVni),
            (Some(SourceCharset::Tcvn3), _) => Some(TextKey::TextToolsFromTcvn3),
            _ => None,
        };
        let parts: Vec<_> = first.into_iter().chain(font.map(t)).collect();
        parts.join(" ")
    }
}
