//! What is known about a released version. The makers of OKey sign all of it.

use privacy_permissions::domain::connection::{ProgramFile, Version};

/// Longest text in one language.
const MAX_TEXT: usize = 16 * 1024;

/// A text for the user in both languages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notes {
    /// Vietnamese.
    pub vi: String,
    /// English.
    pub en: String,
}

impl Notes {
    /// The text; `None` when one language is missing, too long or not plain text.
    pub fn new(vi: &str, en: &str) -> Option<Self> {
        let clean = |text: &str| {
            let text = text.trim().replace("\r\n", "\n");
            let plain = !text.chars().any(|c| c.is_control() && c != '\n');
            (plain && !text.is_empty() && text.len() <= MAX_TEXT).then_some(text)
        };
        Some(Self {
            vi: clean(vi)?,
            en: clean(en)?,
        })
    }
}

/// Day of a release.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ReleaseDate {
    year: u16,
    month: u8,
    day: u8,
}

impl ReleaseDate {
    /// Reads `2026-12-28`.
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split('-');
        let date = Self {
            year: parts.next()?.parse().ok()?,
            month: parts.next()?.parse().ok()?,
            day: parts.next()?.parse().ok()?,
        };
        let real = (2026..=9999).contains(&date.year)
            && (1..=12).contains(&date.month)
            && (1..=31).contains(&date.day);
        // Written again it must be the same text.
        let same = format!("{:04}-{:02}-{:02}", date.year, date.month, date.day) == text;
        (real && same && parts.next().is_none()).then_some(date)
    }

    /// The day as people read it.
    pub fn short(self) -> String {
        format!("{:02}/{:02}/{:04}", self.day, self.month, self.year)
    }
}

/// SHA-256 of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sha256(pub [u8; 32]);

impl Sha256 {
    /// Reads 64 hexadecimal digits in lower case.
    pub fn parse(text: &str) -> Option<Self> {
        let digit = |b: &u8| match b {
            b'0'..=b'9' => Some(b - b'0'),
            b'a'..=b'f' => Some(b - b'a' + 10),
            _ => None,
        };
        let digits: Vec<_> = text.as_bytes().iter().map(digit).collect::<Option<_>>()?;
        let (pairs, []) = digits.as_chunks::<2>() else {
            return None;
        };
        let bytes: Vec<_> = pairs.iter().map(|[high, low]| high << 4 | low).collect();
        bytes.try_into().ok().map(Self)
    }
}

/// Size and content of one file, as signed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileDescriptor {
    /// Which one.
    pub file: ProgramFile,
    /// Bytes.
    pub size: u64,
    /// Content.
    pub sha256: Sha256,
}

/// A released version. As such it says nothing about trust: that is what
/// [`crate::application::verify::VerifiedRelease`] is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    /// Version.
    pub version: Version,
    /// When it was released.
    pub date: ReleaseDate,
    /// What changed.
    pub changes: Notes,
    /// What changed about permissions, connections and privacy; "nothing" is said too.
    pub privacy: Notes,
    files: Vec<FileDescriptor>,
}

impl ReleaseInfo {
    /// Puts a release together; `None` unless every file of OKey is described exactly once.
    pub fn new(
        version: Version,
        date: ReleaseDate,
        changes: Notes,
        privacy: Notes,
        mut files: Vec<FileDescriptor>,
    ) -> Option<Self> {
        files.sort_by_key(|d| d.file);
        let complete = files.iter().map(|d| d.file).eq(ProgramFile::ALL);
        complete.then_some(Self {
            version,
            date,
            changes,
            privacy,
            files,
        })
    }

    /// Every file, in the order they are replaced.
    pub fn files(&self) -> &[FileDescriptor] {
        &self.files
    }

    /// The description of a file.
    pub fn descriptor(&self, file: ProgramFile) -> Option<&FileDescriptor> {
        self.files.iter().find(|d| d.file == file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_date_and_a_fingerprint_are_read_strictly() {
        assert_eq!(
            ReleaseDate::parse("2026-12-28").unwrap().short(),
            "28/12/2026"
        );
        for bad in [
            "",
            "2026-12",
            "2026-13-01",
            "2026-1-1",
            "2026-12-28-1",
            "26-12-28",
            "+026-12-28",
        ] {
            assert_eq!(ReleaseDate::parse(bad), None, "{bad}");
        }
        let text = "0f".repeat(32);
        assert_eq!(Sha256::parse(&text), Some(Sha256([15; 32])));
        for bad in [
            "0F".repeat(32),
            "0f".repeat(31),
            "0f".repeat(33),
            format!("{text}0"),
            "0g".repeat(32),
        ] {
            assert_eq!(Sha256::parse(&bad), None, "{bad}");
        }
    }

    #[test]
    fn notes_need_both_languages_as_plain_text() {
        let notes = Notes::new(" Sửa lỗi\r\nThêm ", "Fixes").unwrap();
        assert_eq!(notes.vi, "Sửa lỗi\nThêm");
        for (vi, en) in [("", "x"), ("x", "  "), ("x\u{1b}[2J", "x"), ("x", "a\tb")] {
            assert_eq!(Notes::new(vi, en), None);
        }
        assert_eq!(Notes::new(&"x".repeat(MAX_TEXT + 1), "x"), None);
    }
}
