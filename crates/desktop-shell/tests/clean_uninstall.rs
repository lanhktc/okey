//! Feature-Test — "Remove OKey from this computer": takes back what OKey changed, deletes data
//! only when asked to, and tells what is left.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "tests"
)]

mod common;

use common::disk::dir;
use common::privacy::Computer;
use common::*;
use desktop_shell::application::menu::MenuCommand;
use desktop_shell::application::settings_form::FieldId;
use desktop_shell::application::sheet::{SheetButton, SheetPart, SheetView};
use desktop_shell::application::shell::Effect;
use desktop_shell::domain::floating::Screen;
use desktop_shell::domain::macro_file::read_macro_file;
use desktop_shell::infrastructure::storage::privacy_store::LEDGER_FILE;
use privacy_permissions::application::ports::Actual;
use privacy_permissions::domain::permission::PermissionKind;
use privacy_permissions::domain::policy::STORED_FILES;
use typing_engine::InputMode;
use windows_input_integration::domain::events::InputEvent;

const STARTUP: FieldId = FieldId::PermissionAction(PermissionKind::StartupWithWindows);

/// The window about removing OKey is open; starting with Windows was allowed.
fn asked(computer: &Computer) -> World {
    let mut w = World::after(Before {
        computer: computer.clone(),
        ..Before::default()
    });
    w.choose(MenuCommand::OpenPrivacy);
    w.press(STARTUP);
    w.app.consent_used(SheetButton::Allow, &[]);
    assert_eq!(computer.entry(), Actual::Active);
    w.press(FieldId::RemoveOpen);
    assert_eq!(w.app.take_effects().pop(), Some(Effect::RaiseRemoval));
    w
}

fn remembered(name: &str) -> InputEvent {
    InputEvent::AppModeRemembered {
        app: app(name),
        mode: InputMode::English,
    }
}

fn words(view: &SheetView) -> String {
    let texts = view.parts.iter().map(|p| match p {
        SheetPart::Text(t) | SheetPart::Reader(t) => t.clone(),
        SheetPart::Check { label, on } => format!("[{on}] {label}"),
    });
    texts.collect::<Vec<_>>().join("\n")
}

fn goodbye(w: &mut World) -> String {
    match w.app.take_effects().pop() {
        Some(Effect::Goodbye(message)) => message,
        other => panic!("{other:?}"),
    }
}

#[test]
fn bam_go_okey_thi_hien_ro_se_lam_gi_truoc_khi_lam_va_mac_dinh_giu_du_lieu() {
    let computer = Computer::answered();
    let mut w = asked(&computer);
    let text = words(&w.app.removal_view().unwrap());
    for part in [
        "gỡ mục khởi động cùng Windows",
        "[false] Xoá cả &dữ liệu của tôi",
        "PROGRAM-FOLDER/data",
        "không khôi phục được",
        "tự xoá okey.exe, okey-net.exe và các file đi kèm",
    ] {
        assert!(text.contains(part), "{part}: {text}");
    }
    w.app.removal_used(SheetButton::Leave, &[true]);
    assert!(w.app.removal_view().is_none());
    assert_eq!(computer.entry(), Actual::Active, "nothing happened");
    assert!(computer.disk.text(LEDGER_FILE).is_some());
}

#[test]
fn go_va_giu_du_lieu_thi_muc_khoi_dong_mat_du_lieu_con_va_duong_dan_duoc_noi_ro() {
    let computer = Computer::answered();
    let mut w = asked(&computer);
    w.app.removal_used(SheetButton::Allow, &[false]);
    assert_eq!(computer.entry(), Actual::Absent);
    let message = goodbye(&mut w);
    assert!(
        message.contains("được giữ ở:\nPROGRAM-FOLDER/data"),
        "{message}"
    );
    let ledger = computer.disk.text(LEDGER_FILE).unwrap();
    assert!(ledger.contains("granted = false"));
}

#[test]
fn go_va_xoa_du_lieu_thi_khong_con_file_nao_cua_okey_va_thoat_khong_ghi_lai_gi() {
    let computer = Computer::answered();
    for file in STORED_FILES {
        for suffix in [".bak", ".tmp", ".corrupt", ".corrupt3"] {
            computer.disk.put(&format!("{}{suffix}", file.name), "x");
        }
    }
    let mut w = asked(&computer);
    w.app.removal_used(SheetButton::Allow, &[true]);
    assert!(
        computer.disk.names().is_empty(),
        "{:?}",
        computer.disk.names()
    );
    assert_eq!(computer.disk.dirs_removed.get(), 1);
    let message = goodbye(&mut w);
    assert!(!message.contains("PROGRAM-FOLDER/data"), "{message}");
    // Until the program ends nothing opens and nothing is written.
    let count = |w: &World| {
        let (a, b, c) = (&w.settings, &w.modes, &w.macros);
        (a.borrow().saves, b.borrow().saves, c.borrow().saves)
    };
    let saves = count(&w);
    w.app.menu_command(MenuCommand::OpenSettings);
    w.app.menu_command(MenuCommand::OpenPrivacy);
    w.app.second_instance_started();
    w.app.button_clicked();
    w.app.open_settings();
    let screen = Screen {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
        dpi: 96,
    };
    w.app.button_moved((1, 1), &[screen]);
    w.events([remembered("a.exe")]);
    w.app.save_pending();
    let file = read_macro_file("ab:nội dung\n".as_bytes());
    w.app.macro_file_read(Ok(file));
    assert!(w.app.import_view().is_none());
    assert!(w.app.settings_view().is_none() && !w.widget_is_open());
    w.app.shut_down();
    assert!(computer.disk.names().is_empty());
    assert_eq!(count(&w), saves);
}

