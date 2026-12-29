//! Feature-Test — tray icon and quick menu.
#![allow(clippy::unwrap_used, reason = "tests")]

mod common;

use common::*;
use desktop_shell::application::menu::{Mark, MenuCommand, MenuEntry};
use desktop_shell::application::shell::Effect;
use desktop_shell::application::text::{TextKey, text};
use desktop_shell::domain::language::UiLanguage;
use desktop_shell::domain::tray::{TaskbarTheme, TrayGlyph};
use typing_engine::{InputMethod, InputMode, OutputCharset, ToneStyle};
use windows_input_integration::domain::events::InputEvent;
use windows_input_integration::domain::mode::ModeSource;
use windows_input_integration::domain::support::UnsupportedReason;

fn marks(entries: &[MenuEntry]) -> Vec<(MenuCommand, Mark)> {
    entries
        .iter()
        .flat_map(|e| match e {
            MenuEntry::Item { command, mark, .. } => vec![(*command, *mark)],
            MenuEntry::Submenu { entries, .. } => marks(entries),
            MenuEntry::Separator => vec![],
        })
        .collect()
}

#[test]
fn bieu_tuong_doi_theo_dung_che_do_ngay_khi_co_su_kien_tren_ca_nen_sang_va_toi() {
    let mut w = World::new();
    assert_eq!(w.app.tray_view().icon.glyph, TrayGlyph::Vietnamese);
    assert_eq!(w.app.tray_view().icon.theme, TaskbarTheme::Dark);
    w.mode(InputMode::English, ModeSource::UserToggle);
    assert_eq!(w.app.tray_view().icon.glyph, TrayGlyph::English);
    assert!(w.app.tray_view().tooltip.contains("Tiếng Anh"));
    w.app.theme_changed(TaskbarTheme::Light);
    assert_eq!(w.app.tray_view().icon.theme, TaskbarTheme::Light);
    assert_eq!(w.app.tray_view().icon.glyph, TrayGlyph::English);
}

#[test]
fn nhieu_lan_doi_che_do_don_lai_thi_bieu_tuong_dung_voi_lan_cuoi() {
    let mut w = World::new();
    w.events([
        InputEvent::ModeChanged {
            mode: InputMode::English,
            source: ModeSource::FullscreenAuto,
        },
        InputEvent::ModeChanged {
            mode: InputMode::Vietnamese,
            source: ModeSource::Default,
        },
        InputEvent::ModeChanged {
            mode: InputMode::English,
            source: ModeSource::PerAppMemory,
        },
    ]);
    assert_eq!(w.app.tray_view().icon.glyph, TrayGlyph::English);
}

#[test]
fn bam_trai_bieu_tuong_thi_dao_che_do() {
    let mut w = World::new();
    w.app.tray_clicked();
    w.app.input_events_arrived();
    assert_eq!(w.app.tray_view().icon.glyph, TrayGlyph::English);
    w.app.tray_clicked();
    w.app.input_events_arrived();
    assert_eq!(
        w.input.borrow().modes,
        [InputMode::English, InputMode::Vietnamese]
    );
    assert_eq!(w.app.tray_view().icon.glyph, TrayGlyph::Vietnamese);
}

#[test]
fn cua_so_khong_go_duoc_thi_bieu_tuong_co_dang_rieng_va_noi_ly_do_roi_tro_lai() {
    let mut w = World::new();
    w.events([InputEvent::TargetUnsupported {
        reason: UnsupportedReason::HigherPrivilege,
    }]);
    let view = w.app.tray_view();
    assert_eq!(view.icon.glyph, TrayGlyph::Unsupported);
    assert!(view.tooltip.contains("quyền quản trị"), "{}", view.tooltip);
    w.events([InputEvent::TargetSupported]);
    assert_eq!(w.app.tray_view().icon.glyph, TrayGlyph::Vietnamese);
}

