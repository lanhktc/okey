//! MacroCatalog: the macros of the user, as they are edited. What makes a key valid belongs to
//! `typing-engine`; this module only adds the limits of the
//! interface. Contents never appear in `Debug` output.

use std::collections::HashSet;
use std::fmt;
use std::sync::Arc;

use typing_engine::{
    MacroBuildReport, MacroRejection, MacroTable, MacroTableFactory, RawMacroEntry, TableVersion,
};

use super::settings::is_disguising;

/// Most macros kept.
pub const MAX_MACROS: usize = 10_000;
/// Longest content, in characters.
pub const MAX_CONTENT_CHARS: usize = 2_000;
/// Room for macros.
#[derive(Debug, Clone, Copy)]
struct Limits {
    macros: usize,
    /// Bytes of all macros in the file.
    bytes: usize,
}
/// Below the 8 MB that are read back.
const LIMITS: Limits = Limits {
    macros: MAX_MACROS,
    bytes: 7 * 1024 * 1024,
};
/// Quotes, brackets, comma and line end of an entry in the file.
const ENTRY_OVERHEAD: usize = 16;

/// Why a macro was not taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MacroProblem {
    /// No key.
    NoKey,
    /// The key has a blank, punctuation or an invisible character: it would never match.
    KeyNotTypable,
    /// The key is longer than a word can be.
    KeyTooLong,
    /// No content.
    NoContent,
    /// The content has a line end, a tab or another control character.
    SeveralLines,
    /// The content is too long.
    ContentTooLong,
    /// There is no room for more.
    Full,
}

/// One macro: what is typed, and what replaces it.
#[derive(Clone, PartialEq, Eq)]
pub struct MacroEntry {
    key: String,
    content: String,
}

impl fmt::Debug for MacroEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MacroEntry").finish_non_exhaustive()
    }
}

impl MacroEntry {
    /// A macro the engine will accept.
    ///
    /// # Errors
    ///
    /// The first [`MacroProblem`].
    pub fn new(key: &str, content: &str) -> Result<Self, MacroProblem> {
        let entry = Self::unchecked(key, content)?;
        let (_, report) = build(&[entry.raw()], TableVersion::default());
        match report.rejected.first().map(|r| r.reason) {
            None => Ok(entry),
            Some(MacroRejection::EmptyKey) => Err(MacroProblem::NoKey),
            Some(MacroRejection::KeyTooLong) => Err(MacroProblem::KeyTooLong),
            Some(MacroRejection::EmptyExpansion) => Err(MacroProblem::NoContent),
            Some(MacroRejection::KeyContainsWhitespace | MacroRejection::KeyContainsBoundary) => {
                Err(MacroProblem::KeyNotTypable)
            }
        }
    }

    /// Checks the limits of the interface; the engine has not been asked yet
    /// ([`Self::only_valid`]).
    pub(super) fn unchecked(key: &str, content: &str) -> Result<Self, MacroProblem> {
        let key = key.trim();
        if key.contains(is_disguising) {
            return Err(MacroProblem::KeyNotTypable);
        }
        // Line and paragraph separator are no control characters, but end a line too.
        if content.contains(|c: char| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}')) {
            return Err(MacroProblem::SeveralLines);
        }
        if content
            .chars()
            .all(|c| c.is_whitespace() || is_disguising(c))
        {
            return Err(MacroProblem::NoContent);
        }
        if content.chars().count() > MAX_CONTENT_CHARS {
            return Err(MacroProblem::ContentTooLong);
        }
        Ok(Self {
            key: key.to_owned(),
            content: content.to_owned(),
        })
    }

    /// Those the engine accepts: asks once for all of them.
    pub(super) fn only_valid(entries: Vec<Self>) -> Vec<Self> {
        let raw: Vec<_> = entries.iter().map(Self::raw).collect();
        let (_, report) = build(&raw, TableVersion::default());
        let refused: HashSet<_> = report.rejected.iter().map(|r| r.index).collect();
        let entries = entries.into_iter().enumerate();
        let good = entries.filter(|(i, _)| !refused.contains(i));
        good.map(|(_, e)| e).collect()
    }

    /// What is typed.
    pub fn key(&self) -> &str {
        &self.key
    }

    /// What replaces it.
    pub fn content(&self) -> &str {
        &self.content
    }

    /// Room the entry takes in the file at most: quotes and backslashes are doubled there.
    fn cost(&self) -> usize {
        let escaped = |s: &str| s.len() + s.matches(['"', '\\']).count();
        escaped(&self.key) + escaped(&self.content) + ENTRY_OVERHEAD
    }

    fn raw(&self) -> RawMacroEntry {
        RawMacroEntry::new(self.key.as_str(), self.content.as_str())
    }
}

