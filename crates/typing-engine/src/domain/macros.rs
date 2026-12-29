//! `MacroTable` aggregate: an immutable, versioned snapshot of macro entries.
//!
//! Shared between threads by reference counting and swapped into a session between two
//! keys. Lookup is a hash lookup at the word boundary
//! only. Built by `MacroTableFactory` (application layer).

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

/// Version of a macro table; increases each time the table is rebuilt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct TableVersion(pub u64);

impl TableVersion {
    /// The next version (saturating).
    pub fn next(self) -> Self {
        Self(self.0.saturating_add(1))
    }
}

/// Immutable macro table: normalized key (NFC, lowercase) → expansion (NFC).
#[derive(Clone)]
pub struct MacroTable {
    version: TableVersion,
    entries: HashMap<Box<str>, Arc<str>>,
}

impl MacroTable {
    /// An empty table at version 0.
    pub fn empty() -> Self {
        Self {
            version: TableVersion::default(),
            entries: HashMap::new(),
        }
    }

    /// Builds a table from already-validated entries (used by the factory).
    pub(crate) fn from_entries(
        version: TableVersion,
        entries: HashMap<Box<str>, Arc<str>>,
    ) -> Self {
        Self { version, entries }
    }

    /// Version of this snapshot.
    pub fn version(&self) -> TableVersion {
        self.version
    }

    /// Number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the table has no entry.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Expansion for a normalized key.
    pub(crate) fn lookup(&self, key: &str) -> Option<&Arc<str>> {
        self.entries.get(key)
    }
}

impl Default for MacroTable {
    fn default() -> Self {
        Self::empty()
    }
}

impl fmt::Debug for MacroTable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MacroTable")
            .field("version", &self.version)
            .field("entries", &self.entries.len())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_table_has_version_zero() {
        let t = MacroTable::default();
        assert_eq!(t.version(), TableVersion(0));
        assert!(t.is_empty());
        assert_eq!(t.len(), 0);
    }

    #[test]
    fn version_next_saturates() {
        assert_eq!(TableVersion(1).next(), TableVersion(2));
        assert_eq!(TableVersion(u64::MAX).next(), TableVersion(u64::MAX));
    }

    #[test]
    fn lookup_and_debug_without_content() {
        let mut map = HashMap::new();
        map.insert(Box::from("vn"), Arc::from("Việt Nam"));
        let t = MacroTable::from_entries(TableVersion(3), map);
        assert_eq!(t.lookup("vn").map(|s| &**s), Some("Việt Nam"));
        assert!(t.lookup("x").is_none());
        let printed = format!("{t:?}");
        assert!(printed.contains("entries: 1") && !printed.contains("Việt"));
    }
}
