//! Feature-Test: output in the legacy character sets TCVN3 and VNI Windows.
#![allow(
    clippy::unwrap_used,
    reason = "test support: a broken expectation must abort the test"
)]

#[path = "common/charsets.rs"]
mod charsets;
mod common;

use charsets::{expected, expected_text, letters};
use common::{Field, telex, typed, vni};
use typing_engine::{Decision, InputMode, InputSignal, KeyInput, OutputCharset, TypingOptions};

const LEGACY: [OutputCharset; 2] = [OutputCharset::Tcvn3, OutputCharset::VniWindows];

/// Vowels, then tones, as typed in Telex and in VNI.
const VOWELS: [(&str, &str); 12] = [
    ("a", "a"),
    ("aw", "a8"),
    ("aa", "a6"),
    ("e", "e"),
    ("ee", "e6"),
    ("i", "i"),
    ("o", "o"),
    ("oo", "o6"),
    ("ow", "o7"),
    ("u", "u"),
    ("uw", "u7"),
    ("y", "y"),
];
const TONES: [(&str, &str); 6] = [
    ("", ""),
    ("s", "1"),
    ("f", "2"),
    ("r", "3"),
    ("x", "4"),
    ("j", "5"),
];

fn with(options: TypingOptions, output_charset: OutputCharset) -> TypingOptions {
    TypingOptions {
        output_charset,
        ..options
    }
}

/// Types every Vietnamese letter in Telex and VNI and compares it with the published list.
fn check_every_letter(charset: OutputCharset) {
    let mut seen = Vec::new();
    let mut check = |telex_keys: String, vni_keys: String| {
        for (options, keys) in [(telex(), telex_keys), (vni(), vni_keys)] {
            let letter = typed(options, &keys);
            let mut chars = letter.chars();
            let (c, rest) = (chars.next().unwrap(), chars.next());
            assert_eq!(rest, None, "{keys} is one letter");
            let out = typed(with(options, charset), &keys);
            assert_eq!(out, expected(charset, c), "{keys} → {c} in {charset:?}");
            seen.push(c);
        }
    };
    for (vowel_t, vowel_v) in VOWELS {
        for (tone_t, tone_v) in TONES {
            let (t, v) = (format!("{vowel_t}{tone_t}"), format!("{vowel_v}{tone_v}"));
            check(t.to_uppercase(), v.to_uppercase());
            check(t, v);
        }
    }
    check("dd".into(), "d9".into());
    check("DD".into(), "D9".into());
    assert_eq!(letters().len(), 134);
    for letter in letters() {
        assert!(seen.contains(&letter), "{letter} was not typed");
    }
}

#[test]
fn gõ_tcvn3_thì_mọi_chữ_tiếng_việt_ra_đúng_mã_của_bảng_tcvn3() {
    check_every_letter(OutputCharset::Tcvn3);
    let o = with(telex(), OutputCharset::Tcvn3);
    assert_eq!(typed(o, "Tieengs Vieetj "), "Ti\u{D5}ng Vi\u{D6}t ");
    assert_eq!(
        typed(o, "nguwowif dduwowcj"),
        "ng\u{AD}\u{EA}i \u{AE}\u{AD}\u{EE}c"
    );
}

#[test]
fn gõ_vni_windows_thì_mọi_chữ_tiếng_việt_ra_đúng_mã_của_bảng_vni() {
    check_every_letter(OutputCharset::VniWindows);
    let o = with(telex(), OutputCharset::VniWindows);
    assert_eq!(typed(o, "Tieengs Vieetj "), "Tie\u{E1}ng Vie\u{E4}t ");
    assert_eq!(
        typed(o, "nguwowif dduwowcj"),
        "ng\u{F6}\u{F4}\u{F8}i \u{F1}\u{F6}\u{F4}\u{EF}c"
    );
}

#[test]
fn thêm_dấu_cho_từ_đang_gõ_ở_vni_windows_không_xoá_nhầm_chữ_đứng_trước() {
    // `Field` also refuses any decision that deletes before the word being typed.
    let o = with(telex(), OutputCharset::VniWindows);
    for keys in [
        "caays tieeng<BS>s",
        "as hoaf hoafn",
        "ddeef thuyr thuyrr",
        "muwowif truwowngf",
        "chuyeenr ddooir ddooirx",
        "toans toanss",
    ] {
        let unicode = typed(telex(), keys);
        assert_eq!(
            typed(o, keys),
            expected_text(OutputCharset::VniWindows, &unicode),
            "{keys}"
        );
    }
    let mut field = Field::new(o);
    field.type_keys("as aas");
    // One more tone key replaces the whole letter `ấ`, which takes two characters here.
    let decision = field.send(InputSignal::Char(KeyInput::new('f').unwrap()));
    assert!(matches!(decision, Decision::Replace { delete: 2, .. }));
    assert_eq!(field.text(), "a\u{F9} a\u{E0}");
}

