//! Feature-Test — applications running with a higher privilege are reported as unsupported.

mod common;

use common::*;
use windows_input_integration::domain::events::InputEvent;
use windows_input_integration::domain::support::{SupportStatus, UnsupportedReason};

#[test]
fn ung_dung_quyen_quan_tri_o_tien_canh_thi_bao_khong_ho_tro_o_cua_so_nay_kem_ly_do() {
    let mut h = Harness::new();
    h.enter(&notepad());
    h.take_events();
    h.enter(&elevated_app());
    let events = h.take_events();
    assert!(
        events.contains(&InputEvent::TargetUnsupported {
            reason: UnsupportedReason::HigherPrivilege
        }),
        "{events:?}"
    );
    assert_eq!(
        h.pipeline.coordinator().support(),
        SupportStatus::Unsupported(UnsupportedReason::HigherPrivilege)
    );
}

#[test]
fn trong_ung_dung_quyen_cao_moi_phim_duoc_nhuong_va_bo_go_khong_duoc_goi() {
    let mut h = Harness::new();
    h.enter(&elevated_app());
    h.type_text("tieengs");
    assert_eq!(h.content(), "tieengs");
    assert!(h.plans.borrow().is_empty());
    assert_eq!(
        h.pipeline.coordinator().composing_len(),
        0,
        "the engine never saw the keys"
    );
}

#[test]
fn quay_lai_ung_dung_thuong_thi_go_lai_duoc() {
    let mut h = Harness::new();
    h.enter(&elevated_app());
    h.take_events();
    h.enter(&notepad());
    assert!(h.take_events().contains(&InputEvent::TargetSupported));
    h.type_text("aa");
    assert_eq!(h.content(), "â");
}

#[test]
fn okey_khong_co_duong_tu_nang_quyen() {
    // Sources of the Win32 layer must never request elevation (runas verb, ShellExecute,
    // uiAccess manifests, token privilege changes).
    for source in windows_input_integration_sources() {
        for banned in [
            "runas",
            "ShellExecute",
            "AdjustTokenPrivileges",
            "uiAccess=\"true\"",
        ] {
            assert!(!source.contains(banned), "found {banned}");
        }
    }
}

fn windows_input_integration_sources() -> [&'static str; 4] {
    [
        include_str!("../src/infrastructure/win32/process.rs"),
        include_str!("../src/infrastructure/win32/mod.rs"),
        include_str!("../src/infrastructure/win32/context_thread.rs"),
        include_str!("../src/infrastructure/win32/input_thread.rs"),
    ]
}
