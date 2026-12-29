//! Property tests of the session invariants.
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test support: a broken expectation must abort the test"
)]

#[path = "common/charsets.rs"]
mod charsets;
mod common;
use charsets::expected_text;
use common::Field;
use proptest::prelude::*;
use typing_engine::{
    Decision, FieldContext, InputMethod, InputMode, InputSignal, KeyInput, OutputCharset,
    ResetReason, ToneStyle, TypingOptions,
};
use unicode_normalization::{char::is_combining_mark, is_nfc};

fn signal() -> impl Strategy<Value = InputSignal> {
    let keys: Vec<char> = "aeiouyAEOdDwWsfrxjzqnghtcmpkl0123456789 .,"
        .chars()
        .collect();
    prop_oneof![
        8 => proptest::sample::select(keys).prop_map(|c| InputSignal::Char(KeyInput::new(c).unwrap())),
        1 => Just(InputSignal::Backspace),
        1 => Just(InputSignal::WordBoundary('\n')),
        1 => Just(InputSignal::Reset(ResetReason::CaretMoved)),
    ]
}

fn options() -> impl Strategy<Value = TypingOptions> {
    (
        any::<bool>(),
        any::<bool>(),
        any::<bool>(),
        any::<bool>(),
        any::<bool>(),
        any::<bool>(),
    )
        .prop_map(|(vni, new, spell, restore, cap, macros)| TypingOptions {
            input_method: if vni {
                InputMethod::Vni
            } else {
                InputMethod::Telex
            },
            tone_style: if new { ToneStyle::New } else { ToneStyle::Old },
            spell_check: spell,
            auto_restore: restore,
            auto_capitalize: cap,
            macros,
            ..TypingOptions::default()
        })
}

/// Like [`signal`], with Vietnamese letters typed directly (keyboard layouts that have them).
fn signal_with_letters() -> impl Strategy<Value = InputSignal> {
    let letters: Vec<char> = "đĐấớỵÁñ€".chars().collect();
    let letter = proptest::sample::select(letters)
        .prop_map(|c| InputSignal::Char(KeyInput::new(c).unwrap()));
    prop_oneof![12 => signal(), 1 => letter, 2 => Just(InputSignal::Backspace)]
}

fn field(o: TypingOptions) -> Field {
    Field::with_macros(o, &[("vn", "Việt Nam"), ("ko", "không")])
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    #[test]
    fn cùng_trạng_thái_và_tín_hiệu_luôn_cho_cùng_quyết_định(o in options(), seq in prop::collection::vec(signal(), 0..60)) {
        let mut a = field(o);
        let mut b = field(o);
        for s in &seq {
            prop_assert_eq!(a.send(*s), b.send(*s));
        }
        prop_assert_eq!(a.text(), b.text());
    }

    #[test]
    fn mọi_văn_bản_chèn_ra_đều_nfc_và_không_xoá_ngoài_từ_hiện_tại(o in options(), seq in prop::collection::vec(signal(), 0..80)) {
        // Field::send asserts that a replace never deletes before the current word.
        let mut f = field(o);
        for s in &seq {
            if let Decision::Replace { delete, insert } = f.send(*s) {
                prop_assert!(delete > 0 || !insert.is_empty());
                let text = insert.to_owned_string();
                prop_assert!(is_nfc(&text));
                prop_assert!(!text.chars().any(is_combining_mark));
            }
        }
        prop_assert!(is_nfc(&f.text()));
    }

    #[test]
    fn sau_kết_thúc_từ_hoặc_đặt_lại_bộ_đệm_rỗng(o in options(), seq in prop::collection::vec(signal(), 0..60)) {
        let mut f = field(o);
        for s in &seq {
            f.send(*s);
            let ends_word = match s {
                InputSignal::WordBoundary(_) | InputSignal::Reset(_) => true,
                InputSignal::Char(k) => k.char() == ' ' || k.char() == '.' || k.char() == ',',
                InputSignal::Backspace => false,
            };
            if ends_word {
                prop_assert_eq!(f.session.composing_len(), 0);
            }
        }
    }

    #[test]
    fn ô_mật_khẩu_luôn_chuyển_nguyên_phím(o in options(), seq in prop::collection::vec(signal(), 0..60)) {
        let mut f = field(o);
        f.context = FieldContext::Password;
        for s in &seq {
            prop_assert_eq!(f.send(*s), Decision::PassThrough);
            prop_assert_eq!(f.session.composing_len(), 0);
        }
    }

    // English mode: keys reach the application as they are, contents of macros do not.
    #[test]
    fn ở_chế_độ_anh_gõ_tắt_vẫn_ra_đúng_bảng_mã_và_không_xoá_nhầm(o in options(), seq in prop::collection::vec(signal(), 0..80)) {
        let o = TypingOptions { mode: InputMode::English, macros: true, macros_in_english: true, ..o };
        for output_charset in [OutputCharset::Tcvn3, OutputCharset::VniWindows] {
            let mut unicode = field(o);
            let mut other = field(TypingOptions { output_charset, ..o });
            for s in &seq {
                if *s == InputSignal::Backspace && unicode.session.composing_len() == 0 {
                    continue;
                }
                unicode.send(*s);
                other.send(*s);
                prop_assert_eq!(other.text(), expected_text(output_charset, &unicode.text()));
            }
        }
    }

    // what
    // stands in the application is what Unicode output would be, written in the character set.
    #[test]
    fn ở_mọi_bảng_mã_ô_chữ_luôn_bằng_văn_bản_unicode_sau_khi_đổi_mã(o in options(), seq in prop::collection::vec(signal_with_letters(), 0..80)) {
        for output_charset in [OutputCharset::UnicodePrecomposed, OutputCharset::Tcvn3, OutputCharset::VniWindows] {
            let mut unicode = field(o);
            let mut other = field(TypingOptions { output_charset, ..o });
            for s in &seq {
                // Outside the word being typed Backspace belongs to the application, which
                // counts its own characters.
                if *s == InputSignal::Backspace && unicode.session.composing_len() == 0 {
                    continue;
                }
                unicode.send(*s);
                other.send(*s);
                prop_assert_eq!(other.text(), expected_text(output_charset, &unicode.text()));
                prop_assert_eq!(other.session.composing_len(), unicode.session.composing_len());
            }
        }
    }
}
