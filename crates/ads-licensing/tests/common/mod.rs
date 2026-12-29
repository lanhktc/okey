//! Test support shared by the Feature-Tests and property tests.
//!
//! A sample catalog on reserved test domains (RFC 2606 / 6761) with minimal synthetic PNG
//! headers — no real domain, link or image.

#![allow(dead_code, reason = "each test binary uses a different subset")]
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "test support: a broken expectation must abort the test"
)]

use ads_licensing::{AdCatalog, AdItem, AdsLicensing, Placement};

/// Reserved test domain of the sample catalog.
pub const SAMPLE_DOMAINS: &[&str] = &["ads.example.com"];

/// A synthetic PNG: signature + IHDR header with the given size, padded to `total` bytes.
pub fn png(width: u32, height: u32, total: usize) -> &'static [u8] {
    let mut v = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    v.extend_from_slice(&13_u32.to_be_bytes());
    v.extend_from_slice(b"IHDR");
    v.extend_from_slice(&width.to_be_bytes());
    v.extend_from_slice(&height.to_be_bytes());
    v.resize(total.max(v.len()), 0);
    Vec::leak(v)
}

/// A sample sponsor item (test only).
pub fn sample_ad(id: &'static str, placements: &'static [Placement]) -> AdItem {
    AdItem {
        id,
        text_vi: Box::leak(format!("Nhà tài trợ mẫu {id}").into_boxed_str()),
        text_en: Box::leak(format!("Sample sponsor {id}").into_boxed_str()),
        alt_vi: Box::leak(format!("Ảnh minh hoạ {id}").into_boxed_str()),
        alt_en: Box::leak(format!("Illustration {id}").into_boxed_str()),
        link: Box::leak(format!("https://ads.example.com/r/{id}").into_boxed_str()),
        image_png: png(320, 64, 2_048),
        placements,
    }
}

/// Sample catalog: three items for the widget and settings, one of them also for the about
/// window; none for utility windows.
pub fn sample_catalog() -> AdCatalog {
    let items = vec![
        sample_ad(
            "mau-1",
            &[
                Placement::Widget,
                Placement::SettingsWindow,
                Placement::AboutWindow,
            ],
        ),
        sample_ad("mau-2", &[Placement::Widget, Placement::SettingsWindow]),
        sample_ad("mau-3", &[Placement::Widget, Placement::SettingsWindow]),
    ];
    AdCatalog::new(Vec::leak(items), SAMPLE_DOMAINS).unwrap()
}

/// Service under test with the sample catalog and a rotation seed.
pub fn service(seed: u64) -> AdsLicensing {
    AdsLicensing::new(sample_catalog(), seed)
}
