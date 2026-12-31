//! Feature-Test — settings survive restarts, crashes, damaged files and full disks. In memory, except one test in the temporary folder.
#![allow(clippy::unwrap_used, clippy::panic, reason = "tests")]

mod common;

use std::path::{Path, PathBuf};

use common::app;
use common::disk::{Disk, dir};
use desktop_shell::application::errors::SaveError;
use desktop_shell::application::ports::{
    LauncherStore, LoadNotice, Loaded, MacroStore, ModeMemoryStore, SettingsStore,
};
use desktop_shell::domain::floating::ButtonPosition;
use desktop_shell::domain::language::UiLanguage;
use desktop_shell::domain::launcher::{BOARD_CAPACITY, LauncherBoard};
use desktop_shell::domain::macro_catalog::MacroCatalog;
use desktop_shell::domain::settings::{SettingChange, UserSettings};
use desktop_shell::domain::shortcut::{
    IconSource, MAX_LOCATION, ShortcutLabel, TargetKind, classify_address, classify_path,
};
use desktop_shell::domain::ui_style::UiStyle;
use desktop_shell::infrastructure::storage::codec::{decode_modes, encode_modes};
use desktop_shell::infrastructure::storage::file_ops::{DiskOps, FileOps};
use desktop_shell::infrastructure::storage::file_store::{
    FileStore, LAUNCHER_FILE, MACROS_FILE, MAX_FILE_BYTES, MODES_FILE, SETTINGS_FILE,
};
use typing_engine::{InputMethod, InputMode, ToneStyle};
use windows_input_integration::domain::app_id::AppId;
use windows_input_integration::domain::chord::ToggleChord;

fn store(disk: &Disk) -> FileStore<Disk> {
    FileStore::new(disk.clone(), Some(dir()))
}

fn load(disk: &Disk) -> Loaded<UserSettings> {
    SettingsStore::load(&mut store(disk))
}

fn save(disk: &Disk, settings: &UserSettings) -> Result<(), SaveError> {
    SettingsStore::save(&mut store(disk), settings)
}

/// Every option away from its default.
fn unusual() -> UserSettings {
    [
        SettingChange::InputMethod(InputMethod::Vni),
        SettingChange::ToneStyle(ToneStyle::New),
        SettingChange::SpellCheck(false),
        SettingChange::AutoRestore(false),
        SettingChange::AutoCapitalize(true),
        SettingChange::RemoveNoCapitalize(app("code.exe")),
        SettingChange::AddNoCapitalize(app("winword.exe")),
        SettingChange::Macros(true),
        SettingChange::MacrosInEnglish(true),
        SettingChange::ToggleChord(ToggleChord::AltZ),
        SettingChange::RememberPerApp(true),
        SettingChange::AutoEnglishForGames(true),
        SettingChange::AddGameException(app("rắc rối \"1\".exe")),
        SettingChange::AddGameException(app("b.exe")),
        SettingChange::Language(UiLanguage::English),
        SettingChange::Style(UiStyle::Pencil),
        SettingChange::FloatingButton(false),
        SettingChange::ButtonPosition(Some(ButtonPosition {
            screen: 1,
            x: 0,
            y: 10_000,
        })),
    ]
    .into_iter()
    .fold(UserSettings::default(), |s, c| s.with(c))
    .with_last_mode(InputMode::English)
}

#[test]
fn khoi_dong_lai_thi_moi_cai_dat_con_nguyen() {
    let disk = Disk::default();
    assert_eq!(save(&disk, &unusual()), Ok(()));
    let loaded = load(&disk);
    assert_eq!(loaded.value, unusual());
    assert_eq!(loaded.notice, None);
    assert_eq!(disk.names(), [SETTINGS_FILE]);
}

#[test]
fn lan_dau_chua_co_file_thi_dung_mac_dinh_va_khong_ghi_gi() {
    let disk = Disk::default();
    let loaded = load(&disk);
    assert_eq!(loaded.value, UserSettings::default());
    assert_eq!(loaded.notice, None);
    assert!(disk.names().is_empty());
}