#[test]
fn khong_nhan_duoc_phim_thi_bao_loi_va_menu_co_muc_thu_lai() {
    let mut w = World::new();
    assert!(
        !items(&w.app.menu())
            .iter()
            .any(|(_, c)| *c == MenuCommand::Retry)
    );
    w.events([
        InputEvent::ChannelFailed { attempts: 3 },
        InputEvent::TargetUnsupported {
            reason: UnsupportedReason::ChannelFailed,
        },
    ]);
    assert_eq!(w.app.tray_view().icon.glyph, TrayGlyph::Failed);
    assert_eq!(w.notifications().len(), 1);
    w.choose(MenuCommand::Retry);
    assert_eq!(w.input.borrow().retries, 1);
    w.events([
        InputEvent::ChannelRecovered { attempts: 1 },
        InputEvent::TargetSupported,
    ]);
    assert_eq!(w.app.tray_view().icon.glyph, TrayGlyph::Vietnamese);
    assert!(
        !items(&w.app.menu())
            .iter()
            .any(|(_, c)| *c == MenuCommand::Retry)
    );
}

#[test]
fn khong_gan_duoc_bo_nhan_phim_luc_khoi_dong_thi_okey_van_chay_va_thu_lai_duoc() {
    let mut w = World::after(Before {
        cannot_start: true,
        ..Before::default()
    });
    assert_eq!(w.app.tray_view().icon.glyph, TrayGlyph::Failed);
    assert_eq!(w.notifications().len(), 1);
    // The settings still work meanwhile.
    w.app.tray_clicked();
    w.choose(MenuCommand::SetInputMethod(InputMethod::Vni));
    w.input.borrow_mut().cannot_start = false;
    w.choose(MenuCommand::Retry);
    assert_eq!(w.app.tray_view().icon.glyph, TrayGlyph::Vietnamese);
    let started = w.input.borrow().started_with.clone().unwrap();
    assert_eq!(started.options.typing.input_method, InputMethod::Vni);
}

#[test]
fn menu_danh_dau_dung_gia_tri_hien_tai_va_doi_duoc_kieu_go_kieu_dau_chinh_ta() {
    let mut w = World::new();
    let on = |w: &World, command| {
        marks(&w.app.menu())
            .into_iter()
            .any(|(c, m)| c == command && m == Mark::Radio(true))
    };
    assert!(on(&w, MenuCommand::SetMode(InputMode::Vietnamese)));
    assert!(on(&w, MenuCommand::SetInputMethod(InputMethod::Telex)));
    assert!(on(&w, MenuCommand::SetToneStyle(ToneStyle::Old)));
    w.choose(MenuCommand::SetInputMethod(InputMethod::Vni));
    w.choose(MenuCommand::SetToneStyle(ToneStyle::New));
    w.choose(MenuCommand::SetSpellCheck(false));
    w.choose(MenuCommand::SetMode(InputMode::English));
    w.app.input_events_arrived();
    assert!(on(&w, MenuCommand::SetMode(InputMode::English)));
    assert!(on(&w, MenuCommand::SetInputMethod(InputMethod::Vni)));
    assert!(on(&w, MenuCommand::SetToneStyle(ToneStyle::New)));
    assert!(marks(&w.app.menu()).contains(&(MenuCommand::SetSpellCheck(true), Mark::Check(false))));
    let input = w.input.borrow();
    let typing = input.options.last().unwrap().typing;
    assert_eq!(typing.input_method, InputMethod::Vni);
    assert_eq!(typing.tone_style, ToneStyle::New);
    assert!(!typing.spell_check);
    assert_eq!(w.settings.borrow().stored.input.typing, typing, "saved too");
}

