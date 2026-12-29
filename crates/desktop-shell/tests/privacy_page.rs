//! Feature-Test — permissions as the user sees and changes them in the windows of OKey.
#![allow(clippy::unwrap_used, clippy::panic, reason = "tests")]

mod common;

use common::privacy::Computer;
use common::*;
use desktop_shell::application::launching::OpenFailure;
use desktop_shell::application::menu::MenuCommand;
use desktop_shell::application::settings_form::{Control, FieldId, FieldInput};
use desktop_shell::application::sheet::{SheetButton, SheetPart, SheetView};
use desktop_shell::application::shell::{Effect, Question};
use desktop_shell::domain::language::UiLanguage;
use desktop_shell::infrastructure::storage::privacy_store::{LEDGER_FILE, LOG_FILE};
use privacy_permissions::application::ports::Actual;
use privacy_permissions::domain::admin::AdminPolicy;
use privacy_permissions::domain::permission::PermissionKind;

const PRIVACY: usize = 5;
const KIND: PermissionKind = PermissionKind::StartupWithWindows;
const STATE: FieldId = FieldId::PermissionState(KIND);
const ACTION: FieldId = FieldId::PermissionAction(KIND);

fn on(computer: &Computer) -> World {
    World::after(Before {
        computer: computer.clone(),
        ..Before::default()
    })
}

/// Opens the page from the tray menu.
fn page(w: &mut World) {
    w.choose(MenuCommand::OpenPrivacy);
    assert_eq!(w.view().page, PRIVACY);
    w.app.take_effects();
}

fn sheet(w: &World) -> SheetView {
    w.app.consent_view().unwrap()
}

fn checks(view: &SheetView) -> Vec<bool> {
    let parts = view.parts.iter();
    let checks = parts.filter_map(|p| match p {
        SheetPart::Check { on, .. } => Some(*on),
        _ => None,
    });
    checks.collect()
}

fn words_of(view: &SheetView) -> String {
    let parts = view.parts.iter().map(|p| match p {
        SheetPart::Text(t) | SheetPart::Reader(t) => t.as_str(),
        SheetPart::Check { label, .. } => label,
    });
    parts.collect::<Vec<_>>().join("\n")
}

fn button(w: &World, id: FieldId) -> (&'static str, bool) {
    let field = w.field(id).unwrap();
    match field.control {
        Control::Button { label } => (label, field.enabled),
        other => panic!("{other:?}"),
    }
}

/// Allows the permission the way a user does.
fn allow(w: &mut World) {
    page(w);
    w.press(ACTION);
    w.app.consent_used(SheetButton::Allow, &[]);
}

#[test]
fn lan_dau_mo_okey_thi_go_duoc_ngay_va_cua_so_gioi_thieu_hien_voi_moi_o_de_trong() {
    let computer = Computer::new();
    let mut w = on(&computer);
    assert_eq!(w.input.borrow().starts, 1, "typing works before any answer");
    let effects = w.app.take_effects();
    assert_eq!(effects, [Effect::RaiseConsent(false)], "takes no keyboard");
    let view = sheet(&w);
    assert_eq!(checks(&view), [false, false]);
    let words = words_of(&view);
    for part in ["GPL-3.0", "nhà tài trợ", "nút nổi", "không ghi ra đĩa"] {
        assert!(words.contains(part), "{part}");
    }
    for part in [
        "Làm gì:",
        "Khi nào:",
        "Thay đổi gì:",
        "Gửi gì:",
        "Tắt ở đâu:",
    ] {
        assert!(words.contains(part), "{part}");
    }
    assert_eq!(computer.touched(), 0);
}

#[test]
fn bo_qua_thi_khong_quyen_nao_bat_va_lan_sau_khong_hoi_lai() {
    let computer = Computer::new();
    let mut w = on(&computer);
    w.app.consent_used(SheetButton::Leave, &[true]);
    assert!(w.app.consent_view().is_none());
    assert_eq!(computer.entry(), Actual::Absent);
    assert_eq!(computer.touched(), 0);
    let next = on(&computer);
    assert!(next.app.consent_view().is_none());
}

#[test]
fn chon_khoi_dong_cung_windows_roi_bam_xong_thi_quyen_duoc_bat() {
    let computer = Computer::new();
    let mut w = on(&computer);
    w.app.consent_used(SheetButton::Done, &[true]);
    assert_eq!(computer.entry(), Actual::Active);
    page(&mut w);
    assert_eq!(w.note(STATE).unwrap(), "Khởi động cùng Windows: đang bật");
    assert_eq!(button(&w, ACTION).0, "Th&u hồi");
    assert!(on(&computer).app.consent_view().is_none());
}

