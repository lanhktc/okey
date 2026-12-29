//! Feature-Test — correct typing in a browser address bar that shows an inline-autocomplete
//! suggestion.

mod common;

use std::sync::Arc;

use common::*;
use windows_input_integration::application::InputCommand;
use windows_input_integration::domain::app_id::AppId;
use windows_input_integration::domain::catalog::CompatProfileCatalogFactory;
use windows_input_integration::domain::keystroke::NavKey;
use windows_input_integration::domain::profile::{CompatProfile, DeliveryStrategy};
use windows_input_integration::infrastructure::product_profiles::builtin_profiles;

#[test]
fn thanh_dia_chi_chrome_dang_hien_goi_y_go_tieengs_vieetj_thi_o_la_dung_tieng_viet() {
    for _ in 0..50 {
        let mut h = Harness::new();
        h.enter(&chrome_address_bar());
        h.type_text("tieengs vieetj");
        assert_eq!(h.content(), "tiếng việt");
        assert!(
            h.plans
                .borrow()
                .iter()
                .all(|s| *s == DeliveryStrategy::ClearSuggestionThenReplace)
        );
    }
}

#[test]
fn goi_y_tu_hoan_thanh_khong_bi_chen_vao_van_ban() {
    let mut h = Harness::new();
    h.enter(&chrome_address_bar());
    h.type_text("ddaau");
    assert_eq!(h.content(), "đâu");
    assert!(!h.content().contains(SUGGESTION));
    assert_eq!(
        h.screen.borrow().suggestion.iter().collect::<String>(),
        SUGGESTION,
        "the suggestion stays a suggestion"
    );
}

#[test]
fn neu_xoa_lui_thuong_o_thanh_dia_chi_co_goi_y_thi_chu_bi_sai_ly_do_can_chien_luoc_rieng() {
    let mut h = Harness::new();
    let chrome = AppId::from_image_path("chrome.exe").unwrap();
    let plain = CompatProfile::user(
        "chrome-thuong",
        vec![chrome],
        DeliveryStrategy::BackspaceThenInsert,
    );
    let (catalog, _) =
        CompatProfileCatalogFactory::build(&builtin_profiles(), vec![plain]).unwrap();
    h.command(InputCommand::SetCatalog(Arc::new(catalog)));
    h.enter(&chrome_address_bar());
    h.type_text("aa");
    assert_ne!(
        h.content(),
        "â",
        "the first Backspace only removes the suggestion"
    );
}

#[test]
fn sua_giua_cau_sau_phim_mui_ten_trai_khong_xoa_chu_sau_con_tro() {
    let mut h = Harness::new();
    h.enter(&chrome_address_bar());
    h.type_text("vie nam");
    for _ in 0..4 {
        h.nav(NavKey::Left);
    }
    h.type_text("aa");
    assert_eq!(h.content(), "vieâ nam");
    assert_eq!(
        h.plans.borrow().last(),
        Some(&DeliveryStrategy::BackspaceThenInsert)
    );
}

#[test]
fn sau_phim_end_lai_dung_chien_luoc_xoa_goi_y() {
    let mut h = Harness::new();
    h.enter(&chrome_address_bar());
    h.type_text("vie");
    h.nav(NavKey::Home);
    h.nav(NavKey::End);
    h.type_text(" aa");
    assert_eq!(h.content(), "vie â");
    assert_eq!(
        h.plans.borrow().last(),
        Some(&DeliveryStrategy::ClearSuggestionThenReplace)
    );
}

#[test]
fn click_chuot_trong_thanh_dia_chi_thi_khong_dung_chien_luoc_xoa_goi_y() {
    let mut h = Harness::new();
    h.enter(&chrome_address_bar());
    h.type_text("ab");
    h.click();
    h.wait(250_001);
    h.type_text("aa");
    assert_eq!(
        h.plans.borrow().last(),
        Some(&DeliveryStrategy::BackspaceThenInsert)
    );
}

#[test]
fn thanh_dia_chi_firefox_dang_hien_goi_y_thi_o_la_dung_tieng_viet() {
    let mut h = Harness::new();
    h.enter(&firefox_address_bar());
    h.type_text("tuooir trer nhacj vieejt");
    assert_eq!(h.content(), "tuổi trẻ nhạc việt");
    // Editing in the middle keeps the letters after the caret.
    h.nav(NavKey::Home);
    h.type_text("aan ");
    assert_eq!(h.content(), "ân tuổi trẻ nhạc việt");
}

#[test]
fn o_nhap_trong_trang_web_dung_chien_luoc_mac_dinh() {
    let mut h = Harness::new();
    h.enter(&chrome_page());
    h.type_text("aa");
    assert_eq!(h.content(), "â");
    let mut h2 = Harness::new();
    h2.enter(&firefox_page());
    h2.type_text("aa");
    assert_eq!(h2.content(), "â");
    for plans in [h.plans.borrow().clone(), h2.plans.borrow().clone()] {
        assert_eq!(plans, vec![DeliveryStrategy::BackspaceThenInsert]);
    }
}