#[test]
fn menu_bang_ma_danh_dau_bang_ma_dang_dung_va_doi_duoc() {
    let mut w = World::new();
    let marked = |w: &World| {
        let all = marks(&w.app.menu());
        let on = all.into_iter().filter(|(_, m)| *m == Mark::Radio(true));
        on.filter_map(|(c, _)| match c {
            MenuCommand::SetCharset(charset) => Some(charset),
            _ => None,
        })
        .collect::<Vec<_>>()
    };
    let has_submenu = w.app.menu().iter().any(
        |e| matches!(e, MenuEntry::Submenu { label, .. } if label.replace('&', "") == "Bảng mã"),
    );
    assert!(has_submenu);
    assert_eq!(marked(&w), [OutputCharset::UnicodePrecomposed]);
    w.choose(MenuCommand::SetCharset(OutputCharset::Tcvn3));
    assert_eq!(marked(&w), [OutputCharset::Tcvn3]);
    let input = w.input.borrow();
    let typing = input.options.last().unwrap().typing;
    assert_eq!(typing.output_charset, OutputCharset::Tcvn3);
    assert_eq!(w.settings.borrow().stored.input.typing, typing, "saved too");
}

#[test]
fn moi_muc_menu_co_phim_truy_cap_rieng_trong_ca_hai_ngon_ngu() {
    fn check(entries: &[MenuEntry]) {
        let labels: Vec<_> = entries
            .iter()
            .filter_map(|e| match e {
                MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => Some(*label),
                MenuEntry::Separator => None,
            })
            .collect();
        let mut keys: Vec<_> = labels
            .iter()
            .map(|l| access_key(l).unwrap_or_else(|| panic!("no access key: {l}")))
            .collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(
            keys.len(),
            labels.len(),
            "duplicate access key in {labels:?}"
        );
        for e in entries {
            if let MenuEntry::Submenu { entries, .. } = e {
                check(entries);
            }
        }
    }
    for language in UiLanguage::ALL {
        let mut w = World::after(Before {
            language: Some(language),
            ..Before::default()
        });
        w.events([InputEvent::ChannelFailed { attempts: 3 }]);
        check(&w.app.menu());
    }
}

#[test]
fn menu_chi_co_nhung_muc_da_dung_duoc_va_khong_co_noi_dung_nha_tai_tro() {
    let w = World::new();
    let commands: Vec<_> = items(&w.app.menu()).into_iter().map(|(_, c)| c).collect();
    assert_eq!(
        commands,
        [
            MenuCommand::OpenWidget,
            MenuCommand::ShowFloatingButton(false),
            MenuCommand::SetMode(InputMode::Vietnamese),
            MenuCommand::SetMode(InputMode::English),
            MenuCommand::SetInputMethod(InputMethod::Telex),
            MenuCommand::SetInputMethod(InputMethod::Vni),
            MenuCommand::SetCharset(OutputCharset::UnicodePrecomposed),
            MenuCommand::SetCharset(OutputCharset::Tcvn3),
            MenuCommand::SetCharset(OutputCharset::VniWindows),
            MenuCommand::SetToneStyle(ToneStyle::Old),
            MenuCommand::SetToneStyle(ToneStyle::New),
            MenuCommand::SetSpellCheck(false),
            MenuCommand::OpenTextTools,
            MenuCommand::OpenSettings,
            MenuCommand::OpenPrivacy,
            MenuCommand::CheckForUpdates,
            MenuCommand::Exit,
        ]
    );
}

#[test]
fn chon_thoat_thi_okey_ghi_not_va_ngung_nhan_phim() {
    let mut w = World::new();
    w.mode(InputMode::English, ModeSource::UserToggle);
    w.app.take_effects();
    w.choose(MenuCommand::Exit);
    assert_eq!(w.app.take_effects(), [Effect::Quit]);
    w.app.shut_down();
    w.app.shut_down();
    assert_eq!(w.input.borrow().stops, 1);
    assert_eq!(
        w.settings.borrow().stored.input.initial_mode,
        InputMode::English
    );
}

#[test]
fn chon_cai_dat_thi_mo_cua_so_cai_dat() {
    let mut w = World::new();
    w.choose(MenuCommand::OpenSettings);
    assert_eq!(w.app.take_effects(), [Effect::RaiseSettings]);
    assert_eq!(
        w.view().title,
        text(TextKey::SettingsTitle, UiLanguage::Vietnamese)
    );
}
