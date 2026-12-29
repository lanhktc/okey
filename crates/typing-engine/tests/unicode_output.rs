//! Feature-Test: output is precomposed Unicode (NFC), never loose combining marks.

mod common;
use common::{telex, typed, vni};
use typing_engine::{OutputCharset, TypingOptions};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark, is_nfc};

const VOWELS_TELEX: [&str; 12] = [
    "a", "aw", "aa", "e", "ee", "i", "o", "oo", "ow", "u", "uw", "y",
];
const TONES_TELEX: [&str; 6] = ["", "s", "f", "r", "x", "j"];

#[test]
fn mọi_nguyên_âm_với_mọi_dấu_thanh_đều_ra_một_ký_tự_dựng_sẵn() {
    for vowel in VOWELS_TELEX {
        for tone in TONES_TELEX {
            for upper in [false, true] {
                let keys = format!("{vowel}{tone}");
                let keys = if upper { keys.to_uppercase() } else { keys };
                let out = typed(telex(), &keys);
                assert_eq!(out.chars().count(), 1, "{keys} → {out}");
                assert!(is_nfc(&out), "{keys} → {out} is not NFC");
                assert!(
                    !out.chars().any(is_combining_mark),
                    "{keys} has a combining mark"
                );
            }
        }
    }
}

#[test]
fn âm_tiết_hợp_lệ_gõ_bằng_telex_hay_vni_đều_ra_dạng_nfc() {
    for (t, v) in [
        ("nguwowif", "ngu7o7i2"),
        ("ddaatj", "d9a6t5"),
        ("khuyeens", "khuye6n1"),
        ("quaxng", "qua4ng"),
        ("giuwax", "giu7a4"),
    ] {
        for out in [typed(telex(), t), typed(vni(), v)] {
            let normalized: String = out.nfc().collect();
            assert_eq!(out, normalized);
            assert!(!out.chars().any(is_combining_mark));
        }
    }
}

#[test]
fn chưa_chọn_bảng_mã_nào_thì_ra_unicode_dựng_sẵn() {
    let default = TypingOptions::default();
    assert_eq!(default.output_charset, OutputCharset::UnicodePrecomposed);
    assert_eq!(typed(default, "Tieengs Vieetj "), "Tiếng Việt ");
}

#[test]
fn đ_viết_hoa_và_viết_thường_đều_là_ký_tự_dựng_sẵn() {
    assert_eq!(typed(telex(), "dd"), "đ");
    assert_eq!(typed(telex(), "DD"), "Đ");
}
