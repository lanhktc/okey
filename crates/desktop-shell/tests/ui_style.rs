//! Feature-Test — the user chooses how OKey looks.
//!
//! @aidlc-unit desktop-shell
//! @aidlc-story US-desktop-shell-ui-style
#![allow(clippy::unwrap_used, clippy::panic, reason = "tests")]

mod common;

use common::disk::{Disk, dir};
use common::*;
use desktop_shell::application::clock::ClockTime;
use desktop_shell::application::countdown::{Now, TimerInput};
use desktop_shell::application::ports::{LoadNotice, SettingsStore};
use desktop_shell::application::settings_form::{Control, FieldId};
use desktop_shell::application::shell::Effect;
use desktop_shell::application::widget::{PageView, WidgetInput};
use desktop_shell::domain::language::UiLanguage;
use desktop_shell::domain::settings::{SettingChange, UserSettings};
use desktop_shell::domain::ui_style::UiStyle;
use desktop_shell::infrastructure::storage::codec::{decode_settings, encode_settings};
use desktop_shell::infrastructure::storage::file_store::{FileStore, SETTINGS_FILE};
use typing_engine::InputMode;
use windows_input_integration::domain::mode::ModeSource;

const GENERAL: usize = 3;
const PENCIL: usize = 1;

/// A shell where the user chose the pencil earlier.
fn with_pencil() -> World {
    World::after(Before {
        settings: UserSettings::default().with(SettingChange::Style(UiStyle::Pencil)),
        ..Before::default()
    })
}

fn now() -> Now {
    Now {
        ticks: 1_000,
        time: ClockTime {
            year: 2026,
            month: 12,
            day: 31,
            weekday: 4,
            hour: 9,
            minute: 30,
            second: 0,
            millisecond: 0,
        },
    }
}

#[test]
fn chua_chon_thi_giao_dien_la_kieu_mac_dinh() {
    let mut w = World::new();
    assert_eq!(w.app.style(), UiStyle::Standard);
    w.open_page(GENERAL);
    assert_eq!(w.selected(FieldId::UiStyle), 0);
    assert_eq!(w.settings.borrow().saves, 0, "nothing chosen for the user");
}

#[test]
fn file_cai_dat_cu_khong_co_kieu_giao_dien_thi_van_la_mac_dinh_va_khong_bao_loi() {
    let old = "schema = 1\nlanguage = \"en\"\n[typing]\ninput_method = \"vni\"\n";
    let disk = Disk::default();
    disk.put(SETTINGS_FILE, old);
    let loaded = SettingsStore::load(&mut FileStore::new(disk, Some(dir())));
    assert_eq!(loaded.value.style, UiStyle::Standard);
    assert_eq!(loaded.notice, None);
}

#[test]
fn chon_but_chi_thi_doi_ngay_va_luu_khong_can_bam_ok() {
    let mut w = World::new();
    w.open_page(GENERAL);
    w.select(FieldId::UiStyle, PENCIL);
    assert_eq!(w.app.style(), UiStyle::Pencil);
    assert_eq!(w.selected(FieldId::UiStyle), PENCIL);
    assert_eq!(w.settings.borrow().stored.style, UiStyle::Pencil);
    w.select(FieldId::UiStyle, 0);
    assert_eq!(w.app.style(), UiStyle::Standard);
    w.select(FieldId::UiStyle, 7);
    assert_eq!(w.app.style(), UiStyle::Standard, "there is no such look");
    assert_eq!(w.settings.borrow().saves, 2);
}

#[test]
fn kieu_da_chon_duoc_giu_cho_lan_mo_sau() {
    assert_eq!(with_pencil().app.style(), UiStyle::Pencil);
    for style in UiStyle::ALL {
        let settings = UserSettings::default().with(SettingChange::Style(style));
        let read = decode_settings(encode_settings(&settings).as_bytes()).unwrap();
        assert_eq!(read.value, settings);
        assert!(!read.some_reset);
    }
}

#[test]
fn kieu_la_trong_file_thi_ve_mac_dinh_va_nguoi_dung_duoc_bao() {
    for value in ["\"crayon\"", "1", "true"] {
        let disk = Disk::default();
        disk.put(
            SETTINGS_FILE,
            &format!("schema = 1\nlook = {value}\nlanguage = \"en\"\n"),
        );
        let loaded = SettingsStore::load(&mut FileStore::new(disk, Some(dir())));
        assert_eq!(loaded.value.style, UiStyle::Standard);
        assert_eq!(loaded.value.language, Some(UiLanguage::English));
        assert_eq!(loaded.notice, Some(LoadNotice::SomeEntriesReset));
    }
}

#[test]
fn khoi_phuc_mac_dinh_thi_ve_kieu_mac_dinh() {
    let mut w = with_pencil();
    w.open_page(GENERAL);
    w.press(FieldId::ResetDefaults);
    let effects = w.app.take_effects();
    let [Effect::Ask(question, _)] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    w.app.answered(*question, true);
    assert_eq!(w.app.style(), UiStyle::Standard);
}

