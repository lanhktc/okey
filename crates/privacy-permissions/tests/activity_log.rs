//! Feature-Test — every decision and change is there, written before it happens.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "test"
)]

mod common;

use common::*;
use privacy_permissions::application::center::MAX_LOG_BYTES;
use privacy_permissions::application::ports::Actual;
use privacy_permissions::domain::gate::Action;
use privacy_permissions::domain::language::Language;
use privacy_permissions::domain::log::{LogEntry, LogEvent, LogGroup};
use privacy_permissions::domain::permission::ConsentBasis;

const PAGE: ConsentBasis = ConsentBasis::PermissionsPage;

#[test]
fn bat_roi_tat_quyen_thi_moi_buoc_deu_co_trong_nhat_ky_theo_dung_thu_tu() {
    let world = World::answered();
    let mut center = world.start();
    center.grant(STARTUP, PAGE).unwrap();
    center.revoke(STARTUP).unwrap();
    let page = center.log_page(None, 100);
    let told: Vec<_> = page
        .entries
        .iter()
        .rev()
        .map(|e| e.event.describe(Language::Vietnamese))
        .collect();
    assert_eq!(
        told,
        [
            "Cho phép thêm mục khởi động cùng Windows (do bạn)",
            "Đã thêm mục khởi động cùng Windows",
            "Bật quyền: Khởi động cùng Windows (do bạn)",
            "Tắt quyền: Khởi động cùng Windows (do bạn)",
            "Cho phép gỡ mục khởi động cùng Windows (do bạn)",
            "Đã gỡ mục khởi động cùng Windows",
        ]
    );
    let numbers: Vec<_> = page.entries.iter().map(|e| e.seq).collect();
    assert_eq!(numbers, [6, 5, 4, 3, 2, 1]);
}

#[test]
fn quyet_dinh_duoc_ghi_truoc_khi_thay_doi() {
    let world = World::answered();
    world.start().grant(STARTUP, PAGE).unwrap();
    assert_eq!(world.0.borrow().performed, [(Action::Apply, 1)]);
}

#[test]
fn khong_ghi_duoc_nhat_ky_hay_so_thay_doi_thi_khong_lam_gi() {
    for log_fails in [true, false] {
        let world = World::answered();
        let mut center = world.start();
        world.0.borrow_mut().log_fails = log_fails;
        world.0.borrow_mut().changes_fail = !log_fails;
        assert!(center.grant(STARTUP, PAGE).is_err());
        assert_eq!((world.touched(), world.entry()), (0, Actual::Absent));
        assert!(!center.status()[0].on);
    }
}

#[test]
fn khong_ghi_duoc_nhat_ky_thi_viec_thu_hoi_van_duoc_thuc_hien() {
    let world = World::answered();
    let mut center = world.start();
    center.grant(STARTUP, PAGE).unwrap();
    world.0.borrow_mut().log_fails = true;
    assert!(center.revoke(STARTUP).is_err(), "the user is told");
    assert_eq!(world.entry(), Actual::Absent);
}

#[test]
fn nhat_ky_day_thi_bo_phan_cu_nhat_va_ghi_lai_dieu_do() {
    let world = World::answered();
    let mut center = world.start();
    center.cancel_request(STARTUP);
    let line = world.log()[0].clone();
    let needed = usize::try_from(MAX_LOG_BYTES).unwrap() / line.len();
    world.0.borrow_mut().log = vec![line; needed + 1];
    for _ in 0..3 {
        center.cancel_request(STARTUP);
    }
    let log = world.log();
    assert_eq!(log.len(), 4, "a new file");
    let first = LogEntry::parse(&log[0]).unwrap();
    assert_eq!(first.event, LogEvent::Cleared { by_user: false });
    assert_eq!(world.0.borrow().old_log.len(), needed + 1);
}

#[test]
fn xoa_nhat_ky_thi_chi_con_mot_dong_noi_da_xoa_va_so_thu_tu_di_tiep() {
    let world = World::answered();
    let mut center = world.start();
    center.open_request(STARTUP);
    center.cancel_request(STARTUP);
    center.clear_log().unwrap();
    let page = world.start().log_page(None, 100);
    assert_eq!(page.entries.len(), 1);
    assert_eq!(page.entries[0].seq, 3);
    assert_eq!(page.entries[0].event, LogEvent::Cleared { by_user: true });
}

#[test]
fn loc_theo_loai_va_gioi_han_so_dong_hien_va_bao_dong_khong_doc_duoc() {
    let world = World::answered();
    let mut center = world.start();
    for _ in 0..5 {
        center.open_request(STARTUP);
    }
    center.grant(STARTUP, PAGE).unwrap();
    world
        .0
        .borrow_mut()
        .log
        .insert(3, "dòng lạ do ai đó thêm".into());
    let page = center.log_page(Some(LogGroup::Permissions), 4);
    assert_eq!((page.entries.len(), page.more, page.unreadable), (4, 2, 1));
    assert!(
        page.entries
            .iter()
            .all(|e| e.event.group() == LogGroup::Permissions)
    );
    assert_eq!(
        center
            .log_page(Some(LogGroup::SystemChanges), 10)
            .entries
            .len(),
        2
    );
}

#[test]
fn khoi_dong_lai_thi_so_thu_tu_van_tang_tiep() {
    let world = World::answered();
    world.start().cancel_request(STARTUP);
    world.start().cancel_request(STARTUP);
    let numbers: Vec<_> = world
        .log()
        .iter()
        .map(|l| LogEntry::parse(l).unwrap().seq)
        .collect();
    assert_eq!(numbers, [1, 2]);
}
