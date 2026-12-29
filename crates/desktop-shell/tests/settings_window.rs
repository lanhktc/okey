//! Feature-Test — settings window.
#![allow(clippy::unwrap_used, clippy::panic, reason = "tests")]

mod common;

use ads_licensing::application::service::AdsLicensing;
use ads_licensing::domain::ad::AdItem;
use ads_licensing::domain::catalog::AdCatalog;
use ads_licensing::domain::placement::Placement;
use common::*;
use desktop_shell::application::errors::SaveError;
use desktop_shell::application::ports::LoadNotice;
use desktop_shell::application::settings_form::{Control, FieldId};
use desktop_shell::application::shell::{Effect, Question};
use desktop_shell::domain::language::UiLanguage;
use desktop_shell::domain::settings::UserSettings;
use desktop_shell::infrastructure::storage::codec::{decode_settings, encode_settings};
use typing_engine::{InputMethod, InputMode, OutputCharset, ToneStyle};
use windows_input_integration::domain::chord::ToggleChord;
use windows_input_integration::domain::events::InputEvent;
use windows_input_integration::domain::mode::ModeSource;

const TYPING: usize = 0;
const MODE: usize = 1;
const GENERAL: usize = 3;
const CUSTOM_CHORD: usize = 2;

#[test]
fn doi_mot_tuy_chon_thi_ap_ngay_va_luu_khong_can_bam_ok() {
    let mut w = World::new();
    w.open_page(TYPING);
    w.select(FieldId::InputMethod, 1);
    w.select(FieldId::ToneStyle, 1);
    w.toggle(FieldId::SpellCheck, false);
    w.toggle(FieldId::AutoRestore, false);
    w.open_page(MODE);
    w.toggle(FieldId::RememberPerApp, true);
    w.toggle(FieldId::AutoEnglish, true);
    assert_eq!(w.input.borrow().options.len(), 6, "applied one by one");
    let applied = w.input.borrow().options.last().unwrap().clone();
    assert_eq!(applied.typing.input_method, InputMethod::Vni);
    assert_eq!(applied.typing.tone_style, ToneStyle::New);
    assert!(!applied.typing.spell_check && !applied.typing.auto_restore);
    assert!(applied.remember_per_app && applied.auto_english_fullscreen);
    assert_eq!(w.settings.borrow().stored.input, applied);
    assert!(w.is_on(FieldId::RememberPerApp) && w.is_on(FieldId::AutoEnglish));
    w.open_page(TYPING);
    assert_eq!(w.selected(FieldId::InputMethod), 1);
    assert_eq!(w.selected(FieldId::ToneStyle), 1);
    assert!(!w.is_on(FieldId::SpellCheck) && !w.is_on(FieldId::AutoRestore));
}

#[test]
fn kieu_go_va_kieu_dat_dau_hien_san_moi_lua_chon() {
    let mut w = World::new();
    w.open_page(0);
    let all: Vec<_> = w
        .view()
        .fields
        .iter()
        .filter(|f| f.shows_all_options())
        .map(|f| f.id)
        .collect();
    assert_eq!(all, [FieldId::InputMethod, FieldId::ToneStyle]);
}

#[test]
fn chon_bang_ma_cu_thi_ap_ngay_va_co_cau_nhac_phai_dung_phong_nao() {
    let mut w = World::new();
    w.open_page(TYPING);
    let Some(Control::Choice { options, .. }) = w.field(FieldId::OutputCharset).map(|f| f.control)
    else {
        panic!("no choice of a character set");
    };
    assert_eq!(options, ["Unicode", "TCVN3", "VNI Windows"]);
    assert_eq!(w.selected(FieldId::OutputCharset), 0);
    assert_eq!(w.note(FieldId::CharsetNote), None);

    w.select(FieldId::OutputCharset, 1);
    let applied = w.input.borrow().options.last().unwrap().typing;
    assert_eq!(applied.output_charset, OutputCharset::Tcvn3);
    assert_eq!(w.settings.borrow().stored.input.typing, applied, "saved");
    let note = w.note(FieldId::CharsetNote).unwrap();
    assert!(
        note.contains(".VnTime") && note.contains(".VnTimeH"),
        "{note}"
    );

    w.select(FieldId::OutputCharset, 2);
    let note = w.note(FieldId::CharsetNote).unwrap();
    assert!(
        note.contains("VNI-Times") && !note.contains("VnTime"),
        "{note}"
    );
    w.select(FieldId::OutputCharset, 9);
    assert_eq!(w.selected(FieldId::OutputCharset), 2);

    w.select(FieldId::OutputCharset, 0);
    assert_eq!(w.note(FieldId::CharsetNote), None);
}

