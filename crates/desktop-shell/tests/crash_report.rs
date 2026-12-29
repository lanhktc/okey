//! Feature-Test — after OKey failed and stopped, the next start shows all of the report; it is
//! saved only when the user says so, and sent nowhere.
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
use desktop_shell::application::launching::OpenFailure;
use desktop_shell::application::menu::MenuCommand;
use desktop_shell::application::settings_form::FieldId;
use desktop_shell::application::sheet::{SheetButton, SheetPart, SheetView};
use desktop_shell::application::shell::Effect;
use desktop_shell::domain::language::UiLanguage;
use desktop_shell::infrastructure::storage::crash_file::CRASH_FILE;

const NOTE: &str = "okey-crash 1\r\nversion 0.1.0\r\ntime 2026-12-28T14:03:22+07:00\r\n\
                    cause program desktop-shell/src/application/shell.rs:412\r\n";

fn failed() -> Computer {
    let computer = Computer::answered();
    computer.disk.put(CRASH_FILE, NOTE);
    computer
}

/// OKey starts and start is over.
fn on(before: Before) -> World {
    let mut w = World::after(before);
    assert!(w.app.crash_view().is_none(), "keys are received first");
    w.app.started();
    w
}

fn next_start(computer: &Computer) -> World {
    on(Before {
        computer: computer.clone(),
        ..Before::default()
    })
}

fn report(view: &SheetView) -> String {
    let readers = view.parts.iter().filter_map(|p| match p {
        SheetPart::Reader(text) => Some(text.clone()),
        _ => None,
    });
    let all: Vec<_> = readers.collect();
    assert_eq!(all.len(), 1);
    all[0].clone()
}

fn texts(view: &SheetView) -> String {
    let texts = view.parts.iter().filter_map(|p| match p {
        SheetPart::Text(text) => Some(text.as_str()),
        _ => None,
    });
    texts.collect::<Vec<_>>().join("\n")
}

/// Presses "Save to a file": the text handed over.
fn saves(w: &mut World) -> String {
    w.app.crash_used(SheetButton::Allow);
    match w.app.take_effects().pop() {
        Some(Effect::ExportCrash(text)) => text,
        other => panic!("{other:?}"),
    }
}

#[test]
fn lan_truoc_bi_loi_thi_lan_mo_sau_hien_toan_bo_va_khong_gianh_ban_phim() {
    let mut w = next_start(&failed());
    // The only effect about it does not ask for the keyboard.
    assert_eq!(w.app.take_effects(), [Effect::RaiseCrash(false)]);
    let view = w.app.crash_view().unwrap();
    let text = report(&view);
    for part in [
        "Phiên bản OKey: 0.1.0",
        "2026-12-28 14:03:22 +07:00",
        "desktop-shell/src/application/shell.rs, dòng 412",
        "Bản dựng Windows: 26300",
    ] {
        assert!(text.contains(part), "{part}: {text}");
    }
    assert!(texts(&view).contains("không gửi đi đâu"));
}

#[test]
fn lan_truoc_thoat_binh_thuong_thi_khong_hoi_gi() {
    let computer = Computer::answered();
    let mut w = next_start(&computer);
    assert!(w.app.crash_view().is_none());
    assert!(w.app.take_effects().is_empty());
    w.app.shut_down();
    assert_eq!(computer.disk.text(CRASH_FILE), None);
}

#[test]
fn chi_co_luu_ra_file_va_bo_khong_co_gui_va_khong_ket_noi_nao() {
    for (language, labels) in [
        (UiLanguage::Vietnamese, ["&Lưu ra file…", "&Bỏ"]),
        (UiLanguage::English, ["&Save to a file…", "&Discard"]),
    ] {
        let mut w = on(Before {
            computer: failed(),
            language: Some(language),
            ..Before::default()
        });
        let view = w.app.crash_view().unwrap();
        let buttons: Vec<_> = view.buttons.iter().map(|(_, l)| *l).collect();
        assert_eq!(buttons, labels);
        saves(&mut w);
        w.app.crash_saved(Ok(()));
        let effects = w.app.take_effects();
        assert!(!effects.iter().any(|e| matches!(e, Effect::Fetch(_))));
    }
}

#[test]
fn khong_bam_luu_thi_khong_co_gi_duoc_ghi_va_bao_loi_cho_lan_sau() {
    let computer = failed();
    let mut w = next_start(&computer);
    let effects = w.app.take_effects();
    assert!(!effects.iter().any(|e| matches!(e, Effect::ExportCrash(_))));
    // Windows shuts down before the user answered.
    w.app.shut_down();
    assert_eq!(computer.disk.text(CRASH_FILE).unwrap(), NOTE);
    assert!(next_start(&computer).app.crash_view().is_some());
}

#[test]
fn file_luu_giong_tung_chu_ban_da_xem() {
    for language in [UiLanguage::Vietnamese, UiLanguage::English] {
        let mut w = on(Before {
            computer: failed(),
            language: Some(language),
            ..Before::default()
        });
        let seen = report(&w.app.crash_view().unwrap());
        assert_eq!(saves(&mut w), seen);
    }
}

#[test]
fn luu_xong_hoac_bo_thi_bao_loi_bi_xoa_va_khong_hoi_lai() {
    let saved = failed();
    let mut w = next_start(&saved);
    saves(&mut w);
    assert!(saved.disk.text(CRASH_FILE).is_some(), "not saved yet");
    w.app.crash_saved(Ok(()));
    assert!(w.notifications()[0].contains("Đã lưu báo lỗi"));
    let discarded = failed();
    let mut other = next_start(&discarded);
    other.app.crash_used(SheetButton::Leave);
    for (computer, w) in [(saved, w), (discarded, other)] {
        assert!(w.app.crash_view().is_none());
        assert_eq!(computer.disk.text(CRASH_FILE), None);
        assert!(next_start(&computer).app.crash_view().is_none());
    }
}

