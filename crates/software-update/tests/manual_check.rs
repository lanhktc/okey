//! Feature-Test — a click is one check, whatever it finds.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "test"
)]

mod common;

use common::*;
use privacy_permissions::domain::connection::{ConnectionOutcome, UpdateAim};
use privacy_permissions::domain::net_protocol::Fetch;
use software_update::application::center::{CheckResult, Refused};
use software_update::application::change_over::Opening;
use software_update::domain::keys::TrustedKeySet;
use software_update::domain::release::ReleaseDate;
use software_update::domain::state::NotOffered;

#[test]
fn bam_kiem_tra_thi_ket_noi_dung_mot_lan_va_co_trong_nhat_ky_du_quyen_tu_kiem_tra_dang_tat() {
    let mut computer = Computer::with_release("0.2.0", "good");
    let (mut center, mut privacy) = (computer.center(Opening::Usual(None)), computer.privacy());
    assert!(!privacy.may_check_by_itself());
    let found = computer.check(&mut center, &mut privacy);
    assert_eq!(found, Ok(CheckResult::Available(v("0.2.0"))));
    assert_eq!(computer.server.asked, [Fetch::ReleaseInfo]);
    let log = computer.log();
    assert_eq!(log.len(), 2);
    assert_eq!(log[0], "Cho phép kết nối để kiểm tra cập nhật (do bạn)");
    assert!(log[1].starts_with("Kiểm tra cập nhật: xong (github.com; nhận "));
}

#[test]
fn da_la_ban_moi_nhat_thi_noi_ro_phien_ban_va_ngay_cua_ban_moi_nhat() {
    for version in ["0.1.0", "0.0.9"] {
        let mut computer = Computer::with_release(version, "good");
        let (mut center, mut privacy) = (computer.center(Opening::Usual(None)), computer.privacy());
        let found = computer.check(&mut center, &mut privacy).unwrap();
        let expected = CheckResult::NotOffered {
            newest: v(version),
            date: ReleaseDate::parse("2027-01-15").unwrap(),
            why: NotOffered::NotNewer,
        };
        assert_eq!(found, expected);
        assert!(center.offer().is_none());
    }
}

#[test]
fn khong_co_mang_thi_bao_loi_va_khong_thu_lai_ngam() {
    let mut computer = Computer::with_release("0.2.0", "good");
    computer.server.fails = Some(ConnectionOutcome::NoConnection);
    let (mut center, mut privacy) = (computer.center(Opening::Usual(None)), computer.privacy());
    let found = computer.check(&mut center, &mut privacy).unwrap();
    assert_eq!(found, CheckResult::Failed(ConnectionOutcome::NoConnection));
    assert_eq!(computer.server.asked.len(), 1);
    assert!(!center.is_busy() && center.offer().is_none());
    computer.server.fails = None;
    let again = computer.check(&mut center, &mut privacy).unwrap();
    assert_eq!(
        again,
        CheckResult::Available(v("0.2.0")),
        "the user may try again"
    );
}

#[test]
fn chua_co_noi_phat_hanh_hoac_chua_co_khoa_thi_noi_ro_va_khong_ket_noi() {
    for has_source in [false, true] {
        let mut computer = Computer::with_release("0.2.0", "good");
        computer.facts.has_source = has_source;
        if has_source {
            computer.facts.keys = TrustedKeySet::default();
        }
        let (mut center, mut privacy) = (computer.center(Opening::Usual(None)), computer.privacy());
        assert!(!center.has_source());
        let refused = computer.check(&mut center, &mut privacy);
        assert_eq!(refused, Err(Refused::NoSource));
        assert!(computer.server.asked.is_empty() && computer.log().is_empty());
    }
}

#[test]
fn dang_kiem_tra_ma_bam_them_thi_khong_co_ket_noi_thu_hai() {
    let computer = Computer::with_release("0.2.0", "good");
    let (mut center, mut privacy) = (computer.center(Opening::Usual(None)), computer.privacy());
    let click_check = || Some(click(UpdateAim::Check));
    let permit = center
        .begin_check(&mut privacy, click_check(), NOW)
        .unwrap();
    let second = center.begin_check(&mut privacy, click_check(), NOW);
    assert_eq!(second.unwrap_err(), Refused::Busy);
    assert_eq!(computer.log().len(), 1);
    drop(permit);
}
