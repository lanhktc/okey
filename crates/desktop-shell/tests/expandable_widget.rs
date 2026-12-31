//! Feature-Test — the widget.
#![allow(clippy::unwrap_used, clippy::panic, reason = "tests")]

mod common;

use common::*;
use desktop_shell::application::launching::{OpenFailure, home_page};
use desktop_shell::application::menu::MenuCommand;
use desktop_shell::application::shell::Effect;
use desktop_shell::application::widget::WidgetInput;
use desktop_shell::domain::floating::{Block, shifts_inside};
use desktop_shell::domain::language::UiLanguage;
use desktop_shell::domain::shortcut::TargetKind;
use privacy_permissions::domain::policy::SOURCE_ADDRESS;
use typing_engine::{InputMethod, InputMode};
use windows_input_integration::domain::context::Fullscreen;
use windows_input_integration::domain::events::InputEvent;
use windows_input_integration::domain::mode::ModeSource;
use windows_input_integration::domain::support::SupportStatus;

fn foreground(fullscreen: Fullscreen) -> InputEvent {
    InputEvent::ForegroundChanged {
        fullscreen,
        support: SupportStatus::Supported,
    }
}

#[test]
fn widget_mo_tu_nut_noi_tu_menu_khay_va_khi_mo_lai_okey() {
    let mut w = World::new();
    w.app.button_clicked();
    assert!(w.app.take_effects().contains(&Effect::RaiseWidget));
    assert!(w.widget_is_open());
    w.used(WidgetInput::Collapse);
    w.choose(MenuCommand::OpenWidget);
    assert!(w.widget_is_open());
    w.used(WidgetInput::Collapse);
    w.app.second_instance_started();
    assert!(w.widget_is_open());
}

#[test]
fn widget_khong_bao_gio_tu_mo() {
    let mut w = World::new();
    assert!(!w.widget_is_open(), "not at start");
    w.events([
        InputEvent::ModeChanged {
            mode: InputMode::English,
            source: ModeSource::UserToggle,
        },
        InputEvent::ChannelFailed { attempts: 3 },
        InputEvent::ChannelRecovered { attempts: 1 },
    ]);
    w.app.save_pending();
    w.app.processes_listed(["UniKeyNT.exe"]);
    w.app.full_screen_changed(true);
    w.app.full_screen_changed(false);
    w.app.button_moved((1, 1), &[]);
    w.app.tray_clicked();
    w.drop_paths(&[(r"C:\a.exe", false)]);
    assert!(!w.widget_is_open());
}

#[test]
fn bam_nut_noi_khi_widget_dang_mo_thi_thu_gon() {
    let mut w = World::new();
    w.open_widget();
    w.app.button_clicked();
    assert!(!w.widget_is_open());
}

#[test]
fn esc_hoac_nut_thu_gon_thi_widget_dong_va_khong_con_giu_gi() {
    let mut w = World::new();
    w.open_widget();
    w.used(WidgetInput::Collapse);
    assert_eq!(w.app.widget_view(), None);
}

#[test]
fn bam_sang_cua_so_khac_thi_widget_van_mo_de_keo_muc_vao() {
    let mut w = World::new();
    w.open_widget();
    w.events([foreground(Fullscreen::No), foreground(Fullscreen::Unknown)]);
    assert!(w.widget_is_open());
    w.drop_paths(&[(r"C:\a.exe", false)]);
    assert_eq!(w.widget().shortcuts.len(), 1, "no mode to switch on first");
}

#[test]
fn ung_dung_chuyen_sang_toan_man_hinh_thi_widget_thu_gon() {
    let mut w = World::new();
    w.open_widget();
    w.app.full_screen_changed(true);
    assert!(!w.widget_is_open());
    // Opened by the user while it is full screen: stays, whatever is reported again.
    w.open_widget();
    w.app.full_screen_changed(true);
    assert!(w.widget_is_open());
    w.app.full_screen_changed(false);
    assert!(w.widget_is_open());
}

#[test]
fn chuyen_cua_so_bang_alt_tab_thi_widget_khong_dong() {
    let mut w = World::new();
    w.open_widget();
    // The pictures of Alt+Tab may cover the whole screen for a moment.
    w.events([foreground(Fullscreen::Yes), foreground(Fullscreen::No)]);
    assert!(w.widget_is_open());
}