#[test]
fn mo_lai_okey_thi_bang_ma_con_nguyen_gia_tri_la_thi_ve_unicode() {
    for charset in [
        OutputCharset::UnicodePrecomposed,
        OutputCharset::Tcvn3,
        OutputCharset::VniWindows,
    ] {
        let mut settings = UserSettings::default();
        settings.input.typing.output_charset = charset;
        let read = decode_settings(encode_settings(&settings).as_bytes()).unwrap();
        assert_eq!(read.value, settings);
        assert!(!read.some_reset);
    }
    for value in ["\"viqr\"", "3", "true"] {
        let file = format!("[typing]\ninput_method = \"vni\"\ncharset = {value}\n");
        let read = decode_settings(file.as_bytes()).unwrap();
        let typing = read.value.input.typing;
        assert_eq!(typing.output_charset, OutputCharset::UnicodePrecomposed);
        assert_eq!(typing.input_method, InputMethod::Vni, "the others count");
        assert!(read.some_reset);
    }
}

#[test]
fn chon_lai_dung_gia_tri_dang_dung_thi_khong_ghi_file() {
    let mut w = World::new();
    w.open_page(TYPING);
    w.select(FieldId::InputMethod, 0);
    w.select(FieldId::InputMethod, 9);
    assert_eq!(w.settings.borrow().saves, 0);
    assert!(w.input.borrow().options.is_empty());
}

#[test]
fn gia_tri_mac_dinh_giong_unikey_va_tinh_nang_moi_deu_tat() {
    let s = UserSettings::default().input;
    assert_eq!(s.toggle_chord, ToggleChord::CtrlShift);
    assert_eq!(s.typing.input_method, InputMethod::Telex);
    assert_eq!(s.typing.tone_style, ToneStyle::Old);
    assert!(s.typing.spell_check && s.typing.auto_restore);
    assert!(!s.typing.macros && !s.typing.macros_in_english);
    assert_eq!(s.typing.output_charset, OutputCharset::UnicodePrecomposed);
    assert!(!s.remember_per_app);
    assert!(!s.typing.auto_capitalize && !s.auto_english_fullscreen);
}

#[test]
fn phim_chuyen_trung_phim_tat_he_thong_bi_tu_choi_kem_ly_do_va_giu_phim_cu() {
    let mut w = World::new();
    w.open_page(MODE);
    w.select(FieldId::ToggleChord, CUSTOM_CHORD);
    w.toggle(FieldId::ChordShift, false);
    w.select(FieldId::ChordKey, 3); // Ctrl + C
    w.press(FieldId::ChordApply);
    let note = w.note(FieldId::ChordNote).unwrap();
    assert!(note.contains("phím tắt quen dùng"), "{note}");
    assert_eq!(w.settings.borrow().saves, 0);
    assert!(w.input.borrow().options.is_empty());
    assert_eq!(w.app.settings().input.toggle_chord, ToggleChord::CtrlShift);
    assert_eq!(
        w.selected(FieldId::ToggleChord),
        CUSTOM_CHORD,
        "the user can correct it"
    );
}

#[test]
fn phim_chuyen_tu_dat_hop_le_thi_duoc_dung() {
    let mut w = World::new();
    w.open_page(MODE);
    w.select(FieldId::ToggleChord, 1);
    assert_eq!(w.app.settings().input.toggle_chord, ToggleChord::AltZ);
    w.select(FieldId::ToggleChord, CUSTOM_CHORD);
    assert!(
        !w.field(FieldId::ChordApply).unwrap().enabled,
        "nothing to apply yet"
    );
    w.toggle(FieldId::ChordCtrl, true);
    w.select(FieldId::ChordKey, 27 + 8); // F9
    assert!(w.field(FieldId::ChordApply).unwrap().enabled);
    w.press(FieldId::ChordApply);
    assert_eq!(w.note(FieldId::ChordNote), None);
    let chord = w.input.borrow().options.last().unwrap().toggle_chord;
    let desktop = desktop_shell::domain::chord_text::chord_label(chord);
    assert_eq!(desktop, "Ctrl + Alt + F9");
    // The choice is still there when the window is opened again.
    w.app.settings_closed();
    w.open_page(MODE);
    assert_eq!(w.selected(FieldId::ToggleChord), CUSTOM_CHORD);
    assert_eq!(w.selected(FieldId::ChordKey), 35);
    w.select(FieldId::ToggleChord, 0);
    assert_eq!(w.app.settings().input.toggle_chord, ToggleChord::CtrlShift);
    assert!(w.field(FieldId::ChordKey).is_none());
}

