//! Feature-Test — password fields (Windows and web) are never transformed.

mod common;

use common::*;
use windows_input_integration::domain::context::{FieldKind, FocusHint};

#[test]
fn o_mat_khau_chuan_cua_windows_go_aa_thi_nhan_aa() {
    let mut h = Harness::new();
    let mut f = notepad();
    f.focus.hint = FocusHint::Win32Edit { password: true };
    f.context.field = FieldKind::Password;
    h.enter(&f);
    h.type_text("aa vieetj");
    assert_eq!(h.content(), "aa vieetj");
    assert_eq!(
        h.pipeline.coordinator().composing_len(),
        0,
        "nothing buffered"
    );
}

#[test]
fn o_mat_khau_windows_duoc_nhan_ra_ngay_ca_khi_ngu_canh_chua_ve() {
    let mut h = Harness::new();
    let mut f = notepad();
    f.focus.hint = FocusHint::Win32Edit { password: true };
    h.enter_without_context(&f);
    h.type_text("aa");
    assert_eq!(h.content(), "aa");
}

#[test]
fn o_mat_khau_tren_web_go_aa_thi_nhan_aa() {
    let mut h = Harness::new();
    let mut f = chrome_page();
    f.context.field = FieldKind::Password;
    h.enter(&f);
    h.type_text("aa");
    assert_eq!(h.content(), "aa");
}

#[test]
fn trong_luc_cho_ngu_canh_o_trinh_duyet_phim_duoc_nhuong_nguyen_ban() {
    let mut h = Harness::new();
    let mut f = chrome_page();
    f.context.field = FieldKind::Password;
    h.enter_without_context(&f);
    h.type_text("aa");
    assert_eq!(
        h.content(),
        "aa",
        "not transformed before the field kind is known"
    );
    h.context(f.context.clone());
    h.type_text("aa");
    assert_eq!(h.content(), "aaaa");
}

#[test]
fn cho_ngu_canh_qua_250_ms_thi_xu_ly_nhu_o_thuong() {
    let mut h = Harness::new();
    h.enter_without_context(&chrome_page());
    h.type_text("a");
    h.wait(249_000);
    h.type_text("a");
    assert_eq!(h.content(), "aa", "still waiting at 249 ms");
    h.wait(2_000);
    h.type_text(" aa");
    assert_eq!(
        h.content(),
        "aa â",
        "unknown field kind is handled as an ordinary field"
    );
}

#[test]
fn khong_nhan_dien_duoc_loai_o_thi_hanh_vi_nhu_o_thuong() {
    let mut h = Harness::new();
    let mut f = chrome_page();
    f.context.field = FieldKind::Unknown;
    h.enter(&f);
    // UI Automation could not tell: after the 250 ms wait the field is handled as ordinary.
    h.wait(250_001);
    h.type_text("aa");
    assert_eq!(h.content(), "â");
}

#[test]
fn ung_dung_win32_khong_co_khoang_cho_ngu_canh() {
    let mut h = Harness::new();
    h.enter_without_context(&notepad());
    h.type_text("aa");
    assert_eq!(h.content(), "â");
}

#[test]
fn uia_tra_loi_nhung_chua_biet_loai_o_thi_van_cho_toi_han_250_ms() {
    let mut h = Harness::new();
    let mut f = chrome_page();
    f.context.field = FieldKind::Unknown;
    h.enter_without_context(&f);
    h.type_text("a");
    h.context(f.context.clone());
    h.type_text("a");
    assert_eq!(
        h.content(),
        "aa",
        "still waiting: the answer did not tell the field kind"
    );
    h.wait(250_001);
    h.type_text(" aa");
    assert_eq!(h.content(), "aa â");
}

#[test]
fn tab_sang_o_khac_trong_cung_trang_web_thi_cho_ngu_canh_lai_truoc_khi_go() {
    let mut h = Harness::new();
    h.enter(&chrome_page());
    h.type_text("vieetj");
    assert_eq!(h.content(), "việt");
    h.type_text("\t");
    h.type_text("aa");
    assert_eq!(
        h.content(),
        "việt\taa",
        "the next field might be a password field"
    );
    let mut password = chrome_page();
    password.context.field = FieldKind::Password;
    h.context(password.context);
    h.type_text("aa");
    assert_eq!(h.content(), "việt\taaaa");
}

#[test]
fn bam_chuot_sang_o_khac_trong_trang_web_thi_cho_ngu_canh_lai() {
    let mut h = Harness::new();
    h.enter(&chrome_page());
    h.click();
    h.type_text("aa");
    assert_eq!(h.content(), "aa");
}

#[test]
fn bam_chuot_trong_o_mat_khau_web_khong_lam_mat_nhan_dien_o_mat_khau() {
    let mut h = Harness::new();
    let mut f = chrome_page();
    f.context.field = FieldKind::Password;
    h.enter(&f);
    h.click();
    h.wait(250_001);
    h.type_text("aa");
    assert_eq!(
        h.content(),
        "aa",
        "no new context: the field is still a password field"
    );
}

