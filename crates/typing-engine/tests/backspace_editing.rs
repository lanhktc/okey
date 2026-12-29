//! Feature-Test: Backspace and reset keep the composing state consistent.

mod common;
use common::{Field, telex, typed};
use typing_engine::{Decision, InputSignal, ResetReason};

#[test]
fn đã_gõ_tiếng_backspace_một_lần_rồi_gõ_tiếp_thì_phím_áp_lên_âm_tiết_còn_lại() {
    assert_eq!(typed(telex(), "tieengs<BS>x"), "tiễn");
    assert_eq!(typed(telex(), "tieengs<BS>g"), "tiếng");
    assert_eq!(typed(telex(), "tieengs<BS><BS>m"), "tiếm");
}

#[test]
fn backspace_hết_từ_thì_phím_sau_bắt_đầu_một_từ_mới() {
    assert_eq!(typed(telex(), "as<BS>ba"), "ba");
    assert_eq!(typed(telex(), "chaof <BS><BS>"), "chà");
}

#[test]
fn di_chuyển_con_trỏ_giữa_chừng_thì_từ_đang_gõ_được_đặt_lại_không_sửa_văn_bản_cũ() {
    assert_eq!(typed(telex(), "hoa<RESET>f"), "hoaf");
    assert_eq!(typed(telex(), "tieeng<RESET>s"), "tiêngs");
}

#[test]
fn đặt_lại_không_bao_giờ_sinh_thay_thế_văn_bản() {
    let mut field = Field::new(telex());
    field.type_keys("tieeng");
    for reason in [
        ResetReason::WindowChanged,
        ResetReason::CaretMoved,
        ResetReason::MouseClick,
    ] {
        assert_eq!(
            field.send(InputSignal::Reset(reason)),
            Decision::PassThrough
        );
    }
    assert_eq!(field.session.composing_len(), 0);
    assert_eq!(field.text(), "tiêng");
}

#[test]
fn backspace_trong_từ_đã_đông_cứng_rồi_sửa_lại_thì_từ_gõ_tiếp_được() {
    assert_eq!(typed(telex(), "ddk<BS>as"), "đá");
    assert_eq!(typed(telex(), "bk<BS>as"), "bá");
}