#[test]
fn nguoi_dung_doc_va_sua_tay_duoc_file_cai_dat() {
    let disk = Disk::default();
    save(&disk, &UserSettings::default()).unwrap();
    let text = disk.text(SETTINGS_FILE).unwrap();
    for line in [
        "schema = 1",
        "input_method = \"telex\"",
        "tone_style = \"old\"",
        "toggle_chord = \"ctrl+shift\"",
    ] {
        assert!(text.contains(line), "{line} missing in:\n{text}");
    }
    disk.put(SETTINGS_FILE, "[typing]\ninput_method = \"vni\"\n");
    let loaded = load(&disk);
    assert_eq!(loaded.value.input.typing.input_method, InputMethod::Vni);
    assert_eq!(loaded.notice, None, "missing entries are simply defaults");
}

#[test]
fn mat_dien_o_bat_ky_buoc_ghi_nao_thi_van_con_ban_cu_hoac_ban_moi() {
    let old = UserSettings::default().with(SettingChange::RememberPerApp(true));
    for torn in [false, true] {
        for steps in 0..8 {
            let disk = Disk::default();
            save(&disk, &old).unwrap();
            disk.left.set(Some(steps));
            disk.torn.set(torn);
            let result = save(&disk, &unusual());
            disk.left.set(None);
            let loaded = load(&disk).value;
            assert!(
                loaded == old || loaded == unusual(),
                "cut after {steps} steps: neither old nor new"
            );
            if result.is_ok() {
                assert_eq!(loaded, unusual(), "reported as saved");
            }
            // Saving works again afterwards.
            assert_eq!(save(&disk, &unusual()), Ok(()));
            assert_eq!(load(&disk).value, unusual());
        }
    }
}

#[test]
fn file_hong_thi_dung_ban_truoc_do_giu_lai_file_hong_va_bao_nguoi_dung() {
    let disk = Disk::default();
    save(&disk, &unusual()).unwrap();
    save(&disk, &UserSettings::default()).unwrap();
    disk.put(SETTINGS_FILE, "schema = = 1");
    let loaded = load(&disk);
    assert_eq!(loaded.value, unusual());
    assert_eq!(loaded.notice, Some(LoadNotice::RecoveredFromBackup));
    assert_eq!(
        disk.text("settings.toml.corrupt").as_deref(),
        Some("schema = = 1")
    );
    // Damaged again: the first damaged file is not overwritten.
    disk.put(SETTINGS_FILE, "\u{0}\u{1}");
    load(&disk);
    assert!(disk.text("settings.toml.corrupt").unwrap().contains("= ="));
    assert!(disk.text("settings.toml.corrupt2").is_some());
}

#[test]
fn file_hong_va_khong_co_ban_truoc_thi_ve_mac_dinh() {
    for bad_backup in [false, true] {
        let disk = Disk::default();
        disk.put(SETTINGS_FILE, "???");
        if bad_backup {
            disk.put("settings.toml.bak", "???");
        }
        let loaded = load(&disk);
        assert_eq!(loaded.value, UserSettings::default());
        assert_eq!(loaded.notice, Some(LoadNotice::ResetToDefaults));
        assert_eq!(save(&disk, &unusual()), Ok(()));
        assert_eq!(load(&disk).value, unusual());
    }
}