#[test]
fn doi_nhanh_che_do_va_kieu_go_ngay_trong_widget() {
    let mut w = World::new();
    w.open_widget();
    assert_eq!(w.widget().method, Some(InputMethod::Telex));
    w.used(WidgetInput::TypeVietnamese(InputMethod::Vni));
    w.app.input_events_arrived();
    assert_eq!(w.widget().method, Some(InputMethod::Vni));
    assert_eq!(
        w.settings.borrow().stored.input.typing.input_method,
        InputMethod::Vni
    );
    w.used(WidgetInput::TypeEnglish);
    w.app.input_events_arrived();
    assert_eq!(w.input.borrow().modes.last(), Some(&InputMode::English));
    assert_eq!(w.widget().method, None, "neither of the two is chosen");
}

#[test]
fn dang_o_tieng_anh_bam_kieu_go_thi_ve_tieng_viet_chi_mot_lan_bam() {
    let mut w = World::new();
    w.open_widget();
    w.mode(InputMode::English, ModeSource::UserToggle);
    assert_eq!(w.widget().method, None);
    w.used(WidgetInput::TypeVietnamese(InputMethod::Vni));
    w.app.input_events_arrived();
    assert_eq!(w.input.borrow().modes, [InputMode::Vietnamese]);
    assert_eq!(w.widget().method, Some(InputMethod::Vni));
    assert_eq!(
        w.settings.borrow().stored.input.typing.input_method,
        InputMethod::Vni
    );
}

#[test]
fn ve_tieng_viet_bang_cach_khac_thi_giu_kieu_go_dang_luu() {
    let mut w = World::new();
    w.open_widget();
    w.mode(InputMode::English, ModeSource::UserToggle);
    // The tray menu changes it without leaving English mode.
    w.choose(MenuCommand::SetInputMethod(InputMethod::Vni));
    assert_eq!(w.widget().method, None);
    w.mode(InputMode::Vietnamese, ModeSource::Tray);
    assert_eq!(w.widget().method, Some(InputMethod::Vni));
}

#[test]
fn widget_hien_so_phien_ban() {
    let mut w = World::new();
    w.open_widget();
    assert_eq!(w.widget().version, "0.1.0");
}

#[test]
fn bam_so_phien_ban_thi_mo_trang_github_mot_lan_cho_moi_lan_bam() {
    let asked = |w: &mut World| {
        let effects = w.app.take_effects();
        effects
            .iter()
            .filter(|e| **e == Effect::OpenHomePage)
            .count()
    };
    let mut w = World::new();
    w.used(WidgetInput::OpenHomePage);
    assert_eq!(asked(&mut w), 0, "không có widget thì không có lần bấm nào");
    w.open_widget();
    assert_eq!(asked(&mut w), 0, "không tự mở");
    // Bấm liền hai lần khi trình duyệt chưa kịp mở.
    w.used(WidgetInput::OpenHomePage);
    w.used(WidgetInput::OpenHomePage);
    assert_eq!(asked(&mut w), 1);
    w.app.home_page_opened(Ok(()));
    assert_eq!(w.widget().message, None);
    w.used(WidgetInput::OpenHomePage);
    assert_eq!(asked(&mut w), 1);
    let page = home_page().unwrap();
    assert_eq!(page.kind(), TargetKind::WebUrl);
    assert_eq!(page.location(), "https://github.com/lanhktc/okey");
    // The page people see is the place updates come from.
    assert_eq!(SOURCE_ADDRESS, Some(page.location()));
}

#[test]
fn khong_mo_duoc_trang_github_thi_noi_ly_do() {
    let mut w = World::new();
    w.open_widget();
    w.used(WidgetInput::OpenHomePage);
    w.app.home_page_opened(Err(OpenFailure::Cancelled));
    assert_eq!(w.widget().message, None, "người dùng tự huỷ");
    w.app.home_page_opened(Err(OpenFailure::NoProgram));
    assert!(w.widget().message.unwrap().contains("GitHub"));
    w.used(WidgetInput::Collapse);
    w.app.take_effects();
    w.app.home_page_opened(Err(OpenFailure::Denied));
    let told = w.notifications();
    assert!(told.len() == 1 && told[0].contains("GitHub"), "{told:?}");
}

#[test]
fn okey_chay_quyen_quan_tri_thi_khong_mo_trinh_duyet() {
    let mut w = World::after(Before {
        elevated: true,
        ..Before::default()
    });
    w.open_widget();
    w.app.take_effects();
    w.used(WidgetInput::OpenHomePage);
    assert!(!w.app.take_effects().contains(&Effect::OpenHomePage));
    assert!(w.widget().message.unwrap().contains("quyền quản trị"));
}

#[test]
fn vao_cai_dat_tu_widget() {
    let mut w = World::new();
    w.open_widget();
    w.used(WidgetInput::OpenSettings);
    assert!(w.app.take_effects().contains(&Effect::RaiseSettings));
    assert!(w.app.settings_view().is_some());
}

