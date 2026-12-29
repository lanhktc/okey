//! Letters, diacritics and tones — the alphabet value objects of the composing word.

/// A Vietnamese tone (dấu thanh).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum Tone {
    /// Level tone (ngang) — no tone mark.
    #[default]
    Level,
    /// Acute (sắc).
    Acute,
    /// Grave (huyền).
    Grave,
    /// Hook above (hỏi).
    Hook,
    /// Tilde (ngã).
    Tilde,
    /// Dot below (nặng).
    Dot,
}

impl Tone {
    /// All tones in table order (ngang, sắc, huyền, hỏi, ngã, nặng).
    pub const ALL: [Tone; 6] = [
        Tone::Level,
        Tone::Acute,
        Tone::Grave,
        Tone::Hook,
        Tone::Tilde,
        Tone::Dot,
    ];

    /// Column of this tone in the precomposed table.
    pub(crate) const fn index(self) -> usize {
        match self {
            Tone::Level => 0,
            Tone::Acute => 1,
            Tone::Grave => 2,
            Tone::Hook => 3,
            Tone::Tilde => 4,
            Tone::Dot => 5,
        }
    }

    /// Whether a syllable ending in a stop consonant (`c ch p t`) may carry this tone.
    pub(crate) const fn allowed_with_stop_final(self) -> bool {
        matches!(self, Tone::Acute | Tone::Dot)
    }
}

/// A letter diacritic (dấu phụ).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum Mark {
    /// No diacritic.
    #[default]
    None,
    /// Circumflex (mũ): â ê ô.
    Circumflex,
    /// Horn (móc): ơ ư.
    Horn,
    /// Breve (trăng): ă.
    Breve,
    /// Stroke (gạch): đ.
    Stroke,
}

impl Mark {
    /// Whether this mark can sit on the given ASCII lowercase base letter.
    pub(crate) const fn fits(self, base: u8) -> bool {
        match self {
            Mark::None => true,
            Mark::Circumflex => matches!(base, b'a' | b'e' | b'o'),
            Mark::Horn => matches!(base, b'o' | b'u'),
            Mark::Breve => base == b'a',
            Mark::Stroke => base == b'd',
        }
    }
}

/// One letter of a composing word: an ASCII lowercase base, a diacritic and its case.
///
/// The base is always an ASCII lowercase letter; non-letters never enter the structured
/// syllable (they freeze the word instead).
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Letter {
    pub base: u8,
    pub mark: Mark,
    pub upper: bool,
}

// WHY: lets fixed letter buffers be wiped with `zeroize` without the derive crate.
impl zeroize::DefaultIsZeroes for Letter {}

impl Letter {
    /// Plain letter from an ASCII alphabetic byte.
    pub const fn plain(base: u8, upper: bool) -> Self {
        Self {
            base: base.to_ascii_lowercase(),
            mark: Mark::None,
            upper,
        }
    }

    /// Lowercase spelling of the letter with its diacritic and without tone.
    pub fn spelling(self) -> char {
        match (self.base, self.mark) {
            (b'a', Mark::Breve) => 'ă',
            (b'a', Mark::Circumflex) => 'â',
            (b'e', Mark::Circumflex) => 'ê',
            (b'o', Mark::Circumflex) => 'ô',
            (b'o', Mark::Horn) => 'ơ',
            (b'u', Mark::Horn) => 'ư',
            (b'd', Mark::Stroke) => 'đ',
            (base, _) => char::from(base),
        }
    }

    /// Row of this vowel in the precomposed table, `None` for consonants.
    pub const fn vowel_row(self) -> Option<usize> {
        let row = match (self.base, self.mark) {
            (b'a', Mark::None) => 0,
            (b'a', Mark::Breve) => 1,
            (b'a', Mark::Circumflex) => 2,
            (b'e', Mark::None) => 3,
            (b'e', Mark::Circumflex) => 4,
            (b'i', _) => 5,
            (b'o', Mark::None) => 6,
            (b'o', Mark::Circumflex) => 7,
            (b'o', Mark::Horn) => 8,
            (b'u', Mark::None) => 9,
            (b'u', Mark::Horn) => 10,
            (b'y', _) => 11,
            _ => return None,
        };
        Some(row)
    }
}