#[test]
fn dong_okey_khi_chua_tra_loi_thi_lan_sau_van_hoi() {
    let computer = Computer::new();
    let mut w = on(&computer);
    w.app.shut_down();
    assert!(on(&computer).app.consent_view().is_some());
}

#[test]
fn cua_so_gioi_thieu_khong_bi_thay_boi_hop_xin_quyen_khac() {
    let computer = Computer::new();
    let mut w = on(&computer);
    let first = sheet(&w);
    page(&mut w);
    w.press(ACTION);
    assert_eq!(w.app.take_effects(), [Effect::RaiseConsent(true)]);
    assert_eq!(sheet(&w), first);
    w.app.consent_used(SheetButton::Allow, &[]);
    assert_eq!(sheet(&w), first, "that button is not there");
    assert_eq!(computer.touched(), 0);
}

#[test]
fn bam_cap_quyen_chi_mo_hop_xin_quyen_va_chi_cho_phep_trong_hop_moi_bat() {
    let computer = Computer::answered();
    let mut w = on(&computer);
    page(&mut w);
    assert_eq!(w.note(STATE).unwrap(), "Khởi động cùng Windows: đang tắt");
    w.press(ACTION);
    assert_eq!(w.app.take_effects(), [Effect::RaiseConsent(true)]);
    assert_eq!(computer.touched(), 0);
    assert!(words_of(&sheet(&w)).contains("danh sách khởi động của riêng bạn"));
    w.app.consent_used(SheetButton::Leave, &[]);
    assert_eq!(computer.touched(), 0);
    assert!(w.app.consent_view().is_none());
    let log = w.list(FieldId::ActivityLog);
    assert!(log[0].contains("không đổi gì"), "{log:?}");
    w.press(ACTION);
    w.app.consent_used(SheetButton::Allow, &[]);
    assert_eq!(computer.entry(), Actual::Active);
    assert!(w.note(STATE).unwrap().contains("đang bật"));
}

#[test]
fn thu_hoi_thi_muc_khoi_dong_bi_go_ngay_va_nhat_ky_ghi_lai() {
    let computer = Computer::answered();
    let mut w = on(&computer);
    allow(&mut w);
    w.press(ACTION);
    assert_eq!(computer.entry(), Actual::Absent);
    assert!(w.note(STATE).unwrap().contains("đang tắt"));
    let log = w.list(FieldId::ActivityLog);
    assert!(
        log[0].contains("Đã gỡ mục khởi động"),
        "newest first: {log:?}"
    );
    assert!(log.iter().any(|l| l.contains("Tắt quyền")));
}

#[test]
fn khong_go_duoc_thi_quyen_van_tat_hien_ro_va_thu_lai_duoc() {
    let computer = Computer::answered();
    let mut w = on(&computer);
    allow(&mut w);
    computer.windows.borrow_mut().refuses = true;
    w.press(ACTION);
    let state = w.note(STATE).unwrap();
    assert!(state.contains("đang tắt") && state.contains("Task Manager"));
    assert_eq!(button(&w, ACTION).0, "&Thử gỡ lại");
    computer.windows.borrow_mut().refuses = false;
    w.press(ACTION);
    assert_eq!(computer.entry(), Actual::Absent);
    assert_eq!(button(&w, ACTION).0, "Cấp &quyền…");
}

#[test]
fn trang_quyen_noi_dung_dieu_dang_co_trong_windows() {
    let computer = Computer::answered();
    let mut w = on(&computer);
    allow(&mut w);
    let mut say = |entry: Actual| {
        let before = computer.touched();
        computer.windows.borrow_mut().entry = entry;
        w.app.page_selected(PRIVACY);
        assert_eq!(computer.touched(), before, "looking changes nothing");
        w.note(STATE).unwrap()
    };
    let text = say(Actual::Absent);
    assert!(text.contains("đang tắt") && text.contains("không tự thêm lại"));
    let text = say(Actual::SwitchedOff);
    assert!(text.contains("đang bật") && text.contains("Task Manager"));
    let text = say(Actual::Foreign(r"D:\khac\okey.exe".into()));
    assert!(text.contains("đang tắt") && text.contains(r"D:\khac\okey.exe"));
}

