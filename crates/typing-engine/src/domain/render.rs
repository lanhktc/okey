//! `Renderer`: computes the displayed text of a word from its structure.
//!
//! Output is always precomposed Unicode with the case of each typed key.

use crate::domain::letter::Tone;
use crate::domain::options::ToneStyle;
use crate::domain::syllable::parse;
use crate::domain::tables::LanguageTables;
use crate::domain::tone::tone_position;
use crate::domain::word::{MAX_WORD_LEN, WordShape};

/// Renders `shape` into `out`; returns the number of characters written.
pub(crate) fn render(
    shape: &WordShape,
    style: ToneStyle,
    tables: &LanguageTables,
    out: &mut [char; MAX_WORD_LEN],
) -> usize {
    let mut spelling = ['\0'; MAX_WORD_LEN];
    let len = shape.spelling(&mut spelling);
    let s = spelling.get(..len).unwrap_or(&[]);
    let syl = parse(s, tables);
    let at = if shape.tone == Tone::Level {
        None
    } else {
        tone_position(s, &syl, style, tables)
    };
    for (i, (slot, letter)) in out.iter_mut().zip(shape.letters()).enumerate() {
        let tone = if Some(i) == at {
            shape.tone
        } else {
            Tone::Level
        };
        *slot = tables.render(*letter, tone);
    }
    len
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::letter::{Letter, Mark};
    use crate::infrastructure::vietnamese::VIETNAMESE;

    fn shape(spec: &[(u8, Mark, bool)], tone: Tone) -> WordShape {
        let mut s = WordShape::new();
        for &(base, mark, upper) in spec {
            s.push(Letter { base, mark, upper });
        }
        s.tone = tone;
        s
    }

    fn rendered(s: &WordShape, style: ToneStyle) -> String {
        let mut out = ['\0'; MAX_WORD_LEN];
        let n = render(s, style, &VIETNAMESE, &mut out);
        out[..n].iter().collect()
    }

    #[test]
    fn renders_tone_on_the_placed_vowel() {
        let tieng = shape(
            &[
                (b't', Mark::None, false),
                (b'i', Mark::None, false),
                (b'e', Mark::Circumflex, false),
                (b'n', Mark::None, false),
                (b'g', Mark::None, false),
            ],
            Tone::Acute,
        );
        assert_eq!(rendered(&tieng, ToneStyle::Old), "tiếng");
    }

    #[test]
    fn keeps_case_of_each_letter() {
        let s = shape(
            &[(b'd', Mark::Stroke, true), (b'a', Mark::None, true)],
            Tone::Dot,
        );
        assert_eq!(rendered(&s, ToneStyle::New), "ĐẠ");
    }

    #[test]
    fn level_tone_renders_plain_letters() {
        let s = shape(
            &[(b'b', Mark::None, false), (b'o', Mark::Horn, false)],
            Tone::Level,
        );
        assert_eq!(rendered(&s, ToneStyle::New), "bơ");
    }
}