fn build(entries: &[RawMacroEntry], previous: TableVersion) -> (MacroTable, MacroBuildReport) {
    MacroTableFactory::build(entries, previous)
}

/// What to do with macros of a file whose key exists already.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Duplicates {
    /// Keep the macro there is.
    Keep,
    /// Take the one of the file.
    Replace,
}

/// What an import would do (MacroImportSession, state `previewed`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ImportPlan {
    new: Vec<MacroEntry>,
    same_key: Vec<MacroEntry>,
    /// Macros that exist exactly like this.
    pub unchanged: usize,
    /// Macros left out: the key was in the file before.
    pub repeated: usize,
    /// Macros left out: there is no room for them.
    pub no_room: usize,
}

impl ImportPlan {
    /// Number of new macros.
    pub fn new_count(&self) -> usize {
        self.new.len()
    }

    /// The new macros.
    pub fn new_entries(&self) -> &[MacroEntry] {
        &self.new
    }

    /// Whether there is anything to take over.
    pub fn is_empty(&self) -> bool {
        self.new.is_empty() && self.same_key.is_empty()
    }

    /// Number of macros with a key that exists, but other content.
    pub fn same_key_count(&self) -> usize {
        self.same_key.len()
    }
}

/// The macros of the user, sorted by key; no key twice.
#[derive(Debug, Clone, Default)]
pub struct MacroCatalog {
    entries: Vec<MacroEntry>,
    table: Arc<MacroTable>,
}

impl PartialEq for MacroCatalog {
    fn eq(&self, other: &Self) -> bool {
        self.entries == other.entries
    }
}

impl Eq for MacroCatalog {}

