//! Feature-Test: old / new tone placement style.

mod common;
use common::{Field, style, telex, typed};
use typing_engine::{ToneStyle, TypingOptions};

#[test]
fn kiểu_đặt_dấu_mới_gõ_hoaf_thuys_thì_ra_hoà_thuý() {
    assert_eq!(
        typed(style(telex(), ToneStyle::New), "hoaf thuys"),
        "hoà thuý"
    );
}

#[test]
fn kiểu_đặt_dấu_cũ_gõ_hoaf_thuys_thì_ra_hòa_thúy() {
    assert_eq!(
        typed(style(telex(), ToneStyle::Old), "hoaf thuys"),
        "hòa thúy"
    );
}

#[test]
fn vần_có_âm_cuối_thì_hai_kiểu_đặt_dấu_như_nhau() {
    for s in [ToneStyle::Old, ToneStyle::New] {
        assert_eq!(typed(style(telex(), s), "hoanf toans"), "hoàn toán");
    }
}

#[test]
fn đổi_kiểu_đặt_dấu_có_hiệu_lực_ngay_từ_từ_tiếp_theo_không_cần_khởi_động_lại() {
    let mut field = Field::new(style(telex(), ToneStyle::Old));
    field.type_keys("hoaf ");
    field
        .session
        .set_options(TypingOptions {
            tone_style: ToneStyle::New,
            ..telex()
        })
        .expect("valid options");
    field.type_keys("hoaf");
    assert_eq!(field.text(), "hòa hoà");
}

#[test]
fn đổi_tuỳ_chọn_giữa_từ_thì_không_sửa_văn_bản_đã_gõ() {
    let mut field = Field::new(style(telex(), ToneStyle::Old));
    field.type_keys("hoaf");
    field
        .session
        .set_options(TypingOptions {
            tone_style: ToneStyle::New,
            ..telex()
        })
        .expect("valid options");
    assert_eq!(field.session.composing_len(), 0);
    field.type_keys("s");
    assert_eq!(field.text(), "hòas");
}
