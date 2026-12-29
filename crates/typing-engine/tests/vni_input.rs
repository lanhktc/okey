//! Feature-Test: typing Vietnamese with VNI.

mod common;
use common::{typed, vni};

#[test]
fn gõ_vni_tie6ng1_vie65t_thì_ra_tiếng_việt() {
    assert_eq!(typed(vni(), "tie6ng1 vie65t"), "tiếng việt");
}

#[test]
fn gõ_vni_d9_thì_ra_đ() {
    assert_eq!(typed(vni(), "d9"), "đ");
    assert_eq!(typed(vni(), "d9i"), "đi");
}

#[test]
fn đủ_bảng_phím_vni_1_đến_5_đặt_dấu_6_mũ_7_móc_8_trăng_9_gạch_0_bỏ_dấu() {
    assert_eq!(typed(vni(), "a1 a2 a3 a4 a5"), "á à ả ã ạ");
    assert_eq!(typed(vni(), "ca6n co6 ke6"), "cân cô kê");
    assert_eq!(typed(vni(), "bo7 tu7 ngu7o7i2"), "bơ tư người");
    assert_eq!(typed(vni(), "tra8ng"), "trăng");
    assert_eq!(typed(vni(), "a10"), "a");
}

#[test]
fn gõ_lặp_phím_số_a11_thì_dấu_bị_huỷ_và_còn_a1() {
    assert_eq!(typed(vni(), "a11"), "a1");
    assert_eq!(typed(vni(), "a11 "), "a1 ");
}

#[test]
fn vni_chữ_cái_telex_không_phải_phím_dấu() {
    assert_eq!(typed(vni(), "as"), "as");
    assert_eq!(typed(vni(), "dd"), "dd");
}
