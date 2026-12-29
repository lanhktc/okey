//! Product sponsor catalog and published domains of this release.
//!
//! **Empty on purpose**: there is no approved sponsor content or redirect domain yet, and none
//! may be invented. An empty catalog is valid — every window gets `NoAd` (also the choice for
//! builds made from source). Fill these tables once the project
//! owner has approved content and domains; images go to `assets/` and are embedded with
//! `include_bytes!`.
//!
//! `PUBLISHED_AD_DOMAINS` is the single source of truth that `privacy-permissions` merges into
//! the published destinations of the privacy policy (decision 3).

use crate::domain::ad::AdItem;
use crate::domain::catalog::{AdCatalog, CatalogError};

/// Sponsor items bundled with this release.
pub static PRODUCT_AD_ITEMS: &[AdItem] = &[];

/// Domains the sponsor links may use (redirect server of the project owner).
pub static PUBLISHED_AD_DOMAINS: &[&str] = &[];

/// The validated product catalog.
///
/// # Errors
///
/// [`CatalogError`] when the product tables are invalid (caught by the build-gate tests).
pub fn product_catalog() -> Result<AdCatalog, CatalogError> {
    AdCatalog::new(PRODUCT_AD_ITEMS, PUBLISHED_AD_DOMAINS)
}
