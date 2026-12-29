//! Constant Vietnamese language tables.
//!
//! Sources: public Vietnamese orthography (initials,
//! rhymes, tone rules, abbreviations) and the Unicode precomposed Latin letters. No table is
//! taken from another input-method engine. Assumption: whitespace and
//! `. , ; : ! ? " ' ( ) [ ] { } < > / \ - _` end a word; digits do not (VNI needs them).

use crate::domain::tables::{FrontRule, LanguageTables};

/// Vietnamese tables used by every session.
pub(crate) static VIETNAMESE: LanguageTables = LanguageTables {
    precomposed: [
        [
            ['a', 'á', 'à', 'ả', 'ã', 'ạ'],
            ['ă', 'ắ', 'ằ', 'ẳ', 'ẵ', 'ặ'],
            ['â', 'ấ', 'ầ', 'ẩ', 'ẫ', 'ậ'],
            ['e', 'é', 'è', 'ẻ', 'ẽ', 'ẹ'],
            ['ê', 'ế', 'ề', 'ể', 'ễ', 'ệ'],
            ['i', 'í', 'ì', 'ỉ', 'ĩ', 'ị'],
            ['o', 'ó', 'ò', 'ỏ', 'õ', 'ọ'],
            ['ô', 'ố', 'ồ', 'ổ', 'ỗ', 'ộ'],
            ['ơ', 'ớ', 'ờ', 'ở', 'ỡ', 'ợ'],
            ['u', 'ú', 'ù', 'ủ', 'ũ', 'ụ'],
            ['ư', 'ứ', 'ừ', 'ử', 'ữ', 'ự'],
            ['y', 'ý', 'ỳ', 'ỷ', 'ỹ', 'ỵ'],
        ],
        [
            ['A', 'Á', 'À', 'Ả', 'Ã', 'Ạ'],
            ['Ă', 'Ắ', 'Ằ', 'Ẳ', 'Ẵ', 'Ặ'],
            ['Â', 'Ấ', 'Ầ', 'Ẩ', 'Ẫ', 'Ậ'],
            ['E', 'É', 'È', 'Ẻ', 'Ẽ', 'Ẹ'],
            ['Ê', 'Ế', 'Ề', 'Ể', 'Ễ', 'Ệ'],
            ['I', 'Í', 'Ì', 'Ỉ', 'Ĩ', 'Ị'],
            ['O', 'Ó', 'Ò', 'Ỏ', 'Õ', 'Ọ'],
            ['Ô', 'Ố', 'Ồ', 'Ổ', 'Ỗ', 'Ộ'],
            ['Ơ', 'Ớ', 'Ờ', 'Ở', 'Ỡ', 'Ợ'],
            ['U', 'Ú', 'Ù', 'Ủ', 'Ũ', 'Ụ'],
            ['Ư', 'Ứ', 'Ừ', 'Ử', 'Ữ', 'Ự'],
            ['Y', 'Ý', 'Ỳ', 'Ỷ', 'Ỹ', 'Ỵ'],
        ],
    ],
    stroke_d: ['đ', 'Đ'],
    initials: &[
        ("", FrontRule::Any),
        ("b", FrontRule::Any),
        ("c", FrontRule::NotFront),
        ("ch", FrontRule::Any),
        ("d", FrontRule::Any),
        ("đ", FrontRule::Any),
        ("g", FrontRule::NotFront),
        ("gh", FrontRule::FrontOnly),
        ("gi", FrontRule::Any),
        ("h", FrontRule::Any),
        ("k", FrontRule::FrontOnly),
        ("kh", FrontRule::Any),
        ("l", FrontRule::Any),
        ("m", FrontRule::Any),
        ("n", FrontRule::Any),
        ("ng", FrontRule::NotFront),
        ("ngh", FrontRule::FrontOnly),
        ("nh", FrontRule::Any),
        ("p", FrontRule::Any),
        ("ph", FrontRule::Any),
        ("qu", FrontRule::Any),
        ("r", FrontRule::Any),
        ("s", FrontRule::Any),
        ("t", FrontRule::Any),
        ("th", FrontRule::Any),
        ("tr", FrontRule::Any),
        ("v", FrontRule::Any),
        ("x", FrontRule::Any),
    ],
    rhymes: RHYMES,
    style_dependent_pairs: &["oa", "oe", "uy"],
    stop_finals: &["c", "ch", "p", "t"],
    abbreviations: &[
        "v.v.", "tp.", "tt.", "ts.", "ths.", "pgs.", "gs.", "bs.", "ks.", "ls.", "st.", "q.", "p.",
        "vd.", "tr.", "mr.", "mrs.", "ms.", "dr.", "e.g.", "i.e.", "etc.",
    ],
    word_boundaries: &[
        '.', ',', ';', ':', '!', '?', '"', '\'', '(', ')', '[', ']', '{', '}', '<', '>', '/', '\\',
        '-', '_',
    ],
    sentence_terminals: &['.', '!', '?'],
    closing_punctuation: &['"', '\'', ')', ']', '}', '>'],
    transparent_openers: &['"', '\'', '(', '[', '{', '<'],
    address_markers: &['@', '/', '\\', ':'],
};

