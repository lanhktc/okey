//! Syllable structure and the `SyllableValidator` domain service.
//!
//! Works on the lowercase spelling of a word (diacritics, no tone) and the syllable tone.

use crate::domain::letter::{Tone, base_of, is_unmarked, is_vowel_char};
use crate::domain::tables::{FrontRule, LanguageTables};

/// How the initial of a syllable was recognised.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InitialKind {
    /// An initial from the table (possibly empty) with its front-vowel rule.
    Plain(FrontRule),
    /// `gi` followed by another vowel (`gia`, `giữa`).
    Gi,
    /// `gi` whose `i` is also the nucleus (`gì`, `gìn`).
    GiShared,
    /// `qu` (`qua`, `quý`).
    Qu,
    /// The leading consonants are not an initial.
    Unknown,
}

/// Structure of a spelling: initial, vowel cluster and final.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Syllable {
    /// Kind of initial.
    pub kind: InitialKind,
    /// Index where the rhyme (vowel cluster + final) starts.
    pub rhyme_start: usize,
    /// Index just after the vowel cluster.
    pub cluster_end: usize,
    /// Total length.
    pub len: usize,
    /// No vowel appears after the final consonants.
    pub ordered: bool,
}

impl Syllable {
    /// Whether the syllable has a vowel cluster.
    pub fn has_cluster(&self) -> bool {
        self.cluster_end > self.rhyme_start
    }

    /// Whether a final consonant follows the cluster.
    pub fn has_final(&self) -> bool {
        self.cluster_end < self.len
    }
}

/// Splits a spelling into initial, vowel cluster and final.
pub(crate) fn parse(s: &[char], tables: &LanguageTables) -> Syllable {
    let lead = s.iter().take_while(|c| !is_vowel_char(**c)).count();
    let (kind, rhyme_start) = match (s.first(), s.get(1), s.get(2)) {
        (Some('q'), Some('u'), _) if lead == 1 => (InitialKind::Qu, 2),
        (Some('g'), Some('i'), next) if lead == 1 => {
            if next.is_some_and(|c| is_vowel_char(*c)) {
                (InitialKind::Gi, 2)
            } else {
                (InitialKind::GiShared, 1)
            }
        }
        _ => {
            let rule = tables.initial_rule(s.get(..lead).unwrap_or(&[]));
            (rule.map_or(InitialKind::Unknown, InitialKind::Plain), lead)
        }
    };
    let rest = s.get(rhyme_start..).unwrap_or(&[]);
    let cluster = rest.iter().take_while(|c| is_vowel_char(**c)).count();
    let cluster_end = rhyme_start + cluster;
    let ordered = s
        .get(cluster_end..)
        .unwrap_or(&[])
        .iter()
        .all(|c| !is_vowel_char(*c));
    Syllable {
        kind,
        rhyme_start,
        cluster_end,
        len: s.len(),
        ordered,
    }
}

/// Whether `s` (with `tone`) can still become a valid syllable by typing more keys.
pub(crate) fn is_valid_prefix(s: &[char], tone: Tone, tables: &LanguageTables) -> bool {
    if s.is_empty() {
        return true;
    }
    let syl = parse(s, tables);
    if !syl.has_cluster() {
        return match syl.kind {
            InitialKind::Qu => s.len() == 2,
            _ => tables
                .initials
                .iter()
                .any(|(init, _)| starts_with_str(init, s)),
        };
    }
    if !syl.ordered || !initial_fits(s, &syl) {
        return false;
    }
    let rhyme = s.get(syl.rhyme_start..).unwrap_or(&[]);
    if is_stop_final(s, &syl, tables) && tone != Tone::Level && !tone.allowed_with_stop_final() {
        return false;
    }
    rhyme_candidates(&syl, tables).any(|r| lenient_prefix(rhyme, r))
}

/// Whether `s` with `tone` is a complete, valid Vietnamese syllable.
pub(crate) fn is_valid(s: &[char], tone: Tone, tables: &LanguageTables) -> bool {
    let syl = parse(s, tables);
    if !syl.has_cluster() || !syl.ordered || !initial_fits(s, &syl) {
        return false;
    }
    if is_stop_final(s, &syl, tables) && !tone.allowed_with_stop_final() {
        return false;
    }
    let rhyme = s.get(syl.rhyme_start..).unwrap_or(&[]);
    rhyme_candidates(&syl, tables).any(|r| eq_str(rhyme, r))
}

/// Rhyme spellings acceptable after the initial: `gi`/`qu` may absorb the leading `i`/`u`
/// of a rhyme (`giếng` = gi + iêng, `quýt` = qu + uyt).
fn rhyme_candidates<'t>(
    syl: &Syllable,
    tables: &'t LanguageTables,
) -> impl Iterator<Item = &'t str> + 't {
    let absorbed = match syl.kind {
        InitialKind::Gi => Some('i'),
        InitialKind::Qu => Some('u'),
        _ => None,
    };
    tables.rhymes.iter().flat_map(move |r| {
        let stripped = absorbed.and_then(|c| r.strip_prefix(c));
        std::iter::once(*r).chain(stripped)
    })
}

/// Front-vowel constraints of the initial and the `y…` rhymes.
fn initial_fits(s: &[char], syl: &Syllable) -> bool {
    let Some(first) = s.get(syl.rhyme_start).map(|c| base_of(*c)) else {
        return false;
    };
    let front = matches!(first, 'i' | 'e' | 'y');
    let ok = match syl.kind {
        InitialKind::Plain(FrontRule::Any) => true,
        InitialKind::Plain(FrontRule::FrontOnly) => front,
        InitialKind::Plain(FrontRule::NotFront) => !front,
        InitialKind::Gi | InitialKind::GiShared => true,
        InitialKind::Qu => first != 'u',
        InitialKind::Unknown => false,
    };
    // WHY: `yêu`, `yên`… only stand without an initial or after `qu` (`quyên`).
    let y_rhyme = first == 'y' && syl.has_final_or_longer_cluster();
    let y_ok = !y_rhyme || syl.rhyme_start == 0 || syl.kind == InitialKind::Qu;
    ok && y_ok
}

