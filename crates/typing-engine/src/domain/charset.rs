//! Legacy character sets: which characters stand for a Vietnamese letter in an application that
//! uses a TCVN3 or VNI Windows font.
//!
//! Such a font shows a letter for the *number* of a character, so the engine sends the Unicode
//! characters with the numbers of the character set. Everything before this last step works
//! with precomposed Unicode.
//!
//! Sources: TCVN 5712 for TCVN3; "VNI Character Sets",
//! <https://vietunicode.sourceforge.net/charset/vni.html>, for VNI Windows. No table is taken
//! from another input-method engine.

use crate::domain::options::OutputCharset;

/// Small letters of TCVN3; the codes are in [`TCVN3_CODES`] at the same place.
const TCVN3: &str = "ăâêôơưđàảãáạằẳẵắặầẩẫấậèẻẽéẹềểễếệìỉĩíịòỏõóọồổỗốộờởỡớợùủũúụừửữứựỳỷỹýỵ";
const TCVN3_CODES: [u8; 67] = *b"\xA8\xA9\xAA\xAB\xAC\xAD\xAE\
    \xB5\xB6\xB7\xB8\xB9\xBB\xBC\xBD\xBE\xC6\xC7\xC8\xC9\xCA\xCB\
    \xCC\xCE\xCF\xD0\xD1\xD2\xD3\xD4\xD5\xD6\
    \xD7\xD8\xDC\xDD\xDE\
    \xDF\xE1\xE2\xE3\xE4\xE5\xE6\xE7\xE8\xE9\xEA\xEB\xEC\xED\xEE\
    \xEF\xF1\xF2\xF3\xF4\xF5\xF6\xF7\xF8\xF9\
    \xFA\xFB\xFC\xFD\xFE";
/// The only capitals TCVN3 has, from 0xA1 on.
const TCVN3_CAPITALS: &str = "ĂÂÊÔƠƯĐ";
const TCVN3_FIRST_CAPITAL: u8 = 0xA1;

/// Letters of VNI Windows made of a first character and a mark: first character, letters, the
/// mark of each letter.
///
/// `ỵ` is an open point: the numbers of the source say two characters like here, its sample
/// character says 0xEE alone. To be settled with a real font.
const VNI_PAIRS: [(u8, &str, &[u8]); 7] = [
    (
        b'a',
        "áàảãạâấầẩẫậăắằẳẵặ",
        b"\xF9\xF8\xFB\xF5\xEF\xE2\xE1\xE0\xE5\xE3\xE4\xEA\xE9\xE8\xFA\xFC\xEB",
    ),
    (b'e', "éèẻẽẹêếềểễệ", VNI_TONES_AND_CIRCUMFLEX),
    (b'o', "óòỏõọôốồổỗộ", VNI_TONES_AND_CIRCUMFLEX),
    (0xF4, "ớờởỡợ", VNI_TONES),
    (b'u', "úùủũụ", VNI_TONES),
    (0xF6, "ứừửữự", VNI_TONES),
    (b'y', "ýỳỷỹỵ", VNI_TONES),
];
const VNI_TONES: &[u8] = b"\xF9\xF8\xFB\xF5\xEF";
const VNI_TONES_AND_CIRCUMFLEX: &[u8] = b"\xF9\xF8\xFB\xF5\xEF\xE2\xE1\xE0\xE5\xE3\xE4";
/// Letters of VNI Windows that are one character.
const VNI_SINGLES: &str = "ơưđíìỉĩị";
const VNI_SINGLE_CODES: [u8; 8] = *b"\xF4\xF6\xF1\xED\xEC\xE6\xF3\xF2";

/// A letter as the application gets it: one character, sometimes two.
pub(crate) type Encoded = (char, Option<char>);

