//! Feature-Test — what OKey keeps about permissions survives restarts, damage and power cuts,
//! and never gives a permission back by accident.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "test")]

mod common;

use common::disk::{Disk, dir};
use desktop_shell::application::ports::{
    LauncherStore, MacroStore, ModeMemoryStore, SettingsStore,
};
use desktop_shell::domain::launcher::LauncherBoard;
use desktop_shell::domain::macro_catalog::MacroCatalog;
use desktop_shell::domain::settings::UserSettings;
use desktop_shell::infrastructure::storage::crash_file::CRASH_FILE;
use desktop_shell::infrastructure::storage::file_ops::DiskOps;
use desktop_shell::infrastructure::storage::file_store::{
    FileStore, LAUNCHER_FILE, MACROS_FILE, MODES_FILE, SETTINGS_FILE,
};
use desktop_shell::infrastructure::storage::privacy_codec::{
    decode_changes, decode_ledger, encode_changes, encode_ledger,
};
use desktop_shell::infrastructure::storage::privacy_store::{
    CHANGES_FILE, ChangesFile, LEDGER_FILE, LOG_FILE, LedgerFile, LogFile, OLD_LOG_FILE,
};
use privacy_permissions::application::ports::{ChangeStore, LedgerStore, LogStore, NotWritten};
use privacy_permissions::domain::change::{ChangeId, ChangeState, SystemChange, SystemChangeKind};
use privacy_permissions::domain::language::Language;
use privacy_permissions::domain::permission::{
    ConsentBasis, Decision, PermissionKind, StoredLedger,
};
use privacy_permissions::domain::policy::{STORED_FILES, policy_text};
use privacy_permissions::domain::time::LocalTime;
use software_update::application::ports::UpdateStore;
use software_update::domain::state::UpdateState;
use software_update::infrastructure::disk::RealDisk;
use software_update::infrastructure::state_file::StateFile;

const STARTUP: PermissionKind = PermissionKind::StartupWithWindows;

fn at() -> LocalTime {
    LocalTime::parse("2026-12-25T09:05:07+07:00").unwrap()
}

fn answer(granted: bool) -> Vec<(PermissionKind, Decision)> {
    let basis = ConsentBasis::FirstRun;
    let decision = Decision {
        granted,
        basis,
        version: 1,
        at: at(),
    };
    vec![(STARTUP, decision)]
}

fn ledger(disk: &Disk) -> LedgerFile<Disk> {
    LedgerFile::new(disk.clone(), Some(dir()))
}

fn log(disk: &Disk) -> LogFile<Disk> {
    LogFile::new(disk.clone(), Some(dir()))
}

fn change(id: u32, state: ChangeState) -> SystemChange {
    SystemChange {
        id: ChangeId(id),
        kind: SystemChangeKind::StartupRegistration,
        basis: ConsentBasis::PermissionsPage,
        state,
        at: at(),
    }
}

#[test]
fn khoi_dong_lai_thi_quyen_da_chon_con_nguyen() {
    let disk = Disk::default();
    assert_eq!(ledger(&disk).load(), StoredLedger::Missing);
    for granted in [true, false] {
        ledger(&disk).save(&answer(granted)).unwrap();
        assert_eq!(ledger(&disk).load(), StoredLedger::Known(answer(granted)));
    }
}

#[test]
fn file_quyen_hong_thi_khong_dung_ban_truoc_du_ban_do_con_ghi_da_cap() {
    let disk = Disk::default();
    ledger(&disk).save(&answer(true)).unwrap();
    ledger(&disk).save(&answer(false)).unwrap();
    assert!(
        disk.text("permissions.toml.bak")
            .unwrap()
            .contains("granted = true")
    );
    disk.put(LEDGER_FILE, "granted = = true");
    let mut store = ledger(&disk);
    assert_eq!(store.load(), StoredLedger::Unusable);
    assert!(
        disk.names()
            .contains(&"permissions.toml.corrupt".to_owned())
    );
    // The user can decide again.
    store.save(&answer(false)).unwrap();
    assert_eq!(ledger(&disk).load(), StoredLedger::Known(answer(false)));
}

#[test]
fn mot_muc_la_trong_file_quyen_thi_ca_file_khong_dung_duoc() {
    let good = encode_ledger(&answer(true));
    assert!(decode_ledger(good.as_bytes()).is_ok());
    for (from, to) in [
        ("granted = true", "granted = 1"),
        ("first-run", "somebody"),
        ("version = 1", "version = -1"),
        ("startup-with-windows", "something-else"),
        ("2026-12-25", "2026-99-25"),
    ] {
        let bad = good.replace(from, to);
        assert_ne!(bad, good);
        assert!(decode_ledger(bad.as_bytes()).is_err(), "{to}");
    }
}

