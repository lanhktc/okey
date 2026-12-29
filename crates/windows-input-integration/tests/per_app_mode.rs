//! Feature-Test — the mode is remembered per application.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test helpers: a broken expectation must abort the test"
)]

mod common;

use common::*;
use typing_engine::InputMode;
use windows_input_integration::application::{InputCommand, StartConfig};
use windows_input_integration::domain::app_id::AppId;
use windows_input_integration::domain::events::InputEvent;
use windows_input_integration::domain::memory::MEMORY_CAPACITY;
use windows_input_integration::domain::mode::ModeSource;
use windows_input_integration::domain::options::InputOptions;

fn remembering() -> InputOptions {
    InputOptions {
        remember_per_app: true,
        ..InputOptions::default()
    }
}

fn app(name: &str) -> AppId {
    AppId::from_image_path(name).unwrap()
}

#[test]
fn dat_vs_code_tieng_anh_va_zalo_tieng_viet_roi_chuyen_qua_lai_thi_che_do_tu_doi_dung() {
    let mut h = Harness::with_options(remembering());
    h.enter(&vscode());
    h.ctrl_shift();
    assert_eq!(h.mode(), InputMode::English);
    h.enter(&zalo());
    if h.mode() == InputMode::English {
        h.ctrl_shift();
    }
    assert_eq!(h.mode(), InputMode::Vietnamese);
    for _ in 0..3 {
        h.enter(&vscode());
        assert_eq!(h.mode(), InputMode::English);
        h.enter(&zalo());
        assert_eq!(h.mode(), InputMode::Vietnamese);
        h.type_text("aa");
        assert_eq!(h.content(), "â");
    }
}

#[test]
fn bo_nho_chi_ghi_ten_tien_trinh_khong_duong_dan_khong_tieu_de() {
    let mut h = Harness::with_options(remembering());
    h.enter(&vscode());
    h.take_events();
    h.ctrl_shift();
    let events = h.take_events();
    assert!(
        events.contains(&InputEvent::AppModeRemembered {
            app: app("code.exe"),
            mode: InputMode::English
        }),
        "{events:?}"
    );
    let snapshot = h.pipeline.coordinator().memory_snapshot();
    assert_eq!(snapshot, vec![(app("code.exe"), InputMode::English)]);
    assert!(!format!("{events:?}{snapshot:?}").contains("AppData"));
}

#[test]
fn tat_tinh_nang_thi_khong_nho_va_phim_chuyen_ap_cho_moi_ung_dung() {
    let mut h = Harness::new();
    h.enter(&vscode());
    h.take_events();
    h.ctrl_shift();
    assert!(
        !h.take_events()
            .iter()
            .any(|e| matches!(e, InputEvent::AppModeRemembered { .. }))
    );
    h.enter(&zalo());
    assert_eq!(
        h.mode(),
        InputMode::English,
        "a toggle is global when memory is off"
    );
    assert!(h.pipeline.coordinator().memory_snapshot().is_empty());
}

#[test]
fn bo_nho_luu_san_tu_desktop_shell_duoc_ap_khi_khoi_dong_va_xoa_duoc() {
    let config = StartConfig {
        options: remembering(),
        mode_memory: vec![(app("code.exe"), InputMode::English)],
        ..StartConfig::default()
    };
    let mut h = Harness::with_config(config);
    h.enter(&vscode());
    assert_eq!(h.mode(), InputMode::English);
    assert!(h.take_events().contains(&InputEvent::ModeChanged {
        mode: InputMode::English,
        source: ModeSource::PerAppMemory
    }));
    // The user removes the entry in the settings window: desktop-shell sends the new list.
    h.enter(&notepad());
    h.command(InputCommand::ReplaceModeMemory(vec![]));
    h.enter(&vscode());
    assert_eq!(h.mode(), InputMode::Vietnamese);
}

#[test]
fn bo_nho_day_thi_bo_ung_dung_it_dung_nhat() {
    let snapshot: Vec<_> = (0..MEMORY_CAPACITY)
        .map(|i| (app(&format!("app{i}.exe")), InputMode::English))
        .collect();
    let config = StartConfig {
        options: remembering(),
        mode_memory: snapshot,
        ..StartConfig::default()
    };
    let mut h = Harness::with_config(config);
    h.enter(&vscode());
    h.ctrl_shift();
    let memory = h.pipeline.coordinator().memory_snapshot();
    assert_eq!(memory.len(), MEMORY_CAPACITY);
    assert!(
        !memory.iter().any(|(a, _)| a == &app("app0.exe")),
        "least recently used dropped"
    );
    assert_eq!(memory.last(), Some(&(app("code.exe"), InputMode::English)));
}

#[test]
fn doi_che_do_ngay_sau_khi_chuyen_ung_dung_truoc_khi_biet_ten_thi_van_duoc_nho_cho_ung_dung_do() {
    let mut h = Harness::with_options(remembering());
    h.enter(&notepad());
    h.enter_without_context(&zalo());
    h.type_text("a");
    h.ctrl_shift();
    assert_eq!(h.mode(), InputMode::English);
    h.take_events();
    h.context(zalo().context);
    assert!(h.take_events().contains(&InputEvent::AppModeRemembered {
        app: app("zalo.exe"),
        mode: InputMode::English
    }));
    assert_eq!(h.mode(), InputMode::English);
    assert!(
        !h.pipeline
            .coordinator()
            .memory_snapshot()
            .iter()
            .any(|(a, _)| a == &app("notepad.exe")),
        "never stored for the application left before"
    );
}

