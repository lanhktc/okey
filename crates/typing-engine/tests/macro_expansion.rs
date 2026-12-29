//! Feature-Test: expand macros at the word boundary.

mod common;
use std::sync::Arc;

use common::{Field, telex};
use typing_engine::{InputMode, MacroTableFactory, RawMacroEntry, TableVersion, TypingOptions};

fn macros(mode: InputMode, in_english: bool) -> TypingOptions {
    TypingOptions {
        macros: true,
        macros_in_english: in_english,
        mode,
        ..telex()
    }
}

const VN: &[(&str, &str)] = &[("vn", "Việt Nam"), ("hn", "Hà Nội")];

#[test]
fn có_mục_gõ_tắt_vn_gõ_vn_rồi_dấu_cách_thì_ra_việt_nam() {
    let mut field = Field::with_macros(macros(InputMode::Vietnamese, false), VN);
    assert_eq!(field.type_keys("vn ").text(), "Việt Nam ");
}

#[test]
fn bật_gõ_tắt_cả_khi_tắt_tiếng_việt_thì_ở_chế_độ_anh_gõ_vn_vẫn_mở_rộng() {
    let mut field = Field::with_macros(macros(InputMode::English, true), VN);
    assert_eq!(field.type_keys("go to vn now").text(), "go to Việt Nam now");
}

#[test]
fn chế_độ_anh_mà_không_bật_tuỳ_chọn_thì_không_mở_rộng() {
    let mut field = Field::with_macros(macros(InputMode::English, false), VN);
    assert_eq!(field.type_keys("vn ").text(), "vn ");
}

#[test]
fn từ_khoá_là_một_phần_của_từ_dài_hơn_như_vnexpress_thì_không_mở_rộng() {
    let mut field = Field::with_macros(macros(InputMode::Vietnamese, false), VN);
    assert_eq!(field.type_keys("vnexpress ").text(), "vnexpress ");
}

#[test]
fn tắt_gõ_tắt_thì_từ_khoá_giữ_nguyên() {
    let options = TypingOptions {
        macros: false,
        ..telex()
    };
    let mut field = Field::with_macros(options, VN);
    assert_eq!(field.type_keys("vn ").text(), "vn ");
}

#[test]
fn từ_khoá_viết_hoa_toàn_bộ_hay_chữ_đầu_thì_nội_dung_viết_hoa_theo() {
    let mut field = Field::with_macros(macros(InputMode::Vietnamese, false), VN);
    assert_eq!(
        field.type_keys("VN Hn hn.").text(),
        "VIỆT NAM Hà Nội Hà Nội."
    );
}

#[test]
fn gõ_tắt_được_áp_trước_tự_khôi_phục_ở_kết_thúc_từ() {
    let mut field = Field::with_macros(macros(InputMode::Vietnamese, false), &[("tex", "TeX")]);
    assert_eq!(field.type_keys("tex ").text(), "tẽ ");
    let mut field = Field::with_macros(macros(InputMode::Vietnamese, false), &[("tẽ", "TeX")]);
    assert_eq!(field.type_keys("tex ").text(), "TeX ");
}

#[test]
fn năm_nghìn_mục_gõ_tắt_vẫn_tra_đúng_và_mở_rộng_nguyên_từ() {
    let entries: Vec<RawMacroEntry> = (0..5_000)
        .map(|i| RawMacroEntry::new(format!("k{i}"), format!("nội dung {i}")))
        .collect();
    let (table, report) = MacroTableFactory::build(&entries, TableVersion(0));
    assert_eq!(report.accepted, 5_000);
    let mut field = Field::with_table(macros(InputMode::Vietnamese, false), Arc::new(table));
    assert_eq!(
        field.type_keys("k4999 k0 k5000 ").text(),
        "nội dung 4999 nội dung 0 k5000 "
    );
}

#[test]
fn thay_bảng_gõ_tắt_giữa_hai_phím_thì_từ_sau_dùng_bảng_mới() {
    let mut field = Field::with_macros(macros(InputMode::Vietnamese, false), VN);
    field.type_keys("vn ");
    let (table, _) = MacroTableFactory::build(
        &[RawMacroEntry::new("vn", "VN")],
        field.session.macro_version(),
    );
    field.session.replace_macros(Arc::new(table));
    assert_eq!(field.session.macro_version(), TableVersion(2));
    assert_eq!(field.type_keys("vn ").text(), "Việt Nam VN ");
}
