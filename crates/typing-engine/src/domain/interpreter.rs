//! `ActionInterpreter` domain service: applies the prioritised actions of a key to the
//! word structure.

use crate::domain::events::TransformKind;
use crate::domain::letter::{Letter, Mark, Tone};
use crate::domain::rules::Action;
use crate::domain::syllable::{Syllable, is_valid_prefix, parse};
use crate::domain::tables::LanguageTables;
use crate::domain::word::{MAX_WORD_LEN, WordShape};

/// Result of interpreting a transform key.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Interpretation {
    /// The key transformed the word into `shape`.
    Applied(WordShape, TransformKind),
    /// The key's transform is already present: `shape` is the word without it, and the
    /// key must be added as a literal.
    AlreadyApplied(WordShape),
    /// No action applies; the key is an ordinary character.
    NotApplicable,
}

/// Settings the interpreter needs.
pub(crate) struct Context<'t> {
    pub tables: &'t LanguageTables,
    pub spell_check: bool,
}

/// Interprets `actions` (highest priority first) on `shape`.
///
/// The first candidate that keeps the word a valid prefix wins. Without spell check the
/// first structurally possible candidate is used when no candidate is valid.
pub(crate) fn interpret(
    shape: &WordShape,
    actions: &[Action],
    upper: bool,
    ctx: &Context<'_>,
) -> Interpretation {
    let mut spelling = ['\0'; MAX_WORD_LEN];
    let len = shape.spelling(&mut spelling);
    let s = spelling.get(..len).unwrap_or(&[]);
    let syl = parse(s, ctx.tables);
    let mut fallback = None;
    for action in actions {
        let mut candidates = Candidates::new();
        match *action {
            Action::SetTone(tone) => {
                if !syl.has_cluster() {
                    continue;
                }
                if shape.tone == tone {
                    return Interpretation::AlreadyApplied(with_tone(shape, Tone::Level));
                }
                candidates.push(with_tone(shape, tone), TransformKind::Tone);
            }
            Action::RemoveTone => {
                if shape.tone == Tone::Level {
                    continue;
                }
                candidates.push(with_tone(shape, Tone::Level), TransformKind::RemoveTone);
            }
            Action::AddMark { mark, targets } => {
                if let Some(undone) = mark_candidates(shape, &syl, mark, targets, &mut candidates) {
                    return Interpretation::AlreadyApplied(undone);
                }
            }
            Action::InsertLetter { base, mark } => {
                let mut next = *shape;
                if next.push(Letter { base, mark, upper }) {
                    candidates.push(next, TransformKind::StandaloneLetter);
                }
            }
        }
        for (candidate, kind) in candidates.iter() {
            if is_valid_shape(&candidate, ctx.tables) {
                return Interpretation::Applied(candidate, kind);
            }
            fallback.get_or_insert((candidate, kind));
        }
    }
    match fallback {
        Some((candidate, kind)) if !ctx.spell_check => Interpretation::Applied(candidate, kind),
        _ => Interpretation::NotApplicable,
    }
}

/// Whether a shape is a valid prefix (spelling + tone).
pub(crate) fn is_valid_shape(shape: &WordShape, tables: &LanguageTables) -> bool {
    let mut spelling = ['\0'; MAX_WORD_LEN];
    let len = shape.spelling(&mut spelling);
    is_valid_prefix(spelling.get(..len).unwrap_or(&[]), shape.tone, tables)
}

/// Pushes the candidates of a diacritic action; returns the undone shape when the primary
/// target already carries the diacritic.
fn mark_candidates(
    shape: &WordShape,
    syl: &Syllable,
    mark: Mark,
    targets: &[u8],
    out: &mut Candidates,
) -> Option<WordShape> {
    let letters = shape.letters();
    if mark == Mark::Stroke {
        let first = letters
            .first()
            .filter(|l| targets.contains(&l.base) && syl.rhyme_start > 0)?;
        return if first.mark == Mark::Stroke {
            Some(with_mark(shape, &[0], Mark::None))
        } else {
            out.push(
                with_mark(shape, &[0], Mark::Stroke),
                TransformKind::Diacritic,
            );
            None
        };
    }
    let positions = (syl.rhyme_start..syl.cluster_end).filter(|&i| {
        letters
            .get(i)
            .is_some_and(|l| targets.contains(&l.base) && mark.fits(l.base))
    });
    if mark == Mark::Horn {
        // WHY: `uo` takes the horn on both letters (`ươ`), the usual Telex/VNI behaviour.
        let pair = (syl.rhyme_start..syl.cluster_end.saturating_sub(1)).find(|&i| {
            letters.get(i).is_some_and(|l| l.base == b'u')
                && letters.get(i + 1).is_some_and(|l| l.base == b'o')
        });
        if let Some(i) = pair {
            let both = [i, i + 1];
            if both
                .iter()
                .all(|&k| letters.get(k).is_some_and(|l| l.mark == Mark::Horn))
            {
                return Some(with_mark(shape, &both, Mark::None));
            }
            out.push(
                with_mark(shape, &both, Mark::Horn),
                TransformKind::Diacritic,
            );
        }
    }
    let mut primary = true;
    for i in positions.rev() {
        let current = letters.get(i).map(|l| l.mark);
        if current == Some(mark) {
            if primary && out.is_empty() {
                return Some(with_mark(shape, &[i], Mark::None));
            }
        } else {
            out.push(with_mark(shape, &[i], mark), TransformKind::Diacritic);
        }
        primary = false;
    }
    None
}

