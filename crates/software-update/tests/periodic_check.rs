//! Feature-Test — OKey looks by itself only when allowed, once a day, and only tells.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "test"
)]

mod common;

use std::time::Duration;

use common::*;
use privacy_permissions::application::connections::ConnectionDenied;
use privacy_permissions::domain::connection::ConnectionOutcome;
use privacy_permissions::domain::net_protocol::Fetch;
use privacy_permissions::domain::permission::PermissionKind;
use software_update::application::center::{CheckResult, Refused, UpdateCenter};
use software_update::application::change_over::Opening;
use software_update::domain::state::NotOffered;

fn by_itself(
    computer: &mut Computer,
    center: &mut UpdateCenter,
    now: u64,
) -> Result<CheckResult, Refused> {
    let mut privacy = computer.privacy();
    let permit = center.begin_check(&mut privacy, None, now)?;
    let (receipt, contents) = computer.fetch(permit);
    Ok(center.check_ended(&mut privacy, receipt, &contents.concat()))
}

#[test]
fn chua_cap_hoac_da_thu_hoi_quyen_thi_khong_ket_noi_va_khong_hen_gio() {
    let mut computer = Computer::with_release("0.2.0", "good");
    let mut center = computer.center(Opening::Usual(None));
    for allowed_before in [false, true] {
        if allowed_before {
            computer.allow_checks();
            let auto = PermissionKind::AutoUpdateCheck;
            computer.privacy().revoke(auto).unwrap();
        }
        assert_eq!(center.wait_before_check(&computer.privacy(), NOW), None);
        let refused = by_itself(&mut computer, &mut center, NOW);
        assert_eq!(refused, Err(ConnectionDenied::NotPermitted.into()));
    }
    assert!(computer.server.asked.is_empty());
}

#[test]
fn da_cap_quyen_thi_kiem_tra_toi_da_mot_lan_moi_ngay_ke_ca_khi_mo_lai_okey() {
    let mut computer = Computer::with_release("0.1.0", "good");
    computer.allow_checks();
    let mut center = computer.center(Opening::Usual(None));
    let wait = |center: &UpdateCenter, computer: &Computer, now| {
        center.wait_before_check(&computer.privacy(), now).unwrap()
    };
    assert_eq!(wait(&center, &computer, NOW), Duration::ZERO);
    by_itself(&mut computer, &mut center, NOW).unwrap();
    let mut center = computer.center(Opening::Usual(None));
    assert_eq!(
        wait(&center, &computer, NOW + 60),
        Duration::from_secs(DAY - 60)
    );
    let early = by_itself(&mut computer, &mut center, NOW + DAY - 1);
    assert_eq!(early, Err(Refused::NotDue));
    by_itself(&mut computer, &mut center, NOW + DAY).unwrap();
    // The clock was set back.
    by_itself(&mut computer, &mut center, NOW - 5 * DAY).unwrap();
    assert_eq!(computer.server.asked.len(), 3);
}

#[test]
fn lan_tu_kiem_tra_bi_loi_cung_khong_lap_lai_trong_ngay_con_bam_tay_thi_van_duoc() {
    let mut computer = Computer::with_release("0.2.0", "good");
    computer.allow_checks();
    computer.server.fails = Some(ConnectionOutcome::NoConnection);
    let mut center = computer.center(Opening::Usual(None));
    by_itself(&mut computer, &mut center, NOW).unwrap();
    let again = by_itself(&mut computer, &mut center, NOW + 60);
    assert_eq!(again, Err(Refused::NotDue));
    computer.server.fails = None;
    let mut privacy = computer.privacy();
    let found = computer.check(&mut center, &mut privacy).unwrap();
    assert_eq!(found, CheckResult::Available(v("0.2.0")));
    let wait = center.wait_before_check(&privacy, NOW + 60);
    let left = Duration::from_secs(DAY - 60);
    assert_eq!(wait, Some(left), "a click does not move the daily check");
}

#[test]
fn co_ban_moi_thi_chi_bao_khong_tu_tai_gi() {
    let mut computer = Computer::with_release("0.2.0", "good");
    computer.allow_checks();
    let before = computer.program_and_data();
    let mut center = computer.center(Opening::Usual(None));
    let found = by_itself(&mut computer, &mut center, NOW).unwrap();
    assert_eq!(found, CheckResult::Available(v("0.2.0")));
    assert_eq!(computer.server.asked, [Fetch::ReleaseInfo]);
    assert_eq!(computer.program_and_data(), before);
    assert!(!center.is_busy());
}

#[test]
fn de_sau_thi_khong_nhac_nua_cho_toi_lan_kiem_tra_ke_tiep() {
    let mut computer = Computer::with_release("0.2.0", "good");
    computer.allow_checks();
    let mut center = computer.center(Opening::Usual(None));
    by_itself(&mut computer, &mut center, NOW).unwrap();
    center.postpone();
    assert!(center.offer().is_none());
    let found = by_itself(&mut computer, &mut center, NOW + DAY).unwrap();
    assert_eq!(found, CheckResult::Available(v("0.2.0")));
}

#[test]
fn bo_qua_thi_dung_phien_ban_do_khong_duoc_de_nghi_lai_con_ban_moi_hon_thi_co() {
    let mut computer = Computer::with_release("0.2.0", "good");
    let (mut center, mut privacy) = (computer.center(Opening::Usual(None)), computer.privacy());
    computer.check(&mut center, &mut privacy).unwrap();
    center.skip().unwrap();
    assert!(center.offer().is_none());
    // Also after a restart.
    let mut center = computer.center(Opening::Usual(None));
    let found = computer.check(&mut center, &mut privacy).unwrap();
    let CheckResult::NotOffered { newest, why, .. } = found else {
        panic!("{found:?}");
    };
    assert_eq!((newest, why), (v("0.2.0"), NotOffered::Skipped));
    computer.publish(&Release::new("0.2.1", "good"));
    let found = computer.check(&mut center, &mut privacy).unwrap();
    assert_eq!(found, CheckResult::Available(v("0.2.1")));
}

#[test]
fn khong_ghi_nho_duoc_lan_kiem_tra_thi_khong_tu_ket_noi() {
    let mut computer = Computer::with_release("0.2.0", "good");
    computer.allow_checks();
    computer.disk.left.set(Some(0));
    let mut center = computer.center(Opening::Usual(None));
    let refused = by_itself(&mut computer, &mut center, NOW);
    assert!(matches!(refused, Err(Refused::NotSaved(_))));
    assert!(computer.server.asked.is_empty());
}
