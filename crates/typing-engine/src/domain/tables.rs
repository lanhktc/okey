//! Shape of the constant language tables the domain services read.
//!
//! The domain only declares the data structure; the constant instance lives in the
//! infrastructure layer, so the services stay generic
//! table readers.

use crate::domain::letter::{Letter, Tone};

/// Constraint an initial consonant puts on the first vowel of the rhyme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FrontRule {
    /// Any vowel may follow.
    Any,
    /// Only front vowels (`i e ê y`) may follow (`k gh ngh`).
    FrontOnly,
    /// Front vowels may not follow (`c g ng`).
    NotFront,
}

/// Constant orthography and rendering data for Vietnamese.
#[derive(Debug)]
pub(crate) struct LanguageTables {
    /// Precomposed characters indexed by `[upper][vowel row][tone]`.
    pub precomposed: [[[char; 6]; 12]; 2],
    /// `đ` and `Đ`.
    pub stroke_d: [char; 2],
    /// Valid initial consonants (lowercase spelling) and their front-vowel constraint.
    pub initials: &'static [(&'static str, FrontRule)],
    /// Valid rhymes (lowercase spelling, without tone).
    pub rhymes: &'static [&'static str],
    /// Medial + nucleus pairs whose tone position depends on the tone placement style.
    pub style_dependent_pairs: &'static [&'static str],
    /// Final consonants that only allow acute or dot tone.
    pub stop_finals: &'static [&'static str],
    /// Abbreviations ending in a dot after which no capitalization happens (lowercase).
    pub abbreviations: &'static [&'static str],
    /// Characters that end a word.
    pub word_boundaries: &'static [char],
    /// Characters that end a sentence.
    pub sentence_terminals: &'static [char],
    /// Closing punctuation that may follow a sentence terminal.
    pub closing_punctuation: &'static [char],
    /// Opening punctuation that keeps the sentence-start state.
    pub transparent_openers: &'static [char],
    /// Characters that make a token look like a web/e-mail address.
    pub address_markers: &'static [char],
}

impl LanguageTables {
    /// Renders one letter with an optional tone into a precomposed character.
    pub fn render(&self, letter: Letter, tone: Tone) -> char {
        let case = usize::from(letter.upper);
        if let Some(row) = letter.vowel_row() {
            return self
                .precomposed
                .get(case)
                .and_then(|rows| rows.get(row))
                .and_then(|tones| tones.get(tone.index()))
                .copied()
                .unwrap_or(char::REPLACEMENT_CHARACTER);
        }
        if letter.spelling() == 'đ' {
            return self.stroke_d.get(case).copied().unwrap_or('đ');
        }
        let c = char::from(letter.base);
        if letter.upper {
            c.to_ascii_uppercase()
        } else {
            c
        }
    }

    /// Inverse of [`Self::render`] for one character: letter and tone it encodes.
    ///
    /// Returns `None` for characters that are not Vietnamese letters.
    pub fn parse_char(&self, c: char) -> Option<(Letter, Tone)> {
        if c.is_ascii_alphabetic() {
            let byte = u8::try_from(c).ok()?;
            return Some((Letter::plain(byte, c.is_ascii_uppercase()), Tone::Level));
        }
        if let Some(case) = self.stroke_d.iter().position(|&d| d == c) {
            return Some((
                Letter {
                    base: b'd',
                    mark: crate::domain::letter::Mark::Stroke,
                    upper: case == 1,
                },
                Tone::Level,
            ));
        }
        for (case, rows) in self.precomposed.iter().enumerate() {
            for (row, tones) in rows.iter().enumerate() {
                if let Some(t) = tones.iter().position(|&x| x == c) {
                    let (base, mark) = crate::domain::letter::row_letter(row)?;
                    let tone = Tone::ALL.get(t).copied()?;
                    return Some((
                        Letter {
                            base,
                            mark,
                            upper: case == 1,
                        },
                        tone,
                    ));
                }
            }
        }
        None
    }

    /// Whether `c` ends a word.
    pub fn is_boundary(&self, c: char) -> bool {
        c.is_whitespace() || self.word_boundaries.contains(&c)
    }

    /// Front-vowel rule of an initial, `None` when the spelling is not an initial.
    pub fn initial_rule(&self, spelling: &[char]) -> Option<FrontRule> {
        self.initials
            .iter()
            .find(|(s, _)| s.chars().eq(spelling.iter().copied()))
            .map(|(_, rule)| *rule)
    }
}
