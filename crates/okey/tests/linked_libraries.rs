//! Feature-Test — `okey.exe` has no way to a network: the libraries it is linked with are all
//! known, none of them connects, and all of them are part of every Windows.
#![cfg(windows)]
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::disallowed_methods,
    reason = "reads the program that was just built; a surprise must abort the test"
)]

/// Libraries of Windows the program may be linked with. A new one needs a reason in the review.
const ALLOWED: [&str; 15] = [
    "advapi32.dll",
    "bcryptprimitives.dll",
    "comctl32.dll",
    "comdlg32.dll",
    // Round corners of the widget.
    "dwmapi.dll",
    "gdi32.dll",
    "imm32.dll",
    "kernel32.dll",
    "ntdll.dll",
    "ole32.dll",
    "oleaut32.dll",
    "shell32.dll",
    "shlwapi.dll",
    "user32.dll",
    // Look of the standard controls, which load it anyway: how a selected shortcut is drawn.
    "uxtheme.dll",
];
/// Forwarders of the parts of Windows above. None of the C runtime: a computer without
/// `VCRUNTIME140.dll` must be able to start OKey.
const ALLOWED_FORWARDERS: [&str; 2] = ["api-ms-win-core-synch-", "api-ms-win-shcore-scaling-"];

/// A little-endian number in the file.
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

/// Address of an entry of the data directory of a 64-bit program; 0 when it has none.
fn directory(file: &[u8], index: usize) -> usize {
    number(file, number(file, 0x3C, 4) + 24 + 112 + 8 * index, 4)
}

/// Names of the libraries in the import table.
fn imports(file: &[u8]) -> Vec<String> {
    let table = position(file, directory(file, 1));
    (0..)
        .map(|i| number(file, table + 20 * i + 12, 4))
        .take_while(|name| *name != 0)
        .map(|name| {
            let start = position(file, name);
            let text = file[start..].iter().take_while(|b| **b != 0);
            text.map(|b| char::from(*b).to_ascii_lowercase()).collect()
        })
        .collect()
}

#[test]
fn chuong_trinh_khong_lien_ket_thu_vien_mang_nao() {
    let file = std::fs::read(env!("CARGO_BIN_EXE_okey")).unwrap();
    let names = imports(&file);
    assert!(names.contains(&"user32.dll".to_owned()), "{names:?}");
    for name in &names {
        let known = ALLOWED.contains(&name.as_str())
            || ALLOWED_FORWARDERS.iter().any(|f| name.starts_with(f));
        assert!(known, "{name} is new: can it connect?");
    }
    assert_eq!(directory(&file, 13), 0, "nothing is linked for later");
}