#[test]
fn moi_nut_cua_widget_co_nhan_va_phim_truy_cap_rieng_trong_ca_hai_ngon_ngu() {
    for language in UiLanguage::ALL {
        let mut w = World::after(Before {
            language: Some(language),
            ..Before::default()
        });
        w.open_widget();
        let labels = w.widget().labels;
        let all = [
            labels.telex,
            labels.vni,
            labels.english,
            labels.shortcuts,
            labels.settings,
            labels.text_tools,
            labels.collapse,
        ];
        let mut keys: Vec<_> = all.iter().map(|l| access_key(l).unwrap()).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), all.len(), "{all:?}");
        let mut menu: Vec<_> = labels
            .item_menu
            .iter()
            .map(|(_, l)| access_key(l).unwrap())
            .collect();
        menu.sort_unstable();
        menu.dedup();
        assert_eq!(menu.len(), labels.item_menu.len());
        assert!(w.widget().hint.is_some(), "an empty board explains itself");
    }
}

#[test]
fn doi_ngon_ngu_thi_widget_dang_mo_doi_ngay() {
    let mut w = World::new();
    w.open_widget();
    let before = w.widget().labels.collapse;
    w.open_page(3);
    w.select(
        desktop_shell::application::settings_form::FieldId::Language,
        1,
    );
    assert_ne!(w.widget().labels.collapse, before);
}

#[test]
fn chan_doan_khong_in_ra_ten_hay_duong_dan_cua_loi_tat() {
    let mut w = World::new();
    w.open_widget();
    w.drop_paths(&[(r"C:\\DuAnMat.exe", false)]);
    let view = w.app.widget_view().unwrap();
    let id = view.shortcuts[0].id;
    let mut printed = format!("{view:?} {:?}", w.launcher.borrow().stored);
    for input in [
        WidgetInput::TypeVietnamese(InputMethod::Vni),
        WidgetInput::TypeEnglish,
        WidgetInput::OpenSettings,
        WidgetInput::OpenTextTools,
        WidgetInput::Collapse,
        WidgetInput::Open(id),
        WidgetInput::Rename(id, "DuAnMat".into()),
        WidgetInput::Move(id, 1),
        WidgetInput::Delete(id),
    ] {
        printed += &format!(" {input:?}");
    }
    assert!(printed.contains("WidgetView") && printed.contains("Rename"));
    assert!(!printed.contains("DuAnMat"), "{printed}");
}

/// A screen without its taskbar.
const SCREEN: Block = Block {
    left: 0,
    top: 0,
    right: 1920,
    bottom: 1040,
};

/// The widget with the button below its right edge, as it opens.
fn widget_and_button(left: i32, top: i32) -> [Block; 2] {
    let widget = Block {
        left,
        top,
        right: left + 420,
        bottom: top + 410,
    };
    let button = Block {
        left: widget.right - 44,
        top: widget.bottom + 8,
        right: widget.right,
        bottom: widget.bottom + 62,
    };
    [widget, button]
}

#[test]
fn keo_ra_ngoai_man_hinh_thi_widget_va_nut_noi_cung_lui_vao_mot_doan() {
    // Dropped inside the screen: both stay where they are.
    let inside = shifts_inside(&widget_and_button(300, 200), SCREEN);
    assert_eq!(inside, [(0, 0), (0, 0)]);
    // Beyond an edge or a corner: the same way back for both, no longer than needed.
    for (left, top, back) in [
        (-50, 200, (50, 0)),
        (1700, 200, (-200, 0)),
        (300, -30, (0, 30)),
        // The button leaves the screen first, and the widget comes with it.
        (300, 600, (0, -32)),
        (-2000, 3000, (2000, -2432)),
    ] {
        let shifts = shifts_inside(&widget_and_button(left, top), SCREEN);
        assert_eq!(shifts, [back, back], "dropped at {left}, {top}");
    }
    // The button is switched off: the widget alone.
    let [widget, _] = widget_and_button(300, 700);
    assert_eq!(shifts_inside(&[widget], SCREEN), [(0, -70)]);
}

#[test]
fn man_hinh_qua_nho_thi_widget_va_nut_noi_tung_cai_deu_nam_trong_man_hinh() {
    let small = Block {
        bottom: 440,
        ..SCREEN
    };
    let shifts = shifts_inside(&widget_and_button(1700, 100), small);
    // Together they are higher than the screen, but not wider.
    assert_eq!(shifts, [(-200, -70), (-200, -132)]);
    let tiny = Block {
        right: 300,
        bottom: 300,
        ..SCREEN
    };
    // Larger than the screen: at least its upper left corner is there.
    let shifts = shifts_inside(&widget_and_button(80, 60), tiny);
    assert_eq!(shifts.first(), Some(&(-80, -60)));
}
