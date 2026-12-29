//! Feature-Test: restore the raw keys of a non-Vietnamese word at the word boundary.

mod common;
use common::{telex, typed};
use typing_engine::TypingOptions;

fn restore(on: bool) -> TypingOptions {
    TypingOptions {
        auto_restore: on,
        ..telex()
    }
}

#[test]
fn bật_tự_khôi_phục_gõ_text_rồi_dấu_cách_thì_ra_text_không_phải_tẽt() {
    assert_eq!(typed(restore(true), "text "), "text ");
}

#[test]
fn bật_tự_khôi_phục_gõ_tieengs_rồi_dấu_cách_thì_vẫn_là_tiếng() {
    assert_eq!(typed(restore(true), "tieengs "), "tiếng ");
}

#[test]
fn tắt_tự_khôi_phục_thì_không_có_biến_đổi_ngược_nào() {
    assert_eq!(typed(restore(false), "text "), "tẽt ");
}

#[test]
fn tự_khôi_phục_áp_dụng_ở_dấu_câu_và_enter() {
    assert_eq!(typed(restore(true), "text."), "text.");
    assert_eq!(typed(restore(true), "text<ENTER>"), "text\n");
    assert_eq!(typed(restore(true), "next,"), "next,");
    assert_eq!(typed(restore(true), "windows "), "windows ");
}

#[test]
fn tự_khôi_phục_chỉ_thay_từ_vừa_kết_thúc_không_chạm_văn_bản_trước() {
    assert_eq!(
        typed(restore(true), "tieengs text vieetj "),
        "tiếng text việt "
    );
}