#[test]
fn backspace_ở_vni_windows_xoá_cả_chữ_có_dấu_không_để_lại_nửa_chữ() {
    let o = with(telex(), OutputCharset::VniWindows);
    assert_eq!(typed(o, "tieeng<BS><BS><BS>"), "ti");
    assert_eq!(typed(o, "bas<BS>"), "b");
    assert_eq!(typed(o, "hoaf as<BS>"), "ho\u{F8}a ");
    // Typing goes on with the letters that are left.
    assert_eq!(typed(o, "tieengs<BS><BS><BS>ms"), "t\u{ED}m");
    assert_eq!(typed(o, "vieetj<BS>n"), "vie\u{E4}n");
    // One character: the key itself does it.
    let mut field = Field::new(o);
    field.type_keys("ddi");
    assert_eq!(field.send(InputSignal::Backspace), Decision::PassThrough);
    assert_eq!(field.send(InputSignal::Backspace), Decision::PassThrough);
    assert_eq!(field.text(), "");
    // Outside the word being typed OKey does not know what stands there.
    field.type_keys("as <BS>");
    assert_eq!(field.send(InputSignal::Backspace), Decision::PassThrough);
    // In TCVN3 every letter is one character.
    let mut field = Field::new(with(telex(), OutputCharset::Tcvn3));
    field.type_keys("bas");
    assert_eq!(field.send(InputSignal::Backspace), Decision::PassThrough);
    assert_eq!(field.text(), "b");
}

#[test]
fn gõ_tắt_và_từ_tiếng_anh_được_trả_lại_phím_ra_đúng_ở_cả_hai_bảng_mã() {
    const MACROS: &[(&str, &str)] = &[("vn", "Việt Nam 5 € 😀"), ("đc", "được")];
    for charset in LEGACY {
        let o = with(
            TypingOptions {
                macros: true,
                macros_in_english: true,
                ..telex()
            },
            charset,
        );
        let text = |keys| Field::with_macros(o, MACROS).type_keys(keys).text();
        let legacy = |t| expected_text(charset, t);
        assert_eq!(text("vn "), legacy("Việt Nam 5 € 😀 "));
        assert_eq!(text("VN "), legacy("VIỆT NAM 5 € 😀 "));
        assert!(text("vn ").ends_with("5 € 😀 "), "not in the list: kept");
        assert_eq!(text("as ddc "), legacy("á được "));
        assert_eq!(text("as text class "), legacy("á text class "));
        // In English mode the keys stay as they are; the content of a macro does not.
        let english = TypingOptions {
            mode: InputMode::English,
            ..o
        };
        let mut field = Field::with_macros(english, MACROS);
        assert_eq!(
            field.type_keys("as vn ").text(),
            legacy("as Việt Nam 5 € 😀 ")
        );
        // `á` typed directly is one character there: Backspace is left to the application.
        let mut field = Field::with_macros(english, MACROS);
        assert_eq!(field.type_keys("xyá<BS>").text(), "xy");
        assert_eq!(
            field.type_keys(" á<BS>vn ").text(),
            legacy("xy Việt Nam 5 € 😀 ")
        );
    }
}

#[test]
fn chữ_gõ_thẳng_từ_bàn_phím_cũng_ra_bảng_mã_đang_chọn_kể_cả_trong_từ_quá_dài() {
    let long = "a".repeat(typing_engine::MAX_WORD_LEN);
    for charset in LEGACY {
        let o = with(telex(), charset);
        for keys in ["đấ".to_owned(), format!("{long}đấ đấ")] {
            assert_eq!(
                typed(o, &keys),
                expected_text(charset, &typed(telex(), &keys))
            );
        }
    }
}

#[test]
fn chữ_hoa_có_dấu_ở_tcvn3_ra_mã_chữ_thường_để_dùng_với_phông_chữ_hoa() {
    let o = with(telex(), OutputCharset::Tcvn3);
    assert_eq!(typed(o, "AS"), "\u{B8}");
    assert_eq!(typed(o, "VIEETJ NAM"), "VI\u{D6}T NAM");
    // Capitals without a tone have codes of their own.
    assert_eq!(
        typed(o, "DDAAU AWN OW UW EE OO"),
        "\u{A7}\u{A2}U \u{A1}N \u{A5} \u{A6} \u{A3} \u{A4}"
    );
}

#[test]
fn đổi_bảng_mã_có_hiệu_lực_từ_từ_tiếp_theo_và_không_sửa_văn_bản_đã_có() {
    let mut field = Field::new(telex());
    field.type_keys("tieengs vieetj");
    let o = with(telex(), OutputCharset::VniWindows);
    field.session.set_options(o).unwrap();
    assert_eq!(field.text(), "tiếng việt");
    assert_eq!(field.session.composing_len(), 0);
    field.type_keys(" vieetj");
    assert_eq!(field.text(), "tiếng việt vie\u{E4}t");
}
