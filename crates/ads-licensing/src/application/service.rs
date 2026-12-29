//! `AdsLicensing`: the use case desktop-shell calls (logical design §5–§6).
//!
//! Since modification 20261218-1453 the service only picks sponsor content for a window: there
//! is no license, no store port, no state and no event (D6, D7).

use std::fmt;

use super::errors::ProductDataError;
use crate::domain::ad::AdDecision;
use crate::domain::catalog::AdCatalog;
use crate::domain::placement::{Language, Placement};
use crate::domain::selector::AdSelector;
use crate::infrastructure::product_catalog;

/// Sponsor content of one running OKey (one instance per process). The name is kept as the
/// stable id of the Unit even though licensing was removed.
pub struct AdsLicensing {
    catalog: AdCatalog,
    selector: AdSelector,
}

impl AdsLicensing {
    /// Creates the service over `catalog`; `rotation_seed` (random per run, supplied by the
    /// caller — the crate never reads a clock or the OS) picks the first item of each rotation.
    #[must_use]
    pub fn new(catalog: AdCatalog, rotation_seed: u64) -> Self {
        Self {
            catalog,
            selector: AdSelector::new(rotation_seed),
        }
    }

    /// Creates the service over the constant product catalog of this release.
    ///
    /// # Errors
    ///
    /// [`ProductDataError`] when the product catalog is invalid (the build-gate tests prevent
    /// shipping such a build).
    pub fn with_product_data(rotation_seed: u64) -> Result<Self, ProductDataError> {
        Ok(Self::new(
            product_catalog::product_catalog()?,
            rotation_seed,
        ))
    }

    /// A window at `placement` opens: which sponsor item, if any, does its slot show?
    pub fn decide(&mut self, placement: Placement, language: Language) -> AdDecision {
        self.selector.decide(placement, language, &self.catalog)
    }
}

impl fmt::Debug for AdsLicensing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AdsLicensing")
            .field("items", &self.catalog.items().len())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_shows_only_the_item_count() {
        let ads = AdsLicensing::new(AdCatalog::empty(), 3);
        assert_eq!(format!("{ads:?}"), "AdsLicensing { items: 0, .. }");
    }

    #[test]
    fn product_data_builds_and_an_empty_catalog_shows_nothing() {
        let mut ads = AdsLicensing::with_product_data(0).unwrap();
        if product_catalog::PRODUCT_AD_ITEMS.is_empty() {
            assert_eq!(
                ads.decide(Placement::Widget, Language::English),
                AdDecision::NoAd
            );
        }
    }
}
