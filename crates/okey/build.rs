//! Embeds the application manifest with the MSVC linker (standard controls version 6,
//! per-monitor DPI, no elevation), the logo and
//! the version information.
#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_macros,
    clippy::disallowed_types,
    clippy::expect_used,
    reason = "a build script talks to Cargo through the environment, its output and files; it stops the build when something is missing"
)]

use std::path::PathBuf;

#[path = "build/resources.rs"]
mod resources;

fn main() {
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=okey.ico");
    println!("cargo:rerun-if-changed=build/resources.rs");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    let variable = |name| std::env::var(name).expect("set by Cargo");
    let dir = variable("CARGO_MANIFEST_DIR");
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bins=/MANIFESTUAC:NO");
    // DLLs are loaded from System32 only, never from the folder of okey.exe: a portable
    // copy may lie next to anything (0x800: LOAD_LIBRARY_SEARCH_SYSTEM32).
    println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{dir}\\app.manifest");

    let logo = std::fs::read("okey.ico").expect("the logo");
    let number = |name| variable(name).parse().expect("a number");
    let version = [
        number("CARGO_PKG_VERSION_MAJOR"),
        number("CARGO_PKG_VERSION_MINOR"),
        number("CARGO_PKG_VERSION_PATCH"),
        0,
    ];
    let names = resources::Names {
        description: "OKey - Bộ gõ tiếng Việt",
        internal: "okey",
        file: "okey.exe",
    };
    let text = variable("CARGO_PKG_VERSION");
    let file =
        resources::resource_file(Some(&logo), version, &text, names).expect("a complete .ico file");
    let path = PathBuf::from(variable("OUT_DIR")).join("okey.res");
    std::fs::write(&path, file).expect("the resource file");
    println!("cargo:rustc-link-arg-bins={}", path.display());
}
