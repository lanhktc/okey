//! Gives `okey-net.exe` a name and a version people can see, and keeps it from loading
//! libraries from the folder it lies in, like `okey.exe`.
#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_macros,
    clippy::disallowed_types,
    clippy::expect_used,
    reason = "a build script talks to Cargo through the environment, its output and files"
)]

use std::path::PathBuf;

#[path = "../okey/build/resources.rs"]
mod resources;

fn main() {
    println!("cargo:rerun-if-changed=../okey/build/resources.rs");
    println!("cargo:rerun-if-changed=../okey/app.manifest");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    let variable = |name| std::env::var(name).expect("set by Cargo");
    let dir = variable("CARGO_MANIFEST_DIR");
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bins=/MANIFESTUAC:NO");
    println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{dir}\\..\\okey\\app.manifest");
    let number = |name| variable(name).parse().expect("a number");
    let version = [
        number("CARGO_PKG_VERSION_MAJOR"),
        number("CARGO_PKG_VERSION_MINOR"),
        number("CARGO_PKG_VERSION_PATCH"),
        0,
    ];
    let names = resources::Names {
        description: "OKey - Kiểm tra và tải cập nhật",
        internal: "okey-net",
        file: "okey-net.exe",
    };
    let text = variable("CARGO_PKG_VERSION");
    let file = resources::resource_file(None, version, &text, names).expect("a resource file");
    let path = PathBuf::from(variable("OUT_DIR")).join("okey-net.res");
    std::fs::write(&path, file).expect("the resource file");
    println!("cargo:rustc-link-arg-bins={}", path.display());
}