#[test]
fn mot_gia_tri_la_chi_lam_muc_do_ve_mac_dinh() {
    let disk = Disk::default();
    disk.put(
        SETTINGS_FILE,
        r#"
schema = 1
language = 7
last_mode = "en"
[typing]
input_method = "viqr"
tone_style = "new"
spell_check = "yes"
auto_restore = false
[mode]
toggle_chord = "ctrl+c"
remember_per_app = true
game_exceptions = ["a.exe", 3, "", "a.exe", "b.exe"]
"#,
    );
    let loaded = load(&disk);
    assert_eq!(loaded.notice, Some(LoadNotice::SomeEntriesReset));
    let s = loaded.value;
    assert_eq!(s.language, None);
    assert_eq!(s.input.initial_mode, InputMode::English);
    assert_eq!(s.input.typing.input_method, InputMethod::Telex);
    assert_eq!(s.input.typing.tone_style, ToneStyle::New);
    assert!(s.input.typing.spell_check && !s.input.typing.auto_restore);
    assert_eq!(
        s.input.toggle_chord,
        ToggleChord::CtrlShift,
        "refused by the owner of the rule, as in the window"
    );
    assert!(s.input.remember_per_app);
    assert_eq!(s.input.game_exceptions, [app("a.exe"), app("b.exe")]);
}

#[test]
fn file_cua_ban_moi_hon_thi_khong_bi_ghi_de() {
    let disk = Disk::default();
    let newer = "schema = 2\n[typing]\ninput_method = \"vni\"\n";
    disk.put(SETTINGS_FILE, newer);
    let mut store = store(&disk);
    let loaded = SettingsStore::load(&mut store);
    assert_eq!(loaded.value, UserSettings::default());
    assert_eq!(loaded.notice, Some(LoadNotice::NewerVersion));
    assert_eq!(
        SettingsStore::save(&mut store, &unusual()),
        Err(SaveError::ReadOnly)
    );
    assert_eq!(disk.text(SETTINGS_FILE).as_deref(), Some(newer));
    assert_eq!(disk.names(), [SETTINGS_FILE]);
}

#[test]
fn khong_doc_duoc_file_thi_khong_ghi_de_len() {
    let disk = Disk::default();
    save(&disk, &unusual()).unwrap();
    disk.unreadable.set(true);
    let mut store = store(&disk);
    let loaded = SettingsStore::load(&mut store);
    assert_eq!(loaded.notice, Some(LoadNotice::Unreadable));
    assert_eq!(
        SettingsStore::save(&mut store, &UserSettings::default()),
        Err(SaveError::ReadOnly)
    );
    disk.unreadable.set(false);
    assert_eq!(load(&disk).value, unusual());
}

#[test]
fn file_hong_ma_khong_doi_ten_duoc_thi_giu_nguyen_file_do() {
    let disk = Disk::default();
    disk.put(SETTINGS_FILE, "???");
    disk.left.set(Some(0));
    let mut store = store(&disk);
    assert!(SettingsStore::load(&mut store).notice.is_some());
    disk.left.set(None);
    assert_eq!(
        SettingsStore::save(&mut store, &unusual()),
        Err(SaveError::ReadOnly)
    );
    assert_eq!(disk.text(SETTINGS_FILE).as_deref(), Some("???"));
}

#[test]
fn thu_muc_khong_ghi_duoc_thi_bao_loi_luu() {
    let disk = Disk::default();
    disk.left.set(Some(0));
    assert_eq!(save(&disk, &unusual()), Err(SaveError::Io));
    let mut nowhere = FileStore::new(disk.clone(), None);
    assert_eq!(SettingsStore::load(&mut nowhere).notice, None);
    assert_eq!(
        SettingsStore::save(&mut nowhere, &unusual()),
        Err(SaveError::Io)
    );
    assert!(disk.names().is_empty());
}

#[test]
fn file_qua_lon_bi_coi_la_hong() {
    let disk = Disk::default();
    let huge = format!(
        "# {}\n",
        "x".repeat(usize::try_from(MAX_FILE_BYTES).unwrap())
    );
    disk.put(SETTINGS_FILE, &huge);
    assert_eq!(load(&disk).notice, Some(LoadNotice::ResetToDefaults));
}

