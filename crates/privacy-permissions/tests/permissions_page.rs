//! Feature-Test — the page tells what is really the case, and taking back works at once.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "test"
)]

mod common;

use common::*;
use privacy_permissions::application::center::{GrantError, StatusNote};
use privacy_permissions::application::ports::Actual;
use privacy_permissions::domain::admin::AdminPolicy;
use privacy_permissions::domain::change::{ChangeId, ChangeState, SystemChange, SystemChangeKind};
use privacy_permissions::domain::language::Language;
use privacy_permissions::domain::permission::{ConsentBasis, StoredLedger};
use privacy_permissions::domain::policy::ABSENT;

const PAGE: ConsentBasis = ConsentBasis::PermissionsPage;

fn granted() -> World {
    let world = World::answered();
    world.start().grant(STARTUP, PAGE).unwrap();
    world
}

#[test]
fn thu_hoi_khoi_dong_cung_windows_thi_muc_khoi_dong_bi_go_ngay() {
    let world = granted();
    let mut center = world.start();
    center.revoke(STARTUP).unwrap();
    assert_eq!(world.entry(), Actual::Absent);
    let status = &center.status()[0];
    assert!(!status.on && status.note.is_none());
    assert_eq!(world.0.borrow().changes[0].state, ChangeState::Undone);
    assert_eq!(center.open_changes().count(), 0);
}

#[test]
fn go_that_bai_thi_quyen_van_tat_va_nguoi_dung_thay_con_sot_va_thu_lai_duoc() {
    let world = granted();
    let mut center = world.start();
    world.0.borrow_mut().refuses = true;
    center.revoke(STARTUP).unwrap();
    let status = &center.status()[0];
    assert!(!status.on);
    assert_eq!(status.note, Some(StatusNote::StillThere));
    assert_eq!(world.0.borrow().changes[0].state, ChangeState::UndoFailed);
    assert_eq!(world.start().status()[0].note, Some(StatusNote::StillThere));
    world.0.borrow_mut().refuses = false;
    center.retry_undo(STARTUP);
    assert_eq!(
        (world.entry(), &center.status()[0].note),
        (Actual::Absent, &None)
    );
}

#[test]
fn nguoi_dung_da_go_trong_windows_thi_hien_la_tat_va_okey_khong_tu_bat_lai() {
    let world = granted();
    world.0.borrow_mut().entry = Actual::Absent;
    let touched = world.touched();
    let center = world.start();
    let status = &center.status()[0];
    assert!(!status.on);
    assert_eq!(status.note, Some(StatusNote::MissingHere));
    assert_eq!((world.touched(), world.entry()), (touched, Actual::Absent));
}

#[test]
fn task_manager_dang_tat_muc_khoi_dong_thi_trang_quyen_noi_ro() {
    let world = granted();
    world.0.borrow_mut().entry = Actual::SwitchedOff;
    let status = &world.start().status()[0];
    assert_eq!(
        (status.on, &status.note),
        (true, &Some(StatusNote::SwitchedOffInWindows))
    );
}

#[test]
fn muc_khoi_dong_cua_ban_okey_khac_thi_duoc_bao_va_khong_bi_go() {
    let other = Actual::Foreign(r"D:\khac\okey.exe".into());
    let world = granted();
    world.0.borrow_mut().entry = other.clone();
    let mut center = world.start();
    assert_eq!(
        center.status()[0].note,
        Some(StatusNote::OtherCopy(r"D:\khac\okey.exe".into()))
    );
    center.revoke(STARTUP).unwrap();
    assert_eq!(world.entry(), other);
    center.grant(STARTUP, PAGE).unwrap();
    assert_eq!(world.entry(), Actual::Active, "replaced after asking");
}

#[test]
fn quan_tri_vien_cam_thi_muc_khoi_dong_bi_go_va_nguoi_dung_khong_bat_duoc() {
    for admin in [AdminPolicy::startup(false), AdminPolicy::UNREADABLE] {
        let world = granted();
        world.0.borrow_mut().admin = admin;
        let mut center = world.start();
        assert_eq!(world.entry(), Actual::Absent);
        assert!(center.grant(STARTUP, PAGE).is_err());
        let status = &center.status()[0];
        assert_eq!(
            (status.on, &status.note),
            (false, &Some(StatusNote::ByAdministrator))
        );
    }
}

