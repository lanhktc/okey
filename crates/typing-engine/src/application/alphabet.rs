//! Read-only access to the Vietnamese alphabet for `text-tools`: one table of letters for what
//! OKey types and what it converts (units/text-tools__typing-engine_integration.md). Typing
//! does not go through here.

use crate::domain::letter::Tone;
use crate::domain::normalize::compose_vietnamese;
use crate::domain::syllable::is_valid;
use crate::infrastructure::vietnamese::VIETNAMESE;

/// Every Vietnamese letter that is not plain ASCII: the small ones, then the capitals.
pub fn letters() -> impl Iterator<Item = char> {
    let cases = VIETNAMESE.precomposed.iter().zip(VIETNAMESE.stroke_d);
    cases.flat_map(|(rows, d)| {
        let vowels = rows.iter().flatten().copied();
        vowels.filter(|c| !c.is_ascii()).chain(std::iter::once(d))
    })
}

/// `text` with loose Vietnamese marks joined to their letters; everything else stays.
pub fn compose(text: &str) -> String {
    compose_vietnamese(text, &VIETNAMESE)
}

/// `c` without its marks (`ệ` → `e`, `Đ` → `D`); any other character stays.
pub fn without_marks(c: char) -> char {
    match VIETNAMESE.parse_char(c) {
        Some((letter, _)) if letter.upper => char::from(letter.base).to_ascii_uppercase(),
        Some((letter, _)) => char::from(letter.base),
        None => c,
    }
}

/// Whether `word` is one valid Vietnamese syllable, whatever its capitals and the place of its
/// tone.
pub fn is_syllable(word: &str) -> bool {
    let mut tone = Tone::Level;
    let mut spelling = Vec::new();
    for c in word.chars() {
        let Some((letter, own)) = VIETNAMESE.parse_char(c) else {
            return false;
        };
        if own != Tone::Level && std::mem::replace(&mut tone, own) != Tone::Level {
            return false;
        }
        spelling.push(letter.spelling());
    }
    is_valid(&spelling, tone, &VIETNAMESE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_are_all_there_once_small_ones_first() {
        let all: Vec<char> = letters().collect();
        assert_eq!(all.len(), 134);
        let (small, capitals) = all.split_at(67);
        assert!(small.iter().all(|c| c.is_lowercase()));
        let of_small = small.iter().flat_map(|c| c.to_uppercase());
        assert_eq!(of_small.collect::<Vec<_>>(), capitals);
    }

    #[test]
    fn marks_are_removed_and_joined() {
        let bare: String = "Đặng Quỳ ñ 1".chars().map(without_marks).collect();
        assert_eq!(bare, "Dang Quy ñ 1");
        assert_eq!(compose("Vie\u{323}\u{302}t"), "Việt");
    }

    #[test]
    fn syllables_are_told_from_other_words() {
        for word in ["việt", "ĐƯỜNG", "hòa", "hoà", "quýt", "giếng", "a"] {
            assert!(is_syllable(word), "{word}");
        }
        for word in ["", "đ", "été", "viẹ̣t", "việt1", "cáć", "càt"] {
            assert!(!is_syllable(word), "{word}");
        }
    }
}
