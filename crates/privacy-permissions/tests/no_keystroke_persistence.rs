//! Feature-Test — nothing typed can get into a record.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "test"
)]

mod common;

use common::*;
use privacy_permissions::application::ports::Actual;
use privacy_permissions::domain::log::LogEntry;
use privacy_permissions::domain::permission::ConsentBasis;
use proptest::prelude::*;

#[test]
fn chuoi_danh_dau_dua_vao_tu_moi_huong_khong_xuat_hien_trong_ban_ghi_nao() {
    const CANARY: &str = "bimatcuatoi";
    let world = World::answered();
    world.0.borrow_mut().entry = Actual::Foreign(format!(r"C:\{CANARY}\okey.exe"));
    world.0.borrow_mut().log.push(CANARY.into());
    let mut center = world.start();
    center.open_request(STARTUP);
    center.revoke(STARTUP).unwrap();
    center
        .grant(STARTUP, ConsentBasis::PermissionsPage)
        .unwrap();
    let c = world.0.borrow();
    assert!(!format!("{:?}{:?}", c.ledger, c.changes).contains(CANARY));
    assert_eq!(
        c.log.iter().filter(|l| l.contains(CANARY)).count(),
        1,
        "only the planted line"
    );
    drop(c);
    let shown = format!("{:?}", center.log_page(None, 100));
    assert!(!shown.contains(CANARY), "and that one is not shown");
}

proptest! {
    #[test]
    fn any_line_is_an_entry_okey_would_write_or_nothing(line in "\\PC{0,80}(\t\\PC{0,12}){0,8}") {
        if let Some(entry) = LogEntry::parse(&line) {
            prop_assert_eq!(entry.to_line(), line);
        }
    }
}
