//! Feature-Test: bundled sponsor content, only in OKey's windows (widget, settings, about,
//! utility), always shown when the catalog has an item, rotating in memory, constant links;
//! plus the build gate on the product catalog.
//! Updated by modification 20261218-1453 (no license, widget placement).
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test support: a broken expectation must abort the test"
)]

mod common;

use ads_licensing::infrastructure::product_catalog::{PRODUCT_AD_ITEMS, product_catalog};
use ads_licensing::{
    AdCatalog, AdDecision, AdItem, AdView, AdsLicensing, CatalogError, Language,
    PUBLISHED_AD_DOMAINS, Placement, TextField,
};
use common::{SAMPLE_DOMAINS, png, sample_ad, service};

fn shown(decision: AdDecision) -> AdView {
    match decision {
        AdDecision::Show(view) => view,
        AdDecision::NoAd => panic!("expected sponsor content"),
    }
}

fn build(items: Vec<AdItem>) -> Result<AdCatalog, CatalogError> {
    AdCatalog::new(Vec::leak(items), SAMPLE_DOMAINS)
}

#[test]
fn mỗi_lần_mở_widget_hoặc_cửa_sổ_cài_đặt_nhận_đúng_một_mục_nhà_tài_trợ_từ_danh_mục() {
    let mut ads = service(7);
    for placement in [Placement::Widget, Placement::SettingsWindow] {
        let view = shown(ads.decide(placement, Language::Vietnamese));
        assert!(["mau-1", "mau-2", "mau-3"].contains(&view.id));
    }
}

#[test]
fn widget_là_một_vị_trí_hiển_thị_hợp_lệ_bên_cạnh_cài_đặt_giới_thiệu_và_tiện_ích() {
    assert_eq!(
        Placement::ALL,
        [
            Placement::Widget,
            Placement::SettingsWindow,
            Placement::AboutWindow,
            Placement::UtilityWindow,
        ]
    );
}

#[test]
fn hai_lần_mở_liên_tiếp_cùng_một_cửa_sổ_thì_nhận_hai_mục_nhà_tài_trợ_khác_nhau() {
    let mut ads = service(123);
    let ids: Vec<&str> = (0..6)
        .map(|_| shown(ads.decide(Placement::Widget, Language::English)).id)
        .collect();
    assert!(ids.windows(2).all(|pair| pair[0] != pair[1]), "{ids:?}");
    let mut first_round = ids[..3].to_vec();
    first_round.sort_unstable();
    assert_eq!(first_round, ["mau-1", "mau-2", "mau-3"]);
}

#[test]
fn nội_dung_nhà_tài_trợ_chỉ_hiện_ở_vị_trí_mà_mục_đó_được_phép() {
    let mut ads = service(0);
    for _ in 0..3 {
        assert_eq!(
            shown(ads.decide(Placement::AboutWindow, Language::English)).id,
            "mau-1"
        );
    }
    assert_eq!(
        ads.decide(Placement::UtilityWindow, Language::English),
        AdDecision::NoAd
    );
}

#[test]
fn nội_dung_nhà_tài_trợ_luôn_hiện_không_có_trạng_thái_nào_tắt_được() {
    let mut ads = service(99);
    for _ in 0..200 {
        for placement in [
            Placement::Widget,
            Placement::SettingsWindow,
            Placement::AboutWindow,
        ] {
            assert!(matches!(
                ads.decide(placement, Language::Vietnamese),
                AdDecision::Show(_)
            ));
        }
    }
}

#[test]
fn danh_mục_rỗng_thì_không_vị_trí_nào_có_ô_nhà_tài_trợ() {
    let mut ads = AdsLicensing::new(AdCatalog::empty(), 1);
    for placement in Placement::ALL {
        assert_eq!(
            ads.decide(placement, Language::Vietnamese),
            AdDecision::NoAd
        );
    }
}

#[test]
fn mục_nhà_tài_trợ_trả_đúng_link_hằng_trong_danh_mục_và_chữ_theo_ngôn_ngữ_giao_diện() {
    let mut ads = service(0);
    let vi = shown(ads.decide(Placement::AboutWindow, Language::Vietnamese));
    let en = shown(ads.decide(Placement::AboutWindow, Language::English));
    assert_eq!(vi.link, "https://ads.example.com/r/mau-1");
    assert_eq!(en.link, vi.link);
    assert_eq!(
        (vi.text, vi.alt_text),
        ("Nhà tài trợ mẫu mau-1", "Ảnh minh hoạ mau-1")
    );
    assert_eq!(
        (en.text, en.alt_text),
        ("Sample sponsor mau-1", "Illustration mau-1")
    );
    assert_eq!(vi.image_png.len(), 2_048);
}

