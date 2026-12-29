//! `MacroTableFactory`: builds an immutable macro table from raw entries and reports
//! rejected and duplicate entries without choosing for the user.

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use crate::application::errors::MacroRejection;
use crate::domain::macros::{MacroTable, TableVersion};
use crate::domain::normalize::compose_vietnamese;
use crate::domain::word::MAX_WORD_LEN;
use crate::infrastructure::vietnamese::VIETNAMESE;

/// A macro entry as stored by desktop-shell.
#[derive(Clone, PartialEq, Eq)]
pub struct RawMacroEntry {
    /// Key (từ khoá).
    pub key: String,
    /// Expansion (nội dung).
    pub expansion: String,
}

impl RawMacroEntry {
    /// Convenience constructor.
    pub fn new(key: impl Into<String>, expansion: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            expansion: expansion.into(),
        }
    }
}

impl fmt::Debug for RawMacroEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RawMacroEntry")
            .field("key_len", &self.key.chars().count())
            .field("expansion_len", &self.expansion.chars().count())
            .finish()
    }
}

/// An entry that was not accepted, by its index in the input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RejectedEntry {
    /// Index in the input list.
    pub index: usize,
    /// Why it was rejected.
    pub reason: MacroRejection,
}

/// Entries sharing the same normalized key; none of them is put in the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplicateKey {
    /// Indices in the input list, ascending.
    pub indices: Vec<usize>,
}

/// Report of a table build.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MacroBuildReport {
    /// Entries received.
    pub received: usize,
    /// Entries put in the table.
    pub accepted: usize,
    /// Entries rejected as invalid.
    pub rejected: Vec<RejectedEntry>,
    /// Groups of entries with the same key (left out; the user must choose).
    pub duplicates: Vec<DuplicateKey>,
}

/// Builds macro tables.
#[derive(Debug, Clone, Copy, Default)]
pub struct MacroTableFactory;

impl MacroTableFactory {
    /// Validates and normalizes `entries` (NFC; keys case-insensitive) into a table whose
    /// version is `previous.next()`.
    pub fn build(
        entries: &[RawMacroEntry],
        previous: TableVersion,
    ) -> (MacroTable, MacroBuildReport) {
        let mut report = MacroBuildReport {
            received: entries.len(),
            ..MacroBuildReport::default()
        };
        let mut by_key: HashMap<Box<str>, Vec<(usize, Arc<str>)>> = HashMap::new();
        for (index, entry) in entries.iter().enumerate() {
            match normalize(entry) {
                Ok((key, expansion)) => by_key.entry(key).or_default().push((index, expansion)),
                Err(reason) => report.rejected.push(RejectedEntry { index, reason }),
            }
        }
        let mut table = HashMap::with_capacity(by_key.len());
        for (key, mut group) in by_key {
            if group.len() > 1 {
                report.duplicates.push(DuplicateKey {
                    indices: group.iter().map(|(i, _)| *i).collect(),
                });
            } else if let Some((_, expansion)) = group.pop() {
                table.insert(key, expansion);
            }
        }
        report
            .duplicates
            .sort_by_key(|d| d.indices.first().copied());
        report.accepted = table.len();
        (MacroTable::from_entries(previous.next(), table), report)
    }
}

fn normalize(entry: &RawMacroEntry) -> Result<(Box<str>, Arc<str>), MacroRejection> {
    let key = compose_vietnamese(entry.key.trim(), &VIETNAMESE).to_lowercase();
    if key.is_empty() {
        return Err(MacroRejection::EmptyKey);
    }
    if key.chars().any(char::is_whitespace) {
        return Err(MacroRejection::KeyContainsWhitespace);
    }
    if key.chars().any(|c| VIETNAMESE.is_boundary(c)) {
        return Err(MacroRejection::KeyContainsBoundary);
    }
    if key.chars().count() > MAX_WORD_LEN {
        return Err(MacroRejection::KeyTooLong);
    }
    if entry.expansion.trim().is_empty() {
        return Err(MacroRejection::EmptyExpansion);
    }
    let expansion = compose_vietnamese(&entry.expansion, &VIETNAMESE);
    Ok((key.into_boxed_str(), Arc::from(expansion)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_next_version_with_normalized_keys() {
        let entries = [
            RawMacroEntry::new("VN", "Vie\u{0302}\u{0323}t Nam"),
            RawMacroEntry::new("đt", "điện thoại"),
        ];
        let (table, report) = MacroTableFactory::build(&entries, TableVersion(4));
        assert_eq!(table.version(), TableVersion(5));
        assert_eq!(report.received, 2);
        assert_eq!(report.accepted, 2);
        assert_eq!(table.lookup("vn").map(|s| &**s), Some("Việt Nam"));
        assert!(table.lookup("đt").is_some());
    }

    #[test]
    fn rejects_invalid_entries_with_reasons() {
        let entries = [
            RawMacroEntry::new("", "x"),
            RawMacroEntry::new("a b", "x"),
            RawMacroEntry::new("a.b", "x"),
            RawMacroEntry::new("a".repeat(MAX_WORD_LEN + 1), "x"),
            RawMacroEntry::new("ok", "  "),
        ];
        let (table, report) = MacroTableFactory::build(&entries, TableVersion(0));
        assert!(table.is_empty());
        let reasons: Vec<_> = report
            .rejected
            .iter()
            .map(|r| (r.index, r.reason))
            .collect();
        assert_eq!(
            reasons,
            vec![
                (0, MacroRejection::EmptyKey),
                (1, MacroRejection::KeyContainsWhitespace),
                (2, MacroRejection::KeyContainsBoundary),
                (3, MacroRejection::KeyTooLong),
                (4, MacroRejection::EmptyExpansion),
            ]
        );
    }

    #[test]
    fn duplicates_are_reported_and_left_out() {
        let entries = [
            RawMacroEntry::new("vn", "Việt Nam"),
            RawMacroEntry::new("VN", "Vietnam"),
            RawMacroEntry::new("hn", "Hà Nội"),
        ];
        let (table, report) = MacroTableFactory::build(&entries, TableVersion(0));
        assert_eq!(
            report.duplicates,
            vec![DuplicateKey {
                indices: vec![0, 1]
            }]
        );
        assert_eq!(report.accepted, 1);
        assert!(table.lookup("vn").is_none());
        assert!(table.lookup("hn").is_some());
    }

    #[test]
    fn debug_hides_entry_content() {
        let printed = format!("{:?}", RawMacroEntry::new("bí", "mật"));
        assert!(!printed.contains("bí") && printed.contains("key_len: 2"));
    }
}