#[test]
fn file_quyen_cua_ban_moi_hon_thi_moi_quyen_tat_va_khong_bi_ghi_de() {
    let disk = Disk::default();
    let newer = encode_ledger(&answer(true)).replace("schema = 1", "schema = 2");
    disk.put(LEDGER_FILE, &newer);
    let mut store = ledger(&disk);
    assert_eq!(store.load(), StoredLedger::Unusable);
    assert_eq!(store.save(&answer(false)), Err(NotWritten));
    assert_eq!(disk.text(LEDGER_FILE).unwrap(), newer);
}

#[test]
fn mat_dien_o_bat_ky_buoc_nao_khi_thu_hoi_thi_quyen_khong_bao_gio_tu_bat_lai_sau_khi_da_luu() {
    for step in 0..5 {
        let disk = Disk::default();
        ledger(&disk).save(&answer(true)).unwrap();
        disk.left.set(Some(step));
        disk.torn.set(true);
        let saved = ledger(&disk).save(&answer(false));
        disk.left.set(None);
        let after = ledger(&disk).load();
        if saved.is_ok() {
            assert_eq!(after, StoredLedger::Known(answer(false)));
        } else {
            let old = StoredLedger::Known(answer(true));
            assert!(
                after == old || after == StoredLedger::Missing,
                "step {step}"
            );
        }
    }
}

#[test]
fn so_thay_doi_hong_thi_dung_ban_truoc_de_khong_quen_go() {
    let disk = Disk::default();
    let mut store = ChangesFile::new(disk.clone(), Some(dir()));
    store.save(&[change(1, ChangeState::Applied)]).unwrap();
    store.save(&[change(1, ChangeState::UndoFailed)]).unwrap();
    disk.put(CHANGES_FILE, "[[[");
    let loaded = ChangesFile::new(disk, Some(dir())).load();
    assert_eq!(loaded.changes(), [change(1, ChangeState::Applied)]);
}

#[test]
fn moi_trang_thai_thay_doi_deu_doc_lai_duoc_va_muc_la_bi_bo_qua() {
    let all: Vec<_> = (1..)
        .zip(ChangeState::ALL)
        .map(|(i, s)| change(i, s))
        .collect();
    let text = encode_changes(&all);
    let decoded = decode_changes(text.as_bytes()).unwrap();
    assert_eq!(
        (decoded.value.changes(), decoded.some_reset),
        (&all[..], false)
    );
    let odd = text.replace("\"undone\"", "\"nowhere\"");
    let decoded = decode_changes(odd.as_bytes()).unwrap();
    assert_eq!(
        (decoded.value.changes().len(), decoded.some_reset),
        (3, true)
    );
}

#[test]
fn nhat_ky_ghi_them_tung_dong_cuon_va_xoa_duoc() {
    let disk = Disk::default();
    let mut store = log(&disk);
    assert!(store.lines().is_empty() && store.size() == 0);
    store.append("một").unwrap();
    store.append("hai").unwrap();
    assert_eq!(disk.text(LOG_FILE).unwrap(), "một\r\nhai\r\n");
    store.roll().unwrap();
    store.append("ba").unwrap();
    assert_eq!(store.lines(), ["một", "hai", "ba"]);
    store.roll().unwrap();
    assert_eq!(store.lines(), ["ba"], "the oldest part is gone");
    store.append("bốn").unwrap();
    store.clear().unwrap();
    assert!(disk.names().is_empty());
}

#[test]
fn mat_dien_giua_mot_dong_nhat_ky_thi_dong_sau_van_nguyen_ven() {
    let disk = Disk::default();
    log(&disk).append("dòng thứ nhất").unwrap();
    // The folder, then half of the line.
    disk.left.set(Some(1));
    disk.torn.set(true);
    assert_eq!(log(&disk).append("dong thu hai"), Err(NotWritten));
    disk.left.set(None);
    log(&disk).append("dòng thứ ba").unwrap();
    assert_eq!(
        log(&disk).lines(),
        ["dòng thứ nhất", "dong th", "dòng thứ ba"]
    );
}

#[test]
fn khong_co_thu_muc_du_lieu_thi_khong_quyen_nao_duoc_cap_va_khong_ghi_duoc_gi() {
    let disk = Disk::default();
    let mut ledger = LedgerFile::new(disk.clone(), None);
    assert_eq!(ledger.load(), StoredLedger::Unusable);
    assert_eq!(ledger.save(&answer(true)), Err(NotWritten));
    let mut log = LogFile::new(disk, None);
    assert_eq!(log.append("x"), Err(NotWritten));
    assert_eq!(log.roll(), Err(NotWritten));
    assert_eq!(log.clear(), Err(NotWritten));
}

