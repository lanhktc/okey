//! Feature-Test — the window of the first start: everything is off until the user says so.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "test"
)]

mod common;

use common::*;
use privacy_permissions::application::center::GrantError;
use privacy_permissions::application::ports::Actual;
use privacy_permissions::domain::admin::AdminPolicy;
use privacy_permissions::domain::language::Language;
use privacy_permissions::domain::permission::{PermissionKind, StoredLedger};
use privacy_permissions::domain::policy::WELCOME;

#[test]
fn lan_chay_dau_bam_bo_qua_thi_khong_quyen_nao_bat_va_khong_co_thay_doi_nao() {
    let world = World::new();
    let mut center = world.start();
    assert!(center.must_ask());
    assert_eq!(center.finish_first_run(&[]), Ok(()));
    assert!(center.status().iter().all(|s| !s.on && s.note.is_none()));
    assert_eq!((world.touched(), world.entry()), (0, Actual::Absent));
}

#[test]
fn da_tra_loi_mot_lan_thi_nhung_lan_sau_khong_hoi_lai() {
    for checked in [&[][..], &[STARTUP]] {
        let world = World::new();
        let mut center = world.start();
        center.finish_first_run(checked).unwrap();
        assert!(!center.must_ask());
        assert!(!world.start().must_ask());
    }
}

#[test]
fn chon_khoi_dong_cung_windows_roi_bam_xong_thi_quyen_bat() {
    let world = World::new();
    let mut center = world.start();
    center.finish_first_run(&[STARTUP]).unwrap();
    assert!(center.status()[0].on);
    assert_eq!(world.entry(), Actual::Active);
    assert!(world.start().status()[0].on, "after a restart");
}

#[test]
fn chi_mo_okey_ma_chua_tra_loi_thi_khong_co_gi_thay_doi() {
    let world = World::new();
    for _ in 0..3 {
        let center = world.start();
        assert!(center.must_ask() && !center.status()[0].on);
    }
    assert_eq!(world.touched(), 0);
    assert_eq!(world.0.borrow().ledger, StoredLedger::Missing);
    assert!(world.log().is_empty());
}

#[test]
fn windows_tu_choi_thi_quyen_van_tat_va_khong_hoi_lai() {
    let world = World::new();
    world.0.borrow_mut().refuses = true;
    let mut center = world.start();
    let result = center.finish_first_run(&[STARTUP]);
    assert_eq!(result, Err(GrantError::Refused));
    assert!(!center.status()[0].on && !world.start().must_ask());
}

#[test]
fn moi_quyen_co_du_mo_ta_trong_ca_hai_ngon_ngu() {
    for kind in PermissionKind::ALL {
        let d = kind.descriptor();
        assert!(d.version > 0);
        for text in [d.title, d.what, d.when, d.sends, d.changes, d.switch_off] {
            let both = [Language::Vietnamese, Language::English].map(|l| text.get(l));
            assert!(both.iter().all(|t| t.chars().count() > 5));
            assert_ne!(both[0], both[1]);
        }
    }
    let welcome: String = WELCOME.iter().map(|t| t.vi).collect();
    for promise in [
        "không ghi ra đĩa",
        "không gửi đi đâu",
        "GPL-3.0",
        "nhà tài trợ",
        "nút nổi",
    ] {
        assert!(welcome.contains(promise), "{promise}");
    }
}

#[test]
fn nguoi_moi_duoc_hoi_ve_tu_kiem_tra_cap_nhat_nguoi_dang_dung_thi_khong() {
    let auto = PermissionKind::AutoUpdateCheck;
    let world = World::new();
    let mut center = world.start();
    assert!(center.must_ask() && !center.may_check_by_itself());
    center.finish_first_run(&[auto]).unwrap();
    assert!(center.may_check_by_itself() && world.start().may_check_by_itself());
    assert_eq!(world.touched(), 0, "nothing changes in Windows");
    // Answered before there was such a permission.
    let known = World::answered().start();
    assert!(!known.must_ask() && !known.may_check_by_itself());
}

#[test]
fn quan_tri_vien_da_dat_moi_quyen_thi_khong_hoi_nguoi_dung() {
    let world = World::new();
    world.0.borrow_mut().admin = AdminPolicy::startup(false).without_updates();
    assert!(!world.start().must_ask());
    world.0.borrow_mut().admin = AdminPolicy::startup(false);
    assert!(world.start().must_ask(), "one is left to ask about");
}

#[test]
fn mo_ta_quyen_doi_y_nghia_thi_quyen_dang_bat_bi_tat_va_duoc_hoi_lai() {
    let world = World::new();
    world.start().finish_first_run(&[STARTUP]).unwrap();
    if let StoredLedger::Known(decisions) = &mut world.0.borrow_mut().ledger {
        decisions[0].1.version += 1;
    }
    let center = world.start();
    assert!(center.must_ask() && !center.status()[0].on);
}

#[test]
fn bo_qua_khi_con_muc_khoi_dong_cu_cua_chinh_ban_nay_thi_muc_do_duoc_go() {
    let world = World::new();
    world.0.borrow_mut().entry = Actual::Active;
    world.start().finish_first_run(&[]).unwrap();
    assert_eq!(world.entry(), Actual::Absent);
    let other = World::new();
    other.0.borrow_mut().entry = Actual::Foreign("D:/khac/okey.exe".into());
    other.start().finish_first_run(&[]).unwrap();
    assert_eq!(other.touched(), 0, "not ours");
}
