//! `CharsetGuesser`: which character set a text is written in. It only suggests; the text is
//! never touched.
//!
//! Each accented word is read in every character set: in the right one nearly all of them are
//! Vietnamese syllables, in the others nearly none.

use typing_engine::application::alphabet::{is_syllable, without_marks};

use crate::read::{Reader, SourceCharset, is_code};

/// A guess.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Guess {
    /// The character set; Unicode when it is not certain.
    pub charset: SourceCharset,
    /// Whether the text says enough.
    pub is_certain: bool,
}

/// Accented characters looked at: enough to be sure, and as fast for a book as for a page.
const MOST_ACCENTED: usize = 4_096;

const CANDIDATES: [SourceCharset; 3] = [
    // First: what reads as well in both is Unicode.
    SourceCharset::Unicode,
    SourceCharset::Tcvn3,
    SourceCharset::VniWindows,
];

/// What the words look like when read in one character set.
#[derive(Default)]
struct Score {
    syllables: usize,
    others: usize,
    first: Option<String>,
    /// Two different syllables were seen: a sign such as `µ`, repeated, says nothing.
    differs: bool,
}

/// How a word reads.
#[derive(PartialEq, Eq)]
enum Reading {
    Syllable,
    Other,
    /// Without accents.
    Nothing,
}

fn reading(word: &str) -> Reading {
    let is_letter = |c: char| c.is_ascii_alphabetic() || without_marks(c) != c;
    // A code of the legacy character sets that is no letter in Unicode: a wrong reading.
    if word.contains(|c| is_code(c) && !is_letter(c)) {
        return Reading::Other;
    }
    if !word.contains(|c| without_marks(c) != c) {
        return Reading::Nothing;
    }
    let mut parts = word.split(|c| !is_letter(c)).filter(|p| !p.is_empty());
    if parts.all(is_syllable) {
        Reading::Syllable
    } else {
        Reading::Other
    }
}

impl Score {
    /// Takes in a word as it reads; `None`: it does not.
    fn add(&mut self, word: Option<String>) {
        let Some(word) = word else {
            self.others += 1;
            return;
        };
        match reading(&word) {
            Reading::Nothing => {}
            Reading::Other => self.others += 1,
            Reading::Syllable => {
                self.syllables += 1;
                match &self.first {
                    None => self.first = Some(word),
                    Some(first) => self.differs |= *first != word,
                }
            }
        }
    }

    fn is_convincing(&self) -> bool {
        self.differs && self.syllables > 2 * self.others
    }
}

/// Guesses the character set of `text`.
pub fn guess(text: &str) -> Guess {
    let mut scores = CANDIDATES.map(|c| (c, Reader::new(c), Score::default()));
    let mut seen = 0;
    // Every code of the legacy character sets is outside of ASCII, so words end at the same
    // places in all of them.
    let words =
        text.split(|c: char| c.is_whitespace() || (c.is_ascii() && !c.is_ascii_alphabetic()));
    // WHY a plain letter too: signs such as `·`, `§` and `×` stand alone, and their numbers are
    // codes of letters in the legacy character sets. Few words have accented letters only.
    let is_told = |w: &&str| !w.is_ascii() && w.contains(|c: char| c.is_ascii_alphabetic());
    for word in words.filter(is_told) {
        for (_, reader, score) in &mut scores {
            score.add(reader.read_exactly(word));
        }
        seen += word.chars().filter(|c| !c.is_ascii()).count();
        if seen >= MOST_ACCENTED {
            break;
        }
    }
    let mut best = Guess::default();
    let mut most = 0;
    for (charset, _, score) in &scores {
        if score.is_convincing() && score.syllables > most {
            most = score.syllables;
            best = Guess {
                charset: *charset,
                is_certain: true,
            };
        }
    }
    best
}
