//! Feature-Test — full-screen games switch to English automatically.

mod common;

use common::*;
use typing_engine::InputMode;
use windows_input_integration::application::InputCommand;
use windows_input_integration::domain::app_id::AppId;
use windows_input_integration::domain::context::Fullscreen;
use windows_input_integration::domain::events::InputEvent;
use windows_input_integration::domain::mode::ModeSource;
use windows_input_integration::domain::options::InputOptions;

/// The feature is off by default: these tests turn it on.
fn auto_english() -> InputOptions {
    InputOptions {
        auto_english_fullscreen: true,
        ..InputOptions::default()
    }
}

#[test]
fn game_toan_man_hinh_nhan_tieu_diem_thi_chuyen_anh_roi_game_thi_tro_lai_che_do_cu() {
    let mut h = Harness::with_options(auto_english());
    h.enter(&notepad());
    assert_eq!(h.mode(), InputMode::Vietnamese);
    h.take_events();
    h.enter(&game());
    assert_eq!(h.mode(), InputMode::English);
    assert!(h.take_events().contains(&InputEvent::ModeChanged {
        mode: InputMode::English,
        source: ModeSource::FullscreenAuto
    }));
    h.enter(&notepad());
    assert_eq!(h.mode(), InputMode::Vietnamese);
    h.type_text("aa");
    assert_eq!(h.content(), "â");
}

#[test]
fn phim_wasd_trong_game_khong_bi_bien_thanh_u() {
    let mut h = Harness::with_options(auto_english());
    h.enter(&game());
    h.type_text("wwasd aw");
    assert_eq!(h.content(), "wwasd aw");
}

#[test]
fn trong_game_bam_phim_chuyen_thi_go_duoc_tieng_viet_cho_o_chat() {
    let mut h = Harness::with_options(auto_english());
    h.enter(&game());
    h.ctrl_shift();
    assert_eq!(h.mode(), InputMode::Vietnamese);
    h.type_text("chaof banj");
    assert_eq!(h.content(), "chào bạn");
}

#[test]
fn ung_dung_trong_danh_sach_ngoai_le_khong_bi_chuyen_anh() {
    let options = InputOptions {
        game_exceptions: vec![AppId::from_image_path("racer.exe").unwrap()],
        ..auto_english()
    };
    let mut h = Harness::with_options(options);
    h.enter(&game());
    assert_eq!(h.mode(), InputMode::Vietnamese);
}

#[test]
fn tat_tuy_chon_tu_chuyen_thi_game_giu_che_do_hien_tai() {
    let options = InputOptions {
        auto_english_fullscreen: false,
        ..InputOptions::default()
    };
    let mut h = Harness::with_options(options);
    h.enter(&game());
    assert_eq!(h.mode(), InputMode::Vietnamese);
}

#[test]
fn trinh_duyet_hay_trinh_chieu_toan_man_hinh_khong_bi_coi_la_game() {
    let mut h = Harness::with_options(auto_english());
    let mut video = chrome_page();
    video.context.fullscreen = Fullscreen::Yes;
    h.enter(&video);
    assert_eq!(h.mode(), InputMode::Vietnamese);
}

#[test]
fn khong_xac_dinh_duoc_toan_man_hinh_thi_khong_tu_chuyen() {
    let mut h = Harness::with_options(auto_english());
    let mut unknown = game();
    unknown.context.fullscreen = Fullscreen::Unknown;
    h.enter(&unknown);
    assert_eq!(h.mode(), InputMode::Vietnamese);
}

#[test]
fn quay_lai_game_sau_khi_da_bat_tieng_viet_trong_game_thi_lai_tu_chuyen_anh() {
    let mut h = Harness::with_options(auto_english());
    h.enter(&game());
    h.ctrl_shift();
    assert_eq!(h.mode(), InputMode::Vietnamese);
    h.enter(&notepad());
    h.enter(&game());
    assert_eq!(
        h.mode(),
        InputMode::English,
        "the choice made in the game ended when leaving it"
    );
}

#[test]
fn doi_che_do_trong_game_khong_doi_che_do_duoc_tra_lai_khi_roi_game() {
    let mut h = Harness::with_options(auto_english());
    h.enter(&notepad());
    h.enter(&game());
    h.ctrl_shift();
    h.ctrl_shift();
    assert_eq!(h.mode(), InputMode::English);
    h.enter(&notepad());
    assert_eq!(
        h.mode(),
        InputMode::Vietnamese,
        "the mode before the game is restored"
    );
}

#[test]
fn ngu_canh_den_muon_cua_cua_so_khac_khong_duoc_ap_cho_cua_so_dang_go() {
    let mut h = Harness::with_options(auto_english());
    h.enter(&notepad());
    h.type_text("a");
    // A context computed for the game window arrives while the user types in Notepad.
    h.context(game().context);
    assert_eq!(h.mode(), InputMode::Vietnamese);
    h.type_text("a");
    assert_eq!(h.content(), "â");
}

#[test]
fn lop_phu_chup_man_hinh_cua_windows_khong_bi_coi_la_game() {
    let mut h = Harness::with_options(auto_english());
    h.enter(&notepad());
    let mut overlay = game();
    overlay.context.app = AppId::from_image_path(r"C:\Windows\SystemApps\ScreenClippingHost.exe");
    h.enter(&overlay);
    assert_eq!(h.mode(), InputMode::Vietnamese);
}

#[test]
fn bat_tieng_viet_tu_khay_khi_dang_choi_game_thi_ap_cho_game_va_khong_doi_che_do_khi_roi_game() {
    let mut h = Harness::with_options(auto_english());
    h.enter(&notepad());
    h.ctrl_shift();
    assert_eq!(h.mode(), InputMode::English);
    h.enter(&game());
    h.enter(&taskbar());
    h.command(InputCommand::SetMode(InputMode::Vietnamese));
    h.enter(&game());
    assert_eq!(h.mode(), InputMode::Vietnamese);
    h.enter(&notepad());
    assert_eq!(h.mode(), InputMode::English, "the mode before the game");
}

#[test]
fn mac_dinh_thi_game_toan_man_hinh_khong_tu_chuyen_tieng_anh() {
    let mut h = Harness::new();
    h.enter(&game());
    assert_eq!(
        h.mode(),
        InputMode::Vietnamese,
        "off by default (BR-defaults)"
    );
}

#[test]
fn ung_dung_dang_go_moi_chuyen_toan_man_hinh_thi_cung_chuyen_anh_va_thu_nho_lai_thi_tro_ve() {
    let mut h = Harness::with_options(auto_english());
    let mut windowed = game();
    windowed.context.fullscreen = Fullscreen::No;
    h.enter(&windowed);
    assert_eq!(h.mode(), InputMode::Vietnamese);
    // Same window, no focus change: only the context is computed again.
    h.context(game().context);
    assert_eq!(h.mode(), InputMode::English);
    h.type_text("wwasd");
    assert_eq!(h.content(), "wwasd");
    h.context(windowed.context);
    assert_eq!(h.mode(), InputMode::Vietnamese);
}

#[test]
fn cong_cu_lam_viec_toan_man_hinh_khong_bi_coi_la_game() {
    for app in [
        "WindowsTerminal.exe",
        "cmd.exe",
        "notepad++.exe",
        "mstsc.exe",
        "devenv.exe",
    ] {
        let mut h = Harness::with_options(auto_english());
        let mut tool = game();
        tool.context.app = AppId::from_image_path(app);
        h.enter(&tool);
        assert_eq!(h.mode(), InputMode::Vietnamese, "{app}");
    }
}