#[test]
fn quan_tri_vien_bat_thi_okey_dang_ky_va_nguoi_dung_khong_tat_duoc() {
    let world = World::answered();
    world.0.borrow_mut().admin = AdminPolicy::startup(true);
    let mut center = world.start();
    assert_eq!(world.entry(), Actual::Active);
    center.revoke(STARTUP).unwrap();
    let status = &center.status()[0];
    assert_eq!(
        (status.on, &status.note),
        (true, &Some(StatusNote::ByAdministrator))
    );
    assert_eq!(world.entry(), Actual::Active);
}

#[test]
fn so_quyen_bi_hong_thi_moi_quyen_tat_va_khong_hoi_nhu_nguoi_moi() {
    let world = granted();
    world.0.borrow_mut().ledger = StoredLedger::Unusable;
    let center = world.start();
    assert!(center.ledger_unusable() && !center.must_ask());
    let status = &center.status()[0];
    assert_eq!(
        (status.on, &status.note),
        (false, &Some(StatusNote::StillThere))
    );
}

#[test]
fn khong_luu_duoc_viec_thu_hoi_thi_van_co_hieu_luc_va_bao_loi() {
    let world = granted();
    let mut center = world.start();
    world.0.borrow_mut().ledger_fails = true;
    assert!(center.revoke(STARTUP).is_err());
    assert_eq!(
        (center.status()[0].on, world.entry()),
        (false, Actual::Absent)
    );
}

#[test]
fn trang_quyen_noi_ro_nhung_gi_okey_khong_lam() {
    let all: String = ABSENT.iter().map(|t| t.get(Language::Vietnamese)).collect();
    for promise in [
        "phím bạn gõ",
        "không theo dõi",
        "đám mây",
        "nhà tài trợ",
        "lối tắt",
    ] {
        assert!(all.contains(promise), "{promise}");
    }
}

#[test]
fn okey_dung_giua_luc_dang_thay_doi_thi_lan_sau_doi_chieu_voi_windows() {
    for (entry, state) in [
        (Actual::Active, ChangeState::Applied),
        (Actual::Absent, ChangeState::Undone),
    ] {
        let world = granted();
        world.0.borrow_mut().changes[0].state = ChangeState::Pending;
        world.0.borrow_mut().entry = entry;
        let center = world.start();
        assert_eq!(world.0.borrow().changes[0].state, state);
        let open: Vec<_> = center.open_changes().collect();
        let expected = [SystemChangeKind::StartupRegistration];
        assert_eq!(open, expected[..usize::from(state == ChangeState::Applied)]);
    }
}

#[test]
fn quan_tri_vien_doi_chinh_sach_khi_okey_dang_chay_thi_co_hieu_luc_ngay_lan_cap_quyen_toi() {
    let world = World::answered();
    let mut center = world.start();
    world.0.borrow_mut().admin = AdminPolicy::startup(false);
    let refused = center.grant(STARTUP, ConsentBasis::PermissionsPage);
    assert!(matches!(refused, Err(GrantError::Locked(_))));
    assert_eq!(world.touched(), 0);
    world.0.borrow_mut().admin = AdminPolicy::startup(true);
    center.refresh_policy();
    assert_eq!(world.entry(), Actual::Active);
    world.0.borrow_mut().admin = AdminPolicy::NONE;
    center.refresh_policy();
    assert!(!center.is_locked(STARTUP));
}

#[test]
fn so_quyen_hong_thi_ca_lan_mo_sau_cung_khong_hoi_nhu_nguoi_moi() {
    let world = World::new();
    world.0.borrow_mut().ledger = StoredLedger::Unusable;
    assert!(world.start().ledger_unusable());
    let next = world.start();
    assert!(!next.must_ask() && !next.ledger_unusable());
}

#[test]
fn thu_doc_khong_duoc_trong_windows_thi_noi_la_chua_ro() {
    let world = granted();
    world.0.borrow_mut().entry = Actual::Unknown;
    let status = world.start().status().remove(0);
    assert_eq!((status.on, status.note), (true, Some(StatusNote::Unclear)));
}