#[test]
fn quan_tri_vien_dat_thi_nut_khong_dung_duoc_kem_ly_do() {
    let computer = Computer::answered();
    let nothing_left = AdminPolicy::startup(false).without_updates();
    computer.windows.borrow_mut().admin = nothing_left;
    let mut w = on(&computer);
    page(&mut w);
    assert!(w.note(STATE).unwrap().contains("quản trị viên"));
    assert!(!button(&w, ACTION).1);
    assert!(!button(&w, FieldId::PermissionReview).1);
    let first = Computer::new();
    first.windows.borrow_mut().admin = nothing_left;
    assert!(on(&first).app.consent_view().is_none(), "nothing to ask");
    // The state is told without suggesting what the user cannot do.
    let mut say = |entry: Actual| {
        computer.windows.borrow_mut().entry = entry;
        w.app.page_selected(PRIVACY);
        w.note(STATE).unwrap()
    };
    let other = say(Actual::Foreign("D:/khac/okey.exe".into()));
    assert!(other.contains("quản trị viên") && other.contains("D:/khac/okey.exe"));
    assert!(!other.contains("thay bản đó"));
    assert!(say(Actual::Unknown).contains("không đọc được"));
}

#[test]
fn quan_tri_vien_khoa_khi_okey_dang_chay_thi_mo_trang_quyen_la_thay_ngay() {
    let computer = Computer::answered();
    let mut w = on(&computer);
    page(&mut w);
    assert!(button(&w, ACTION).1);
    computer.windows.borrow_mut().admin = AdminPolicy::startup(false);
    w.app.page_selected(0);
    w.app.page_selected(PRIVACY);
    assert!(!button(&w, ACTION).1);
}

#[test]
fn windows_dang_khoi_dong_ban_khac_thi_moi_cua_so_xin_quyen_deu_noi_se_thay_ban_do() {
    let path = "D:/khac/okey.exe";
    let computer = Computer::new();
    computer.windows.borrow_mut().entry = Actual::Foreign(path.into());
    let mut w = on(&computer);
    let says = |w: &World| {
        let words = words_of(&sheet(w));
        words.contains(path) && words.contains("sẽ thay bản đó")
    };
    assert!(says(&w), "first start");
    w.app.consent_used(SheetButton::Leave, &[]);
    assert_eq!(computer.touched(), 0, "the other copy keeps its entry");
    page(&mut w);
    for id in [FieldId::PermissionReview, ACTION] {
        w.press(id);
        assert!(says(&w), "{id:?}");
        w.app.consent_used(SheetButton::Leave, &[]);
    }
}

#[test]
fn chay_voi_quyen_quan_tri_thi_khong_hoi_khong_cap_quyen_va_khong_mo_hop_chon_file() {
    let computer = Computer::new();
    let mut w = World::after(Before {
        computer: computer.clone(),
        elevated: true,
        ..Before::default()
    });
    assert!(w.app.consent_view().is_none());
    page(&mut w);
    for id in [ACTION, FieldId::PermissionReview, FieldId::LogExport] {
        w.press(id);
        assert!(w.app.consent_view().is_none() && w.app.take_effects().is_empty());
        let note = w.note(FieldId::PrivacyNote).unwrap();
        assert!(note.contains("quyền quản trị"), "{note}");
    }
    assert_eq!(computer.touched(), 0);
    assert!(
        on(&computer).app.consent_view().is_some(),
        "asked next time"
    );
}

#[test]
fn khong_ghi_duoc_vao_dia_thi_khong_cap_quyen_va_noi_ro() {
    let computer = Computer::answered();
    let mut w = on(&computer);
    page(&mut w);
    w.press(ACTION);
    computer.disk.left.set(Some(0));
    w.app.consent_used(SheetButton::Allow, &[]);
    assert_eq!(computer.touched(), 0);
    let note = w.note(FieldId::PrivacyNote).unwrap();
    assert!(note.contains("Quyền vẫn tắt"));
    w.app.page_selected(0);
    w.app.page_selected(PRIVACY);
    assert!(w.field(FieldId::PrivacyNote).is_none(), "said once");
}

#[test]
fn windows_tu_choi_thi_noi_ro_ca_khi_trang_quyen_khong_mo() {
    let computer = Computer::new();
    computer.windows.borrow_mut().refuses = true;
    let mut w = on(&computer);
    w.app.consent_used(SheetButton::Done, &[true]);
    let told = w.notifications();
    assert!(told.iter().any(|n| n.contains("Windows không cho")));
    page(&mut w);
    assert!(w.note(STATE).unwrap().contains("đang tắt"));
}