#[test]
fn danh_mục_nhà_tài_trợ_sản_phẩm_vượt_qua_gate_build() {
    let catalog = product_catalog().expect("product catalog must be valid to ship");
    assert_eq!(catalog.items().len(), PRODUCT_AD_ITEMS.len());
    AdsLicensing::with_product_data(0).expect("product data must be valid to ship");
    for item in PRODUCT_AD_ITEMS {
        assert!(
            !SAMPLE_DOMAINS.iter().any(|d| item.link.contains(d)),
            "test domain in product"
        );
    }
    // Reserved test / documentation names (RFC 2606, RFC 6761) must never ship.
    let reserved_suffixes = [".test", ".example", ".invalid", ".localhost"];
    let reserved_names = ["example.com", "example.net", "example.org"];
    for domain in PUBLISHED_AD_DOMAINS {
        let reserved = reserved_suffixes.iter().any(|s| domain.ends_with(s))
            || reserved_names
                .iter()
                .any(|n| domain == n || domain.ends_with(&format!(".{n}")));
        assert!(!reserved, "reserved domain in product: {domain}");
    }
}

#[test]
fn danh_mục_có_link_không_https_tên_miền_lạ_hoặc_tham_số_thì_bị_gate_build_từ_chối() {
    for link in [
        "http://ads.example.com/r/x",
        "https://tracker.example.org/r/x",
        "https://ads.example.com/r/x?uid=123",
        "https://ads.example.com/r/x#ref",
    ] {
        let bad = AdItem {
            link,
            ..sample_ad("x", &[Placement::SettingsWindow])
        };
        assert_eq!(
            build(vec![bad]).unwrap_err(),
            CatalogError::InvalidLink(link)
        );
    }
}

#[test]
fn danh_mục_thiếu_chữ_tiếng_anh_hoặc_mô_tả_thay_thế_thì_bị_gate_build_từ_chối() {
    let no_en = AdItem {
        text_en: "",
        ..sample_ad("x", &[Placement::SettingsWindow])
    };
    assert_eq!(
        build(vec![no_en]).unwrap_err(),
        CatalogError::InvalidText {
            id: "x",
            field: TextField::TextEn
        }
    );
    let no_alt = AdItem {
        alt_vi: "  ",
        ..sample_ad("y", &[Placement::SettingsWindow])
    };
    assert_eq!(
        build(vec![no_alt]).unwrap_err(),
        CatalogError::InvalidText {
            id: "y",
            field: TextField::AltVi
        }
    );
}

#[test]
fn danh_mục_có_ảnh_quá_cỡ_hoặc_tổng_ảnh_quá_128_kb_thì_bị_gate_build_từ_chối() {
    let heavy = AdItem {
        image_png: png(320, 64, 32 * 1024 + 1),
        ..sample_ad("x", &[Placement::SettingsWindow])
    };
    assert!(matches!(
        build(vec![heavy]).unwrap_err(),
        CatalogError::ImageTooLarge { .. }
    ));
    let huge = AdItem {
        image_png: png(640, 64, 100),
        ..sample_ad("x", &[Placement::SettingsWindow])
    };
    assert!(matches!(
        build(vec![huge]).unwrap_err(),
        CatalogError::ImageDimensions { .. }
    ));
    let ids = ["a", "b", "c", "d", "e"];
    let five = ids
        .iter()
        .map(|id| AdItem {
            image_png: png(320, 64, 30 * 1024),
            ..sample_ad(id, &[Placement::SettingsWindow])
        })
        .collect();
    assert!(matches!(
        build(five).unwrap_err(),
        CatalogError::TotalImagesTooLarge(_)
    ));
}

#[test]
fn danh_mục_có_hai_mục_trùng_mã_thì_bị_gate_build_từ_chối() {
    let dup = vec![
        sample_ad("x", &[Placement::SettingsWindow]),
        sample_ad("x", &[Placement::AboutWindow]),
    ];
    assert_eq!(build(dup).unwrap_err(), CatalogError::DuplicateId("x"));
}
