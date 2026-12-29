//! Feature-Test — every connection has a reason, a permit that serves once, and a line in the
//! log that was there first. That a permit or a click cannot be used twice is checked by the
//! compiler (`compile_fail` examples in `domain/connection.rs`).
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "test"
)]

mod common;

use common::*;
use privacy_permissions::application::connections::ConnectionDenied;
use privacy_permissions::application::ports::NotWritten;
use privacy_permissions::domain::admin::AdminPolicy;
use privacy_permissions::domain::connection::{
    ConnectionBasis, ConnectionOutcome, ConnectionReport, Destination, HostName,
    PUBLISHED_DESTINATIONS, ProgramFile, UpdateAim, UserActionToken, Version,
};
use privacy_permissions::domain::language::Language;
use privacy_permissions::domain::log::{LogEntry, LogGroup};
use privacy_permissions::domain::permission::{ConsentBasis, PermissionKind};

const MANIFEST: &str = include_str!("../Cargo.toml");
const AUTO: PermissionKind = PermissionKind::AutoUpdateCheck;
const FILES: [ProgramFile; 2] = [ProgramFile::OkeyNet, ProgramFile::Okey];

fn version() -> Version {
    Version::parse("0.2.0").unwrap()
}

fn click(aim: UpdateAim) -> ConnectionBasis {
    ConnectionBasis::UserAction(UserActionToken::from_click(aim))
}

fn told(world: &World) -> Vec<String> {
    let entries = world
        .log()
        .into_iter()
        .map(|l| LogEntry::parse(&l).unwrap());
    let entries = entries.filter(|e| e.event.group() == LogGroup::Connections);
    entries
        .map(|e| e.event.describe(Language::Vietnamese))
        .collect()
}

#[test]
fn bam_kiem_tra_thi_duoc_phep_mot_lan_ke_ca_khi_quyen_tu_kiem_tra_dang_tat() {
    let world = World::answered();
    let mut center = world.start();
    let permit = center
        .allow_connection(click(UpdateAim::Check), &[])
        .unwrap();
    assert_eq!((permit.aim(), permit.files()), (UpdateAim::Check, &[][..]));
    assert_eq!(
        told(&world),
        ["Cho phép kết nối để kiểm tra cập nhật (do bạn)"]
    );
    let hosts = ["github.com", "release-assets.githubusercontent.com"];
    center.connection_ended(permit.finished(vec![ConnectionReport {
        outcome: ConnectionOutcome::Done,
        hosts: hosts.map(|h| HostName::published(h).unwrap()).to_vec(),
        received: 2048,
    }]));
    assert_eq!(
        told(&world)[1],
        "Kiểm tra cập nhật: xong (github.com, release-assets.githubusercontent.com; nhận 2048 byte)"
    );
}

#[test]
fn okey_tu_kiem_tra_chi_khi_quyen_dang_bat() {
    let world = World::answered();
    let mut center = world.start();
    let denied = center.allow_connection(ConnectionBasis::Permission, &[]);
    assert_eq!(denied, Err(ConnectionDenied::NotPermitted));
    center.grant(AUTO, ConsentBasis::PermissionsPage).unwrap();
    let permit = center.allow_connection(ConnectionBasis::Permission, &FILES);
    let permit = permit.unwrap();
    assert_eq!(
        permit.aim(),
        UpdateAim::Check,
        "the permission never downloads"
    );
    assert!(permit.files().is_empty());
    center.revoke(AUTO).unwrap();
    let denied = center.allow_connection(ConnectionBasis::Permission, &[]);
    assert_eq!(denied, Err(ConnectionDenied::NotPermitted));
    assert_eq!(world.touched(), 0);
}