#[test]
fn doi_kieu_khong_dung_toi_viec_go_va_khong_lay_ban_phim() {
    let mut w = World::new();
    w.mode(InputMode::English, ModeSource::Tray);
    w.open_widget();
    w.open_page(GENERAL);
    let before = (w.app.button_view(), w.app.tray_view());
    w.select(FieldId::UiStyle, PENCIL);
    assert_eq!((w.app.button_view(), w.app.tray_view()), before);
    assert!(w.input.borrow().options.is_empty() && w.input.borrow().modes.is_empty());
    let effects = w.app.take_effects();
    assert!(
        !effects.iter().any(|e| matches!(
            e,
            Effect::RaiseSettings | Effect::RaiseWidget | Effect::ShowWidget
        )),
        "{effects:?}"
    );
}

#[test]
fn doi_kieu_thi_widget_van_o_trang_dang_xem_va_hen_gio_van_chay() {
    let mut w = World::new();
    w.open_widget();
    w.used(WidgetInput::Timer(TimerInput::Open));
    w.used(WidgetInput::Timer(TimerInput::Start(25, now())));
    w.open_page(GENERAL);
    let before = w.widget();
    assert!(matches!(before.page, Some(PageView::Timer(_))));
    w.select(FieldId::UiStyle, PENCIL);
    let after = w.widget();
    assert!(after.page == before.page && after.timer == before.timer);
    assert_eq!(after.method, before.method);
}

#[test]
fn bam_nut_tren_widget_thi_doi_sang_kieu_kia_va_bam_lan_nua_thi_ve() {
    let mut w = World::new();
    w.open_widget();
    for expected in [UiStyle::Pencil, UiStyle::Standard, UiStyle::Pencil] {
        w.used(WidgetInput::SwitchStyle);
        assert_eq!(w.app.style(), expected);
    }
    let effects = w.app.take_effects();
    assert!(
        !effects.iter().any(|e| matches!(e, Effect::Ask(..))),
        "one click is enough: {effects:?}"
    );
}

#[test]
fn doi_bang_nut_thi_duoc_luu_va_trang_cai_dat_dang_mo_doi_theo() {
    let mut w = World::new();
    w.open_page(GENERAL);
    w.open_widget();
    w.used(WidgetInput::SwitchStyle);
    assert_eq!(w.settings.borrow().stored.style, UiStyle::Pencil);
    assert_eq!(w.settings.borrow().saves, 1);
    assert_eq!(w.selected(FieldId::UiStyle), PENCIL);
}

#[test]
fn bam_nut_thi_widget_van_mo_va_van_o_trang_dang_xem() {
    let mut w = World::new();
    w.open_widget();
    w.used(WidgetInput::Timer(TimerInput::Open));
    let page = w.widget().page;
    assert!(matches!(page, Some(PageView::Timer(_))));
    w.used(WidgetInput::SwitchStyle);
    assert!(w.widget().page == page);
    assert!(w.input.borrow().options.is_empty() && w.input.borrow().modes.is_empty());
}

#[test]
fn ten_cua_nut_noi_kieu_se_doi_sang_bang_ca_hai_ngon_ngu() {
    let names = [
        (
            UiLanguage::Vietnamese,
            ["Đổi sang giao diện Bút chì", "Đổi sang giao diện Mặc định"],
        ),
        (
            UiLanguage::English,
            ["Switch to the Pencil look", "Switch to the Default look"],
        ),
    ];
    for (language, [to_pencil, to_standard]) in names {
        let mut w = World::after(Before {
            language: Some(language),
            ..Before::default()
        });
        w.open_widget();
        assert_eq!(w.widget().labels.switch_style, to_pencil);
        w.used(WidgetInput::SwitchStyle);
        assert_eq!(w.widget().labels.switch_style, to_standard);
    }
}

#[test]
fn cua_so_chuyen_ma_mo_ra_theo_kieu_da_chon() {
    let look = |text: &str| {
        let disk = Disk::default();
        disk.put(SETTINGS_FILE, text);
        let names = disk.names();
        let look = FileStore::new(disk.clone(), Some(dir())).appearance();
        assert_eq!(disk.names(), names, "nothing written, nothing set aside");
        look
    };
    let (vi, en) = (UiLanguage::Vietnamese, UiLanguage::English);
    assert_eq!(
        look("schema = 1\nlanguage = \"en\"\nlook = \"pencil\"\n"),
        (en, UiStyle::Pencil)
    );
    assert_eq!(look("schema = 1\n"), (vi, UiStyle::Standard));
    assert_eq!(look("<<< damaged"), (vi, UiStyle::Standard));
}

#[test]
fn moi_kieu_co_ten_bang_tieng_viet_va_tieng_anh() {
    let names = [
        (UiLanguage::Vietnamese, ["Mặc định", "Bút chì"]),
        (UiLanguage::English, ["Default", "Pencil"]),
    ];
    for (language, expected) in names {
        let mut w = World::after(Before {
            language: Some(language),
            ..Before::default()
        });
        w.open_page(GENERAL);
        let field = w.field(FieldId::UiStyle).unwrap();
        assert!(field.shows_all_options(), "both can be seen at once");
        let Control::Choice { options, .. } = field.control else {
            panic!("not a choice");
        };
        assert_eq!(options, expected);
    }
}