#[test]
fn xem_lai_cac_quyen_hien_dung_trang_thai_huy_thi_giu_nguyen_xong_thi_theo_o_chon() {
    let computer = Computer::answered();
    let mut w = on(&computer);
    allow(&mut w);
    let touched = computer.touched();
    w.press(FieldId::PermissionReview);
    assert_eq!(checks(&sheet(&w)), [true, false]);
    w.app.consent_used(SheetButton::Leave, &[false]);
    w.press(FieldId::PermissionReview);
    w.app.consent_used(SheetButton::Done, &[true]);
    assert_eq!(computer.touched(), touched, "nothing to change");
    w.press(FieldId::PermissionReview);
    w.app.consent_used(SheetButton::Done, &[false]);
    assert_eq!(computer.entry(), Actual::Absent);
    w.press(FieldId::PermissionReview);
    assert_eq!(checks(&sheet(&w)), [false, false]);
    w.app.consent_used(SheetButton::Done, &[true]);
    assert_eq!(computer.entry(), Actual::Active);
}

#[test]
fn file_quyen_hong_thi_moi_quyen_tat_nguoi_dung_duoc_bao_va_muc_con_lai_go_duoc() {
    let computer = Computer::answered();
    computer.disk.put(LEDGER_FILE, "hỏng = = =");
    computer.windows.borrow_mut().entry = Actual::Active;
    let mut w = on(&computer);
    let told = w.notifications();
    assert!(told.iter().any(|n| n.contains("mọi quyền đang tắt")));
    assert!(w.app.consent_view().is_none(), "not a new user");
    let mut next = on(&computer);
    assert!(next.app.consent_view().is_none(), "nor the next time");
    assert!(next.notifications().is_empty(), "told once");
    page(&mut w);
    assert_eq!(button(&w, ACTION).0, "&Thử gỡ lại");
    w.press(ACTION);
    assert_eq!(computer.entry(), Actual::Absent);
}

#[test]
fn nhat_ky_loc_duoc_theo_loai() {
    let mut w = on(&Computer::answered());
    allow(&mut w);
    let all = w.list(FieldId::ActivityLog).len();
    let mut parts = 0;
    for group in 1..=3 {
        w.select(FieldId::LogGroup, group);
        assert_eq!(w.selected(FieldId::LogGroup), group);
        parts += w.list(FieldId::ActivityLog).len();
    }
    assert!(all >= 3);
    assert_eq!(parts, all);
    w.select(FieldId::LogGroup, 99);
    assert_eq!(w.selected(FieldId::LogGroup), 3);
}

#[test]
fn xoa_nhat_ky_thi_hoi_lai_va_de_lai_mot_dong_quyen_khong_doi() {
    let computer = Computer::answered();
    let mut w = on(&computer);
    allow(&mut w);
    let before = w.list(FieldId::ActivityLog);
    w.press(FieldId::LogClear);
    assert!(matches!(
        w.app.take_effects().last(),
        Some(Effect::Ask(Question::ClearLog, _))
    ));
    w.app.answered(Question::ClearLog, false);
    assert_eq!(w.list(FieldId::ActivityLog), before);
    w.app.answered(Question::ClearLog, true);
    let after = w.list(FieldId::ActivityLog);
    assert_eq!(after.len(), 1);
    assert!(after[0].contains("Bạn đã xoá nhật ký"));
    assert_eq!(computer.entry(), Actual::Active);
}

#[test]
fn xuat_nhat_ky_co_du_moi_muc_tu_cu_toi_moi_va_bao_ket_qua() {
    let computer = Computer::answered();
    let mut w = on(&computer);
    allow(&mut w);
    let stored = computer.disk.text(LOG_FILE).unwrap();
    computer.disk.put(LOG_FILE, &format!("{stored}rác\r\n"));
    w.select(FieldId::LogGroup, 3);
    w.press(FieldId::LogExport);
    let Some(Effect::ExportLog(text)) = w.app.take_effects().pop() else {
        panic!("no export");
    };
    let (allowed, added) = (text.find("Cho phép thêm"), text.find("Đã thêm"));
    assert!(allowed.is_some() && allowed < added, "{text}");
    assert!(text.contains("1 dòng không đọc được"));
    assert!(!button(&w, FieldId::LogExport).1, "one at a time");
    w.press(FieldId::LogExport);
    assert!(w.app.take_effects().is_empty());
    w.app.log_exported(Err(OpenFailure::Cancelled));
    assert!(w.field(FieldId::PrivacyNote).is_none());
    for (result, word) in [(Ok(()), "Đã xuất"), (Err(OpenFailure::Denied), "Chưa xuất")] {
        w.press(FieldId::LogExport);
        w.app.log_exported(result);
        assert!(w.note(FieldId::PrivacyNote).unwrap().contains(word));
    }
}

