//! Feature-Test: capitalize the first letter of a sentence (off by default).

mod common;
use common::{Field, telex, typed};
use typing_engine::{FieldContext, TypingOptions};

fn capitalize() -> TypingOptions {
    TypingOptions {
        auto_capitalize: true,
        ..telex()
    }
}

#[test]
fn bật_tự_viết_hoa_gõ_xin_chào_chấm_bạn_thì_bạn_được_viết_hoa() {
    assert_eq!(
        typed(capitalize(), "<RESET>xin chaof. banj"),
        "xin chào. Bạn"
    );
}

#[test]
fn bật_tự_viết_hoa_chữ_đầu_phiên_và_sau_xuống_dòng_được_viết_hoa() {
    assert_eq!(typed(capitalize(), "xin chaof<ENTER>banj"), "Xin chào\nBạn");
    assert_eq!(
        typed(capitalize(), "<RESET>ddi ddaau? veef! ddaay"),
        "đi đâu? Về! Đây"
    );
}

#[test]
fn không_tự_viết_hoa_sau_chữ_viết_tắt_có_dấu_chấm_như_vv_và_tp() {
    assert_eq!(
        typed(capitalize(), "<RESET>sach, vowr v.v. con"),
        "sach, vở v.v. con"
    );
    assert_eq!(typed(capitalize(), "<RESET>ow TP. hcm"), "ơ TP. hcm");
}

#[test]
fn không_tự_viết_hoa_sau_chuỗi_giống_địa_chỉ_web_hoặc_email() {
    assert_eq!(
        typed(capitalize(), "<RESET>xem vnexpress.net. tin"),
        "xem vnexpress.net. tin"
    );
    assert_eq!(
        typed(capitalize(), "<RESET>gui a@b.vn. nhes"),
        "gui a@b.vn. nhé"
    );
}

#[test]
fn xoá_ngay_chữ_hoa_vừa_tự_tạo_bằng_backspace_thì_lần_gõ_lại_giữ_chữ_thường() {
    assert_eq!(typed(capitalize(), "<RESET>het. b<BS>banj"), "het. bạn");
}

#[test]
fn xoá_hết_từ_đầu_câu_bằng_backspace_thì_chữ_gõ_lại_vẫn_được_viết_hoa() {
    assert_eq!(
        typed(capitalize(), "<RESET>het. ab<BS><BS>banj"),
        "het. Bạn"
    );
    assert_eq!(typed(capitalize(), "<RESET>het. 1<BS>banj"), "het. Bạn");
}

#[test]
fn dấu_đóng_ngoặc_hoặc_ngoặc_kép_sau_dấu_chấm_vẫn_kết_thúc_câu() {
    assert_eq!(typed(capitalize(), "<RESET>het.\" xin"), "het.\" Xin");
    assert_eq!(typed(capitalize(), "<RESET>het.) xin"), "het.) Xin");
}

#[test]
fn ứng_dụng_trong_danh_sách_tắt_tự_viết_hoa_thì_không_tự_viết_hoa() {
    let mut field = Field::new(capitalize());
    field.context = FieldContext::CapitalizationExcluded;
    field.type_keys("xin chaof. banj");
    assert_eq!(field.text(), "xin chào. bạn");
}

#[test]
fn mặc_định_tự_viết_hoa_đang_tắt() {
    assert_eq!(typed(telex(), "xin chaof. banj"), "xin chào. bạn");
}