#[test]
fn o_mat_khau_trong_ung_dung_store_khong_bi_them_dau_ke_ca_khi_go_ngay() {
    let mut h = Harness::new();
    let mut f = store_app(900, "SystemSettings.exe");
    f.context.field = FieldKind::Password;
    h.enter_without_context(&f);
    h.type_text("aa");
    assert_eq!(h.content(), "aa", "not known yet");
    h.context(f.context);
    h.type_text("aa");
    assert_eq!(h.content(), "aaaa");
}

#[test]
fn o_thuong_trong_ung_dung_store_go_duoc_tieng_viet_ngay_khi_biet_loai_o() {
    let mut h = Harness::new();
    h.enter(&store_app(900, "Microsoft.Notes.exe"));
    h.type_text("aa");
    assert_eq!(h.content(), "â");
}

#[test]
fn chuyen_o_trong_ung_dung_store_thi_doi_biet_loai_o_moi_go_tieng_viet() {
    let mut h = Harness::new();
    let mut f = store_app(900, "SystemSettings.exe");
    h.enter(&f);
    h.type_text("aan\t");
    // Same window for Windows: only the new context tells that this is a password field.
    h.type_text("aa");
    f.context.field = FieldKind::Password;
    h.context(f.context);
    h.type_text("oo");
    assert_eq!(h.content(), "ân\taaoo");
}

#[test]
fn o_tim_kiem_cua_menu_start_go_duoc_ngay_khong_phai_cho() {
    let mut h = Harness::new();
    h.enter_without_context(&start_menu());
    h.type_text("vieetj");
    assert_eq!(h.content(), "việt");
}

#[test]
fn hop_dang_nhap_cua_windows_khong_bao_gio_bi_them_dau_ke_ca_phim_dau_tien() {
    let mut h = Harness::new();
    let mut f = store_app(950, r"C:\Windows\System32\CredentialUIBroker.exe");
    f.focus.hint = FocusHint::SignInDialog;
    // Windows does not tell which field of this dialog is focused.
    f.context.field = FieldKind::Password;
    h.enter_without_context(&f);
    h.type_text("hoos");
    h.context(f.context);
    h.type_text("maas");
    assert_eq!(h.content(), "hoosmaas");
    h.enter(&notepad());
    h.type_text("hoos");
    assert_eq!(h.content(), "hố", "elsewhere nothing changed");
}

#[test]
fn da_biet_la_o_mat_khau_thi_mot_lan_khong_doc_duoc_khong_lam_quen() {
    for mut f in [chrome_page(), store_app(900, "SystemSettings.exe")] {
        let mut h = Harness::new();
        f.context.field = FieldKind::Password;
        h.enter(&f);
        h.type_text("a");
        // The context is computed again (another application went full screen) and UI
        // Automation does not answer this time.
        f.context.field = FieldKind::Unknown;
        h.context(f.context.clone());
        h.type_text("aas");
        assert_eq!(h.content(), "aaas");
        f.context.field = FieldKind::Normal;
        h.context(f.context);
        h.type_text(" aan");
        assert_eq!(h.content(), "aaas ân", "a definite answer counts");
    }
}

#[test]
fn bam_tab_hai_lan_lien_tiep_thi_van_doi_biet_o_cuoi_cung() {
    let mut f = store_app(900, "SystemSettings.exe");
    let mut h = Harness::new();
    h.enter(&f);
    h.type_text("\t");
    h.wait(200_000);
    h.type_text("\t");
    h.wait(60_000);
    h.type_text("aa");
    assert_eq!(h.content(), "\t\taa", "the second Tab starts a new wait");

    let mut h = Harness::new();
    h.enter(&f);
    h.type_text("\t");
    let between = h.pipeline.coordinator().field_epoch();
    h.type_text("\t");
    // The answer about the field in between comes late: it says nothing about this one.
    f.context.field_epoch = between;
    h.late_context(f.context.clone());
    h.type_text("aa");
    f.context.field = FieldKind::Password;
    h.context(f.context);
    h.type_text("oo");
    assert_eq!(h.content(), "\t\taaoo");
}

#[test]
fn ung_dung_xaml_ngoai_khung_store_bam_tab_sang_o_mat_khau_thi_khong_them_dau() {
    let mut f = store_app(901, "WinUi3App.exe");
    f.focus.hint = FocusHint::Xaml;
    let mut h = Harness::new();
    h.enter(&f);
    h.type_text("lan\taas");
    assert_eq!(h.content(), "lan\taas");
    f.context.field = FieldKind::Password;
    h.context(f.context);
    assert_eq!(h.pipeline.coordinator().composing_len(), 0);
}

#[test]
fn trong_terminal_bam_tab_xong_go_tieng_viet_duoc_ngay() {
    let mut f = store_app(902, "WindowsTerminal.exe");
    f.focus.hint = FocusHint::Xaml;
    f.context.field = FieldKind::Unknown;
    let mut h = Harness::new();
    h.enter(&f);
    h.type_text("cd\tvieejt");
    assert_eq!(h.content(), "cd\tviệt");
}

#[test]
fn o_mat_khau_trong_trang_web_nhung_khong_bi_them_dau() {
    let mut f = embedded_page();
    f.context.field = FieldKind::Password;
    let mut h = Harness::new();
    h.enter_without_context(&f);
    h.type_text("maas");
    h.context(f.context);
    h.type_text("hoos");
    assert_eq!(h.content(), "maashoos");
}