#[test]
fn khi_uia_chua_tra_loi_qua_han_cho_thi_dung_tam_dau_hieu_cua_so_giao_dien_chromium() {
    let mut h = Harness::new();
    // The browser process is already known from an earlier field.
    h.enter(&chrome_page());
    h.enter_without_context(&chrome_address_bar());
    h.type_text("b");
    h.wait(250_001);
    // The word started while waiting stays untouched; the next word is served.
    h.type_text("a aa");
    assert_eq!(
        h.plans.borrow().last(),
        Some(&DeliveryStrategy::ClearSuggestionThenReplace)
    );
    assert_eq!(h.content(), "ba â");
}

#[test]
fn ctrl_mui_ten_trai_trong_thanh_dia_chi_thi_khong_dung_chien_luoc_xoa_goi_y() {
    let mut h = Harness::new();
    h.enter(&chrome_address_bar());
    h.type_text("vie nam");
    let ctrl = windows_input_integration::domain::keystroke::Modifiers {
        ctrl: true,
        ..windows_input_integration::domain::keystroke::Modifiers::NONE
    };
    h.key(
        windows_input_integration::domain::keystroke::KeyStroke::down(
            windows_input_integration::domain::keystroke::KeyKind::Navigation(NavKey::Left),
        )
        .with_modifiers(ctrl),
    );
    h.type_text("aa");
    assert_eq!(
        h.plans.borrow().last(),
        Some(&DeliveryStrategy::BackspaceThenInsert)
    );
}

#[test]
fn click_vao_cuoi_thanh_dia_chi_dang_co_tieu_diem_roi_go_thi_van_dung_chu() {
    let mut h = Harness::new();
    let bar = chrome_address_bar();
    h.enter(&bar);
    h.type_text("tieengs");
    // Click at the end of the text: the context thread re-reads the caret ~30 ms later.
    h.click();
    let mut after_click = bar.context.clone();
    after_click.caret_at_end = Some(true);
    h.context(after_click);
    h.type_text(" vieetj");
    assert_eq!(h.content(), "tiếng việt");
    assert_eq!(
        h.plans.borrow().last(),
        Some(&DeliveryStrategy::ClearSuggestionThenReplace)
    );
}

#[test]
fn click_vao_giua_thanh_dia_chi_roi_sua_thi_khong_xoa_chu_sau_con_tro() {
    let mut h = Harness::new();
    let bar = chrome_address_bar();
    h.enter(&bar);
    h.type_text("vie nam");
    h.click();
    {
        let mut s = h.screen.borrow_mut();
        s.caret = 3;
        s.suggestion.clear();
    }
    let mut after_click = bar.context.clone();
    after_click.caret_at_end = Some(false);
    h.context(after_click);
    h.type_text("aa");
    assert_eq!(h.content(), "vieâ nam");
    assert_eq!(
        h.plans.borrow().last(),
        Some(&DeliveryStrategy::BackspaceThenInsert)
    );
}

#[test]
fn uia_khong_cho_biet_vi_tri_con_tro_sau_click_thi_giu_cach_an_toan() {
    let mut h = Harness::new();
    let bar = chrome_address_bar();
    h.enter(&bar);
    h.type_text("ab");
    h.click();
    h.context(bar.context.clone());
    h.type_text(" aa");
    assert_eq!(
        h.plans.borrow().last(),
        Some(&DeliveryStrategy::BackspaceThenInsert)
    );
}

#[test]
fn vi_tri_con_tro_tu_ngu_canh_cu_khong_ghi_de_luc_nhan_tieu_diem_lai() {
    let mut h = Harness::new();
    let bar = chrome_address_bar();
    let mut stale = bar.context.clone();
    stale.caret_at_end = Some(false);
    // Cached context says "not at end"; focusing the bar again puts the caret at the end.
    h.context(stale);
    h.enter_without_context(&chrome_page());
    h.type_text("x");
    h.wait(250_001);
    h.enter_without_context(&bar);
    h.type_text("aa");
    assert_eq!(
        h.plans.borrow().last(),
        Some(&DeliveryStrategy::ClearSuggestionThenReplace)
    );
}

#[test]
fn click_trong_trang_firefox_roi_sang_thanh_dia_chi_thi_van_dung_chu() {
    let mut h = Harness::new();
    h.enter(&firefox_page());
    h.click();
    h.context(firefox_page().context);
    // Ctrl+L: for Windows it is the same window, only the context tells the difference.
    h.screen.borrow_mut().autocomplete = true;
    h.context(firefox_address_bar().context);
    h.type_text("tuooir trer");
    assert_eq!(h.content(), "tuổi trẻ");
}

#[test]
fn vua_nhay_vao_thanh_dia_chi_trinh_duyet_bao_thoang_qua_con_tro_khong_o_cuoi_thi_van_dung_chu() {
    // Measured with Firefox 162: the answer that comes with Ctrl+L is older than the selection
    // of the whole address that follows.
    let mut bar = firefox_address_bar();
    bar.context.caret_at_end = Some(false);
    let mut h = Harness::new();
    h.enter(&bar);
    h.type_text("tuooir trer");
    assert_eq!(h.content(), "tuổi trẻ");

    let mut h = Harness::new();
    h.enter(&firefox_page());
    h.click();
    h.context(firefox_page().context);
    h.screen.borrow_mut().autocomplete = true;
    h.context(bar.context);
    h.type_text("nhacj vieejt");
    assert_eq!(h.content(), "nhạc việt");
}
