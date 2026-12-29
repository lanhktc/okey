//! Feature-Test — `okey-net.exe` is linked with the HTTPS library and nothing it has no use
//! for, no other crate may connect, and without a place of release it does nothing. That
//! `okey.exe` has no network library at all is checked in `crates/okey/tests/linked_libraries.rs`.
#![cfg(windows)]
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "reads the program that was just built and the sources; starts the program"
)]

use std::path::Path;
use std::process::Command;

use privacy_permissions::domain::connection::ConnectionOutcome;
use privacy_permissions::domain::net_protocol::outcome_of;
use privacy_permissions::domain::policy::SOURCE_ADDRESS;

/// Everything `okey-net.exe` may be linked with. A new one needs a reason in the review.
const ALLOWED: [&str; 4] = [
    "bcryptprimitives.dll",
    "kernel32.dll",
    "ntdll.dll",
    // The one library that connects.
    "winhttp.dll",
];
const ALLOWED_FORWARDERS: [&str; 1] = ["api-ms-win-core-synch-"];

fn number(file: &[u8], at: usize, bytes: usize) -> usize {
    let part = file[at..at + bytes].iter().rev();
    part.fold(0, |sum, b| sum << 8 | usize::from(*b))
}

/// Position in the file of an address in memory, from the section table.
fn position(file: &[u8], address: usize) -> usize {
    let header = number(file, 0x3C, 4);
    let sections = header + 24 + number(file, header + 20, 2);
    let count = number(file, header + 6, 2);
    let section = (0..count).map(|i| sections + 40 * i).find(|s| {
        let start = number(file, s + 12, 4);
        (start..start + number(file, s + 8, 4)).contains(&address)
    });
    let section = section.unwrap();
    address - number(file, section + 12, 4) + number(file, section + 20, 4)
}

fn imports(file: &[u8]) -> Vec<String> {
    let directory = number(file, 0x3C, 4) + 24 + 112 + 8;
    let table = position(file, number(file, directory, 4));
    (0..)
        .map(|i| number(file, table + 20 * i + 12, 4))
        .take_while(|name| *name != 0)
        .map(|name| {
            let text = file[position(file, name)..].iter().take_while(|b| **b != 0);
            text.map(|b| char::from(*b).to_ascii_lowercase()).collect()
        })
        .collect()
}

#[test]
fn okey_net_chi_lien_ket_dung_thu_vien_da_khai() {
    let file = std::fs::read(env!("CARGO_BIN_EXE_okey-net")).unwrap();
    let names = imports(&file);
    assert!(names.contains(&"winhttp.dll".to_owned()), "{names:?}");
    for name in &names {
        let known = ALLOWED.contains(&name.as_str())
            || ALLOWED_FORWARDERS.iter().any(|f| name.starts_with(f));
        assert!(known, "{name} is new: what for?");
    }
}

#[test]
fn khong_crate_nao_khac_bat_tinh_nang_mang_cua_windows() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut seen = 0;
    for entry in std::fs::read_dir(crates).unwrap() {
        let folder = entry.unwrap().path();
        let Ok(manifest) = std::fs::read_to_string(folder.join("Cargo.toml")) else {
            continue;
        };
        seen += 1;
        let code = manifest.lines().map(|l| l.split('#').next().unwrap());
        let code: String = code.collect::<Vec<_>>().join("\n");
        let connects = ["Win32_Networking", "Win32_Web", "\"Networking", "\"Web"];
        let connects = connects.iter().any(|f| code.contains(f));
        let is_this = folder.ends_with("okey-net");
        assert_eq!(connects, is_this, "{}", folder.display());
        let depends = code.lines().any(|l| l.starts_with("okey-net"));
        assert!(!depends, "{} would link it", folder.display());
    }
    assert!(seen > 6);
}

#[test]
fn phien_ban_cua_hai_chuong_trinh_giong_nhau() {
    let okey = include_str!("../../okey/Cargo.toml");
    let version = format!("\nversion = \"{}\"\n", env!("CARGO_PKG_VERSION"));
    assert!(okey.contains(&version), "released together");
}

fn run(arguments: &[&str]) -> (ConnectionOutcome, usize) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_okey-net"));
    let output = command.args(arguments).output().unwrap();
    let written = output.stdout.len() + output.stderr.len();
    (outcome_of(output.status.code()), written)
}

#[test]
fn yeu_cau_la_thi_khong_ket_noi_va_khong_dua_ra_gi() {
    for arguments in [
        &[][..],
        &["https://github.com/x/y"],
        &["check", "https://github.com/x/y"],
        &["file", "0.2.0", "..\\okey.exe"],
    ] {
        assert_eq!(run(arguments), (ConnectionOutcome::NotMade, 0));
    }
}

#[test]
fn chua_co_dia_chi_kho_thi_khong_ket_noi_du_duoc_yeu_cau_dung() {
    // With an address this would connect, which a test must not do.
    if SOURCE_ADDRESS.is_none() {
        assert_eq!(run(&["check"]), (ConnectionOutcome::NotMade, 0));
    }
}