#[test]
fn phim_chuyen_trung_phim_doi_bo_cuc_cua_windows_thi_canh_bao() {
    let mut w = World::new();
    w.open_page(MODE);
    assert_eq!(w.note(FieldId::ChordNote), None);
    w.input.borrow_mut().layout_conflict = true;
    assert!(
        w.note(FieldId::ChordNote)
            .unwrap()
            .contains("bố cục bàn phím")
    );
}

#[test]
fn xem_va_xoa_duoc_che_do_da_nho_cua_tung_ung_dung() {
    let mut w = World::after(Before {
        modes: vec![
            (app("code.exe"), InputMode::English),
            (app("zalo.exe"), InputMode::Vietnamese),
        ],
        ..Before::default()
    });
    assert_eq!(
        w.input
            .borrow()
            .started_with
            .as_ref()
            .unwrap()
            .mode_memory
            .len(),
        2
    );
    w.open_page(MODE);
    w.events([InputEvent::AppModeRemembered {
        app: app("word.exe"),
        mode: InputMode::Vietnamese,
    }]);
    assert_eq!(
        w.list(FieldId::RememberedApps),
        [
            "code.exe — Tiếng Anh",
            "zalo.exe — Tiếng Việt",
            "word.exe — Tiếng Việt"
        ]
    );
    w.press_with(FieldId::ForgetApp, None, "");
    w.press_with(FieldId::ForgetApp, Some(7), "");
    assert_eq!(w.list(FieldId::RememberedApps).len(), 3, "nothing selected");
    w.press_with(FieldId::ForgetApp, Some(0), "");
    let left = vec![
        (app("zalo.exe"), InputMode::Vietnamese),
        (app("word.exe"), InputMode::Vietnamese),
    ];
    assert_eq!(w.modes.borrow().stored, left);
    assert_eq!(w.input.borrow().memories.last(), Some(&left));
}

#[test]
fn xoa_het_che_do_da_nho_phai_duoc_xac_nhan() {
    let mut w = World::after(Before {
        modes: vec![(app("code.exe"), InputMode::English)],
        ..Before::default()
    });
    w.open_page(MODE);
    w.press(FieldId::ForgetAllApps);
    assert!(matches!(
        w.app.take_effects().as_slice(),
        [Effect::Ask(Question::ForgetAllApps, _)]
    ));
    assert_eq!(w.list(FieldId::RememberedApps).len(), 1, "not yet");
    w.app.answered(Question::ForgetAllApps, true);
    assert!(w.modes.borrow().stored.is_empty());
    assert_eq!(w.input.borrow().memories.last(), Some(&vec![]));
    assert!(!w.field(FieldId::ForgetAllApps).unwrap().enabled);
}

#[test]
fn them_va_bo_ung_dung_toan_man_hinh_khong_tu_chuyen_tieng_anh() {
    let mut w = World::new();
    w.open_page(MODE);
    w.press_with(FieldId::GameExceptionAdd, None, r" D:\Games\Racer.exe ");
    assert_eq!(w.list(FieldId::GameExceptions), ["racer.exe"]);
    assert_eq!(
        w.input.borrow().options.last().unwrap().game_exceptions,
        [app("racer.exe")]
    );
    w.press_with(FieldId::GameExceptionAdd, None, "   ");
    assert!(w.note(FieldId::GameExceptionNote).is_some());
    assert_eq!(w.list(FieldId::GameExceptions).len(), 1);
    w.press_with(FieldId::GameExceptionRemove, Some(0), "");
    assert!(w.list(FieldId::GameExceptions).is_empty());
    assert!(w.settings.borrow().stored.input.game_exceptions.is_empty());
}

#[test]
fn khoi_phuc_mac_dinh_phai_xac_nhan_va_khong_dung_che_do_da_nho() {
    let mut w = World::after(Before {
        modes: vec![(app("code.exe"), InputMode::English)],
        ..Before::default()
    });
    w.mode(InputMode::English, ModeSource::Tray);
    w.open_page(TYPING);
    w.select(FieldId::InputMethod, 1);
    w.open_page(MODE);
    w.press_with(FieldId::GameExceptionAdd, None, "racer.exe");
    w.open_page(GENERAL);
    w.select(FieldId::Language, 1);
    w.app.take_effects();
    let before = w.app.settings().clone();
    w.press(FieldId::ResetDefaults);
    let effects = w.app.take_effects();
    let [Effect::Ask(question, _)] = effects.as_slice() else {
        panic!("{effects:?}");
    };
    // Not answered (or "No"): nothing changed.
    w.app.answered(*question, false);
    assert_eq!(w.app.settings(), &before);
    w.app.answered(*question, true);
    let expected = UserSettings::default().with_last_mode(InputMode::English);
    assert_eq!(w.app.settings(), &expected);
    assert_eq!(w.settings.borrow().stored, expected);
    assert_eq!(w.app.language(), UiLanguage::Vietnamese, "follows Windows");
    assert_eq!(w.modes.borrow().stored.len(), 1);
    assert!(w.input.borrow().memories.is_empty());
}