impl OutputCharset {
    /// The characters that stand for the letter `c` in this character set, one or two; `None`
    /// when the set does not have `c`. Read-only access for `text-tools`, so that typed and
    /// converted text always have the same codes.
    pub fn code_of(self, c: char) -> Option<(char, Option<char>)> {
        if c.is_ascii() {
            return None;
        }
        let (first, second) = match self {
            Self::UnicodePrecomposed => None,
            Self::Tcvn3 => tcvn3(c).map(|code| (code, None)),
            Self::VniWindows => vni(c),
        }?;
        Some((char::from(first), second.map(char::from)))
    }

    /// `c` in this character set. A character that is not in the set stays as it is.
    pub(crate) fn encode(self, c: char) -> Encoded {
        self.code_of(c).unwrap_or((c, None))
    }

    /// Number of characters the application holds for `text`.
    pub(crate) fn width(self, text: &[char]) -> usize {
        let pairs = text.iter().filter(|c| self.encode(**c).1.is_some());
        text.len() + pairs.count()
    }
}

/// The value at the place where `c` is in `letters`.
fn at_same_place(letters: &str, values: &[u8], c: char) -> Option<u8> {
    letters
        .chars()
        .zip(values)
        .find_map(|(letter, value)| (letter == c).then_some(*value))
}

/// The small letter of `c`; Vietnamese letters have exactly one.
fn small(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

fn tcvn3(c: char) -> Option<u8> {
    let capitals = TCVN3_CAPITALS.chars().zip(TCVN3_FIRST_CAPITAL..);
    let capital = capitals
        .into_iter()
        .find_map(|(letter, code)| (letter == c).then_some(code));
    // Capitals with a tone have no code: that of the small letter, for a font of capitals.
    capital.or_else(|| at_same_place(TCVN3, &TCVN3_CODES, small(c)))
}

fn vni(c: char) -> Option<(u8, Option<u8>)> {
    let letter = small(c);
    let single = at_same_place(VNI_SINGLES, &VNI_SINGLE_CODES, letter).map(|code| (code, None));
    let (first, second) = single.or_else(|| {
        VNI_PAIRS.iter().find_map(|(first, letters, marks)| {
            at_same_place(letters, marks, letter).map(|mark| (*first, Some(mark)))
        })
    })?;
    // Capitals stand 0x20 before the small ones, the marks included.
    let shift = if letter == c { 0 } else { 0x20 };
    Some((first - shift, second.map(|mark| mark - shift)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_and_codes_have_the_same_length() {
        assert_eq!(TCVN3.chars().count(), TCVN3_CODES.len());
        assert_eq!(VNI_SINGLES.chars().count(), VNI_SINGLE_CODES.len());
        for (_, letters, marks) in VNI_PAIRS {
            assert_eq!(letters.chars().count(), marks.len(), "{letters}");
        }
    }

    #[test]
    fn unicode_and_unknown_characters_stay_as_they_are() {
        assert_eq!(OutputCharset::UnicodePrecomposed.encode('ấ'), ('ấ', None));
        for charset in [OutputCharset::Tcvn3, OutputCharset::VniWindows] {
            for c in ['a', ' ', '€', 'ñ', 'ß', '😀'] {
                assert_eq!(charset.encode(c), (c, None));
            }
        }
    }

    #[test]
    fn capitals_of_vni_windows_change_both_characters() {
        let vni = OutputCharset::VniWindows;
        assert_eq!(vni.encode('ấ'), ('a', Some('\u{E1}')));
        assert_eq!(vni.encode('Ấ'), ('A', Some('\u{C1}')));
        assert_eq!(vni.encode('Ợ'), ('\u{D4}', Some('\u{CF}')));
        assert_eq!(vni.encode('Đ'), ('\u{D1}', None));
    }

    #[test]
    fn width_counts_the_characters_of_the_application() {
        let text = ['đ', 'ư', 'ợ', 'c'];
        assert_eq!(OutputCharset::UnicodePrecomposed.width(&text), 4);
        assert_eq!(OutputCharset::Tcvn3.width(&text), 4);
        assert_eq!(OutputCharset::VniWindows.width(&text), 5);
    }
}
