//! Gate the Windows API features enabled
//! for `windows-sys` / `windows` stay inside the allow-list — `cargo-deny` cannot see
//! features.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test helpers: a broken expectation must abort the test"
)]

const MANIFEST: &str = include_str!("../Cargo.toml");

const ALLOWED_WINDOWS_SYS: &[&str] = &[
    "Win32_Foundation",
    "Win32_UI_Input_KeyboardAndMouse",
    "Win32_UI_WindowsAndMessaging",
    "Win32_UI_Accessibility",
    "Win32_System_Threading",
    "Win32_Security",
    "Win32_UI_Shell",
    "Win32_Graphics_Gdi",
    "Win32_System_Registry",
    "Win32_System_Performance",
    "Win32_System_SystemInformation",
];

const ALLOWED_WINDOWS: &[&str] = &[
    "Win32_Foundation",
    "Win32_System_Com",
    "Win32_UI_Accessibility",
];

const BANNED_PREFIXES: &[&str] = &[
    "Win32_Networking",
    "Win32_Web",
    "Networking",
    "Web",
    "Win32_System_RemoteDesktop",
];

/// Feature names listed in the `features = [ ... ]` array of the dependency `name`.
fn features_of(name: &str) -> Vec<String> {
    let start = MANIFEST
        .lines()
        .position(|l| l.trim_start().starts_with(&format!("{name} = {{")))
        .unwrap_or_else(|| panic!("dependency {name} not found"));
    let mut out = Vec::new();
    for line in MANIFEST.lines().skip(start) {
        let code = line.split('#').next().unwrap_or("");
        for part in code.split('"').skip(1).step_by(2) {
            out.push(part.to_owned());
        }
        if code.contains(']') {
            break;
        }
    }
    out
}

#[test]
fn tinh_nang_windows_sys_nam_trong_danh_sach_cho_phep() {
    let features = features_of("windows-sys");
    assert!(!features.is_empty());
    for f in &features {
        assert!(
            ALLOWED_WINDOWS_SYS.contains(&f.as_str()),
            "windows-sys feature {f} is not allowed"
        );
    }
}

#[test]
fn tinh_nang_windows_nam_trong_danh_sach_cho_phep() {
    let features = features_of("windows");
    assert!(!features.is_empty());
    for f in &features {
        assert!(
            ALLOWED_WINDOWS.contains(&f.as_str()),
            "windows feature {f} is not allowed"
        );
    }
}

#[test]
fn khong_co_tinh_nang_mang_nao_trong_danh_sach_cho_phep() {
    for f in ALLOWED_WINDOWS_SYS.iter().chain(ALLOWED_WINDOWS) {
        assert!(!BANNED_PREFIXES.iter().any(|p| f.starts_with(p)), "{f}");
    }
}

#[test]
fn chi_lop_win32_phu_thuoc_crate_ho_windows() {
    let target_section = MANIFEST
        .find("[target.'cfg(windows)'.dependencies]")
        .expect("Windows-only section");
    for name in ["windows-sys = {", "windows = {"] {
        let at = MANIFEST.find(name).expect("dependency present");
        assert!(
            at > target_section,
            "{name} must be a Windows-only dependency"
        );
    }
    let dev = MANIFEST.find("[dev-dependencies]").expect("dev section");
    assert!(MANIFEST.find("windows = {").expect("present") < dev);
}
