//! Feature-Test: typing Vietnamese with Telex.

mod common;
use common::{telex, typed};

#[test]
fn gõ_telex_tieengs_vieetj_thì_ra_tiếng_việt() {
    assert_eq!(typed(telex(), "tieengs vieetj"), "tiếng việt");
}

#[test]
fn gõ_lặp_phím_dấu_ass_thì_dấu_bị_huỷ_và_còn_ký_tự_gốc_as() {
    assert_eq!(typed(telex(), "ass"), "as");
    assert_eq!(typed(telex(), "aaa"), "aa");
    assert_eq!(typed(telex(), "ddd"), "dd");
}

#[test]
fn từ_đã_huỷ_dấu_bằng_phím_lặp_thì_không_bị_tự_khôi_phục_ở_kết_thúc_từ() {
    assert_eq!(typed(telex(), "ass "), "as ");
    assert_eq!(typed(telex(), "aaa "), "aa ");
    assert_eq!(typed(telex(), "ddd."), "dd.");
}

#[test]
fn gõ_dấu_sau_cả_từ_hay_giữa_từ_thì_dấu_đều_đặt_đúng_nguyên_âm() {
    assert_eq!(typed(telex(), "tieengs"), "tiếng");
    assert_eq!(typed(telex(), "tieesng"), "tiếng");
    assert_eq!(typed(telex(), "tiengse"), "tiếng");
    assert_eq!(typed(telex(), "nguoiwf"), "người");
}

#[test]
fn đủ_bảng_phím_telex_aa_aw_oo_ee_ow_uw_w_dd_sfrxj_và_z_bỏ_dấu() {
    assert_eq!(typed(telex(), "caan"), "cân");
    assert_eq!(typed(telex(), "trawng"), "trăng");
    assert_eq!(typed(telex(), "coo"), "cô");
    assert_eq!(typed(telex(), "kee"), "kê");
    assert_eq!(typed(telex(), "bow"), "bơ");
    assert_eq!(typed(telex(), "tuw"), "tư");
    assert_eq!(typed(telex(), "w"), "ư");
    assert_eq!(typed(telex(), "ddi"), "đi");
    assert_eq!(typed(telex(), "as af ar ax aj"), "á à ả ã ạ");
    assert_eq!(typed(telex(), "asz"), "a");
}

#[test]
fn phím_điều_khiển_dấu_viết_hoa_hay_thường_có_cùng_tác_dụng_như_as_hoa_ra_á_hoa() {
    assert_eq!(typed(telex(), "AS"), "Á");
    assert_eq!(typed(telex(), "As"), "Á");
    assert_eq!(typed(telex(), "VIEETJ"), "VIỆT");
}
