//! Feature-Test: only transform into valid Vietnamese syllables (switchable).

mod common;
use common::{telex, typed};
use typing_engine::TypingOptions;

fn spell(on: bool) -> TypingOptions {
    TypingOptions {
        spell_check: on,
        auto_restore: false,
        ..telex()
    }
}

#[test]
fn bật_kiểm_tra_chính_tả_phím_dấu_tạo_âm_tiết_sai_thì_được_giữ_là_ký_tự_thường() {
    assert_eq!(typed(spell(true), "tacf"), "tacf");
    assert_eq!(typed(spell(true), "kas"), "kas");
    assert_eq!(typed(spell(true), "gej"), "gej");
}

#[test]
fn tắt_kiểm_tra_chính_tả_thì_cùng_chuỗi_phím_vẫn_được_biến_đổi() {
    assert_eq!(typed(spell(false), "tacf"), "tàc");
    assert_eq!(typed(spell(false), "kas"), "ká");
}

#[test]
fn từ_không_thể_là_tiếng_việt_thì_mọi_phím_sau_là_ký_tự_thường() {
    assert_eq!(typed(spell(true), "class"), "class");
    assert_eq!(typed(spell(true), "facebook"), "facebook");
    assert_eq!(typed(spell(true), "zoos"), "zoos");
}

#[test]
fn bật_kiểm_tra_chính_tả_từ_hợp_lệ_vẫn_được_biến_đổi_bình_thường() {
    assert_eq!(typed(spell(true), "ddaauf"), "đầu");
    assert_eq!(typed(spell(true), "nghieeng"), "nghiêng");
}
