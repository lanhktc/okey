//! Feature-Test — the administrator says no, and nothing connects.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "test"
)]

mod common;

use common::*;
use privacy_permissions::application::connections::ConnectionDenied;
use privacy_permissions::domain::admin::AdminPolicy;
use privacy_permissions::domain::connection::UpdateAim;
use privacy_permissions::domain::permission::PermissionKind;
use software_update::application::center::Refused;
use software_update::application::change_over::Opening;

const FORBIDDEN: Refused = Refused::Denied(ConnectionDenied::ByAdministrator);

#[test]
fn quan_tri_vien_cam_thi_bam_kiem_tra_cung_khong_ket_noi_va_biet_ly_do() {
    for policy in [AdminPolicy::NONE.without_updates(), AdminPolicy::UNREADABLE] {
        let mut computer = Computer::with_release("0.2.0", "good");
        computer.allow_checks();
        computer.records.0.borrow_mut().admin = policy;
        let (mut center, mut privacy) = (computer.center(Opening::Usual(None)), computer.privacy());
        assert!(privacy.updates_forbidden());
        assert_eq!(computer.check(&mut center, &mut privacy), Err(FORBIDDEN));
        assert_eq!(
            center.wait_before_check(&privacy, NOW),
            None,
            "no timer either"
        );
        assert!(computer.server.asked.is_empty() && !center.is_busy());
        let told = computer.log().pop().unwrap();
        assert!(told.contains("quản trị viên không cho phép"), "{told}");
    }
}

#[test]
fn quan_tri_vien_cam_sau_khi_da_thay_ban_moi_thi_khong_tai_va_khong_de_lai_gi() {
    let mut computer = Computer::with_release("0.2.0", "good");
    let before = computer.program_and_data();
    let (mut center, mut privacy) = (computer.center(Opening::Usual(None)), computer.privacy());
    computer.check(&mut center, &mut privacy).unwrap();
    computer.records.0.borrow_mut().admin = AdminPolicy::NONE.without_updates();
    let aim = UpdateAim::Download(v("0.2.0"));
    let refused = center.begin_update(&mut privacy, click(aim));
    assert_eq!(refused.unwrap_err(), FORBIDDEN);
    assert_eq!(computer.server.asked.len(), 1, "only the check before");
    assert_eq!(computer.program_and_data(), before);
    assert!(!center.is_busy());
}

#[test]
fn nguoi_dung_tat_quyen_thi_khong_tu_kiem_tra_nua_nhung_bam_tay_van_duoc() {
    let mut computer = Computer::with_release("0.2.0", "good");
    computer.allow_checks();
    let (mut center, mut privacy) = (computer.center(Opening::Usual(None)), computer.privacy());
    assert!(center.wait_before_check(&privacy, NOW).is_some());
    privacy.revoke(PermissionKind::AutoUpdateCheck).unwrap();
    assert_eq!(center.wait_before_check(&privacy, NOW), None);
    assert!(computer.check(&mut center, &mut privacy).is_ok());
}
