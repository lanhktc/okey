//! Feature-Test — floating button.
#![allow(clippy::unwrap_used, reason = "tests")]

mod common;

use common::*;
use desktop_shell::application::menu::MenuCommand;
use desktop_shell::application::settings_form::FieldId;
use desktop_shell::domain::floating::{Screen, place_button};
use desktop_shell::domain::language::UiLanguage;
use desktop_shell::domain::tray::TrayGlyph;
use typing_engine::InputMode;
use windows_input_integration::domain::context::Fullscreen;
use windows_input_integration::domain::events::InputEvent;
use windows_input_integration::domain::mode::ModeSource;
use windows_input_integration::domain::support::{SupportStatus, UnsupportedReason};

const FLOATING: usize = 4;
const SCREEN: Screen = Screen {
    left: 0,
    top: 0,
    right: 1920,
    bottom: 1040,
    dpi: 96,
};

fn foreground(fullscreen: Fullscreen) -> InputEvent {
    InputEvent::ForegroundChanged {
        fullscreen,
        support: SupportStatus::Supported,
    }
}

#[test]
fn mac_dinh_nut_noi_hien_va_doi_theo_che_do_ngay_khi_co_su_kien() {
    let mut w = World::new();
    let view = w.app.button_view();
    assert!(view.visible);
    assert_eq!(view.glyph, TrayGlyph::Vietnamese);
    w.mode(InputMode::English, ModeSource::UserToggle);
    assert_eq!(w.app.button_view().glyph, TrayGlyph::English);
    w.events([InputEvent::TargetUnsupported {
        reason: UnsupportedReason::HigherPrivilege,
    }]);
    assert_eq!(w.app.button_view().glyph, TrayGlyph::Unsupported);
}

#[test]
fn trinh_doc_man_hinh_doc_duoc_trang_thai_cua_nut_theo_ngon_ngu_giao_dien() {
    let mut w = World::new();
    assert_eq!(
        w.app.button_view().name,
        "OKey — Tiếng Việt · Telex · Unicode"
    );
    w.mode(InputMode::English, ModeSource::Tray);
    assert_eq!(w.app.button_view().name, "OKey — Tiếng Anh");
    w.open_page(3);
    w.select(FieldId::Language, 1);
    assert_eq!(w.app.button_view().name, "OKey — English");
}

#[test]
fn ung_dung_toan_man_hinh_thi_nut_an_thoat_toan_man_hinh_thi_hien_lai() {
    let mut w = World::new();
    w.events([foreground(Fullscreen::Yes)]);
    assert!(!w.app.button_view().visible);
    w.events([foreground(Fullscreen::No)]);
    assert!(w.app.button_view().visible);
    w.events([foreground(Fullscreen::Unknown)]);
    assert!(w.app.button_view().visible, "unknown is not full screen");
}

#[test]
fn bam_f11_trong_cung_mot_cua_so_thi_nut_cung_an_va_hien_lai() {
    // The foreground window does not change: only the taskbar tells.
    let mut w = World::new();
    w.app.full_screen_changed(true);
    assert!(!w.app.button_view().visible);
    w.app.full_screen_changed(false);
    assert!(w.app.button_view().visible);
    // Entered with a window change, left with F11.
    w.events([foreground(Fullscreen::Yes)]);
    w.app.full_screen_changed(true);
    w.app.full_screen_changed(false);
    assert!(w.app.button_view().visible);
    // The two sources disagree: hidden.
    w.app.full_screen_changed(true);
    w.events([foreground(Fullscreen::No)]);
    assert!(!w.app.button_view().visible);
}

#[test]
fn tat_nut_noi_tu_khay_hoac_cai_dat_thi_chi_con_bieu_tuong_khay_va_bat_lai_duoc() {
    let mut w = World::new();
    w.choose(MenuCommand::ShowFloatingButton(false));
    assert!(!w.app.button_view().visible);
    assert!(!w.settings.borrow().stored.floating.enabled);
    w.choose(MenuCommand::ShowFloatingButton(true));
    assert!(w.app.button_view().visible);
    w.open_page(FLOATING);
    assert!(w.is_on(FieldId::FloatingEnabled));
    w.toggle(FieldId::FloatingEnabled, false);
    assert!(!w.app.button_view().visible);
    assert!(
        w.input.borrow().options.is_empty(),
        "typing is not disturbed"
    );
}

#[test]
fn vi_tri_da_keo_duoc_nho_va_dua_ve_mac_dinh_duoc() {
    let mut w = World::new();
    assert_eq!(w.app.button_view().position, None);
    w.app.button_moved((100, 200), &[SCREEN]);
    let stored = w.settings.borrow().stored.clone();
    let mut next = World::after(Before {
        settings: stored,
        ..Before::default()
    });
    let place = place_button(next.app.button_view().position, &[SCREEN]);
    assert_eq!(place, Some((100, 200, 44)));
    next.open_page(FLOATING);
    assert!(next.field(FieldId::FloatingReset).unwrap().enabled);
    next.press(FieldId::FloatingReset);
    assert_eq!(next.app.button_view().position, None);
    assert!(!next.field(FieldId::FloatingReset).unwrap().enabled);
}

#[test]
fn trang_nut_noi_co_trong_cai_dat_ca_hai_ngon_ngu() {
    for (language, title) in [
        (UiLanguage::Vietnamese, "Nút nổi và widget"),
        (UiLanguage::English, "Button and widget"),
    ] {
        let mut w = World::after(Before {
            language: Some(language),
            ..Before::default()
        });
        w.open_page(FLOATING);
        assert_eq!(w.view().pages.get(FLOATING), Some(&title));
    }
}

#[test]
fn thanh_tac_vu_bao_toan_man_hinh_thi_phan_nhap_lieu_xem_lai_cua_so_dang_go() {
    let mut w = World::new();
    assert_eq!(w.input.borrow().rechecks, 0);
    w.app.full_screen_changed(true);
    w.app.full_screen_changed(false);
    assert_eq!(w.input.borrow().rechecks, 2);
}
