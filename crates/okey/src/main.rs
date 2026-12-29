//! `okey.exe`: puts the Units together and runs them. No behaviour of its own: the window, the tray
//! and the settings are in `desktop-shell`, typing is in `windows-input-integration`.

#![forbid(unsafe_code)]
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
fn main() {
    use std::hash::{BuildHasher, Hasher};

    use ads_licensing::application::service::AdsLicensing;
    use ads_licensing::domain::catalog::AdCatalog;
    use desktop_shell::infrastructure::win32::{Product, run};

    // Random per run and unrelated to the machine or the user.
    let rotation = std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish();
    let ads = AdsLicensing::with_product_data(rotation)
        .unwrap_or_else(|_| AdsLicensing::new(AdCatalog::empty(), rotation));
    run(Product {
        version: env!("CARGO_PKG_VERSION"),
        ads,
        start_input: windows_input_integration::infrastructure::win32::start,
    });
}

#[cfg(not(windows))]
fn main() {
    // OKey runs on Windows; the other crates of the workspace are tested on every system.
}
