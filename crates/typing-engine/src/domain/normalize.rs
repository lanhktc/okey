//! Vietnamese NFC composition without a Unicode database.
//!
//! Composes a base letter followed by combining Vietnamese diacritics (in any order) into
//! the precomposed character of the language tables. Other
//! characters are copied unchanged. Used when building macro tables.

use crate::domain::letter::{Mark, Tone};
use crate::domain::tables::LanguageTables;

/// Combining diacritic → mark or tone.
fn combining(c: char) -> Option<Result<Mark, Tone>> {
    let value = match c {
        '\u{0302}' => Ok(Mark::Circumflex),
        '\u{0306}' => Ok(Mark::Breve),
        '\u{031B}' => Ok(Mark::Horn),
        '\u{0301}' => Err(Tone::Acute),
        '\u{0300}' => Err(Tone::Grave),
        '\u{0309}' => Err(Tone::Hook),
        '\u{0303}' => Err(Tone::Tilde),
        '\u{0323}' => Err(Tone::Dot),
        _ => return None,
    };
    Some(value)
}

/// Returns `input` with Vietnamese letters composed to precomposed form.
pub(crate) fn compose_vietnamese(input: &str, tables: &LanguageTables) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        let Some((mut letter, mut tone)) = tables.parse_char(c) else {
            out.push(c);
            continue;
        };
        let mut pending = String::new();
        let mut composable = true;
        while let Some(&next) = chars.peek() {
            let Some(diacritic) = combining(next) else {
                break;
            };
            chars.next();
            pending.push(next);
            match diacritic {
                Ok(mark) if letter.mark == Mark::None && mark.fits(letter.base) => {
                    letter.mark = mark
                }
                Err(t) if tone == Tone::Level && letter.vowel_row().is_some() => tone = t,
                _ => composable = false,
            }
        }
        if composable {
            out.push(tables.render(letter, tone));
        } else {
            out.push(c);
            out.push_str(&pending);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::vietnamese::VIETNAMESE;

    #[test]
    fn composes_decomposed_vietnamese() {
        assert_eq!(
            compose_vietnamese("Vie\u{0302}\u{0323}t Nam", &VIETNAMESE),
            "Việt Nam"
        );
        assert_eq!(compose_vietnamese("a\u{0323}\u{0302}", &VIETNAMESE), "ậ");
        assert_eq!(compose_vietnamese("o\u{031B}\u{0300}", &VIETNAMESE), "ờ");
        assert_eq!(compose_vietnamese("\u{00E2}\u{0301}", &VIETNAMESE), "ấ");
    }

    #[test]
    fn leaves_other_text_unchanged() {
        assert_eq!(compose_vietnamese("abc 123 ñ", &VIETNAMESE), "abc 123 ñ");
        assert_eq!(compose_vietnamese("b\u{0301}", &VIETNAMESE), "b\u{0301}");
        assert_eq!(
            compose_vietnamese("a\u{0301}\u{0300}", &VIETNAMESE),
            "a\u{0301}\u{0300}"
        );
        assert_eq!(compose_vietnamese("\u{0301}x", &VIETNAMESE), "\u{0301}x");
    }
}