/// VS Code remembered as English, Zalo as Vietnamese, the user is back in VS Code.
fn typing_in_vscode_in_english() -> Harness {
    let mut h = Harness::with_options(remembering());
    h.enter(&vscode());
    h.ctrl_shift();
    h.enter(&zalo());
    h.ctrl_shift();
    h.enter(&vscode());
    assert_eq!(h.mode(), InputMode::English);
    h.take_events();
    h
}

#[test]
fn bam_bieu_tuong_khay_thi_che_do_duoc_nho_cho_ung_dung_dang_go_khong_phai_thanh_tac_vu() {
    let mut h = typing_in_vscode_in_english();
    h.enter(&taskbar());
    h.command(InputCommand::SetMode(InputMode::Vietnamese));
    assert_eq!(h.mode(), InputMode::Vietnamese);
    let events = h.take_events();
    assert!(
        events.contains(&InputEvent::AppModeRemembered {
            app: app("code.exe"),
            mode: InputMode::Vietnamese
        }),
        "{events:?}"
    );
    h.enter(&vscode());
    assert_eq!(h.mode(), InputMode::Vietnamese);
    h.type_text("aa");
    assert_eq!(h.content(), "â");
    let memory = h.pipeline.coordinator().memory_snapshot();
    assert!(
        !memory.iter().any(|(a, _)| a == &app("explorer.exe")),
        "{memory:?}"
    );
}

#[test]
fn chon_che_do_tu_menu_cua_okey_thi_che_do_duoc_nho_cho_ung_dung_dang_go() {
    let mut h = typing_in_vscode_in_english();
    h.enter(&taskbar());
    h.enter_without_context(&okey_window());
    h.type_text("a");
    h.command(InputCommand::SetMode(InputMode::Vietnamese));
    h.enter(&vscode());
    assert_eq!(h.mode(), InputMode::Vietnamese);
    assert!(
        h.pipeline
            .coordinator()
            .memory_snapshot()
            .contains(&(app("code.exe"), InputMode::Vietnamese))
    );
}

#[test]
fn chi_chuyen_sang_thanh_tac_vu_thi_che_do_khong_tu_doi() {
    let mut h = typing_in_vscode_in_english();
    h.enter(&taskbar());
    assert_eq!(h.mode(), InputMode::English);
    assert!(
        !h.take_events()
            .iter()
            .any(|e| matches!(e, InputEvent::ModeChanged { .. })),
        "the tray icon must not flip just before it is clicked"
    );
}

#[test]
fn cua_so_thu_muc_cung_tien_trinh_voi_thanh_tac_vu_van_la_ung_dung_co_che_do_rieng() {
    let mut h = typing_in_vscode_in_english();
    h.enter(&taskbar());
    h.enter(&file_explorer());
    assert_eq!(
        h.mode(),
        InputMode::Vietnamese,
        "File Explorer is not VS Code"
    );
    h.enter(&taskbar());
    h.command(InputCommand::SetMode(InputMode::English));
    h.enter(&zalo());
    h.enter(&file_explorer());
    assert_eq!(h.mode(), InputMode::English);
    assert!(
        h.pipeline
            .coordinator()
            .memory_snapshot()
            .contains(&(app("explorer.exe"), InputMode::English))
    );
}

#[test]
fn bam_phim_chuyen_khi_dang_mo_cua_so_cua_okey_thi_cung_ap_cho_ung_dung_dang_go() {
    let mut h = typing_in_vscode_in_english();
    h.enter_without_context(&okey_window());
    h.ctrl_shift();
    assert_eq!(h.mode(), InputMode::Vietnamese);
    h.enter(&vscode());
    assert_eq!(h.mode(), InputMode::Vietnamese);
}

#[test]
fn hai_ung_dung_store_nho_hai_che_do_khac_nhau() {
    let mut h = Harness::with_options(remembering());
    let notes = store_app(
        900,
        r"C:\Program Files\WindowsApps\Notes\Microsoft.Notes.exe",
    );
    let calculator = store_app(901, r"C:\Program Files\WindowsApps\Calc\CalculatorApp.exe");
    h.enter(&notes);
    h.ctrl_shift();
    assert_eq!(h.mode(), InputMode::English);
    h.enter(&calculator);
    // Not remembered yet: it starts with the mode chosen last.
    h.ctrl_shift();
    assert_eq!(h.mode(), InputMode::Vietnamese);
    for _ in 0..2 {
        h.enter(&notes);
        assert_eq!(h.mode(), InputMode::English);
        h.enter(&calculator);
        assert_eq!(h.mode(), InputMode::Vietnamese);
    }
    let mut remembered = h.pipeline.coordinator().memory_snapshot();
    remembered.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        remembered,
        [
            (app("calculatorapp.exe"), InputMode::Vietnamese),
            (app("microsoft.notes.exe"), InputMode::English)
        ]
    );
}
