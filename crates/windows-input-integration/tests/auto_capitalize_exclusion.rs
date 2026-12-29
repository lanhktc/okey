//! Feature-Test — automatic capitals and macros as they reach an application, and the list of
//! applications without automatic capitals.
#![allow(clippy::unwrap_used, reason = "tests")]

mod common;

use std::sync::Arc;

use common::*;
use typing_engine::{MacroTableFactory, RawMacroEntry, TableVersion, TypingOptions};
use windows_input_integration::application::InputCommand;
use windows_input_integration::domain::app_id::AppId;
use windows_input_integration::domain::options::InputOptions;
use windows_input_integration::domain::profile::DeliveryStrategy;

fn capitals(no_capitalize: &[&str]) -> InputOptions {
    let apps = no_capitalize.iter();
    InputOptions {
        typing: TypingOptions {
            auto_capitalize: true,
            ..TypingOptions::default()
        },
        no_capitalize: apps.map(|a| AppId::from_image_path(a).unwrap()).collect(),
        ..InputOptions::default()
    }
}

fn typed_in(field: &Field, options: InputOptions) -> String {
    let mut h = Harness::with_options(options);
    h.enter(field);
    h.type_text("xin chaof. banj");
    h.content()
}

#[test]
fn ung_dung_trong_danh_sach_loai_tru_thi_khong_tu_viet_hoa_ung_dung_khac_van_co() {
    let options = || capitals(&["code.exe"]);
    assert_eq!(typed_in(&vscode(), options()), "xin chào. bạn");
    // The first letter stays: after a focus change nobody knows what is before the caret.
    assert_eq!(typed_in(&notepad(), options()), "xin chào. Bạn");
}

#[test]
fn trinh_soan_ma_va_cua_so_dong_lenh_co_san_trong_danh_sach_loai_tru() {
    let defaults = InputOptions::default();
    for name in [
        "code.exe",
        "WindowsTerminal.exe",
        "devenv.exe",
        "cmd.exe",
        "clion64.exe",
    ] {
        let app = AppId::from_image_path(name).unwrap();
        assert!(defaults.is_without_capitals(&app), "{name}");
    }
    assert!(!defaults.typing.auto_capitalize, "off by default");
}

#[test]
fn loai_tru_chrome_thi_thanh_dia_chi_van_go_dung_tieng_viet() {
    let mut h = Harness::with_options(capitals(&["chrome.exe"]));
    h.enter(&chrome_address_bar());
    h.type_text("tieengs vieetj");
    assert_eq!(h.content(), "tiếng việt");
    let plans = h.plans.borrow();
    let special = DeliveryStrategy::ClearSuggestionThenReplace;
    assert!(plans.iter().all(|s| *s == special));
}

#[test]
fn bang_go_tat_moi_co_hieu_luc_tu_tu_go_tiep_theo() {
    let mut options = InputOptions::default();
    options.typing.macros = true;
    let mut h = Harness::with_options(options);
    h.enter(&notepad());
    h.type_text("vn ");
    let entries = [RawMacroEntry::new("vn", "Việt Nam")];
    let (table, _) = MacroTableFactory::build(&entries, TableVersion(0));
    h.command(InputCommand::ReplaceMacros(Arc::new(table)));
    h.type_text("vn ");
    assert_eq!(h.content(), "vn Việt Nam ");
}

#[test]
fn trong_cua_so_cua_okey_thi_tu_khoa_khong_bi_mo_rong_ngay_khi_dang_nhap() {
    let entries = [RawMacroEntry::new("vn", "Việt Nam")];
    let (table, _) = MacroTableFactory::build(&entries, TableVersion(0));
    let mut options = capitals(&[]);
    options.typing.macros = true;
    let mut h = Harness::with_options(options);
    h.command(InputCommand::ReplaceMacros(Arc::new(table)));
    h.enter(&okey_window());
    h.type_text("vn tieengs a. b ");
    assert_eq!(h.content(), "vn tiếng a. b ", "Vietnamese still works");
    h.screen.borrow_mut().text.clear();
    h.screen.borrow_mut().caret = 0;
    h.enter(&notepad());
    h.type_text("vn ");
    assert_eq!(h.content(), "Việt Nam ");
}