#[test]
fn che_do_da_nho_duoc_luu_rieng_chi_gom_ten_ung_dung_va_che_do() {
    let disk = Disk::default();
    let memory = vec![
        (app(r"C:\Users\someone\Code.exe"), InputMode::English),
        (app("zalo.exe"), InputMode::Vietnamese),
        // Quotes in a name must not be taken for a multi-line string.
        (app("''''.exe"), InputMode::English),
    ];
    assert_eq!(ModeMemoryStore::save(&mut store(&disk), &memory), Ok(()));
    let text = disk.text(MODES_FILE).unwrap();
    assert!(!text.contains("someone") && !text.contains('\\'), "{text}");
    let loaded = ModeMemoryStore::load(&mut store(&disk));
    assert_eq!(
        loaded.value, memory,
        "same order: least recently used first"
    );
    assert_eq!(loaded.notice, None);
    disk.put(
        MODES_FILE,
        "schema = 1\n[[app]]\nname = \"a.exe\"\nmode = \"en\"\n[[app]]\nname = \"b.exe\"\nmode = \"fr\"\n[[app]]\nmode = \"vi\"\n",
    );
    let loaded = ModeMemoryStore::load(&mut store(&disk));
    assert_eq!(loaded.value, [(app("a.exe"), InputMode::English)]);
    assert_eq!(loaded.notice, Some(LoadNotice::SomeEntriesReset));
    assert_eq!(
        load(&disk).notice,
        None,
        "the settings file is not affected"
    );
}

#[test]
fn ghi_va_doc_tren_dia_that_trong_thu_muc_tam() {
    // Unique per run; only this folder is written and removed.
    let dir = tempdir();
    let mut store = FileStore::new(DiskOps, Some(dir.join("OKey")));
    for settings in [unusual(), UserSettings::default(), unusual()] {
        assert_eq!(SettingsStore::save(&mut store, &settings), Ok(()));
        let mut again = FileStore::new(DiskOps, Some(dir.join("OKey")));
        assert_eq!(SettingsStore::load(&mut again).value, settings);
    }
    let backup = DiskOps
        .read(&dir.join("OKey").join("settings.toml.bak"), MAX_FILE_BYTES)
        .unwrap();
    assert!(String::from_utf8(backup).unwrap().contains("telex"));
    remove(&dir);
}