/// Inverse of [`Letter::vowel_row`]: base letter and mark of a table row.
pub(crate) const fn row_letter(row: usize) -> Option<(u8, Mark)> {
    let pair = match row {
        0 => (b'a', Mark::None),
        1 => (b'a', Mark::Breve),
        2 => (b'a', Mark::Circumflex),
        3 => (b'e', Mark::None),
        4 => (b'e', Mark::Circumflex),
        5 => (b'i', Mark::None),
        6 => (b'o', Mark::None),
        7 => (b'o', Mark::Circumflex),
        8 => (b'o', Mark::Horn),
        9 => (b'u', Mark::None),
        10 => (b'u', Mark::Horn),
        11 => (b'y', Mark::None),
        _ => return None,
    };
    Some(pair)
}

/// Whether a lowercase spelling character (with diacritic, without tone) is a vowel.
pub(crate) fn is_vowel_char(c: char) -> bool {
    matches!(
        c,
        'a' | 'ă' | 'â' | 'e' | 'ê' | 'i' | 'o' | 'ô' | 'ơ' | 'u' | 'ư' | 'y'
    )
}

/// ASCII base of a lowercase spelling character (`â` → `a`, `đ` → `d`).
pub(crate) fn base_of(c: char) -> char {
    match c {
        'ă' | 'â' => 'a',
        'ê' => 'e',
        'ô' | 'ơ' => 'o',
        'ư' => 'u',
        'đ' => 'd',
        other => other,
    }
}

/// Whether a spelling character carries no diacritic (so a diacritic may still be added).
pub(crate) fn is_unmarked(c: char) -> bool {
    base_of(c) == c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tone_index_follows_table_order() {
        for (i, tone) in Tone::ALL.iter().enumerate() {
            assert_eq!(tone.index(), i);
        }
    }

    #[test]
    fn only_acute_and_dot_fit_stop_finals() {
        let allowed: Vec<Tone> = Tone::ALL
            .into_iter()
            .filter(|t| t.allowed_with_stop_final())
            .collect();
        assert_eq!(allowed, vec![Tone::Acute, Tone::Dot]);
    }

    #[test]
    fn marks_fit_only_their_bases() {
        assert!(
            Mark::Circumflex.fits(b'a')
                && Mark::Circumflex.fits(b'e')
                && Mark::Circumflex.fits(b'o')
        );
        assert!(!Mark::Circumflex.fits(b'u'));
        assert!(Mark::Horn.fits(b'o') && Mark::Horn.fits(b'u') && !Mark::Horn.fits(b'a'));
        assert!(Mark::Breve.fits(b'a') && !Mark::Breve.fits(b'o'));
        assert!(Mark::Stroke.fits(b'd') && !Mark::Stroke.fits(b't'));
        assert!(Mark::None.fits(b'x'));
    }

    #[test]
    fn spelling_renders_diacritics_without_tone() {
        let l = |b, m| Letter {
            base: b,
            mark: m,
            upper: false,
        };
        assert_eq!(l(b'a', Mark::Breve).spelling(), 'ă');
        assert_eq!(l(b'a', Mark::Circumflex).spelling(), 'â');
        assert_eq!(l(b'e', Mark::Circumflex).spelling(), 'ê');
        assert_eq!(l(b'o', Mark::Circumflex).spelling(), 'ô');
        assert_eq!(l(b'o', Mark::Horn).spelling(), 'ơ');
        assert_eq!(l(b'u', Mark::Horn).spelling(), 'ư');
        assert_eq!(l(b'd', Mark::Stroke).spelling(), 'đ');
        assert_eq!(Letter::plain(b'T', true).spelling(), 't');
    }

    #[test]
    fn vowel_rows_round_trip() {
        for row in 0..12 {
            let (base, mark) = row_letter(row).unwrap();
            let letter = Letter {
                base,
                mark,
                upper: false,
            };
            assert_eq!(letter.vowel_row(), Some(row));
        }
        assert_eq!(row_letter(12), None);
        assert_eq!(Letter::plain(b'b', false).vowel_row(), None);
    }

    #[test]
    fn spelling_helpers_classify_characters() {
        assert!(is_vowel_char('ư') && is_vowel_char('y') && !is_vowel_char('đ'));
        assert_eq!(base_of('ơ'), 'o');
        assert_eq!(base_of('đ'), 'd');
        assert!(is_unmarked('a') && !is_unmarked('â'));
    }
}