impl MacroCatalog {
    /// A catalog of keys and contents from the file of OKey; of several with one key the
    /// first counts. Also tells how many were left out.
    ///
    /// WHY not one by one: the engine looks at every letter, and a list as OKey wrote it needs
    /// that only once (5,000 macros: 15 ms instead of 48).
    pub fn from_file<'a>(pairs: impl IntoIterator<Item = (&'a str, &'a str)>) -> (Self, usize) {
        let mut received = 0;
        let checked = pairs.into_iter().inspect(|_| received += 1);
        let entries: Vec<_> = checked
            .filter_map(|(key, content)| MacroEntry::unchecked(key, content).ok())
            .collect();
        let raw: Vec<_> = entries.iter().map(MacroEntry::raw).collect();
        let (table, report) = build(&raw, TableVersion::default());
        let clean = report.rejected.is_empty() && report.duplicates.is_empty();
        let sorted = entries.is_sorted_by_key(|e| e.key.to_lowercase());
        let catalog = if clean && sorted && fits(&entries, LIMITS) {
            Self {
                entries,
                table: Arc::new(table),
            }
        } else {
            let empty = Self::default();
            let plan = empty.plan_import(MacroEntry::only_valid(entries));
            empty.import(&plan, Duplicates::Keep)
        };
        let left_out = received - catalog.entries.len();
        (catalog, left_out)
    }

    /// The next version with these macros, which have different keys.
    fn next(&self, mut entries: Vec<MacroEntry>) -> Self {
        entries.sort_by_cached_key(|e| e.key.to_lowercase());
        let raw: Vec<_> = entries.iter().map(MacroEntry::raw).collect();
        let (table, _nothing_refused) = build(&raw, self.table.version());
        Self {
            entries,
            table: Arc::new(table),
        }
    }

    /// The macros, sorted by key.
    pub fn entries(&self) -> &[MacroEntry] {
        &self.entries
    }

    /// Snapshot for the typing engine; every change makes a new one.
    pub fn table(&self) -> Arc<MacroTable> {
        Arc::clone(&self.table)
    }

    /// The macro the engine would use for this key.
    pub fn find(&self, key: &MacroEntry) -> Option<&MacroEntry> {
        self.entries.get(self.place_of(key)?)
    }

    fn place_of(&self, entry: &MacroEntry) -> Option<usize> {
        let mut raw: Vec<_> = self.entries.iter().map(MacroEntry::raw).collect();
        raw.push(entry.raw());
        let (_, report) = build(&raw, TableVersion::default());
        report.duplicates.first()?.indices.first().copied()
    }

    /// With this macro, in place of the one with the same key.
    ///
    /// # Errors
    ///
    /// [`MacroProblem::Full`].
    pub fn with(&self, entry: MacroEntry) -> Result<Self, MacroProblem> {
        let mut entries = self.entries.clone();
        if let Some(at) = self.place_of(&entry) {
            entries.remove(at);
        }
        entries.push(entry);
        if fits(&entries, LIMITS) {
            Ok(self.next(entries))
        } else {
            Err(MacroProblem::Full)
        }
    }

    /// Without the macro of this key.
    pub fn without(&self, entry: &MacroEntry) -> Self {
        let mut entries = self.entries.clone();
        if let Some(at) = self.place_of(entry) {
            entries.remove(at);
        }
        self.next(entries)
    }

    /// Macros whose key or content contains `text`, whatever the case; all when it is empty.
    pub fn search(&self, text: &str) -> impl Iterator<Item = &MacroEntry> {
        let wanted = text.trim().to_lowercase();
        self.entries.iter().filter(move |e| {
            wanted.is_empty()
                || e.key.to_lowercase().contains(&wanted)
                || e.content.to_lowercase().contains(&wanted)
        })
    }

    /// Compares the macros of a file with the catalog; changes nothing.
    pub fn plan_import(&self, file: Vec<MacroEntry>) -> ImportPlan {
        self.plan_within(file, LIMITS)
    }

    fn plan_within(&self, file: Vec<MacroEntry>, limits: Limits) -> ImportPlan {
        let mine = self.entries.len();
        let all = self.entries.iter().chain(&file).map(MacroEntry::raw);
        let (_, report) = build(&all.collect::<Vec<_>>(), TableVersion::default());
        // For each macro of the file: the first one with its key, if that is another one.
        let mut first_with_key = vec![None; file.len()];
        for group in &report.duplicates {
            let first = group.indices.first().copied();
            for at in group.indices.iter().skip(1) {
                let slot = at.checked_sub(mine);
                if let Some(slot) = slot.and_then(|i| first_with_key.get_mut(i)) {
                    *slot = first;
                }
            }
        }
        let mut plan = ImportPlan::default();
        let mut asked = HashSet::new();
        for (entry, first) in file.into_iter().zip(first_with_key) {
            match first {
                None => plan.new.push(entry),
                // In the file before.
                Some(first) if first >= mine || !asked.insert(first) => plan.repeated += 1,
                Some(first)
                    if self
                        .entries
                        .get(first)
                        .is_some_and(|e| e.content == entry.content) =>
                {
                    plan.unchanged += 1;
                }
                Some(_) => plan.same_key.push(entry),
            }
        }
        // Room is counted as if the old contents stayed: the answer about them comes later.
        let mut room = limits
            .bytes
            .saturating_sub(self.entries.iter().map(MacroEntry::cost).sum());
        let mut places = limits.macros.saturating_sub(mine);
        let mut take = |entry: &MacroEntry| {
            let fits = entry.cost() <= room;
            room -= if fits { entry.cost() } else { 0 };
            fits
        };
        let wanted = plan.new.len() + plan.same_key.len();
        plan.same_key.retain(&mut take);
        plan.new.retain(|e| {
            let fits = places > 0 && take(e);
            places -= usize::from(fits);
            fits
        });
        plan.no_room = wanted - plan.new.len() - plan.same_key.len();
        plan
    }

    /// With the macros of the plan, all at once.
    pub fn import(&self, plan: &ImportPlan, duplicates: Duplicates) -> Self {
        let mut entries = self.entries.clone();
        if duplicates == Duplicates::Replace {
            let all = self.entries.iter().chain(&plan.same_key);
            let raw: Vec<_> = all.map(MacroEntry::raw).collect();
            let (_, report) = build(&raw, TableVersion::default());
            for group in &report.duplicates {
                if let [old, new] = group.indices.as_slice()
                    && let Some(slot) = entries.get_mut(*old)
                    && let Some(entry) = plan.same_key.get(new - self.entries.len())
                {
                    *slot = entry.clone();
                }
            }
        }
        entries.extend(plan.new.iter().cloned());
        self.next(entries)
    }
}