#[test]
fn chinh_sach_rieng_tu_ke_dung_nhung_file_okey_that_su_ghi() {
    let named: Vec<_> = STORED_FILES.iter().map(|f| f.name).collect();
    let written = [
        SETTINGS_FILE,
        MODES_FILE,
        MACROS_FILE,
        LAUNCHER_FILE,
        LEDGER_FILE,
        CHANGES_FILE,
        LOG_FILE,
        OLD_LOG_FILE,
        // Written by `software-update`, checked there.
        "update.toml",
        CRASH_FILE,
    ];
    assert_eq!(named, written);
}

#[test]
#[allow(clippy::disallowed_methods, reason = "a temporary folder of this run")]
fn ghi_that_tren_dia_trong_thu_muc_tam() {
    use std::hash::{BuildHasher, Hasher};
    let unique = std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish();
    let folder = std::env::temp_dir().join(format!("okey-test-{unique:016x}"));
    let mut store = LogFile::new(DiskOps, Some(folder.clone()));
    store.append("một").unwrap();
    store.append("hai").unwrap();
    assert_eq!(store.size(), 12);
    store.roll().unwrap();
    store.append("ba").unwrap();
    assert_eq!(store.lines(), ["một", "hai", "ba"]);
    store.clear().unwrap();
    assert_eq!(store.size(), 0);
    let mut answers = LedgerFile::new(DiskOps, Some(folder.clone()));
    answers.save(&answer(true)).unwrap();
    answers.save(&answer(false)).unwrap();
    assert_eq!(answers.load(), StoredLedger::Known(answer(false)));
    std::fs::remove_dir_all(&folder).unwrap();
}

/// The policy says which files have an older version beside them; this writes every file twice
/// on a real disk and looks.
#[test]
#[allow(clippy::disallowed_methods, reason = "a temporary folder of this run")]
fn chinh_sach_noi_dung_file_nao_con_ban_truoc_voi_duoi_bak() {
    use std::hash::{BuildHasher, Hasher};
    let unique = std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish();
    let folder = std::env::temp_dir().join(format!("okey-test-{unique:016x}"));
    let place = || Some(folder.clone());
    for _ in 0..2 {
        let mut store = FileStore::new(DiskOps, place());
        SettingsStore::save(&mut store, &UserSettings::default()).unwrap();
        ModeMemoryStore::save(&mut store, &[]).unwrap();
        LauncherStore::save(&mut store, &LauncherBoard::default()).unwrap();
        MacroStore::save(&mut store, &MacroCatalog::default()).unwrap();
        let mut ledger = LedgerFile::new(DiskOps, place());
        ledger.save(&answer(true)).unwrap();
        let mut changes = ChangesFile::new(DiskOps, place());
        changes.save(&[change(1, ChangeState::Undone)]).unwrap();
        let mut log = LogFile::new(DiskOps, place());
        log.append("x").unwrap();
        log.roll().unwrap();
        log.append("x").unwrap();
        let mut updates = StateFile::new(RealDisk, place());
        updates.save(&UpdateState::default()).unwrap();
        // As `win32::crash_note` does, which is tested there.
        std::fs::write(folder.join(CRASH_FILE), "x").unwrap();
    }
    let without: Vec<_> = STORED_FILES
        .iter()
        .map(|f| f.name)
        .filter(|name| {
            assert!(folder.join(name).exists(), "{name}");
            !folder.join(format!("{name}.bak")).exists()
        })
        .collect();
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(without, [LOG_FILE, OLD_LOG_FILE, "update.toml", CRASH_FILE]);
    for (language, sentence) in [
        (
            Language::Vietnamese,
            "Khi thay một file, OKey giữ lại bản trước đó với đuôi .bak; nhật ký, file cập nhật và báo lỗi thì không.",
        ),
        (
            Language::English,
            "When OKey replaces a file it keeps the previous version with the ending .bak, except for the log, the file about updates and the failure report.",
        ),
    ] {
        assert!(policy_text(language).contains(sentence));
    }
}

#[test]
fn file_thay_doi_dai_bat_thuong_thi_chi_doc_nhung_muc_moi_nhat() {
    let many: Vec<_> = (1..=1_000)
        .map(|n| change(n, ChangeState::Undone))
        .collect();
    let decoded = decode_changes(encode_changes(&many).as_bytes()).unwrap();
    assert_eq!(decoded.value.changes(), &many[800..]);
}