#[test]
fn khong_luu_duoc_thi_thay_doi_van_co_hieu_luc_va_nguoi_dung_duoc_bao() {
    let mut w = World::new();
    w.settings.borrow_mut().fail = Some(SaveError::Io);
    w.open_page(TYPING);
    w.select(FieldId::InputMethod, 1);
    assert_eq!(
        w.input.borrow().options.last().unwrap().typing.input_method,
        InputMethod::Vni
    );
    assert!(
        w.note(FieldId::StorageNote)
            .unwrap()
            .contains("Chưa lưu được")
    );
    assert!(w.notifications().is_empty(), "already shown in the window");
    w.settings.borrow_mut().fail = None;
    w.select(FieldId::InputMethod, 0);
    assert_eq!(w.note(FieldId::StorageNote), None);
}

#[test]
fn khong_luu_duoc_khi_cua_so_dang_dong_thi_thong_bao_mot_lan() {
    let mut w = World::new();
    w.settings.borrow_mut().fail = Some(SaveError::Io);
    for mode in [InputMode::English, InputMode::Vietnamese] {
        w.mode(mode, ModeSource::UserToggle);
        w.app.save_pending();
    }
    assert_eq!(w.notifications().len(), 1);
}

#[test]
fn file_do_ban_moi_hon_tao_thi_cua_so_noi_ro_dang_chi_doc() {
    let mut w = World::after(Before {
        settings_notice: Some(LoadNotice::NewerVersion),
        ..Before::default()
    });
    assert_eq!(w.notifications().len(), 1);
    w.open_page(TYPING);
    assert!(w.note(FieldId::StorageNote).unwrap().contains("chỉ đọc"));
}

#[test]
fn che_do_lan_truoc_chi_luu_khi_nguoi_dung_tu_doi_va_luu_gop_mot_lan() {
    let mut w = World::new();
    w.mode(InputMode::English, ModeSource::FullscreenAuto);
    w.mode(InputMode::English, ModeSource::PerAppMemory);
    assert!(
        w.app.take_effects().is_empty(),
        "automatic changes are not kept"
    );
    w.mode(InputMode::Vietnamese, ModeSource::UserToggle);
    w.mode(InputMode::English, ModeSource::UserToggle);
    assert_eq!(w.app.take_effects(), [Effect::StartSaveTimer]);
    assert_eq!(w.settings.borrow().saves, 0);
    w.app.save_pending();
    w.app.save_pending();
    assert_eq!(w.settings.borrow().saves, 1);
    assert_eq!(
        w.settings.borrow().stored.input.initial_mode,
        InputMode::English
    );
    // Next start: the same mode.
    let stored = w.settings.borrow().stored.clone();
    let next = World::after(Before {
        settings: stored,
        ..Before::default()
    });
    let started = next.input.borrow().started_with.clone().unwrap();
    assert_eq!(started.options.initial_mode, InputMode::English);
}

#[test]
fn dong_cua_so_thi_khong_con_giu_gi_va_mo_lai_o_trang_dau() {
    let mut w = World::new();
    w.open_page(GENERAL);
    w.app.settings_closed();
    assert_eq!(w.app.settings_view(), None);
    w.app.open_settings();
    assert_eq!(w.view().page, TYPING);
}

#[test]
fn trang_chung_noi_noi_luu_cai_dat_phien_ban_va_giay_phep() {
    let mut w = World::new();
    w.open_page(GENERAL);
    let field = w.field(FieldId::DataFolder).unwrap();
    assert!(
        matches!(field.control, Control::ReadOnly { text, .. } if text == "PROGRAM-FOLDER/data")
    );
    let about = w.note(FieldId::About).unwrap();
    assert!(about.contains("0.1.0") && about.contains("GPL-3.0-or-later"));
}

#[test]
fn danh_muc_nha_tai_tro_rong_thi_cua_so_khong_co_o_nao() {
    let mut w = World::new();
    w.app.open_settings();
    assert_eq!(w.view().sponsor, None);
}

