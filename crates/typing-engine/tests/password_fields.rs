//! Feature-Test (engine part): password fields always pass keys through.

mod common;
use common::{Field, signals, telex};
use typing_engine::{Decision, FieldContext};

#[test]
fn ô_mật_khẩu_thì_mọi_tín_hiệu_đều_chuyển_nguyên_phím() {
    let mut field = Field::new(telex());
    field.context = FieldContext::Password;
    for signal in signals("tieengs vieetj<BS><RESET>aa<ENTER>") {
        assert_eq!(field.send(signal), Decision::PassThrough);
        assert_eq!(field.session.composing_len(), 0);
    }
    assert_eq!(field.text(), "tieengs vieet\n".replace("\n", "aa\n"));
}

#[test]
fn chuyển_sang_ô_mật_khẩu_giữa_từ_thì_từ_đang_gõ_bị_xoá_khỏi_bộ_đệm() {
    let mut field = Field::new(telex());
    field.type_keys("tieen");
    assert_eq!(field.session.composing_len(), 4);
    field.context = FieldContext::Password;
    field.type_keys("s");
    assert_eq!(field.session.composing_len(), 0);
    field.context = FieldContext::Normal;
    field.type_keys("s");
    assert_eq!(field.text(), "tiênss");
}