#[test]
fn file_cua_nguoi_dung_trong_thu_muc_du_lieu_thi_de_nguyen() {
    let computer = Computer::answered();
    computer.disk.put("ghi-chu.txt", "của tôi");
    let mut w = asked(&computer);
    w.app.removal_used(SheetButton::Allow, &[true]);
    assert_eq!(computer.disk.names(), ["ghi-chu.txt"]);
    assert_eq!(computer.disk.dirs_removed.get(), 0);
    let message = goodbye(&mut w);
    let expected = "file không phải của OKey, được giữ nguyên, ở:\nPROGRAM-FOLDER/data";
    assert!(message.contains(expected), "{message}");
}

#[test]
fn windows_khong_cho_go_thi_khong_xoa_du_lieu_khong_thoat_noi_cach_tu_go_va_lam_lai_duoc() {
    let computer = Computer::answered();
    let mut w = asked(&computer);
    computer.windows.borrow_mut().refuses = true;
    w.app.removal_used(SheetButton::Allow, &[true]);
    assert_eq!(w.app.take_effects().pop(), Some(Effect::RaiseRemoval));
    let text = words(&w.app.removal_view().unwrap());
    assert!(
        text.contains("Chưa gỡ xong") && text.contains("Task Manager"),
        "{text}"
    );
    assert!(computer.disk.text(LEDGER_FILE).is_some(), "data goes last");
    computer.windows.borrow_mut().refuses = false;
    w.app.removal_used(SheetButton::Allow, &[true]);
    goodbye(&mut w);
    assert!(computer.disk.names().is_empty());
}

#[test]
fn file_khong_xoa_duoc_thi_neu_ten_tung_file() {
    let computer = Computer::answered();
    let mut w = asked(&computer);
    // Taking back writes; then every deletion fails.
    computer
        .disk
        .locked
        .borrow_mut()
        .push(dir().join(LEDGER_FILE));
    w.app.removal_used(SheetButton::Allow, &[true]);
    let text = words(&w.app.removal_view().unwrap());
    assert!(text.contains(LEDGER_FILE), "{text}");
    assert_eq!(computer.disk.names(), [LEDGER_FILE]);
}

#[test]
fn chua_tung_bat_gi_thi_noi_khong_co_gi_can_go_trong_windows() {
    let mut w = World::new();
    w.choose(MenuCommand::OpenPrivacy);
    w.press(FieldId::RemoveOpen);
    let text = words(&w.app.removal_view().unwrap());
    assert!(
        text.contains("không có mục nào đang khởi động cùng Windows"),
        "{text}"
    );
    w.app.removal_used(SheetButton::Allow, &[]);
    assert_eq!(w.computer.touched(), 0);
}

#[test]
fn chay_voi_quyen_quan_tri_thi_khong_go() {
    let mut w = World::after(Before {
        elevated: true,
        ..Before::default()
    });
    w.choose(MenuCommand::OpenPrivacy);
    w.press(FieldId::RemoveOpen);
    assert!(w.app.removal_view().is_none());
    assert!(
        w.note(FieldId::PrivacyNote)
            .unwrap()
            .contains("quyền quản trị")
    );
}

#[test]
fn cua_so_gioi_thieu_con_mo_luc_go_thi_dong_theo_va_khong_ghi_lai_gi_vao_may() {
    let computer = Computer::new();
    let mut w = World::after(Before {
        computer: computer.clone(),
        ..Before::default()
    });
    assert!(w.app.consent_view().is_some());
    w.choose(MenuCommand::OpenPrivacy);
    w.press(FieldId::RemoveOpen);
    w.app.removal_used(SheetButton::Allow, &[true]);
    assert!(w.app.consent_view().is_none());
    assert!(w.app.import_view().is_none() && w.app.policy_view().is_none());
    w.app.consent_used(SheetButton::Allow, &[true]);
    w.app.consent_used(SheetButton::Done, &[true]);
    assert_eq!(computer.entry(), Actual::Absent);
    assert!(
        computer.disk.names().is_empty(),
        "{:?}",
        computer.disk.names()
    );
}

#[test]
fn dieu_cho_ghi_luc_go_thi_van_vao_du_lieu_duoc_giu() {
    let computer = Computer::answered();
    let mut w = asked(&computer);
    w.events([remembered("a.exe")]);
    assert!(w.modes.borrow().stored.is_empty());
    w.app.removal_used(SheetButton::Allow, &[false]);
    assert_eq!(w.modes.borrow().stored.len(), 1);
}

#[test]
fn doi_thu_muc_roi_go_thi_muc_khoi_dong_tro_toi_cho_cu_duoc_noi_ro_chu_khong_bao_da_sach() {
    let computer = Computer::answered();
    let mut w = asked(&computer);
    let old = "D:/cho-cu/okey.exe";
    computer.windows.borrow_mut().entry = Actual::Foreign(old.to_owned());
    let text = words(&w.app.removal_view().unwrap());
    assert!(
        text.contains(old) && text.contains("Task Manager"),
        "{text}"
    );
    w.app.removal_used(SheetButton::Allow, &[true]);
    let message = goodbye(&mut w);
    assert!(
        message.contains(old) && message.contains("Task Manager"),
        "{message}"
    );
    assert_eq!(
        computer.entry(),
        Actual::Foreign(old.to_owned()),
        "not ours"
    );
}
