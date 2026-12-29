//! # ads-licensing
//!
//! Bundled sponsor content of OKey, as a pure-logic library. Items come from a catalog compiled
//! into the release (text, constant HTTPS link, embedded PNG); [`AdsLicensing::decide`] picks
//! the item for a OKey window ([`Placement`]: widget, settings, about, utility) and rotates in
//! memory only. Nothing is counted or stored about impressions or clicks, and no network, file,
//! clock, OS or logging API is used.
//!
//! Licensing was removed by modification 20261218-1453 (the project became open source under
//! GPL-3.0-or-later); the crate keeps its name as the stable id of the Unit.
//!
//! ```
//! use ads_licensing::{AdDecision, AdsLicensing, Language, Placement};
//!
//! let mut ads = AdsLicensing::with_product_data(0x5EED)?;
//! // This release bundles no sponsor content yet, so every window gets `NoAd`.
//! assert_eq!(ads.decide(Placement::Widget, Language::Vietnamese), AdDecision::NoAd);
//! # Ok::<(), ads_licensing::ProductDataError>(())
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod application;
pub mod domain;
pub mod infrastructure;

pub use application::errors::ProductDataError;
pub use application::service::AdsLicensing;
pub use domain::ad::{AdDecision, AdItem, AdView};
pub use domain::catalog::{AdCatalog, CatalogError, TextField};
pub use domain::placement::{Language, Placement};
pub use infrastructure::product_catalog::PUBLISHED_AD_DOMAINS;