#[test]
fn co_muc_nha_tai_tro_thi_cua_so_nhan_dung_muc_va_giu_nguyen_khi_dang_mo() {
    const ITEM: AdItem = AdItem {
        id: "a",
        text_vi: "chữ",
        text_en: "text",
        alt_vi: "mô tả",
        alt_en: "alt",
        link: "https://ads.example.com/r/a",
        // Header of a 1×1 PNG: the catalog checks size, not pixels.
        image_png: &PNG,
        placements: &[Placement::SettingsWindow],
    };
    const PNG: [u8; 33] = [
        0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13, b'I', b'H', b'D', b'R', 0, 0,
        0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 0x1F, 0x15, 0xC4, 0x89,
    ];
    let catalog = match AdCatalog::new(&[ITEM], &["ads.example.com"]) {
        Ok(c) => c,
        Err(e) => panic!("{e}"),
    };
    let mut w = World::after(Before {
        ads: AdsLicensing::new(catalog, 0),
        ..Before::default()
    });
    w.app.open_settings();
    assert_eq!(w.view().sponsor.unwrap().text, "chữ");
    w.select(FieldId::InputMethod, 1);
    assert_eq!(w.view().sponsor.unwrap().id, "a");
}

fn remembered(name: &str) -> InputEvent {
    InputEvent::AppModeRemembered {
        app: app(name),
        mode: InputMode::English,
    }
}

#[test]
fn chi_file_che_do_da_nho_loi_thi_bao_mot_lan_chu_khong_bao_moi_lan_doi_che_do() {
    let mut w = World::new();
    w.modes.borrow_mut().fail = Some(SaveError::ReadOnly);
    for (i, mode) in [
        InputMode::English,
        InputMode::Vietnamese,
        InputMode::English,
    ]
    .into_iter()
    .enumerate()
    {
        w.mode(mode, ModeSource::UserToggle);
        w.events([remembered(&format!("app{i}.exe"))]);
        w.app.save_pending();
    }
    assert_eq!(w.notifications().len(), 1);
}

#[test]
fn file_che_do_da_nho_luu_lai_duoc_thi_canh_bao_trong_cua_so_bien_mat() {
    let mut w = World::new();
    w.open_page(TYPING);
    w.modes.borrow_mut().fail = Some(SaveError::Io);
    w.events([remembered("a.exe")]);
    w.app.save_pending();
    assert!(w.note(FieldId::StorageNote).is_some());
    w.modes.borrow_mut().fail = None;
    w.events([remembered("b.exe")]);
    w.app.save_pending();
    assert_eq!(w.note(FieldId::StorageNote), None);
}

#[test]
fn lan_luu_truoc_bi_loi_thi_khi_thoat_okey_luu_lai() {
    let mut w = World::new();
    w.settings.borrow_mut().fail = Some(SaveError::Io);
    w.modes.borrow_mut().fail = Some(SaveError::Io);
    w.open_page(TYPING);
    w.select(FieldId::InputMethod, 1);
    w.events([remembered("a.exe")]);
    w.app.save_pending();
    w.settings.borrow_mut().fail = None;
    w.modes.borrow_mut().fail = None;
    w.app.shut_down();
    assert_eq!(
        w.settings.borrow().stored.input.typing.input_method,
        InputMethod::Vni
    );
    assert_eq!(w.modes.borrow().stored.len(), 1);
}

#[test]
fn doi_che_do_ngay_truoc_khi_tat_may_van_duoc_luu() {
    let mut w = World::new();
    // Queued, but the shell has not been woken yet.
    w.input
        .borrow_mut()
        .events
        .push_back(InputEvent::ModeChanged {
            mode: InputMode::English,
            source: ModeSource::UserToggle,
        });
    w.app.shut_down();
    assert_eq!(
        w.settings.borrow().stored.input.initial_mode,
        InputMode::English
    );
}

#[test]
fn chua_co_phan_ve_o_nha_tai_tro_thi_khong_duoc_phat_hanh_noi_dung_nha_tai_tro() {
    // The windows do not draw sponsor items yet: a
    // release that has content would silently not show it. Draw them first, then remove this
    // test.
    use ads_licensing::infrastructure::product_catalog::PRODUCT_AD_ITEMS;
    assert!(
        PRODUCT_AD_ITEMS.is_empty(),
        "sponsor content was added but no window draws it"
    );
}

#[test]
fn so_phien_ban_hien_o_moi_trang() {
    let mut w = World::new();
    for page in 0..6 {
        w.open_page(page);
        assert_eq!(w.view().version, "OKey 0.1.0", "page {page}");
    }
}