#[allow(clippy::disallowed_methods, reason = "test folder")]
fn tempdir() -> PathBuf {
    use std::hash::{BuildHasher, Hasher};
    let unique = std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish();
    let dir = std::env::temp_dir().join(format!("okey-test-{unique:016x}"));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[allow(
    clippy::disallowed_methods,
    reason = "removes the folder this test created"
)]
fn remove(dir: &Path) {
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn file_long_sau_bat_thuong_bi_coi_la_hong_chu_khong_lam_okey_dung() {
    // Nested tables with long dotted keys: small, but thousands of levels deep.
    let key = vec!["a"; 80].join(".");
    let mut text = format!("{key} = ");
    for _ in 0..78 {
        text.push_str(&format!("{{ {key} = "));
    }
    text.push('1');
    text.push_str(&"}".repeat(78));
    let disk = Disk::default();
    disk.put(SETTINGS_FILE, &text);
    let result = load(&disk);
    assert_eq!(result.notice, Some(LoadNotice::ResetToDefaults));
    assert_eq!(result.value, UserSettings::default());
}

#[test]
fn danh_sach_dai_bat_thuong_trong_file_duoc_cat_bot_va_doc_nhanh() {
    let names: Vec<_> = (0..20_000).map(|i| format!("\"{i}\"")).collect();
    let text = format!("[mode]\ngame_exceptions = [{}]\n", names.join(","));
    let disk = Disk::default();
    disk.put(SETTINGS_FILE, &text);
    let loaded = load(&disk);
    assert!(loaded.value.input.game_exceptions.len() <= 256);
    assert_eq!(loaded.notice, Some(LoadNotice::SomeEntriesReset));
}

#[test]
fn file_long_o_muc_duoc_phep_van_doc_duoc_va_ngoac_trong_ten_khong_bi_dem() {
    let disk = Disk::default();
    let key = vec!["a"; 80].join(".");
    disk.put(
        SETTINGS_FILE,
        &format!(
            "{key} = {{ {key} = {{ {key} = {{ {key} = 1 }} }} }}\n[mode]\ngame_exceptions = [\"[[[[[{{\\\".exe\", '#[[[[[[.exe']\n"
        ),
    );
    let loaded = load(&disk);
    assert_eq!(loaded.value.input.game_exceptions.len(), 2);
    disk.put(SETTINGS_FILE, "x = \"\"\"\n\"\"\"");
    assert_eq!(load(&disk).notice, Some(LoadNotice::ResetToDefaults));
}

#[test]
fn xoa_che_do_da_nho_thi_ten_ung_dung_khong_con_trong_file_nao() {
    let disk = Disk::default();
    let mut store = store(&disk);
    let memory = vec![(app("secret.exe"), InputMode::English)];
    ModeMemoryStore::save(&mut store, &memory).unwrap();
    ModeMemoryStore::save(&mut store, &memory).unwrap();
    assert_eq!(ModeMemoryStore::forget(&mut store, &[]), Ok(()));
    for name in disk.names() {
        assert!(!disk.text(&name).unwrap().contains("secret"), "{name}");
    }
}

#[test]
fn mat_file_chinh_ma_ban_truoc_do_cua_ban_moi_hon_thi_cung_khong_ghi_de() {
    let disk = Disk::default();
    disk.put("settings.toml.bak", "schema = 2\n");
    let mut store = store(&disk);
    assert_eq!(
        SettingsStore::load(&mut store).notice,
        Some(LoadNotice::NewerVersion)
    );
    assert_eq!(
        SettingsStore::save(&mut store, &unusual()),
        Err(SaveError::ReadOnly)
    );
}

fn load_board(disk: &Disk) -> Loaded<LauncherBoard> {
    LauncherStore::load(&mut store(disk))
}

#[test]
fn vi_tri_nut_noi_khong_hop_le_trong_file_thi_ve_cho_mac_dinh() {
    let disk = Disk::default();
    for bad in [
        "[0, 1]",
        "[0, 1, 10001]",
        "[-1, 0, 0]",
        "[0, 1.5, 2]",
        "\"x\"",
    ] {
        disk.put(
            SETTINGS_FILE,
            &format!("[floating]\nenabled = false\nposition = {bad}\n"),
        );
        let loaded = load(&disk);
        assert_eq!(loaded.value.floating.position, None, "{bad}");
        assert!(!loaded.value.floating.enabled);
        assert_eq!(loaded.notice, Some(LoadNotice::SomeEntriesReset));
    }
}

#[test]
fn bang_loi_tat_con_nguyen_sau_khi_khoi_dong_lai() {
    let disk = Disk::default();
    let mut board = LauncherBoard::default();
    let icon = IconSource::new("C:\\Apps\\\"x'.dll", -3);
    board
        .add(
            classify_path(r"C:\Apps\Zalo.lnk", false).unwrap(),
            None,
            icon,
        )
        .unwrap();
    let name = ShortcutLabel::new("Trang \"của\" tôi").unwrap();
    board
        .add(
            classify_address("https://a.com/ă?x='1'").unwrap(),
            Some(name),
            None,
        )
        .unwrap();
    board
        .add(classify_path(r"\\nas\ảnh", true).unwrap(), None, None)
        .unwrap();
    assert_eq!(LauncherStore::save(&mut store(&disk), &board), Ok(()));
    let loaded = load_board(&disk);
    assert_eq!(loaded.value, board);
    assert_eq!(loaded.notice, None);
    assert_eq!(load(&disk).notice, None, "a file of its own");
}

#[test]
fn bang_day_voi_duong_dan_dai_nhat_van_doc_lai_duoc() {
    let disk = Disk::default();
    let mut board = LauncherBoard::default();
    let path = format!(r"C:\{}", "ệ".repeat(MAX_LOCATION - 3));
    for _ in 0..BOARD_CAPACITY {
        let icon = IconSource::new(&path, i32::MIN);
        let target = classify_path(&path, true).unwrap();
        board.add(target, None, icon).unwrap();
    }
    LauncherStore::save(&mut store(&disk), &board).unwrap();
    let loaded = load_board(&disk);
    assert_eq!(loaded.notice, None);
    assert_eq!(loaded.value, board);
}

#[test]
fn file_loi_tat_bi_sua_thanh_muc_bi_cam_thi_muc_do_bi_bo() {
    let disk = Disk::default();
    let entry = |kind: &str, target: &str| {
        format!("[[shortcut]]\nkind = \"{kind}\"\ntarget = '{target}'\n")
    };
    let text = [
        entry("program", r"C:\good.exe"),
        entry("document", r"C:\evil.bat"),
        entry("document", r"C:\hidden.exe"),
        entry("web", "file:///C:/x.exe"),
        entry("script", r"C:\x.exe"),
        String::from("[[shortcut]]\nkind = 3\n"),
        entry("link", r"C:\good.lnk") + "icon = '\\\\evil\\share\\x.ico'\n",
    ];
    disk.put(LAUNCHER_FILE, &text.concat());
    let loaded = load_board(&disk);
    assert_eq!(loaded.notice, Some(LoadNotice::SomeEntriesReset));
    let left = loaded.value.shortcuts();
    let kinds: Vec<_> = left.iter().map(|s| s.target.kind()).collect();
    assert_eq!(kinds, [TargetKind::Executable, TargetKind::AppLink]);
    assert!(
        left.iter().all(|s| s.icon.is_none()),
        "no picture is read from another computer"
    );
    let many = entry("folder", r"C:\x").repeat(BOARD_CAPACITY + 1);
    disk.put(LAUNCHER_FILE, &many);
    let loaded = load_board(&disk);
    assert_eq!(loaded.value.shortcuts().len(), BOARD_CAPACITY);
    assert_eq!(loaded.notice, Some(LoadNotice::SomeEntriesReset));
}

#[test]
fn xoa_loi_tat_thi_duong_dan_khong_con_trong_file_nao() {
    let disk = Disk::default();
    let mut store = store(&disk);
    let mut board = LauncherBoard::default();
    let target = classify_path(r"C:\secret.exe", false).unwrap();
    let id = board.add(target, None, None).unwrap();
    LauncherStore::save(&mut store, &board).unwrap();
    LauncherStore::save(&mut store, &board).unwrap();
    board.remove(id);
    assert_eq!(LauncherStore::forget(&mut store, &board), Ok(()));
    for name in disk.names() {
        assert!(!disk.text(&name).unwrap().contains("secret"), "{name}");
    }
}

#[test]
fn ten_ung_dung_co_ky_tu_an_thi_khong_duoc_doc_lai() {
    // Found by the property test: a name of a single invisible letter.
    for hidden in ['\u{115F}', '\u{00AD}', '\u{061C}', '\u{3164}'] {
        let app = AppId::from_image_path(&format!("a{hidden}.exe")).unwrap();
        let text = encode_modes(&[(app, InputMode::Vietnamese)]);
        assert!(decode_modes(text.as_bytes()).unwrap().value.is_empty());
    }
}

fn macros(disk: &Disk) -> Loaded<MacroCatalog> {
    MacroStore::load(&mut store(disk))
}

#[test]
fn go_tat_luu_roi_doc_lai_thi_con_nguyen_ke_ca_ky_tu_dac_biet() {
    let pairs = [
        ("a", r#""trích" \ 'dẫn' # [x] = {y}"#),
        ("vn", " Việt Nam 🇻🇳 "),
    ];
    let (catalog, _) = MacroCatalog::from_file(pairs);
    let disk = Disk::default();
    assert_eq!(MacroStore::save(&mut store(&disk), &catalog), Ok(()));
    assert_eq!(disk.names(), [MACROS_FILE]);
    let loaded = macros(&disk);
    assert_eq!((loaded.value, loaded.notice), (catalog, None));
}

#[test]
fn xoa_go_tat_thi_ban_luu_truoc_cung_khong_con_noi_dung_ay() {
    let disk = Disk::default();
    let (both, _) = MacroCatalog::from_file([("a", "BI-MAT"), ("b", "x")]);
    MacroStore::save(&mut store(&disk), &both).unwrap();
    let (one, _) = MacroCatalog::from_file([("b", "x")]);
    MacroStore::forget(&mut store(&disk), &one).unwrap();
    for name in disk.names() {
        assert!(!disk.text(&name).unwrap().contains("BI-MAT"), "{name}");
    }
}

#[test]
fn file_go_tat_sua_tay_sai_vai_muc_thi_cac_muc_dung_van_dung_duoc() {
    let disk = Disk::default();
    disk.put(
        MACROS_FILE,
        "schema = 1\nmacros = [\n [\"b\", \"2\"], [\"a\", \"1\"], [\"a\", \"lần hai\"],\n [\"một\"], [\"x y\", \"z\"], 5,\n [\"c\", 3],\n]\n",
    );
    let loaded = macros(&disk);
    let keys: Vec<_> = loaded.value.entries().iter().map(|e| e.key()).collect();
    assert_eq!(keys, ["a", "b"]);
    assert_eq!(loaded.notice, Some(LoadNotice::SomeEntriesReset));
    assert_eq!(loaded.value.table().len(), 2);
}

#[test]
fn danh_sach_khong_tu_viet_hoa_rong_thi_giu_rong_vang_mat_thi_dung_danh_sach_co_san() {
    let disk = Disk::default();
    disk.put(SETTINGS_FILE, "schema = 1\n[typing]\nno_capitalize = []\n");
    assert!(load(&disk).value.input.no_capitalize.is_empty());
    disk.put(
        SETTINGS_FILE,
        "schema = 1\n[typing]\nauto_capitalize = true\n",
    );
    let settings = load(&disk).value;
    assert_eq!(
        settings.input.no_capitalize,
        UserSettings::default().input.no_capitalize
    );
    disk.put(
        SETTINGS_FILE,
        "schema = 1\n[typing]\nmacros_in_english = true\n",
    );
    let loaded = load(&disk);
    assert!(!loaded.value.input.typing.macros_in_english, "needs macros");
    assert_eq!(loaded.notice, Some(LoadNotice::SomeEntriesReset));
}

#[test]
fn file_go_tat_cua_ban_moi_hon_thi_khong_doc_va_khong_ghi_de() {
    let disk = Disk::default();
    let newer = "schema = 2\nmacros = [[\"vn\", \"Việt Nam\"]]\n";
    disk.put(MACROS_FILE, newer);
    let mut store = store(&disk);
    let loaded = MacroStore::load(&mut store);
    assert_eq!(loaded.notice, Some(LoadNotice::NewerVersion));
    assert!(loaded.value.entries().is_empty());
    assert_eq!(
        MacroStore::save(&mut store, &loaded.value),
        Err(SaveError::ReadOnly)
    );
    assert_eq!(
        MacroStore::forget(&mut store, &loaded.value),
        Err(SaveError::ReadOnly)
    );
    assert_eq!(disk.text(MACROS_FILE).unwrap(), newer);
}

#[test]
fn file_go_tat_bi_nhoi_hang_trieu_gia_tri_thi_bi_coi_la_hong_chu_khong_doc() {
    let disk = Disk::default();
    let many = "[],".repeat(200_000);
    disk.put(MACROS_FILE, &format!("schema = 1\nmacros = [{many}]\n"));
    let loaded = macros(&disk);
    assert_eq!(loaded.notice, Some(LoadNotice::ResetToDefaults));
    // The largest list OKey writes itself is no flood, whatever is in the texts.
    let names: Vec<_> = (0..10_000).map(|i| format!("k{i}")).collect();
    let (full, _) = MacroCatalog::from_file(names.iter().map(|n| (n.as_str(), "[,[,[,[,")));
    let disk = Disk::default();
    MacroStore::save(&mut store(&disk), &full).unwrap();
    assert_eq!(macros(&disk).value, full);
}