fn with_tone(shape: &WordShape, tone: Tone) -> WordShape {
    let mut next = *shape;
    next.tone = tone;
    next
}

fn with_mark(shape: &WordShape, at: &[usize], mark: Mark) -> WordShape {
    let mut next = *shape;
    for &i in at {
        if let Some(letter) = next.letter_mut(i) {
            letter.mark = mark;
        }
    }
    next
}

/// Small fixed list of candidates (no allocation on the keystroke path).
struct Candidates {
    items: [Option<(WordShape, TransformKind)>; 4],
    len: usize,
}

impl Candidates {
    const fn new() -> Self {
        Self {
            items: [None; 4],
            len: 0,
        }
    }

    fn push(&mut self, shape: WordShape, kind: TransformKind) {
        if let Some(slot) = self.items.get_mut(self.len) {
            *slot = Some((shape, kind));
            self.len += 1;
        }
    }

    fn is_empty(&self) -> bool {
        self.len == 0
    }

    fn iter(&self) -> impl Iterator<Item = (WordShape, TransformKind)> + '_ {
        self.items.iter().flatten().copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::options::ToneStyle;
    use crate::domain::render::render;
    use crate::infrastructure::rule_sets::{TELEX, VNI};
    use crate::infrastructure::vietnamese::VIETNAMESE;

    fn shape_of(word: &str) -> WordShape {
        let mut s = WordShape::new();
        for c in word.chars() {
            let (letter, tone) = VIETNAMESE.parse_char(c).unwrap();
            s.push(letter);
            if tone != Tone::Level {
                s.tone = tone;
            }
        }
        s
    }

    fn text(shape: &WordShape) -> String {
        let mut out = ['\0'; MAX_WORD_LEN];
        let n = render(shape, ToneStyle::New, &VIETNAMESE, &mut out);
        out[..n].iter().collect()
    }

    fn run(word: &str, key: u8, telex: bool, spell: bool) -> (String, &'static str) {
        let rules = if telex { TELEX } else { VNI };
        let ctx = Context {
            tables: &VIETNAMESE,
            spell_check: spell,
        };
        match interpret(&shape_of(word), rules.actions_for(key), false, &ctx) {
            Interpretation::Applied(s, _) => (text(&s), "applied"),
            Interpretation::AlreadyApplied(s) => (text(&s), "undo"),
            Interpretation::NotApplicable => (word.to_string(), "literal"),
        }
    }

    #[test]
    fn telex_tone_keys_set_the_tone() {
        assert_eq!(run("tiêng", b's', true, true), ("tiếng".into(), "applied"));
        assert_eq!(run("a", b'f', true, true), ("à".into(), "applied"));
    }

    #[test]
    fn tone_key_without_vowel_is_literal() {
        assert_eq!(run("t", b's', true, true).1, "literal");
    }

    #[test]
    fn same_tone_again_is_an_undo() {
        assert_eq!(run("á", b's', true, true), ("a".into(), "undo"));
    }

    #[test]
    fn remove_tone_only_when_there_is_a_tone() {
        assert_eq!(run("á", b'z', true, true), ("a".into(), "applied"));
        assert_eq!(run("a", b'z', true, true).1, "literal");
    }

    #[test]
    fn telex_w_prefers_horn_then_breve_then_standalone_u() {
        assert_eq!(run("u", b'w', true, true).0, "ư");
        assert_eq!(run("uo", b'w', true, true).0, "ươ");
        assert_eq!(run("hoa", b'w', true, true).0, "hoă");
        assert_eq!(run("hoa", b'w', true, false).0, "hoă");
        assert_eq!(run("t", b'w', true, true).0, "tư");
        assert_eq!(run("mua", b'w', true, true).0, "mưa");
    }

    #[test]
    fn horn_pair_already_horned_is_an_undo() {
        assert_eq!(run("ươ", b'w', true, true), ("uo".into(), "undo"));
    }

    #[test]
    fn circumflex_targets_the_cluster_vowel() {
        assert_eq!(run("tie", b'e', true, true).0, "tiê");
        assert_eq!(run("can", b'a', true, true).0, "cân");
        assert_eq!(run("â", b'a', true, true), ("a".into(), "undo"));
        assert_eq!(run("tie", b'6', false, true).0, "tiê");
    }

    #[test]
    fn stroke_targets_the_initial_d_only() {
        assert_eq!(run("d", b'd', true, true).0, "đ");
        assert_eq!(run("di", b'd', true, true).0, "đi");
        assert_eq!(run("đ", b'd', true, true), ("d".into(), "undo"));
        assert_eq!(run("a", b'd', true, true).1, "literal");
        assert_eq!(run("d", b'9', false, true).0, "đ");
    }

    #[test]
    fn spell_check_blocks_invalid_transforms() {
        assert_eq!(run("tac", b'f', true, true).1, "literal");
        assert_eq!(run("tac", b'f', true, false).0, "tàc");
    }

    #[test]
    fn mark_replaces_a_different_mark_on_the_same_vowel() {
        assert_eq!(run("â", b'w', true, false).0, "ă");
        assert_eq!(run("ă", b'a', true, true).0, "â");
    }

    #[test]
    fn letter_key_without_action_is_literal() {
        assert_eq!(run("t", b'b', true, true).1, "literal");
        assert_eq!(run("i", b'w', true, true).1, "literal");
    }

    #[test]
    fn candidates_list_is_bounded() {
        let mut c = Candidates::new();
        for _ in 0..6 {
            c.push(WordShape::new(), TransformKind::Tone);
        }
        assert_eq!(c.iter().count(), 4);
    }
}
