//! Application errors.

use crate::domain::catalog::CatalogError;

/// The constant product data of this build is invalid (caught by the build-gate tests).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ProductDataError {
    /// Invalid sponsor catalog or published domains.
    #[error("invalid product sponsor catalog: {0}")]
    Catalog(#[from] CatalogError),
}