fn fits(entries: &[MacroEntry], limits: Limits) -> bool {
    let bytes: usize = entries.iter().map(MacroEntry::cost).sum();
    entries.len() <= limits.macros && bytes <= limits.bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(key: &str, content: &str) -> MacroEntry {
        MacroEntry::new(key, content).unwrap()
    }

    fn keys(catalog: &MacroCatalog) -> Vec<&str> {
        catalog.entries().iter().map(MacroEntry::key).collect()
    }

    #[test]
    fn a_macro_the_engine_would_refuse_or_that_has_several_lines_is_refused_with_its_reason() {
        let long = "a".repeat(MAX_CONTENT_CHARS + 1);
        for (key, content, problem) in [
            (" ", "x", MacroProblem::NoKey),
            ("a b", "x", MacroProblem::KeyNotTypable),
            ("a.b", "x", MacroProblem::KeyNotTypable),
            ("a\u{200B}b", "x", MacroProblem::KeyNotTypable),
            (long.as_str(), "x", MacroProblem::KeyTooLong),
            ("a", " ", MacroProblem::NoContent),
            ("a", "x\ny", MacroProblem::SeveralLines),
            ("a", "x\ty", MacroProblem::SeveralLines),
            ("a", "x\u{2028}y", MacroProblem::SeveralLines),
            ("a", "\u{200B} \u{2800}", MacroProblem::NoContent),
            ("vn\u{FE0F}", "x", MacroProblem::KeyNotTypable),
            ("a", long.as_str(), MacroProblem::ContentTooLong),
        ] {
            assert_eq!(MacroEntry::new(key, content), Err(problem));
        }
        let kept = entry(" vn ", " Việt Nam ");
        assert_eq!((kept.key(), kept.content()), ("vn", " Việt Nam "));
        assert!(!format!("{kept:?}").contains("Nam"));
    }

    #[test]
    fn keys_are_unique_whatever_the_case_and_every_change_is_a_new_version() {
        let first = MacroCatalog::default()
            .with(entry("vn", "Việt Nam"))
            .unwrap();
        let second = first.with(entry("VN", "Vietnam")).unwrap();
        assert_eq!(keys(&second), ["VN"]);
        assert_eq!(second.table().len(), 1);
        assert!(second.table().version() > first.table().version());
        assert_eq!(
            second.find(&entry("Vn", "x")),
            Some(&entry("VN", "Vietnam"))
        );
        let third = second
            .with(entry("a", "b"))
            .unwrap()
            .without(&entry("vN", "x"));
        assert_eq!(keys(&third), ["a"]);
        assert_eq!(third.without(&entry("zz", "x")), third);
    }

    #[test]
    fn a_plan_counts_and_changes_nothing_until_it_is_carried_out() {
        let (mine, _) = MacroCatalog::from_file([("a", "1"), ("b", "2")]);
        let plan = mine.plan_import(vec![
            entry("a", "1"),
            entry("B", "khác"),
            entry("c", "3"),
            entry("C", "lần hai"),
            entry("b", "lần ba"),
        ]);
        let counts = (
            plan.new_count(),
            plan.same_key_count(),
            plan.unchanged,
            plan.repeated,
        );
        assert_eq!(counts, (1, 1, 1, 2));
        let content = |c: &MacroCatalog| {
            let all = c.entries().iter().map(|e| e.content().to_owned());
            all.collect::<Vec<_>>()
        };
        assert_eq!(
            content(&mine.import(&plan, Duplicates::Keep)),
            ["1", "2", "3"]
        );
        assert_eq!(
            content(&mine.import(&plan, Duplicates::Replace)),
            ["1", "khác", "3"]
        );
    }

    #[test]
    fn there_is_a_limit_for_the_number_and_for_the_size_of_the_file() {
        let four = || {
            (0..4)
                .map(|i| entry(&format!("k{i}"), "\"\"\"\""))
                .collect()
        };
        let (one, _) = MacroCatalog::from_file([("k0", "cũ")]);
        // k0 is there already; its new content needs room too.
        let cost = entry("k0", "\"\"\"\"").cost();
        assert_eq!(cost, 2 + 8 + ENTRY_OVERHEAD, "quotes count twice");
        for (macros, bytes, new) in [(3, 10_000, 2), (100, one.entries[0].cost() + 3 * cost, 2)] {
            let plan = one.plan_within(four(), Limits { macros, bytes });
            assert_eq!((plan.new_count(), plan.no_room), (new, 3 - new));
            let entries = one.import(&plan, Duplicates::Replace).entries;
            assert!(fits(&entries, Limits { macros, bytes }));
        }
        let entries: Vec<_> = four();
        assert!(!fits(
            &entries,
            Limits {
                macros: 3,
                bytes: 10_000
            }
        ));
        assert!(!fits(
            &entries,
            Limits {
                macros: 9,
                bytes: 4 * cost - 1
            }
        ));
    }

    #[test]
    fn a_file_edited_by_hand_gives_a_catalog_that_keeps_every_rule() {
        let pairs = [
            ("b", "2"),
            ("a", "1"),
            ("a.b", "x"),
            ("A", "lần hai"),
            ("c", "x\ny"),
        ];
        let (catalog, left_out) = MacroCatalog::from_file(pairs);
        assert_eq!((keys(&catalog), left_out), (vec!["a", "b"], 3));
        assert_eq!(catalog.table().len(), 2);
        let pairs = catalog.entries().iter().map(|e| (e.key(), e.content()));
        assert_eq!(MacroCatalog::from_file(pairs), (catalog.clone(), 0));
    }

    #[test]
    fn search_looks_at_keys_and_contents() {
        let (catalog, _) = MacroCatalog::from_file([("vn", "Việt Nam"), ("hn", "Hà Nội")]);
        let found = |text| {
            catalog
                .search(text)
                .map(MacroEntry::key)
                .collect::<Vec<_>>()
        };
        assert_eq!(found(" "), ["hn", "vn"]);
        assert_eq!(found("VIỆT"), ["vn"]);
        assert_eq!(found("Hn"), ["hn"]);
        assert!(found("zz").is_empty());
    }
}