/// Valid rhymes (vần), lowercase, without tone — from public Vietnamese orthography.
#[rustfmt::skip]
const RHYMES: &[&str] = &[
    // a ă â
    "a", "ac", "ach", "ai", "am", "an", "ang", "anh", "ao", "ap", "at", "au", "ay",
    "ăc", "ăm", "ăn", "ăng", "ăp", "ăt",
    "âc", "âm", "ân", "âng", "âp", "ât", "âu", "ây",
    // e ê
    "e", "ec", "em", "en", "eng", "eo", "ep", "et",
    "ê", "êch", "êm", "ên", "ênh", "êp", "êt", "êu",
    // i iê
    "i", "ia", "ich", "im", "in", "inh", "ip", "it", "iu",
    "iêc", "iêm", "iên", "iêng", "iêp", "iêt", "iêu",
    // o oa oă oe oo
    "o", "oc", "oi", "om", "on", "ong", "op", "ot",
    "oa", "oac", "oach", "oai", "oam", "oan", "oang", "oanh", "oao", "oap", "oat", "oay",
    "oăc", "oăm", "oăn", "oăng", "oăt",
    "oe", "oen", "oeo", "oet",
    "ooc", "oong",
    // ô ơ
    "ô", "ôc", "ôi", "ôm", "ôn", "ông", "ôp", "ôt",
    "ơ", "ơi", "ơm", "ơn", "ơp", "ơt",
    // u uâ uê uô uơ uy
    "u", "ua", "uc", "ui", "um", "un", "ung", "up", "ut",
    "uân", "uâng", "uât", "uây",
    "uê", "uêch", "uênh",
    "uôc", "uôi", "uôm", "uôn", "uông", "uôt",
    "uơ",
    "uy", "uya", "uych", "uyên", "uyêt", "uynh", "uyt", "uyu",
    // ư ươ
    "ư", "ưa", "ưc", "ưi", "ưm", "ưng", "ưt", "ưu",
    "ươc", "ươi", "ươm", "ươn", "ương", "ươp", "ươt", "ươu",
    // y yê
    "y", "yêm", "yên", "yêng", "yêt", "yêu",
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::letter::{Letter, Tone, is_vowel_char, row_letter};
    use crate::domain::syllable::parse;
    use unicode_normalization::UnicodeNormalization;

    #[test]
    fn precomposed_table_matches_unicode_composition() {
        let tone_marks = [
            '\0', '\u{0301}', '\u{0300}', '\u{0309}', '\u{0303}', '\u{0323}',
        ];
        for (case, rows) in VIETNAMESE.precomposed.iter().enumerate() {
            for (row, tones) in rows.iter().enumerate() {
                let (base, mark) = row_letter(row).unwrap();
                let base_char = VIETNAMESE.render(
                    Letter {
                        base,
                        mark,
                        upper: case == 1,
                    },
                    Tone::Level,
                );
                for (t, &c) in tones.iter().enumerate() {
                    let mut decomposed = String::from(base_char);
                    if t > 0 {
                        decomposed.push(tone_marks[t]);
                    }
                    let composed: String = decomposed.nfc().collect();
                    assert_eq!(composed, c.to_string(), "row {row} tone {t} case {case}");
                    assert!(unicode_normalization::is_nfc(&c.to_string()));
                }
            }
        }
    }

    #[test]
    fn parse_char_inverts_render() {
        for (case, rows) in VIETNAMESE.precomposed.iter().enumerate() {
            for (row, tones) in rows.iter().enumerate() {
                for (t, &c) in tones.iter().enumerate() {
                    let (letter, tone) = VIETNAMESE.parse_char(c).unwrap();
                    assert_eq!(letter.vowel_row(), Some(row));
                    assert_eq!(letter.upper, case == 1);
                    assert_eq!(tone, Tone::ALL[t]);
                    assert_eq!(VIETNAMESE.render(letter, tone), c);
                }
            }
        }
        assert_eq!(
            VIETNAMESE.parse_char('Đ').map(|(l, _)| l.spelling()),
            Some('đ')
        );
        assert_eq!(VIETNAMESE.parse_char('B').map(|(l, _)| l.upper), Some(true));
        assert!(VIETNAMESE.parse_char('1').is_none());
        assert!(VIETNAMESE.parse_char('ñ').is_none());
    }

    #[test]
    fn every_rhyme_is_vowels_then_a_final_consonant() {
        let finals = ["", "c", "ch", "m", "n", "ng", "nh", "p", "t"];
        for rhyme in RHYMES {
            let chars: Vec<char> = rhyme.chars().collect();
            let cluster = chars.iter().take_while(|c| is_vowel_char(**c)).count();
            assert!(cluster > 0, "{rhyme} has no vowel");
            let fin: String = chars[cluster..].iter().collect();
            assert!(
                finals.contains(&fin.as_str()),
                "{rhyme} has an invalid final"
            );
            let syl = parse(&chars, &VIETNAMESE);
            assert_eq!(syl.cluster_end, cluster, "{rhyme}");
        }
    }

    #[test]
    fn rhymes_are_unique() {
        for (i, r) in RHYMES.iter().enumerate() {
            assert!(!RHYMES[i + 1..].contains(r), "duplicate rhyme {r}");
        }
    }

    #[test]
    fn style_pairs_and_stop_finals_are_known_rhymes() {
        for pair in VIETNAMESE.style_dependent_pairs {
            assert!(RHYMES.contains(pair), "{pair}");
        }
        for fin in VIETNAMESE.stop_finals {
            assert!(RHYMES.iter().any(|r| r.ends_with(fin)), "{fin}");
        }
    }

    #[test]
    fn initials_are_unique_consonant_clusters() {
        for (i, (init, _)) in VIETNAMESE.initials.iter().enumerate() {
            assert!(
                VIETNAMESE.initials[i + 1..].iter().all(|(o, _)| o != init),
                "{init}"
            );
            let chars: Vec<char> = init.chars().collect();
            assert!(VIETNAMESE.initial_rule(&chars).is_some());
        }
        assert!(VIETNAMESE.initial_rule(&['f']).is_none());
    }

    #[test]
    fn abbreviations_fit_the_classifier_and_end_with_a_dot() {
        assert!(VIETNAMESE.abbreviations.len() <= 64);
        for abbr in VIETNAMESE.abbreviations {
            assert!(abbr.ends_with('.'));
            assert_eq!(abbr.to_lowercase(), *abbr);
        }
    }

    #[test]
    fn digits_do_not_end_words() {
        assert!(!VIETNAMESE.is_boundary('1'));
        assert!(VIETNAMESE.is_boundary(' '));
        assert!(VIETNAMESE.is_boundary('\n'));
        assert!(VIETNAMESE.is_boundary('-'));
    }
}
