//! Gate the Windows API features of the two
//! crates that make up the visible part of OKey stay inside the allow-list — `cargo-deny`
//! cannot see features.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::disallowed_methods,
    reason = "tests; reads the sources of the workspace"
)]

const DESKTOP_SHELL: &str = include_str!("../Cargo.toml");
const OKEY: &str = include_str!("../../okey/Cargo.toml");

const ALLOWED: &[&str] = &[
    "Win32_Foundation",
    "Win32_Graphics_Dwm",
    "Win32_Graphics_Gdi",
    "Win32_Security",
    "Win32_Storage_FileSystem",
    "Win32_System_Com",
    "Win32_System_DataExchange",
    "Win32_System_Diagnostics_Debug",
    "Win32_System_Diagnostics_ToolHelp",
    "Win32_System_Kernel",
    "Win32_System_LibraryLoader",
    "Win32_System_Memory",
    "Win32_System_Registry",
    "Win32_System_SystemInformation",
    "Win32_System_Threading",
    "Win32_System_Time",
    "Win32_UI_Accessibility",
    "Win32_UI_Controls",
    "Win32_UI_Controls_Dialogs",
    "Win32_UI_HiDpi",
    "Win32_UI_Input_Ime",
    "Win32_UI_Input_KeyboardAndMouse",
    "Win32_UI_Shell",
    "Win32_UI_WindowsAndMessaging",
];

/// The `windows` crate, for COM only: drag and drop, and reading `.lnk` files.
const ALLOWED_COM: &[&str] = &[
    "Win32_Foundation",
    "Win32_Graphics_Gdi",
    "Win32_Storage_FileSystem",
    "Win32_System_Com",
    "Win32_System_Com_StructuredStorage",
    "Win32_System_Ole",
    "Win32_System_SystemServices",
    "Win32_UI_Shell",
    // Only structures: the filter of the dialog that chooses shortcuts.
    "Win32_UI_Shell_Common",
];

const BANNED_PREFIXES: &[&str] = &[
    "Win32_Networking",
    "Win32_Web",
    "Networking",
    "Web",
    "Win32_System_RemoteDesktop",
];

/// The manifest without comments.
fn code(manifest: &str) -> String {
    manifest
        .lines()
        .map(|l| l.split('#').next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Names of the dependencies declared in the `[…dependencies]` sections.
fn dependencies(manifest: &str) -> Vec<String> {
    let mut inside = false;
    let mut out = Vec::new();
    for line in code(manifest).lines() {
        if line.starts_with('[') {
            inside = line.contains("dependencies]");
        } else if inside && !line.starts_with([' ', ']']) {
            let name = line.split(['.', '=', ' ']).next().unwrap_or("").trim();
            if !name.is_empty() {
                out.push(name.to_owned());
            }
        }
    }
    out
}

/// Features of a dependency, in the order of the manifest.
fn features(name: &str) -> Vec<String> {
    let manifest = code(DESKTOP_SHELL);
    let start = manifest.find(&format!("\n{name} = {{")).unwrap();
    let list = manifest.get(start..).unwrap();
    let list = list.get(..list.find(']').unwrap()).unwrap();
    list.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

#[test]
fn tinh_nang_windows_cua_desktop_shell_nam_trong_danh_sach_cho_phep() {
    assert_eq!(features("windows-sys"), ALLOWED, "same list, same order");
    assert_eq!(features("windows"), ALLOWED_COM, "same list, same order");
    for f in ALLOWED.iter().chain(ALLOWED_COM) {
        assert!(!BANNED_PREFIXES.iter().any(|p| f.starts_with(p)), "{f}");
    }
}

#[test]
fn hai_crate_moi_chi_phu_thuoc_nhung_gi_adr_cho_phep() {
    assert_eq!(
        dependencies(DESKTOP_SHELL),
        [
            "typing-engine",
            "windows-input-integration",
            "ads-licensing",
            "privacy-permissions",
            "software-update",
            "text-tools",
            "lunar-calendar",
            "thiserror",
            "toml",
            "windows-sys",
            "windows",
            "windows-core",
            // For tests only.
            "proptest",
            "minisign",
            "sha2",
        ]
    );
    assert_eq!(
        dependencies(OKEY),
        [
            "desktop-shell",
            "ads-licensing",
            "windows-input-integration"
        ],
        "the executable calls Windows only through the Units"
    );
}

#[test]
fn chi_lop_win32_phu_thuoc_windows() {
    let windows_only = DESKTOP_SHELL
        .find("[target.'cfg(windows)'.dependencies]")
        .unwrap();
    assert!(DESKTOP_SHELL.find("windows-sys = {").unwrap() > windows_only);
}

#[test]
fn workspace_khong_bat_them_tinh_nang_windows_nao() {
    // Features set in the workspace would be added to the lists above without being seen.
    const WORKSPACE: &str = include_str!("../../../Cargo.toml");
    for line in code(WORKSPACE).lines() {
        if line.starts_with("windows") {
            assert!(!line.contains("features"), "{line}");
        }
    }
}

/// Every source file below a folder.
fn sources(folder: &std::path::Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            out.extend(sources(&path));
        } else if path.extension().is_some_and(|e| e == "rs") {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            out.push((name, std::fs::read_to_string(&path).unwrap()));
        }
    }
    out
}

#[test]
fn chi_mot_file_trong_ca_chuong_trinh_ghi_registry() {
    const WRITES: [&str; 12] = [
        "RegSet",
        "RegCreateKey",
        "RegDelete",
        "RegRenameKey",
        "RegRestoreKey",
        "RegReplaceKey",
        "RegLoadKey",
        "SHSetValue",
        "SHDeleteKey",
        "SHDeleteValue",
        "SHRegSet",
        "SHRegWrite",
    ];
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = 0;
    for entry in std::fs::read_dir(crates).unwrap() {
        for (name, source) in sources(&entry.unwrap().path().join("src")) {
            files += 1;
            // Tests write below a key of their own.
            if ["startup.rs", "startup_tests.rs"].contains(&name.as_str()) {
                continue;
            }
            let found = WRITES.iter().find(|w| source.contains(**w));
            assert!(found.is_none(), "{name}: {found:?}");
        }
    }
    assert!(files > 80, "looked at {files} files");
}

#[test]
fn viec_dau_tien_cua_okey_la_chan_windows_luu_bo_nho() {
    let source = include_str!("../src/infrastructure/win32/mod.rs");
    let run = source
        .split("pub fn run(product: Product) {")
        .nth(1)
        .unwrap();
    let mut code = run.lines().map(str::trim);
    let first = code.find(|l| !l.is_empty() && !l.starts_with("//"));
    assert_eq!(first, Some("quiet_crash::keep_memory_private();"));
    // Then no failure prints its message, which may quote what is typed. Notes are written by
    // the one running copy only: not by a helper, not by a copy that leaves at once.
    let steps = [
        "crash_note::be_silent();",
        "opener::helper()",
        "decide_start(",
        "crash_note::note_failures(",
        "run_host(",
    ];
    let places = steps.map(|step| {
        assert_eq!(run.matches(step).count(), 1, "{step}");
        run.find(step)
    });
    assert!(places.is_sorted(), "{places:?}");
}