#[test]
fn cap_lai_sau_khi_muc_bi_go_o_noi_khac_roi_thu_hoi_thi_so_thay_doi_khong_con_muc_nao_mo() {
    let world = granted();
    let mut center = world.start();
    world.0.borrow_mut().entry = Actual::Absent;
    center
        .grant(STARTUP, ConsentBasis::PermissionsPage)
        .unwrap();
    assert_eq!(center.open_changes().count(), 1);
    center.revoke(STARTUP).unwrap();
    assert_eq!(center.open_changes().count(), 0);
    let changes = &world.0.borrow().changes;
    assert!(changes.iter().all(|c| !c.state.is_open()), "{changes:?}");
}

#[test]
fn so_thay_doi_bi_sua_so_lon_nhat_thi_thay_doi_moi_van_co_so_rieng() {
    let world = granted();
    world.0.borrow_mut().changes[0].id = ChangeId(u32::MAX);
    let mut center = world.start();
    center
        .grant(STARTUP, ConsentBasis::PermissionsPage)
        .unwrap();
    let changes = &world.0.borrow().changes;
    let ids: Vec<_> = changes.iter().map(|c| c.id.0).collect();
    assert_eq!(ids, [u32::MAX, 1]);
    let states: Vec<_> = changes.iter().map(|c| c.state).collect();
    assert_eq!(states, [ChangeState::Undone, ChangeState::Applied]);
}

#[test]
fn nhieu_thay_doi_do_dang_thi_so_chi_duoc_ghi_mot_lan() {
    let world = granted();
    {
        let mut computer = world.0.borrow_mut();
        let one = computer.changes[0];
        computer.changes = (1..=40)
            .map(|n| SystemChange {
                id: ChangeId(n),
                state: ChangeState::Pending,
                ..one
            })
            .collect();
        computer.change_saves = 0;
    }
    world.start();
    assert_eq!(world.0.borrow().change_saves, 1);
    world.0.borrow_mut().entry = Actual::Unknown;
    world.0.borrow_mut().changes[0].state = ChangeState::Pending;
    world.start();
    assert_eq!(world.0.borrow().changes[0].state, ChangeState::Pending);
}

// Removing OKey.
#[test]
fn go_okey_thi_moi_thay_doi_cua_ban_nay_duoc_hoan_tac_ke_ca_khi_quan_tri_vien_bat() {
    let world = granted();
    let mut center = world.start();
    assert!(center.take_everything_back().is_empty());
    assert_eq!(world.entry(), Actual::Absent);
    assert_eq!(center.open_changes().count(), 0);
    assert!(world.log().iter().any(|l| l.contains("removal")));
    let forced = granted();
    forced.0.borrow_mut().admin = AdminPolicy::startup(true);
    assert!(forced.start().take_everything_back().is_empty());
    assert_eq!(forced.entry(), Actual::Absent);
}

#[test]
fn go_okey_ma_windows_tu_choi_thi_noi_con_gi_va_lam_lai_duoc_muc_cua_ban_khac_de_nguyen() {
    let world = granted();
    let mut center = world.start();
    world.0.borrow_mut().refuses = true;
    let left = center.take_everything_back();
    assert_eq!(left, [SystemChangeKind::StartupRegistration]);
    world.0.borrow_mut().refuses = false;
    assert!(center.take_everything_back().is_empty());
    let other = World::answered();
    let entry = Actual::Foreign("D:/khac/okey.exe".into());
    other.0.borrow_mut().entry = entry.clone();
    assert!(other.start().take_everything_back().is_empty());
    assert_eq!((other.entry(), other.touched()), (entry, 0));
}

#[test]
fn go_okey_ma_khong_doc_duoc_muc_da_dang_ky_thi_khong_bao_la_da_xong() {
    let world = granted();
    let mut center = world.start();
    world.0.borrow_mut().entry = Actual::Unknown;
    world.0.borrow_mut().refuses = true;
    let left = center.take_everything_back();
    assert_eq!(left, [SystemChangeKind::StartupRegistration]);
}