#[test]
fn nhat_ky_dai_thi_cua_so_hien_500_muc_moi_nhat_va_noi_con_bao_nhieu() {
    let computer = Computer::answered();
    let mut w = on(&computer);
    for _ in 0..260 {
        page(&mut w);
        w.press(ACTION);
        w.app.consent_used(SheetButton::Leave, &[]);
    }
    let shown = w.list(FieldId::ActivityLog);
    assert_eq!(shown.len(), 501);
    assert!(shown[500].contains("còn 20 mục"));
}

#[test]
fn chinh_sach_rieng_tu_mo_duoc_tu_cua_so_gioi_thieu_va_tu_trang_quyen() {
    let mut w = on(&Computer::new());
    w.app.take_effects();
    w.app.consent_used(SheetButton::Policy, &[true]);
    assert_eq!(w.app.take_effects(), [Effect::RaisePolicy]);
    assert!(
        w.app.consent_view().is_some(),
        "still waiting for the answer"
    );
    let text = words_of(&w.app.policy_view().unwrap());
    for file in ["permissions.toml", "activity.log", "settings.toml"] {
        assert!(text.contains(file));
    }
    w.app.policy_closed();
    assert!(w.app.policy_view().is_none());
    page(&mut w);
    w.press(FieldId::PolicyOpen);
    assert!(w.app.policy_view().is_some());
}

#[test]
fn trang_quyen_ke_nhung_viec_okey_khong_lam() {
    let mut w = on(&Computer::answered());
    page(&mut w);
    let text = w.note(FieldId::AbsentNote).unwrap();
    for word in ["phím", "theo dõi", "đám mây", "nhà tài trợ", "lối tắt"] {
        assert!(text.contains(word), "{word}");
    }
}

#[test]
fn khoi_phuc_mac_dinh_khong_dung_toi_quyen_va_nhat_ky() {
    let computer = Computer::answered();
    let mut w = on(&computer);
    allow(&mut w);
    let (ledger, log) = (
        computer.disk.text(LEDGER_FILE),
        computer.disk.text(LOG_FILE),
    );
    w.app.answered(Question::ResetDefaults, true);
    assert_eq!(computer.disk.text(LEDGER_FILE), ledger);
    assert_eq!(computer.disk.text(LOG_FILE), log);
    assert_eq!(computer.entry(), Actual::Active);
}

#[test]
fn cac_cua_so_ve_quyen_dung_duoc_bang_ban_phim_trong_ca_hai_ngon_ngu() {
    for language in UiLanguage::ALL {
        let mut w = World::after(Before {
            computer: Computer::new(),
            language: Some(language),
            ..Before::default()
        });
        let mut views = vec![sheet(&w)];
        w.app.consent_used(SheetButton::Leave, &[]);
        w.open_page(PRIVACY);
        for id in [FieldId::PermissionReview, ACTION] {
            w.press(id);
            views.push(sheet(&w));
        }
        w.press(FieldId::PolicyOpen);
        views.push(w.app.policy_view().unwrap());
        for view in views {
            let checks = view.parts.iter().filter_map(|p| match p {
                SheetPart::Check { label, .. } => Some(label.as_str()),
                _ => None,
            });
            let labels: Vec<_> = checks.chain(view.buttons.iter().map(|(_, l)| *l)).collect();
            let mut keys: Vec<_> = labels.iter().map(|l| access_key(l).unwrap()).collect();
            keys.sort_unstable();
            keys.dedup();
            assert_eq!(keys.len(), labels.len(), "{labels:?}");
            assert!(view.buttons.iter().any(|(b, _)| *b == SheetButton::Leave));
        }
    }
}

#[test]
fn thao_tac_la_voi_truong_cua_trang_quyen_khong_lam_gi() {
    let computer = Computer::answered();
    let mut w = on(&computer);
    page(&mut w);
    w.app.field_used(ACTION, FieldInput::Toggled(true));
    w.app.consent_used(SheetButton::Allow, &[true]);
    assert!(w.app.consent_view().is_none());
    assert_eq!(computer.touched(), 0);
}
