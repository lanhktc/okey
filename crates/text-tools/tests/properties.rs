//! Property tests (not a Feature-Test: no story tag): there and back again gives the same text,
//! and nothing is ever lost.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "test")]

#[path = "../../typing-engine/tests/common/charsets.rs"]
mod charsets;

use charsets::{expected_text, letters};
use proptest::prelude::*;
use text_tools::{Conversion, LetterChange, SourceCharset, convert, guess};
use typing_engine::OutputCharset;

/// Vietnamese letters in any order, plain letters, digits, signs, and characters no legacy
/// character set has.
fn text() -> impl Strategy<Value = String> {
    let plain: Vec<char> = (' '..='~').chain(['\r', '\n', '\t']).collect();
    let c = prop_oneof![
        4 => proptest::sample::select(letters()),
        4 => proptest::sample::select(plain),
        1 => proptest::sample::select(vec!['–', '“', '…', '€', '日', '😀']),
    ];
    proptest::collection::vec(c, 0..60).prop_map(|c| c.into_iter().collect())
}

fn through(text: &str, from: SourceCharset, to: OutputCharset) -> String {
    convert(text, &Conversion::new(from, to)).unwrap().text
}

/// What TCVN3 can say: no capitals with a tone.
fn without_toned_capitals(text: &str) -> String {
    let small = |c: char| match c {
        'Ă' | 'Â' | 'Ê' | 'Ô' | 'Ơ' | 'Ư' | 'Đ' => c,
        c if letters().contains(&c) => c.to_lowercase().next().unwrap(),
        c => c,
    };
    text.chars().map(small).collect()
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 400, ..ProptestConfig::default() })]

    #[test]
    fn there_and_back_again(text in text()) {
        let vni = through(&text, SourceCharset::Unicode, OutputCharset::VniWindows);
        prop_assert_eq!(&vni, &expected_text(OutputCharset::VniWindows, &text));
        let back = through(&vni, SourceCharset::VniWindows, OutputCharset::UnicodePrecomposed);
        prop_assert_eq!(&back, &text);
        let tcvn3 = through(&text, SourceCharset::Unicode, OutputCharset::Tcvn3);
        prop_assert_eq!(&tcvn3, &expected_text(OutputCharset::Tcvn3, &text));
        let back = through(&tcvn3, SourceCharset::Tcvn3, OutputCharset::UnicodePrecomposed);
        prop_assert_eq!(back, without_toned_capitals(&text));
    }

    #[test]
    fn what_a_character_set_does_not_have_is_counted(text in text()) {
        let foreign = text.chars().filter(|c| !c.is_ascii() && !letters().contains(c)).count();
        for to in [OutputCharset::Tcvn3, OutputCharset::VniWindows] {
            let done = convert(&text, &Conversion::new(SourceCharset::Unicode, to)).unwrap();
            prop_assert_eq!(done.kept, foreign);
        }
    }

    #[test]
    fn any_text_can_be_read_and_guessed(text in any::<String>()) {
        let _guess = guess(&text);
        for from in [SourceCharset::Unicode, SourceCharset::Tcvn3, SourceCharset::VniWindows] {
            let read = through(&text, from, OutputCharset::UnicodePrecomposed);
            // Two characters may become one, never none.
            prop_assert!(read.chars().count() <= text.chars().count());
            prop_assert_eq!(read.is_empty(), text.is_empty());
        }
    }

    #[test]
    fn letters_change_one_by_one(text in text()) {
        let same = Conversion::new(SourceCharset::Unicode, OutputCharset::UnicodePrecomposed);
        let with = |change| convert(&text, &same.with_changes(&[change])).unwrap().text;
        let bare = with(LetterChange::RemoveMarks);
        prop_assert!(!bare.contains(|c| letters().contains(&c)));
        let (upper, lower) = (with(LetterChange::Upper), with(LetterChange::Lower));
        for changed in [&bare, &upper, &lower] {
            prop_assert_eq!(changed.chars().count(), text.chars().count());
        }
        prop_assert_eq!(upper.to_lowercase(), text.to_lowercase());
        prop_assert_eq!(lower, text.to_lowercase());
    }
}