impl Syllable {
    fn has_final_or_longer_cluster(&self) -> bool {
        self.len > self.rhyme_start + 1
    }
}

/// Whether the final consonant is a stop (`c ch p t`).
fn is_stop_final(s: &[char], syl: &Syllable, tables: &LanguageTables) -> bool {
    let fin = s.get(syl.cluster_end..).unwrap_or(&[]);
    !fin.is_empty() && tables.stop_finals.iter().any(|f| eq_str(fin, f))
}

/// `x` is a prefix of `r`, where an unmarked vowel in `x` also matches its marked forms
/// (a diacritic can still be typed later: `tien` → `tiên`).
fn lenient_prefix(x: &[char], r: &str) -> bool {
    let mut rc = r.chars();
    x.iter().all(|&xc| {
        rc.next()
            .is_some_and(|c| c == xc || (is_unmarked(xc) && base_of(c) == xc))
    })
}

/// Character slice equals string.
pub(crate) fn eq_str(a: &[char], s: &str) -> bool {
    a.iter().copied().eq(s.chars())
}

/// String starts with the character slice.
fn starts_with_str(s: &str, prefix: &[char]) -> bool {
    let mut chars = s.chars();
    prefix.iter().all(|&p| chars.next() == Some(p))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::vietnamese::VIETNAMESE;

    fn chars(s: &str) -> Vec<char> {
        s.chars().collect()
    }

    fn valid(s: &str, tone: Tone) -> bool {
        is_valid(&chars(s), tone, &VIETNAMESE)
    }

    fn prefix(s: &str, tone: Tone) -> bool {
        is_valid_prefix(&chars(s), tone, &VIETNAMESE)
    }

    #[test]
    fn parses_plain_initial_cluster_and_final() {
        let syl = parse(&chars("nghiêng"), &VIETNAMESE);
        assert_eq!(syl.rhyme_start, 3);
        assert_eq!(syl.cluster_end, 5);
        assert!(syl.has_final() && syl.ordered);
        assert!(matches!(syl.kind, InitialKind::Plain(FrontRule::FrontOnly)));
    }

    #[test]
    fn parses_gi_and_qu_initials() {
        assert_eq!(parse(&chars("giưa"), &VIETNAMESE).kind, InitialKind::Gi);
        let shared = parse(&chars("gin"), &VIETNAMESE);
        assert_eq!(shared.kind, InitialKind::GiShared);
        assert_eq!((shared.rhyme_start, shared.cluster_end), (1, 2));
        assert_eq!(parse(&chars("quy"), &VIETNAMESE).kind, InitialKind::Qu);
        assert_eq!(parse(&chars("tl"), &VIETNAMESE).kind, InitialKind::Unknown);
    }

    #[test]
    fn accepts_common_valid_syllables() {
        for (s, tone) in [
            ("tiêng", Tone::Acute),
            ("viêt", Tone::Dot),
            ("hoa", Tone::Grave),
            ("thuy", Tone::Acute),
            ("gia", Tone::Grave),
            ("giưa", Tone::Tilde),
            ("qua", Tone::Acute),
            ("quyên", Tone::Level),
            ("giêng", Tone::Level),
            ("gi", Tone::Grave),
            ("yêu", Tone::Level),
            ("người", Tone::Grave),
            ("khuya", Tone::Level),
            ("kiêm", Tone::Acute),
            ("đươc", Tone::Dot),
            ("quyt", Tone::Acute),
        ] {
            let spelled = s.replace("người", "ngươi");
            assert!(valid(&spelled, tone), "{spelled} {tone:?} should be valid");
        }
    }

    #[test]
    fn rejects_invalid_syllables() {
        for (s, tone) in [
            ("text", Tone::Level),
            ("tet", Tone::Tilde),
            ("tac", Tone::Grave),
            ("tet", Tone::Level),
            ("ka", Tone::Acute),
            ("ge", Tone::Level),
            ("ci", Tone::Level),
            ("tieng", Tone::Acute),
            ("tyên", Tone::Level),
            ("quu", Tone::Level),
            ("vn", Tone::Level),
            ("bana", Tone::Level),
            ("fa", Tone::Level),
        ] {
            assert!(!valid(s, tone), "{s} {tone:?} should be invalid");
        }
    }

    #[test]
    fn ghe_with_front_vowel_is_valid() {
        assert!(valid("ghe", Tone::Level));
        assert!(valid("nghe", Tone::Level));
    }

    #[test]
    fn prefix_accepts_incomplete_words_that_can_still_grow() {
        for s in [
            "", "ng", "ngh", "q", "qu", "tie", "tien", "tiê", "vie", "hoa", "gi", "uo",
        ] {
            assert!(prefix(s, Tone::Level), "{s} should be a valid prefix");
        }
        assert!(prefix("tiê", Tone::Acute));
    }

    #[test]
    fn prefix_rejects_words_that_cannot_be_vietnamese() {
        for s in [
            "vn", "cl", "qa", "qun", "bana", "kas", "tapx", "f", "z", "tl",
        ] {
            assert!(!prefix(s, Tone::Level), "{s} should not be a valid prefix");
        }
        assert!(!prefix("tac", Tone::Grave));
        assert!(prefix("tac", Tone::Level));
    }
}