#[test]
fn bam_cap_nhat_thi_moi_file_la_mot_ket_noi_va_co_mot_dong_nhat_ky_truoc_do() {
    let world = World::answered();
    let mut center = world.start();
    let aim = UpdateAim::Download(version());
    let permit = center.allow_connection(click(aim), &FILES).unwrap();
    assert_eq!((permit.aim(), permit.files()), (aim, &FILES[..]));
    assert_eq!(
        told(&world),
        [
            "Cho phép kết nối để tải okey-net.exe (0.2.0) (do bạn)",
            "Cho phép kết nối để tải okey.exe (0.2.0) (do bạn)",
        ]
    );
    // The first one failed, so there was no second one.
    let failed = ConnectionReport::without_connection(ConnectionOutcome::NoConnection);
    center.connection_ended(permit.finished(vec![failed]));
    assert_eq!(
        told(&world)[2..],
        [
            "Tải okey-net.exe (0.2.0): không kết nối được",
            "Tải okey.exe (0.2.0): không thực hiện",
        ]
    );
}

#[test]
fn quan_tri_vien_cam_cap_nhat_thi_khong_ai_ket_noi_duoc_ke_ca_khi_bam() {
    for admin in [AdminPolicy::NONE.without_updates(), AdminPolicy::UNREADABLE] {
        let world = World::answered();
        let mut center = world.start();
        center.grant(AUTO, ConsentBasis::PermissionsPage).unwrap();
        // Decided while OKey is running.
        world.0.borrow_mut().admin = admin;
        for basis in [
            ConnectionBasis::Permission,
            click(UpdateAim::Check),
            click(UpdateAim::Download(version())),
        ] {
            let denied = center.allow_connection(basis, &FILES);
            assert_eq!(denied, Err(ConnectionDenied::ByAdministrator));
        }
        assert!(center.updates_forbidden() && !center.may_check_by_itself());
        assert!(center.grant(AUTO, ConsentBasis::PermissionsPage).is_err());
        assert_eq!(told(&world).len(), 3, "each attempt is told");
        assert!(told(&world)[0].contains("quản trị viên không cho phép"));
    }
}

#[test]
fn chinh_sach_cam_cap_nhat_khong_dung_toi_muc_khoi_dong_cung_windows() {
    let world = World::answered();
    world
        .start()
        .grant(STARTUP, ConsentBasis::PermissionsPage)
        .unwrap();
    world.0.borrow_mut().admin = AdminPolicy::NONE.without_updates();
    let center = world.start();
    assert!(center.status()[0].on && !center.is_locked(STARTUP));
    assert!(!center.status()[1].on && center.is_locked(AUTO));
}

#[test]
fn khong_ghi_duoc_nhat_ky_thi_khong_ket_noi() {
    let world = World::answered();
    let mut center = world.start();
    world.0.borrow_mut().log_fails = true;
    for aim in [UpdateAim::Check, UpdateAim::Download(version())] {
        let denied = center.allow_connection(click(aim), &FILES);
        assert_eq!(denied, Err(ConnectionDenied::NotRecorded(NotWritten)));
    }
    assert!(center.grant(AUTO, ConsentBasis::PermissionsPage).is_err());
    assert!(!center.may_check_by_itself(), "nor switched on");
}

#[test]
fn khong_ghi_nho_duoc_quyen_tu_kiem_tra_thi_quyen_van_tat() {
    let world = World::answered();
    let mut center = world.start();
    world.0.borrow_mut().ledger_fails = true;
    assert!(center.grant(AUTO, ConsentBasis::PermissionsPage).is_err());
    assert!(!center.may_check_by_itself() && !world.start().may_check_by_itself());
}

#[test]
fn danh_sach_dich_chi_co_github_va_may_chu_tai_file_cua_no() {
    assert_eq!(
        PUBLISHED_DESTINATIONS,
        [
            Destination::Host("github.com"),
            Destination::HostsBelow("githubusercontent.com"),
        ]
    );
}

#[test]
fn crate_quyet_dinh_khong_co_phu_thuoc_nao_ngoai_kieu_loi() {
    let part = MANIFEST.split("[dependencies]").nth(1).unwrap();
    let part = part.split("[dev-dependencies]").next().unwrap();
    let names: Vec<_> = part
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .collect();
    assert_eq!(names, ["thiserror.workspace = true"]);
}
