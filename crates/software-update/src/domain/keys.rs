//! The keys OKey trusts. They are part of the program and change only with a version that was
//! signed with one of them. The secret halves are never in this project.

use std::collections::BTreeSet;

/// Whether a key still counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyState {
    /// Signatures with it are accepted.
    Active,
    /// It was lost or stolen: never accepted again.
    Revoked,
}

/// A public key in the text form of `minisign`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustedKey {
    /// The key.
    pub public: String,
    /// Whether it counts.
    pub state: KeyState,
}

/// Every key OKey knows.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TrustedKeySet(Vec<TrustedKey>);

/// Keys of the product: text form and whether it counts. Empty until the owner of the project
/// has made both keys on their own computer; OKey does not connect until then.
const PRODUCT: &[(&str, KeyState)] = &[];

impl TrustedKeySet {
    /// These keys.
    pub fn new(keys: Vec<TrustedKey>) -> Self {
        Self(keys)
    }

    /// The keys of the product.
    pub fn product() -> Self {
        let key = |(public, state): &(&str, KeyState)| TrustedKey {
            public: (*public).to_owned(),
            state: *state,
        };
        Self(PRODUCT.iter().map(key).collect())
    }

    /// The keys.
    pub fn keys(&self) -> &[TrustedKey] {
        &self.0
    }

    /// Different keys that count; one written down twice is still one.
    pub fn active(&self) -> usize {
        let counts = |k: &&TrustedKey| k.state == KeyState::Active;
        let keys = self.0.iter().filter(counts).map(|k| k.public.as_str());
        keys.collect::<BTreeSet<_>>().len()
    }
}