#[test]
fn huy_hop_chon_noi_luu_hoac_luu_loi_thi_bao_loi_con_nguyen() {
    let computer = failed();
    let mut w = next_start(&computer);
    saves(&mut w);
    w.app.crash_used(SheetButton::Allow);
    assert!(w.app.take_effects().is_empty(), "one dialog at a time");
    let before = w.app.crash_view().unwrap();
    w.app.crash_saved(Err(OpenFailure::Cancelled));
    assert_eq!(w.app.crash_view().unwrap(), before);
    saves(&mut w);
    w.app.crash_saved(Err(OpenFailure::Denied));
    assert_eq!(w.app.take_effects(), [Effect::RaiseCrash(true)]);
    let view = w.app.crash_view().unwrap();
    assert!(texts(&view).contains("Chưa lưu được"));
    assert_eq!(report(&view), report(&before));
    assert_eq!(computer.disk.text(CRASH_FILE).unwrap(), NOTE);
    saves(&mut w);
    assert!(!texts(&w.app.crash_view().unwrap()).contains("Chưa lưu được"));
}

#[test]
fn bo_trong_luc_hop_chon_noi_luu_con_mo_thi_ket_qua_ve_sau_khong_mo_lai_gi() {
    let computer = failed();
    let mut w = next_start(&computer);
    saves(&mut w);
    w.app.crash_used(SheetButton::Leave);
    for result in [Err(OpenFailure::Other), Ok(())] {
        w.app.crash_saved(result);
        assert!(w.app.crash_view().is_none());
        assert!(w.app.take_effects().is_empty());
    }
}

#[test]
fn khong_xoa_duoc_thi_khong_hoi_lap_trong_cung_lan_chay() {
    let computer = failed();
    let mut w = next_start(&computer);
    computer
        .disk
        .locked
        .borrow_mut()
        .push(dir().join(CRASH_FILE));
    w.app.crash_used(SheetButton::Leave);
    w.app.started();
    assert!(w.app.crash_view().is_none());
    assert!(next_start(&computer).app.crash_view().is_some());
}

#[test]
fn chay_bang_quyen_quan_tri_thi_khong_mo_hop_chon_noi_luu_va_noi_ro_ly_do() {
    let computer = failed();
    let mut w = on(Before {
        computer: computer.clone(),
        elevated: true,
        ..Before::default()
    });
    w.app.take_effects();
    let view = w.app.crash_view().unwrap();
    assert!(texts(&view).contains("quyền quản trị"));
    assert!(texts(&view).contains("mở lại OKey theo cách thường"));
    let buttons: Vec<_> = view.buttons.iter().map(|(b, l)| (*b, *l)).collect();
    let expected = [(SheetButton::Skip, "&Bỏ"), (SheetButton::Leave, "Đón&g")];
    assert_eq!(buttons, expected);
    w.app.crash_used(SheetButton::Allow);
    assert!(w.app.take_effects().is_empty(), "no such button");
    // Closing, to start OKey the normal way, keeps the report.
    w.app.crash_used(SheetButton::Leave);
    assert!(w.app.crash_view().is_none());
    assert_eq!(computer.disk.text(CRASH_FILE).unwrap(), NOTE);
    assert!(next_start(&computer).app.crash_view().is_some());
    let mut again = on(Before {
        computer: computer.clone(),
        elevated: true,
        ..Before::default()
    });
    again.app.crash_used(SheetButton::Skip);
    assert!(again.app.crash_view().is_none());
    assert_eq!(computer.disk.text(CRASH_FILE), None);
}

#[test]
fn cua_so_gioi_thieu_lan_dau_dang_mo_thi_bao_loi_cho_lan_mo_sau() {
    let computer = Computer::new();
    computer.disk.put(CRASH_FILE, NOTE);
    let mut w = next_start(&computer);
    assert!(w.app.consent_view().is_some() && w.app.crash_view().is_none());
    w.app.consent_used(SheetButton::Leave, &[]);
    assert!(w.app.crash_view().is_none());
    assert!(next_start(&computer).app.crash_view().is_some());
}

#[test]
fn file_khong_dung_dang_thi_xoa_va_khong_hien_gi() {
    let long = NOTE.repeat(200);
    for planted in ["bí mật của tôi", "", &format!("{NOTE}bí mật"), &long] {
        let computer = Computer::answered();
        computer.disk.put(CRASH_FILE, planted);
        let mut w = next_start(&computer);
        assert!(w.app.crash_view().is_none());
        assert!(w.app.take_effects().is_empty());
        assert_eq!(computer.disk.text(CRASH_FILE), None);
    }
}

#[test]
fn file_khong_doc_duoc_thi_khong_hien_va_khong_dung_toi() {
    let computer = failed();
    let mut w = World::after(Before {
        computer: computer.clone(),
        ..Before::default()
    });
    computer.disk.unreadable.set(true);
    w.app.started();
    assert!(w.app.crash_view().is_none());
    assert!(computer.disk.text(CRASH_FILE).is_some());
}

#[test]
fn go_okey_va_xoa_du_lieu_thi_bao_loi_cung_mat() {
    let computer = failed();
    let mut w = next_start(&computer);
    w.choose(MenuCommand::OpenPrivacy);
    w.press(FieldId::RemoveOpen);
    w.app.removal_used(SheetButton::Allow, &[true]);
    assert!(computer.disk.names().is_empty());
    assert!(w.app.crash_view().is_none());
    w.app.started();
    assert!(w.app.crash_view().is_none());
}
