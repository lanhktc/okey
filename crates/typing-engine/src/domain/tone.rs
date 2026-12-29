//! `TonePlacer` domain service: which vowel carries the tone mark.

use crate::domain::letter::is_unmarked;
use crate::domain::options::ToneStyle;
use crate::domain::syllable::{Syllable, eq_str};
use crate::domain::tables::LanguageTables;

/// Index (in the spelling) of the vowel that carries the tone, `None` without vowel.
pub(crate) fn tone_position(
    s: &[char],
    syl: &Syllable,
    style: ToneStyle,
    tables: &LanguageTables,
) -> Option<usize> {
    let start = syl.rhyme_start;
    let cluster = s.get(start..syl.cluster_end).filter(|c| !c.is_empty())?;
    // WHY: a vowel with a diacritic always carries the tone; in `ươ` the second one does.
    if let Some(k) = cluster.iter().rposition(|c| !is_unmarked(*c)) {
        return Some(start + k);
    }
    let offset = match cluster.len() {
        1 => 0,
        2 if syl.has_final() => 1,
        2 if tables
            .style_dependent_pairs
            .iter()
            .any(|p| eq_str(cluster, p)) =>
        {
            match style {
                ToneStyle::Old => 0,
                ToneStyle::New => 1,
            }
        }
        2 | 3 => usize::from(cluster.len() == 3),
        n if syl.has_final() => n - 1,
        _ => 1,
    };
    Some(start + offset)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::syllable::parse;
    use crate::infrastructure::vietnamese::VIETNAMESE;

    fn pos(word: &str, style: ToneStyle) -> Option<usize> {
        let s: Vec<char> = word.chars().collect();
        let syl = parse(&s, &VIETNAMESE);
        tone_position(&s, &syl, style, &VIETNAMESE)
    }

    #[test]
    fn marked_vowel_takes_the_tone() {
        assert_eq!(pos("tiêng", ToneStyle::Old), Some(2));
        assert_eq!(pos("ngươi", ToneStyle::Old), Some(3));
        assert_eq!(pos("mưa", ToneStyle::New), Some(1));
        assert_eq!(pos("tuân", ToneStyle::Old), Some(2));
    }

    #[test]
    fn open_diphthongs_take_tone_on_first_vowel() {
        assert_eq!(pos("mia", ToneStyle::New), Some(1));
        assert_eq!(pos("mua", ToneStyle::New), Some(1));
        assert_eq!(pos("hai", ToneStyle::New), Some(1));
    }

    #[test]
    fn medial_pairs_follow_the_style_without_final() {
        assert_eq!(pos("hoa", ToneStyle::Old), Some(1));
        assert_eq!(pos("hoa", ToneStyle::New), Some(2));
        assert_eq!(pos("thuy", ToneStyle::Old), Some(2));
        assert_eq!(pos("thuy", ToneStyle::New), Some(3));
        assert_eq!(pos("hoe", ToneStyle::New), Some(2));
    }

    #[test]
    fn final_consonant_moves_tone_to_second_vowel() {
        assert_eq!(pos("hoan", ToneStyle::Old), Some(2));
        assert_eq!(pos("toan", ToneStyle::New), Some(2));
    }

    #[test]
    fn gi_and_qu_do_not_carry_the_tone() {
        assert_eq!(pos("gia", ToneStyle::Old), Some(2));
        assert_eq!(pos("qua", ToneStyle::Old), Some(2));
        assert_eq!(pos("gi", ToneStyle::Old), Some(1));
        assert_eq!(pos("gin", ToneStyle::Old), Some(1));
    }

    #[test]
    fn three_vowels_take_tone_in_the_middle() {
        assert_eq!(pos("hoai", ToneStyle::Old), Some(2));
        assert_eq!(pos("khuyu", ToneStyle::Old), Some(3));
    }

    #[test]
    fn unusual_clusters_still_get_a_position() {
        assert_eq!(pos("aiai", ToneStyle::Old), Some(1));
        assert_eq!(pos("aiain", ToneStyle::Old), Some(3));
        assert_eq!(pos("ng", ToneStyle::Old), None);
    }
}
