//! Feature-Test — the user asks, OKey never does.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "test"
)]

mod common;

use common::*;
use privacy_permissions::application::center::GrantError;
use privacy_permissions::application::ports::{Actual, NotWritten};
use privacy_permissions::domain::admin::AdminPolicy;
use privacy_permissions::domain::permission::{ConsentBasis, LockedByAdministrator};

const PAGE: ConsentBasis = ConsentBasis::PermissionsPage;

#[test]
fn da_bo_qua_luc_dau_van_cap_quyen_duoc_tu_trang_quyen() {
    let world = World::new();
    let mut center = world.start();
    center.finish_first_run(&[]).unwrap();
    assert!(center.open_request(STARTUP));
    assert_eq!(world.entry(), Actual::Absent, "opening is not allowing");
    center.grant(STARTUP, PAGE).unwrap();
    assert!(center.status()[0].on);
}

#[test]
fn mo_hop_xin_quyen_roi_huy_thi_khong_doi_gi_nhung_co_trong_nhat_ky() {
    let world = World::answered();
    let mut center = world.start();
    center.open_request(STARTUP);
    center.cancel_request(STARTUP);
    assert!(!center.status()[0].on);
    assert_eq!(world.touched(), 0);
    let log = world.log();
    assert_eq!(log.len(), 2);
    assert!(log[0].contains("opened") && log[1].contains("cancelled"));
}

#[test]
fn quan_tri_vien_da_khoa_thi_hop_xin_quyen_khong_mo() {
    let world = World::answered();
    world.0.borrow_mut().admin = AdminPolicy::startup(false);
    let mut center = world.start();
    assert!(!center.open_request(STARTUP));
    let locked = Err(GrantError::Locked(LockedByAdministrator));
    assert_eq!(center.grant(STARTUP, PAGE), locked);
    assert_eq!(world.touched(), 0);
}

#[test]
fn khong_ghi_nho_duoc_quyen_thi_khong_dung_toi_windows_ke_ca_muc_cua_ban_khac() {
    let world = World::answered();
    let other = Actual::Foreign("D:/khac/okey.exe".into());
    world.0.borrow_mut().entry = other.clone();
    let mut center = world.start();
    world.0.borrow_mut().ledger_fails = true;
    let result = center.grant(STARTUP, PAGE);
    assert_eq!(result, Err(GrantError::NotRecorded(NotWritten)));
    assert_eq!((world.entry(), center.status()[0].on), (other, false));
    assert_eq!(world.touched(), 0);
}
