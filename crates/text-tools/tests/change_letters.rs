//! Feature-Test — removing marks, capitals and small letters.
#![allow(clippy::unwrap_used, reason = "test")]

use text_tools::{Conversion, LetterChange, SourceCharset, convert};
use typing_engine::OutputCharset;

fn changed(text: &str, changes: &[LetterChange]) -> String {
    let same = Conversion::new(SourceCharset::Unicode, OutputCharset::UnicodePrecomposed);
    convert(text, &same.with_changes(changes)).unwrap().text
}

#[test]
fn bo_dau_ca_dau_phu_dau_thanh_va_chu_d() {
    let bare = |text| changed(text, &[LetterChange::RemoveMarks]);
    assert_eq!(bare("Đường Nguyễn Huệ"), "Duong Nguyen Hue");
    assert_eq!(bare("ĐẶNG ỶỲỴ đặng"), "DANG YYY dang");
    assert_eq!(bare("Vie\u{323}\u{302}t"), "Viet");
}

#[test]
fn doi_hoa_thuong_thi_dau_giu_nguyen() {
    assert_eq!(
        changed("tiếng Việt ở đó", &[LetterChange::Upper]),
        "TIẾNG VIỆT Ở ĐÓ"
    );
    assert_eq!(
        changed("TIẾNG VIỆT Ở ĐÓ", &[LetterChange::Lower]),
        "tiếng việt ở đó"
    );
}

#[test]
fn chu_khong_phai_tieng_viet_so_dau_cau_va_xuong_dong_giu_nguyen() {
    let text = "ñ ß ø я 日 “123” – €\r\n\t;\n";
    for change in [
        LetterChange::RemoveMarks,
        LetterChange::Upper,
        LetterChange::Lower,
    ] {
        assert_eq!(changed(text, &[change]), text, "{change:?}");
    }
}

#[test]
fn van_ban_phong_chu_hoa_tcvn3_doi_sang_unicode_roi_thanh_chu_hoa() {
    // Written with small codes and shown as capitals by `.VnTimeH`.
    let from_font = Conversion::new(SourceCharset::Tcvn3, OutputCharset::UnicodePrecomposed);
    let text = "c\u{E9}ng h\u{DF}a";
    assert_eq!(convert(text, &from_font).unwrap().text, "cộng hòa");
    let capitals = from_font.with_changes(&[LetterChange::Upper]);
    assert_eq!(convert(text, &capitals).unwrap().text, "CỘNG HÒA");
}

#[test]
fn cac_phep_doi_chu_lam_theo_thu_tu_va_truoc_khi_doi_bang_ma() {
    let both = [LetterChange::RemoveMarks, LetterChange::Upper];
    assert_eq!(changed("Đường về", &both), "DUONG VE");
    let vni = Conversion::new(SourceCharset::VniWindows, OutputCharset::VniWindows);
    let vni = vni.with_changes(&[LetterChange::Upper]);
    assert_eq!(convert("tie\u{E1}ng", &vni).unwrap().text, "TIE\u{C1}NG");
}
